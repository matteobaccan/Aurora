// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Modular utilities for Aurora-RS:
//! - Multi-file recursive Aurora RegExp search (`SCAN` / `SCAN2` / `SCAN3`)
//! - `TRAN.AML` as-you-type abbreviation / translation table loader
//! - Desktop & Project (`default.dsk` / `default.prj`) persistence
//! - `file:line` argument parser and `gotoerror` parser.

use aurora_core::{EditorConfig, Position, WindowSettings};
use aurora_regex::{SearchOptions, search_str};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// A single match found by multi-file `scan_directory`.
#[derive(Debug, Clone)]
pub struct ScanHit {
    pub path: PathBuf,
    pub line: usize,
    pub col: usize,
    pub snippet: String,
}

/// Recursively scans files under `root` for `pattern` using Aurora RegExp options (`ix`, etc.).
/// Skips binary files, `.git`, and `target` build directories to stay fast.
pub fn scan_directory(
    root: &Path,
    pattern: &str,
    flags: &str,
    max_hits: usize,
) -> Vec<ScanHit> {
    let mut hits = Vec::new();
    let opts = SearchOptions::from_aml_flags(flags);
    scan_dir_rec(root, pattern, opts, max_hits.max(1), &mut hits);
    hits
}

fn scan_dir_rec(
    dir: &Path,
    pattern: &str,
    opts: SearchOptions,
    max_hits: usize,
    hits: &mut Vec<ScanHit>,
) {
    if hits.len() >= max_hits {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();

    for path in entries {
        if hits.len() >= max_hits {
            break;
        }
        if path.is_dir() {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if matches!(name, ".git" | "target" | "node_modules" | ".hg" | ".svn") {
                continue;
            }
            scan_dir_rec(&path, pattern, opts, max_hits, hits);
        } else if path.is_file() {
            let Ok(meta) = fs::metadata(&path) else {
                continue;
            };
            // Skip very large files (> 4 MB)
            if meta.len() > 4 * 1024 * 1024 {
                continue;
            }
            let Ok(bytes) = fs::read(&path) else {
                continue;
            };
            // Skip binary files containing NUL bytes
            if bytes.iter().take(4096).any(|&b| b == 0) {
                continue;
            }
            let text = String::from_utf8_lossy(&bytes);
            for (idx, line) in text.lines().enumerate() {
                if hits.len() >= max_hits {
                    break;
                }
                if let Ok(Some(m)) = search_str(line, pattern, 0, 0, None, opts) {
                    hits.push(ScanHit {
                        path: path.clone(),
                        line: idx + 1,
                        col: m.start_char + 1,
                        snippet: line.trim().chars().take(80).collect(),
                    });
                }
            }
        }
    }
}

/// Full Aurora/32 `TRAN.AML` translation table supporting:
/// - `immediate`: words without trailing `*` (expanded immediately when the final char is typed)
/// - `delimited`: words defined with trailing `*` (expanded only on a word delimiter like space)
/// - `macro_funcs`: AML macro translations (`dt`, `bip*`, or custom `function <name>` in `TRAN.AML`).
#[derive(Debug, Clone, Default)]
pub struct TranslationTable {
    pub immediate: HashMap<String, String>,
    pub delimited: HashMap<String, String>,
    pub macro_funcs: std::collections::HashSet<String>,
}

impl TranslationTable {
    pub fn is_empty(&self) -> bool {
        self.immediate.is_empty() && self.delimited.is_empty() && self.macro_funcs.is_empty()
    }

    pub fn parse_aml_bytes(&mut self, bytes: &[u8]) {
        let text = aurora_core::decode_cp437(bytes);
        let mut current_when: Option<String> = None;
        let mut in_block_comment = false;

        for raw_line in text.lines() {
            let mut line = raw_line.trim();
            if in_block_comment {
                if let Some(end) = line.find("*/") {
                    line = line[end + 2..].trim();
                    in_block_comment = false;
                } else {
                    continue;
                }
            }
            if line.is_empty() || line.starts_with("//") {
                continue;
            }
            if let Some(bc) = line.find("/*") {
                if !line[bc + 2..].contains("*/") {
                    in_block_comment = true;
                }
                line = line[..bc].trim();
                if line.is_empty() {
                    continue;
                }
            }
            let lower = line.to_ascii_lowercase();
            // 1. Classic `TRAN.AML` syntax: `set "abbr" "expansion"`
            if lower.starts_with("set ") || lower.starts_with("set\t") {
                let rest = line[3..].trim();
                if let Some((k, after)) = extract_quoted_with_rest(rest)
                    && let Some((v, _)) = extract_quoted_with_rest(after)
                    && !k.is_empty()
                {
                    if let Some(base) = k.strip_suffix('*') {
                        self.delimited.insert(base.to_string(), v);
                    } else {
                        self.immediate.insert(k, v);
                    }
                }
                continue;
            }
            // 2. Macro translation: `function dt` or `function "bip*"`
            if lower.starts_with("function ") || lower.starts_with("function\t") {
                let rest = line[8..].trim();
                let fname = if let Some((q, _)) = extract_quoted_with_rest(rest) {
                    q
                } else {
                    rest.split_whitespace().next().unwrap_or("").to_string()
                };
                if !fname.is_empty() {
                    self.macro_funcs.insert(fname);
                }
                continue;
            }
            // 3. Legacy `when "abbr"` + `instext "expansion"`
            if lower.starts_with("when ") {
                current_when = extract_quoted(&line[5..]);
            } else if let Some(key) = &current_when
                && (lower.contains("instext") || lower.contains("writetext") || lower.contains("ovltext"))
                && let Some(val) = extract_quoted(line)
            {
                if let Some(base) = key.strip_suffix('*') {
                    self.delimited.insert(base.to_string(), val);
                } else {
                    self.immediate.insert(key.clone(), val);
                }
                current_when = None;
            }
        }
    }
}

/// Loads `TranslationTable` with built-in classic `TRAN.AML` defaults merged with `bootpath/TRAN.AML` and `start_dir/TRAN.AML`.
pub fn load_translation_table(bootpath: &Path, start_dir: &Path) -> TranslationTable {
    let mut table = TranslationTable::default();
    const DEFAULTS: &[(&str, &str)] = &[
        ("adn", "and"),
        ("asap", "as soon as possible"),
        ("aurora", "The Aurora Editor"),
        ("btw", "by the way,"),
        ("don;t", "don't"),
        ("etc", "et cetera"),
        ("imho", "In my humble opinion,"),
        ("incl", "include"),
        ("occurence", "occurrence"),
        ("recieve", "receive"),
        ("teh", "the"),
    ];
    for &(k, v) in DEFAULTS {
        table.immediate.insert(k.to_string(), v.to_string());
    }
    table.macro_funcs.insert("dt".into());
    table.macro_funcs.insert("bip*".into());

    for dir in [bootpath, start_dir] {
        let p = dir.join("TRAN.AML");
        if let Ok(bytes) = fs::read(&p) {
            table.parse_aml_bytes(&bytes);
        }
    }
    table
}

fn extract_quoted_with_rest(s: &str) -> Option<(String, &str)> {
    let trimmed = s.trim_start();
    let quote = trimmed.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let after = &trimmed[quote.len_utf8()..];
    let end = after.find(quote)?;
    Some((after[..end].to_string(), &after[end + quote.len_utf8()..]))
}

fn extract_quoted(s: &str) -> Option<String> {
    for quote in ['"', '\''] {
        if let Some(start) = s.find(quote) {
            let after = &s[start + 1..];
            if let Some(end) = after.find(quote) {
                return Some(after[..end].to_string());
            }
        }
    }
    None
}

/// Entry persisted in a desktop/project file (`default.dsk` / `default.prj`).
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopWindowEntry {
    pub path: PathBuf,
    pub row: usize,
    pub col: usize,
}

/// Saves open editor windows and cursor positions to a `.dsk`/`.prj` file.
#[allow(dead_code)]
pub fn save_desktop_file(path: &Path, entries: &[DesktopWindowEntry]) -> std::io::Result<()> {
    let mut out = String::from("# Aurora-RS Desktop/Project State\n");
    for e in entries {
        out.push_str(&format!("file={} | row={} | col={}\n", e.path.display(), e.row, e.col));
    }
    fs::write(path, out)
}

/// Loads desktop/project entries from a `.dsk`/`.prj` file.
#[allow(dead_code)]
pub fn load_desktop_file(path: &Path) -> Vec<DesktopWindowEntry> {
    let Ok(content) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut entries = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("file=") {
            let mut parts = rest.split(" | ");
            let fpath = parts.next().unwrap_or("").trim();
            let mut row = 1usize;
            let mut col = 1usize;
            for p in parts {
                if let Some(r) = p.trim().strip_prefix("row=") {
                    row = r.parse().unwrap_or(1).max(1);
                } else if let Some(c) = p.trim().strip_prefix("col=") {
                    col = c.parse().unwrap_or(1).max(1);
                }
            }
            if !fpath.is_empty() {
                entries.push(DesktopWindowEntry {
                    path: PathBuf::from(fpath),
                    row,
                    col,
                });
            }
        } else {
            // Classic Aurora default.prj plain file paths (one per line)
            let p = PathBuf::from(trimmed);
            if p.exists() {
                entries.push(DesktopWindowEntry { path: p, row: 1, col: 1 });
            }
        }
    }
    entries
}

/// Parses `path:line` or `path(line)` into `(PathBuf, Option<usize>)`.
/// Carefully preserves Windows drive letters like `C:\foo.rs:42`.
pub fn parse_file_line_spec(spec: &str) -> (PathBuf, Option<usize>) {
    // Check `path(line)` format (MSVC/Aurora compiler errors)
    if let Some(open) = spec.rfind('(')
        && let Some(close) = spec[open..].find(')') {
            let num_str = &spec[open + 1..open + close];
            if let Ok(line) = num_str.trim().parse::<usize>() {
                let p = spec[..open].trim();
                if !p.is_empty() {
                    return (PathBuf::from(p), Some(line.max(1)));
                }
            }
        }
    // Check `path:line` format (Rust/GCC/Cargo errors)
    if let Some(colon) = spec.rfind(':') {
        // Ignore Windows drive colon at index 1 (`C:\...`)
        if colon > 1 {
            let after = &spec[colon + 1..];
            let num_part = after.split(':').next().unwrap_or(after);
            if let Ok(line) = num_part.trim().parse::<usize>() {
                let p = spec[..colon].trim();
                if !p.is_empty() && !Path::new(spec).exists() {
                    return (PathBuf::from(p), Some(line.max(1)));
                }
            }
        }
    }
    (PathBuf::from(spec), None)
}

/// Extracts a `(PathBuf, usize)` error location from a compiler/log output line (`gotoerror`).
pub fn extract_error_location(line: &str, base_dir: &Path) -> Option<(PathBuf, usize)> {
    for token in line.split_whitespace() {
        let cleaned = token.trim_matches(|c: char| matches!(c, ',' | ';' | '"' | '\'' | '>' | '['));
        let (p, line_opt) = parse_file_line_spec(cleaned);
        if let Some(lnum) = line_opt {
            if p.is_file() {
                return Some((p, lnum));
            }
            let joined = base_dir.join(&p);
            if joined.is_file() {
                return Some((joined, lnum));
            }
        }
    }
    None
}

/// Full parsed Aurora Open prompt specification (`/ibcenzlhrvp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenSpec {
    pub path: PathBuf,
    pub line: Option<usize>,
    pub binary_len: Option<usize>,
    /// `/i` — insert file at cursor in current buffer
    pub insert_into_current: bool,
    /// `/c` — open in current window (replace buffer)
    pub reuse_window: bool,
    /// `/z` — open maximized
    pub maximize: bool,
    /// `/n` — create new even if exists
    pub force_new: bool,
    /// `/h` — open with Hex View enabled
    pub hex_view: bool,
    /// `/v` — view-only (read-only)
    pub view_only: bool,
    /// `/e` — open as edit window even if directory/wildcard
    pub force_edit: bool,
    /// `/r` — reload if already open
    pub reload: bool,
    /// `/p` — load as project/desktop file
    pub project_file: bool,
}

/// Parses an Aurora Open prompt specification supporting classic flags
/// (`path/b16`, `path/ibcenzlhrvp`, `path/l42`, `path:42`).
pub fn parse_open_spec_full(spec: &str, default_bin_len: usize) -> OpenSpec {
    let mut out = OpenSpec {
        path: PathBuf::new(),
        line: None,
        binary_len: None,
        insert_into_current: false,
        reuse_window: false,
        maximize: false,
        force_new: false,
        hex_view: false,
        view_only: false,
        force_edit: false,
        reload: false,
        project_file: false,
    };
    let trimmed = spec.trim();
    let mut path_str = trimmed;

    // Look for trailing `/options` segment (only treat as Aurora flags if the segment
    // after the last `/` does not contain path separators and matches option letters/digits,
    // and the full string is not an existing path on Unix/Windows).
    if let Some(idx) = trimmed.rfind('/') {
        let candidate = &trimmed[idx + 1..];
        let before = trimmed[..idx].trim();
        let is_flag_tail = !candidate.is_empty()
            && !before.is_empty()
            && !Path::new(trimmed).exists()
            && parse_open_flags(candidate, default_bin_len, &mut out);
        if is_flag_tail {
            path_str = before;
        }
    }

    let (p, line_opt) = parse_file_line_spec(path_str);
    out.path = p;
    if out.line.is_none() {
        out.line = line_opt;
    }
    out
}

fn parse_open_flags(tail: &str, default_bin_len: usize, out: &mut OpenSpec) -> bool {
    let mut tmp = out.clone();
    let bytes = tail.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let ch = (bytes[i] as char).to_ascii_lowercase();
        i += 1;
        match ch {
            'b' => {
                let start = i;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                let n = if i > start {
                    tail[start..i].parse::<usize>().ok().filter(|&v| v > 0)
                } else {
                    None
                };
                tmp.binary_len = Some(n.unwrap_or(default_bin_len.max(1)));
            }
            'l' => {
                let start = i;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                if i > start
                    && let Ok(row) = tail[start..i].parse::<usize>()
                {
                    tmp.line = Some(row.max(1));
                }
            }
            'i' => tmp.insert_into_current = true,
            'c' => tmp.reuse_window = true,
            'z' => tmp.maximize = true,
            'n' => tmp.force_new = true,
            'h' => tmp.hex_view = true,
            'v' => tmp.view_only = true,
            'e' => tmp.force_edit = true,
            'r' => tmp.reload = true,
            'p' => tmp.project_file = true,
            _ => return false,
        }
    }
    *out = tmp;
    true
}

/// Parses an Aurora Open prompt specification supporting:
/// - Classic binary record length suffix: `M:\CorsoHTML\README.md/b16` (`open binary.png`!)
/// - Line jump suffix: `src/main.rs:42`
///
/// Returns `(path, line_opt, binary_len_opt)`.
#[allow(dead_code)]
pub fn parse_open_spec(spec: &str) -> (PathBuf, Option<usize>, Option<usize>) {
    let full = parse_open_spec_full(spec, 16);
    (full.path, full.line, full.binary_len)
}

/// Completes a partial file/directory path in Prompts (`<tab>` key).
/// Returns `(completed_string, candidate_names)`.
pub fn complete_path(input: &str, base_dir: &Path) -> (String, Vec<String>) {
    let trimmed = input.trim();
    let sep = if trimmed.contains('\\') || cfg!(windows) {
        '\\'
    } else {
        '/'
    };
    let (dir_prefix, file_prefix) = match trimmed.rfind(['\\', '/']) {
        Some(idx) => (&trimmed[..=idx], &trimmed[idx + 1..]),
        None => ("", trimmed),
    };

    let search_dir = if dir_prefix.is_empty() {
        base_dir.to_path_buf()
    } else {
        let p = PathBuf::from(dir_prefix);
        if p.is_absolute() {
            p
        } else {
            base_dir.join(p)
        }
    };

    let Ok(rd) = fs::read_dir(&search_dir) else {
        return (input.to_string(), Vec::new());
    };

    let pref_low = file_prefix.to_ascii_lowercase();
    let mut matches: Vec<(String, bool)> = Vec::new();
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.to_ascii_lowercase().starts_with(&pref_low) {
            let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
            matches.push((name, is_dir));
        }
    }
    matches.sort_by_key(|a| a.0.to_ascii_lowercase());

    if matches.is_empty() {
        return (input.to_string(), Vec::new());
    }

    let candidates: Vec<String> = matches
        .iter()
        .map(|(n, d)| if *d { format!("{n}{sep}") } else { n.clone() })
        .collect();

    if matches.len() == 1 {
        let (ref name, is_dir) = matches[0];
        let mut completed = format!("{dir_prefix}{name}");
        if is_dir {
            completed.push(sep);
        }
        return (completed, candidates);
    }

    // Longest common prefix (case-preserving from first match)
    let first_chars: Vec<char> = matches[0].0.chars().collect();
    let mut lcp_len = first_chars.len();
    for (m, _) in &matches[1..] {
        let mc: Vec<char> = m.chars().collect();
        let mut k = 0;
        while k < lcp_len && k < mc.len() && first_chars[k].eq_ignore_ascii_case(&mc[k]) {
            k += 1;
        }
        lcp_len = k;
    }
    let lcp: String = first_chars[..lcp_len].iter().collect();
    (format!("{dir_prefix}{lcp}"), candidates)
}

/// Saves the Macro List catalog back to `<bootpath>/MACRO/MACLIST.DAT`.
pub fn save_macro_catalog(bootpath: &Path, entries: &[(String, String)]) -> std::io::Result<()> {
    let dir = bootpath.join("MACRO");
    let _ = fs::create_dir_all(&dir);
    let mut out = String::new();
    for (name, desc) in entries {
        if desc.is_empty() {
            out.push_str(&format!("{name}\n"));
        } else {
            out.push_str(&format!("{name:<14}  {desc}\n"));
        }
    }
    fs::write(dir.join("MACLIST.DAT"), out)
}

/// Persisted state of one open window inside `Default.prj` / session files.
#[derive(Debug, Clone)]
pub struct SessionWindow {
    pub is_fmgr: bool,
    pub path: PathBuf,
    pub row: usize,
    pub col: usize,
    pub view_top: usize,
    pub view_left: usize,
    pub rect: (i32, i32, i32, i32),
    pub maximized: bool,
    pub minimized: bool,
    pub settings: WindowSettings,
}

/// Complete Aurora-RS Project / Session state (`Default.prj`).
#[derive(Debug, Clone, Default)]
pub struct SessionState {
    pub windows: Vec<SessionWindow>,
    pub histories: HashMap<String, Vec<String>>,
    pub saved_positions: HashMap<PathBuf, Position>,
}

/// Saves full multi-window + history + per-file cursor positions to a `.prj` / `.dsk` file.
pub fn save_session_file(path: &Path, state: &SessionState) -> std::io::Result<()> {
    let mut out = String::from("# Aurora-RS Project/Session State v2\n");
    for w in &state.windows {
        let kind = if w.is_fmgr { "fmgr" } else { "edit" };
        let flags = format!(
            "{}{}{}{}{}{}{}{}{}{}{}{}{}",
            if w.settings.autoindent { 'A' } else { '-' },
            if w.settings.backup { 'B' } else { '-' },
            if w.settings.draw_mode { 'D' } else { '-' },
            if w.settings.hex_view { 'H' } else { '-' },
            if w.settings.insert_mode { 'I' } else { '-' },
            if w.settings.live_word_wrap { 'L' } else { '-' },
            if w.settings.match_char { 'M' } else { '-' },
            if w.settings.smart_tabs { 'S' } else { '-' },
            if w.settings.translate { 'T' } else { '-' },
            if w.settings.undo_enabled { 'U' } else { '-' },
            if w.settings.variable_tabs { 'V' } else { '-' },
            if w.settings.word_wrap { 'W' } else { '-' },
            if w.settings.syntax_highlight { 'X' } else { '-' },
        );
        out.push_str(&format!(
            "win={kind} | path={} | row={} | col={} | vt={} | vl={} | rect={},{},{},{} | max={} | min={} | flags={flags} | ruler={}\n",
            w.path.display(),
            w.row,
            w.col,
            w.view_top,
            w.view_left,
            w.rect.0,
            w.rect.1,
            w.rect.2,
            w.rect.3,
            if w.maximized { 1 } else { 0 },
            if w.minimized { 1 } else { 0 },
            if w.settings.show_ruler { 1 } else { 0 },
        ));
    }
    for (k, items) in &state.histories {
        for item in items.iter().take(40) {
            let clean = item.replace(['\r', '\n'], " ");
            out.push_str(&format!("hist={k}={clean}\n"));
        }
    }
    for (p, pos) in &state.saved_positions {
        out.push_str(&format!("pos={} | row={} | col={}\n", p.display(), pos.row, pos.col));
    }
    fs::write(path, out)
}

/// Loads full `SessionState` from a `.prj` / `.dsk` file (also backward-compatible with v1 `file=...`).
pub fn load_session_file(path: &Path) -> SessionState {
    let mut state = SessionState::default();
    let Ok(content) = fs::read_to_string(path) else {
        return state;
    };
    for raw in content.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if let Some(rest) = line.strip_prefix("win=") {
            let mut w = SessionWindow {
                is_fmgr: false,
                path: PathBuf::new(),
                row: 1,
                col: 1,
                view_top: 1,
                view_left: 1,
                rect: (0, 0, 79, 23),
                maximized: true,
                minimized: false,
                settings: WindowSettings::default(),
            };
            let mut parts = rest.split(" | ");
            if let Some(k) = parts.next() {
                w.is_fmgr = k.trim().eq_ignore_ascii_case("fmgr");
            }
            for p in parts {
                let p = p.trim();
                if let Some(v) = p.strip_prefix("path=") {
                    w.path = PathBuf::from(v);
                } else if let Some(v) = p.strip_prefix("row=") {
                    w.row = v.parse().unwrap_or(1).max(1);
                } else if let Some(v) = p.strip_prefix("col=") {
                    w.col = v.parse().unwrap_or(1).max(1);
                } else if let Some(v) = p.strip_prefix("vt=") {
                    w.view_top = v.parse().unwrap_or(1).max(1);
                } else if let Some(v) = p.strip_prefix("vl=") {
                    w.view_left = v.parse().unwrap_or(1).max(1);
                } else if let Some(v) = p.strip_prefix("rect=") {
                    let nums: Vec<i32> = v.split(',').filter_map(|n| n.parse().ok()).collect();
                    if nums.len() == 4 {
                        w.rect = (nums[0], nums[1], nums[2], nums[3]);
                    }
                } else if let Some(v) = p.strip_prefix("max=") {
                    w.maximized = v == "1";
                } else if let Some(v) = p.strip_prefix("min=") {
                    w.minimized = v == "1";
                } else if let Some(v) = p.strip_prefix("flags=") {
                    w.settings = WindowSettings::from_default_set(v);
                } else if let Some(v) = p.strip_prefix("ruler=") {
                    w.settings.show_ruler = v == "1";
                }
            }
            if !w.path.as_os_str().is_empty() {
                state.windows.push(w);
            }
        } else if let Some(rest) = line.strip_prefix("hist=") {
            if let Some((k, v)) = rest.split_once('=') {
                state
                    .histories
                    .entry(k.to_string())
                    .or_default()
                    .push(v.to_string());
            }
        } else if let Some(rest) = line.strip_prefix("pos=") {
            let mut parts = rest.split(" | ");
            let fpath = parts.next().unwrap_or("").trim();
            let mut row = 1usize;
            let mut col = 1usize;
            for p in parts {
                if let Some(r) = p.trim().strip_prefix("row=") {
                    row = r.parse().unwrap_or(1).max(1);
                } else if let Some(c) = p.trim().strip_prefix("col=") {
                    col = c.parse().unwrap_or(1).max(1);
                }
            }
            if !fpath.is_empty() {
                state
                    .saved_positions
                    .insert(PathBuf::from(fpath), Position::new(row, col));
            }
        } else if let Some(rest) = line.strip_prefix("file=") {
            // Backward compatibility with v1 desktop files
            let mut parts = rest.split(" | ");
            let fpath = parts.next().unwrap_or("").trim();
            let mut row = 1usize;
            let mut col = 1usize;
            for p in parts {
                if let Some(r) = p.trim().strip_prefix("row=") {
                    row = r.parse().unwrap_or(1).max(1);
                } else if let Some(c) = p.trim().strip_prefix("col=") {
                    col = c.parse().unwrap_or(1).max(1);
                }
            }
            if !fpath.is_empty() {
                state.windows.push(SessionWindow {
                    is_fmgr: false,
                    path: PathBuf::from(fpath),
                    row,
                    col,
                    view_top: 1,
                    view_left: 1,
                    rect: (0, 0, 79, 23),
                    maximized: true,
                    minimized: false,
                    settings: WindowSettings::default(),
                });
            }
        }
    }
    state
}

/// Formats the current UTC date & time according to `EditorConfig` (`DateOpt`, `DateSep`, `TimeOpt`, `TimeSep`)
/// for `<ctrl k><t>` Date/Time Stamp (zero external dependencies).
pub fn format_datetime_stamp(cfg: &EditorConfig) -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let sod = secs % 86_400;
    let hh = (sod / 3600) as u32;
    let mm = ((sod % 3600) / 60) as u32;
    let ss = (sod % 60) as u32;

    // Howard Hinnant civil_from_days algorithm (exact proleptic Gregorian calendar)
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if month <= 2 { 1 } else { 0 };

    let ds = cfg.date_sep;
    let ts = cfg.time_sep;
    let date_s = match cfg.date_opt.as_str() {
        "dmy" => format!("{day:02}{ds}{month:02}{ds}{year:04}"),
        "ymd" => format!("{year:04}{ds}{month:02}{ds}{day:02}"),
        _ => format!("{month:02}{ds}{day:02}{ds}{year:04}"),
    };
    let time_s = if cfg.time_opt == "12" {
        let (h12, ampm) = match hh {
            0 => (12, "am"),
            1..=11 => (hh, "am"),
            12 => (12, "pm"),
            _ => (hh - 12, "pm"),
        };
        format!("{h12:2}{ts}{mm:02}{ampm}")
    } else {
        format!("{hh:02}{ts}{mm:02}{ts}{ss:02}")
    };
    format!("{date_s} {time_s}")
}

/// Loads the Aurora Macro List (`MACRO\MACLIST.DAT`, shown in `macro.png`) with built-in fallback.
pub fn load_macro_catalog(bootpath: &Path) -> Vec<(String, String)> {
    let dat_path = bootpath.join("MACRO").join("MACLIST.DAT");
    if let Ok(content) = fs::read_to_string(&dat_path) {
        let mut out = Vec::new();
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some(idx) = trimmed.find("  ") {
                let name = trimmed[..idx].trim().to_string();
                let desc = trimmed[idx..].trim().to_string();
                if !name.is_empty() {
                    out.push((name, desc));
                }
            } else {
                out.push((trimmed.to_string(), String::new()));
            }
        }
        if !out.is_empty() {
            return out;
        }
    }

    // Embedded fallback matching `macro.png` 1-to-1
    const BUILTIN_MACROS: &[(&str, &str)] = &[
        ("Alarm", "Set up to four alarms"),
        ("Ascii2", "2-Dimensional Ascii chart"),
        ("Autosave", "Set automatic save interval in minutes"),
        ("BeautyCode", "Clipper/xBase keyword beautifier (EXT.AML)"),
        ("Bookauto", "Save and Restore bookmarks automatically"),
        ("Booklist", "List all bookmarks"),
        ("Calcpad", "Calculator"),
        ("Calen4", "Four-month calendar"),
        ("Calendar", "One-month calendar"),
        ("Capital", "Capitalize words"),
        ("Caseword", "Toggle case of word at cursor"),
        ("Clipview", "Clipboard Viewer"),
        ("Clock", "Digital clock with large digits"),
        ("Clrchart", "Color chart"),
        ("Compare", "Compare two files"),
        ("Compress", "Display occurrences of a search string by folding lines"),
        ("Countchr", "Count the characters in a file or block"),
        ("Countlin", "Count the lines in multiple files"),
        ("Countwrd", "Count the words in a file or block"),
        ("Delblank", "Delete blank Lines in a file or block"),
        ("Deldup", "Delete duplicate lines in a file"),
        ("Deskopen", "Open and restore a previously saved desktop layout"),
        ("Desksave", "Save the current desktop layout to a file"),
        ("Dlgdemo", "Dialog Box demo with dialog box controls"),
        ("Drawbox", "Draw a box around a column mark"),
        ("Fattr", "Change file/directory attributes"),
        ("Fcopy", "Copy file/directory"),
        ("Filestat", "Display file or directory statistics"),
        ("Fillnum", "Fill a block with a numeric sequence"),
        ("Findo", "Find Occurrences of a string or pattern"),
        ("Globrepl", "Global multi-file search and replace"),
        ("Hilitewd", "Highlight the word at the cursor"),
        ("Install", "Full Installation"),
        ("Installs", "Lite Installation"),
        ("Joinfixed", "Join next line with single normalized space (EXT.AML)"),
        ("Keycodes", "Display various keycodes for any key pressed"),
        ("Keydef", "Display the assigned state of each assignable key"),
        ("Killhist", "Clear all saved prompt histories"),
        ("Logevent", "Start editor event log or display event log"),
        ("Longdate", "Display the current date and time in long format"),
        ("Longline", "Go to the longest line in the current file"),
        ("Openword", "Open filename/path under cursor (supports file:line)"),
        ("Palette", "Change the color palette"),
        ("Paragrph", "Find next/prev paragraph"),
        ("Projopen", "Open and restore a previously saved project"),
        ("Projsave", "Save the current editor state as a project"),
        ("Quote", "Quote marked block or current paragraph with '>'"),
        ("Repkey", "Record and repeat a key sequence N times"),
        ("Ruler", "Insert a ruler line above the current line"),
        ("Saveall", "Save all open files"),
        ("Scan", "Scan files for a string"),
        ("Scan2", "Find all occurrences of a string in a directory/filespec"),
        ("Scrsaver", "Screen Saver install or remove"),
        ("Sieve", "Sieve of Eratosthenes demo"),
        ("Slang", "TWT-Slang CP437/leet text transformer (EXT.AML)"),
        ("Sortstr", "Sort a string"),
        ("Status", "Custom status line example install or remove"),
        ("Stopwtch", "Stopwatch timer"),
        ("Style", "Change the editor keyboard/menu style"),
        ("Sumblock", "Add up numbers in a marked block"),
        ("Sweep", "Run an OS command across subdirectories"),
        ("Synch", "Synchronized scrolling toggle"),
        ("SyntaxLang", "Switch syntax highlighting language live"),
        ("Tabauto", "Expand tabs automatically when opening files"),
        ("Tabs", "Detab a file or block"),
        ("Tabs e", "Entab a file or block"),
        ("Template", "Template Editing install or remove"),
        ("TranEdit", "Edit as-you-type translations table (TRAN.AML)"),
        ("Tree", "Directory Tree"),
        ("Trimline", "Trim trailing blanks and tabs"),
        ("Vcursor", "Vertical cursor line install or remove"),
        ("Where", "Where-is utility: locate files on any disk drive"),
        ("Winclock", "Edit window clock install or remove"),
        ("ZapEm", "Shoot'em-up game for those unproductive sessions"),
    ];
    BUILTIN_MACROS
        .iter()
        .map(|&(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

/// Lightweight on-disk timestamp + size fingerprint for external file-change detection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileStamp {
    pub modified: std::time::SystemTime,
    pub len: u64,
}

/// Reads the current on-disk `FileStamp` of `path` (`None` if unreadable).
pub fn file_stamp(path: &Path) -> Option<FileStamp> {
    let meta = std::fs::metadata(path).ok()?;
    let modified = meta.modified().ok()?;
    Some(FileStamp {
        modified,
        len: meta.len(),
    })
}

/// Persists all prompt histories to a plain-text `aurora.hst` file (`CONFIG.AML` `SaveHistory`).
pub fn save_prompt_history_file(
    history: &HashMap<String, Vec<String>>,
    path: &Path,
) -> std::io::Result<usize> {
    let mut keys: Vec<&String> = history.keys().collect();
    keys.sort();
    let mut out = String::from("# Aurora-RS Prompt History (aurora.hst)\n");
    let mut total = 0usize;
    for k in keys {
        if let Some(entries) = history.get(k)
            && !entries.is_empty()
        {
            out.push_str(&format!("[{k}]\n"));
            for item in entries {
                let clean = item.replace(['\r', '\n'], " ");
                if !clean.is_empty() {
                    out.push_str(&clean);
                    out.push('\n');
                    total += 1;
                }
            }
        }
    }
    fs::write(path, out)?;
    Ok(total)
}

/// Loads persisted prompt histories from `aurora.hst`.
pub fn load_prompt_history_file(path: &Path, max_per_bucket: usize) -> HashMap<String, Vec<String>> {
    let mut map: HashMap<String, Vec<String>> = HashMap::new();
    let Ok(content) = fs::read_to_string(path) else {
        return map;
    };
    let cap = max_per_bucket.max(4);
    let mut cur_key: Option<String> = None;
    for raw in content.lines() {
        let line = raw.trim_end_matches('\r');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') && line.len() > 2 {
            cur_key = Some(line[1..line.len() - 1].to_string());
            continue;
        }
        if let Some(ref k) = cur_key {
            let bucket = map.entry(k.clone()).or_default();
            bucket.retain(|h| h != line);
            bucket.push(line.to_string());
            if bucket.len() > cap {
                let excess = bucket.len() - cap;
                bucket.drain(0..excess);
            }
        }
    }
    map
}

/// Persists scrap & key-assigned macros to `aurora.mac` (`CONFIG.AML` `SaveMac`).
pub fn save_key_macros_file(
    recorded: &[aurora_tui::InputEvent],
    assigned: &HashMap<String, Vec<aurora_tui::InputEvent>>,
    path: &Path,
) -> std::io::Result<usize> {
    let mut out = String::from("# Aurora-RS Key Macros (aurora.mac)\n");
    let mut count = 0usize;
    let write_seq = |buf: &mut String, header: &str, seq: &[aurora_tui::InputEvent]| {
        if seq.is_empty() {
            return false;
        }
        buf.push_str(&format!("[{header}]\n"));
        for ev in seq {
            if let aurora_tui::InputEvent::Key { aml_name, ch } = ev {
                if let Some(c) = ch {
                    buf.push_str(&format!("{aml_name}\t{}\n", *c as u32));
                } else {
                    buf.push_str(&format!("{aml_name}\n"));
                }
            }
        }
        true
    };
    if write_seq(&mut out, "__scrap__", recorded) {
        count += 1;
    }
    let mut keys: Vec<&String> = assigned.keys().collect();
    keys.sort();
    for k in keys {
        if let Some(seq) = assigned.get(k)
            && write_seq(&mut out, k, seq)
        {
            count += 1;
        }
    }
    fs::write(path, out)?;
    Ok(count)
}

/// Loads persisted scrap & key-assigned macros from `aurora.mac`.
pub fn load_key_macros_file(
    path: &Path,
) -> (Vec<aurora_tui::InputEvent>, HashMap<String, Vec<aurora_tui::InputEvent>>) {
    let mut scrap = Vec::new();
    let mut assigned: HashMap<String, Vec<aurora_tui::InputEvent>> = HashMap::new();
    let Ok(content) = fs::read_to_string(path) else {
        return (scrap, assigned);
    };
    let mut cur: Option<String> = None;
    for raw in content.lines() {
        let line = raw.trim_end_matches('\r');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') && line.len() > 2 {
            cur = Some(line[1..line.len() - 1].to_string());
            continue;
        }
        if let Some(ref sec) = cur {
            let ev = if let Some((k, code_s)) = line.split_once('\t') {
                let ch = code_s.parse::<u32>().ok().and_then(char::from_u32);
                aurora_tui::InputEvent::Key {
                    aml_name: k.to_string(),
                    ch,
                }
            } else {
                aurora_tui::InputEvent::Key {
                    aml_name: line.to_string(),
                    ch: None,
                }
            };
            if sec == "__scrap__" {
                scrap.push(ev);
            } else {
                assigned.entry(sec.clone()).or_default().push(ev);
            }
        }
    }
    (scrap, assigned)
}

/// Returns `true` when `s` uses Aurora/32's virtual OS clipboard device prefix (`^:` or `^:c`).
pub fn is_clipboard_spec(s: &str) -> bool {
    s.starts_with("^:")
}

/// Returns `true` when `path` refers to Aurora/32's virtual OS clipboard device (`^:` or `^:c`).
pub fn is_clipboard_path(path: &Path) -> bool {
    path.to_str().is_some_and(is_clipboard_spec)
}
