// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Zero-dependency side-by-side line diff engine for Aurora-RS (`File -> Compare` / `--diff`).
//!
//! Uses prefix/suffix trimming + exact LCS dynamic programming (with bounded fallback for huge
//! inputs) and pairs adjacent Removed+Added runs into `Modified` rows for clean side-by-side view.

/// Kind of aligned side-by-side diff row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffRowKind {
    Equal,
    Added,
    Removed,
    Modified,
}

/// One aligned row in a side-by-side diff view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffRow {
    pub kind: DiffRowKind,
    pub left_line: Option<usize>,
    pub left_text: String,
    pub right_line: Option<usize>,
    pub right_text: String,
}

/// Complete side-by-side diff result with summary counters.
#[derive(Debug, Clone, Default)]
pub struct DiffResult {
    pub left_title: String,
    pub right_title: String,
    pub rows: Vec<DiffRow>,
    pub equal: usize,
    pub added: usize,
    pub removed: usize,
    pub modified: usize,
}

impl DiffResult {
    /// Total number of non-equal rows.
    pub fn diff_count(&self) -> usize {
        self.added + self.removed + self.modified
    }

    /// Finds the 0-based index of the next diff hunk after `from_row_0`.
    pub fn next_hunk(&self, from_row_0: usize) -> Option<usize> {
        let mut i = from_row_0;
        // Skip current diff run if we are already inside one.
        while i < self.rows.len() && self.rows[i].kind != DiffRowKind::Equal {
            i += 1;
        }
        // Find start of next non-equal run.
        while i < self.rows.len() && self.rows[i].kind == DiffRowKind::Equal {
            i += 1;
        }
        if i < self.rows.len() {
            Some(i)
        } else {
            // Wrap around from top
            self.rows.iter().position(|r| r.kind != DiffRowKind::Equal)
        }
    }

    /// Finds the 0-based index of the previous diff hunk before `from_row_0`.
    pub fn prev_hunk(&self, from_row_0: usize) -> Option<usize> {
        if self.rows.is_empty() {
            return None;
        }
        let mut i = from_row_0.min(self.rows.len() - 1);
        // Step back out of current diff run.
        while i > 0 && self.rows[i].kind != DiffRowKind::Equal {
            i -= 1;
        }
        // Step back across equal lines to find previous diff run end.
        while i > 0 && self.rows[i].kind == DiffRowKind::Equal {
            i -= 1;
        }
        if self.rows[i].kind != DiffRowKind::Equal {
            // Walk to the start of that hunk.
            while i > 0 && self.rows[i - 1].kind != DiffRowKind::Equal {
                i -= 1;
            }
            return Some(i);
        }
        // Wrap around from bottom.
        let mut last = self.rows.len();
        while last > 0 {
            last -= 1;
            if self.rows[last].kind != DiffRowKind::Equal {
                while last > 0 && self.rows[last - 1].kind != DiffRowKind::Equal {
                    last -= 1;
                }
                return Some(last);
            }
        }
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RawOp {
    Equal(usize, usize),
    Remove(usize),
    Add(usize),
}

/// Computes a side-by-side diff between two line slices.
pub fn diff_lines(
    left_title: impl Into<String>,
    left: &[&str],
    right_title: impl Into<String>,
    right: &[&str],
) -> DiffResult {
    let mut ops = Vec::with_capacity(left.len().max(right.len()));

    // 1. Common prefix
    let mut prefix = 0usize;
    let min_len = left.len().min(right.len());
    while prefix < min_len && left[prefix] == right[prefix] {
        ops.push(RawOp::Equal(prefix, prefix));
        prefix += 1;
    }

    // 2. Common suffix
    let mut l_end = left.len();
    let mut r_end = right.len();
    while l_end > prefix && r_end > prefix && left[l_end - 1] == right[r_end - 1] {
        l_end -= 1;
        r_end -= 1;
    }

    // 3. Middle diff (LCS DP for bounded region, fast greedy sync for huge regions)
    let l_mid = &left[prefix..l_end];
    let r_mid = &right[prefix..r_end];
    const MAX_DP_CELLS: usize = 2_500_000;
    if l_mid.is_empty() {
        for j in 0..r_mid.len() {
            ops.push(RawOp::Add(prefix + j));
        }
    } else if r_mid.is_empty() {
        for i in 0..l_mid.len() {
            ops.push(RawOp::Remove(prefix + i));
        }
    } else if l_mid.len().saturating_mul(r_mid.len()) <= MAX_DP_CELLS {
        let cols = r_mid.len() + 1;
        let mut dp = vec![0u32; (l_mid.len() + 1) * cols];
        for i in (0..l_mid.len()).rev() {
            for j in (0..r_mid.len()).rev() {
                dp[i * cols + j] = if l_mid[i] == r_mid[j] {
                    dp[(i + 1) * cols + (j + 1)] + 1
                } else {
                    dp[(i + 1) * cols + j].max(dp[i * cols + (j + 1)])
                };
            }
        }
        let mut i = 0usize;
        let mut j = 0usize;
        while i < l_mid.len() && j < r_mid.len() {
            if l_mid[i] == r_mid[j] {
                ops.push(RawOp::Equal(prefix + i, prefix + j));
                i += 1;
                j += 1;
            } else if dp[(i + 1) * cols + j] >= dp[i * cols + (j + 1)] {
                ops.push(RawOp::Remove(prefix + i));
                i += 1;
            } else {
                ops.push(RawOp::Add(prefix + j));
                j += 1;
            }
        }
        while i < l_mid.len() {
            ops.push(RawOp::Remove(prefix + i));
            i += 1;
        }
        while j < r_mid.len() {
            ops.push(RawOp::Add(prefix + j));
            j += 1;
        }
    } else {
        // Windowed lookahead fallback for huge diverging inputs
        let mut i = 0usize;
        let mut j = 0usize;
        const LOOKAHEAD: usize = 64;
        while i < l_mid.len() && j < r_mid.len() {
            if l_mid[i] == r_mid[j] {
                ops.push(RawOp::Equal(prefix + i, prefix + j));
                i += 1;
                j += 1;
            } else {
                let mut found_r = None;
                for k in 1..=LOOKAHEAD.min(r_mid.len() - j - 1) {
                    if l_mid[i] == r_mid[j + k] {
                        found_r = Some(k);
                        break;
                    }
                }
                let mut found_l = None;
                for k in 1..=LOOKAHEAD.min(l_mid.len() - i - 1) {
                    if l_mid[i + k] == r_mid[j] {
                        found_l = Some(k);
                        break;
                    }
                }
                match (found_l, found_r) {
                    (Some(kl), Some(kr)) if kl <= kr => {
                        for _ in 0..kl {
                            ops.push(RawOp::Remove(prefix + i));
                            i += 1;
                        }
                    }
                    (_, Some(kr)) => {
                        for _ in 0..kr {
                            ops.push(RawOp::Add(prefix + j));
                            j += 1;
                        }
                    }
                    (Some(kl), None) => {
                        for _ in 0..kl {
                            ops.push(RawOp::Remove(prefix + i));
                            i += 1;
                        }
                    }
                    (None, None) => {
                        ops.push(RawOp::Remove(prefix + i));
                        ops.push(RawOp::Add(prefix + j));
                        i += 1;
                        j += 1;
                    }
                }
            }
        }
        while i < l_mid.len() {
            ops.push(RawOp::Remove(prefix + i));
            i += 1;
        }
        while j < r_mid.len() {
            ops.push(RawOp::Add(prefix + j));
            j += 1;
        }
    }

    // 4. Append suffix
    let suffix_len = left.len() - l_end;
    for k in 0..suffix_len {
        ops.push(RawOp::Equal(l_end + k, r_end + k));
    }

    // 5. Pair adjacent Remove + Add runs into Modified rows
    let mut rows = Vec::with_capacity(ops.len());
    let mut equal = 0usize;
    let mut added = 0usize;
    let mut removed = 0usize;
    let mut modified = 0usize;

    let mut idx = 0usize;
    while idx < ops.len() {
        match ops[idx] {
            RawOp::Equal(li, ri) => {
                rows.push(DiffRow {
                    kind: DiffRowKind::Equal,
                    left_line: Some(li + 1),
                    left_text: left[li].to_string(),
                    right_line: Some(ri + 1),
                    right_text: right[ri].to_string(),
                });
                equal += 1;
                idx += 1;
            }
            RawOp::Remove(_) | RawOp::Add(_) => {
                let mut rems = Vec::new();
                let mut adds = Vec::new();
                while idx < ops.len() {
                    match ops[idx] {
                        RawOp::Remove(li) => {
                            rems.push(li);
                            idx += 1;
                        }
                        RawOp::Add(ri) => {
                            adds.push(ri);
                            idx += 1;
                        }
                        RawOp::Equal(_, _) => break,
                    }
                }
                let paired = rems.len().min(adds.len());
                for k in 0..paired {
                    rows.push(DiffRow {
                        kind: DiffRowKind::Modified,
                        left_line: Some(rems[k] + 1),
                        left_text: left[rems[k]].to_string(),
                        right_line: Some(adds[k] + 1),
                        right_text: right[adds[k]].to_string(),
                    });
                    modified += 1;
                }
                for &li in &rems[paired..] {
                    rows.push(DiffRow {
                        kind: DiffRowKind::Removed,
                        left_line: Some(li + 1),
                        left_text: left[li].to_string(),
                        right_line: None,
                        right_text: String::new(),
                    });
                    removed += 1;
                }
                for &ri in &adds[paired..] {
                    rows.push(DiffRow {
                        kind: DiffRowKind::Added,
                        left_line: None,
                        left_text: String::new(),
                        right_line: Some(ri + 1),
                        right_text: right[ri].to_string(),
                    });
                    added += 1;
                }
            }
        }
    }

    DiffResult {
        left_title: left_title.into(),
        right_title: right_title.into(),
        rows,
        equal,
        added,
        removed,
        modified,
    }
}
