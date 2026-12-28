// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Singolo Buffer di testo Aurora con editing, undo/redo, folding, blocchi, ricerca e file I/O.

use crate::line::Line;
use crate::mark::{Mark, MarkType};
use crate::undo::{UndoOp, UndoStack};
use aurora_core::{AuroraError, BufId, LineEnding, Position, Result, TextEncoding, decode_cp437};
use aurora_regex::{Match, SearchOptions, search_str};
use std::borrow::Cow;
use std::fs;
use std::path::Path;

/// Threshold (bytes) above which Aurora automatically activates `large_file_mode`.
pub const LARGE_FILE_BYTES: usize = 10 * 1024 * 1024;
/// Threshold (line count) above which Aurora automatically activates `large_file_mode`.
pub const LARGE_FILE_LINES: usize = 100_000;

/// Modalità di cambio maiuscole/minuscole per `caseblock`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaseMode {
    Upper,
    Lower,
    Flip,
    Capitalize,
}

/// Modalità di giustificazione per `justblock`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JustifyMode {
    Left,
    Right,
    Center,
}

/// Opzioni di ordinamento per `sortblock`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SortOptions {
    pub descending: bool,
    pub ignore_case: bool,
    pub numeric: bool,
}

/// Risultato di `find` / `replace` nel buffer (coordinate 1-based).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BufferMatch {
    pub row: usize,
    pub col: usize,
    pub len_chars: usize,
    pub matched: Match,
}

/// Buffer di testo Aurora.
#[derive(Debug, Clone)]
pub struct Buffer {
    pub id: BufId,
    pub name: String,
    pub lines: Vec<Line>,
    pub encoding: TextEncoding,
    pub line_ending: LineEnding,
    pub trailing_newline: bool,
    pub tab_width: usize,
    pub binary_len: Option<usize>,
    pub changed: bool,
    pub readonly: bool,
    pub hex_mode: bool,
    /// True when the loaded file exceeds `LARGE_FILE_BYTES` or `LARGE_FILE_LINES`.
    pub large_file_mode: bool,
    /// Original byte size when loaded from disk/bytes.
    pub source_byte_len: usize,
    pub undo: UndoStack,
}

impl Buffer {
    pub fn new(id: BufId, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            lines: vec![Line::new("")],
            encoding: TextEncoding::Utf8,
            line_ending: LineEnding::Lf,
            trailing_newline: true,
            tab_width: 4,
            binary_len: None,
            changed: false,
            readonly: false,
            hex_mode: false,
            large_file_mode: false,
            source_byte_len: 0,
            undo: UndoStack::default(),
        }
    }

    pub fn new_binary(id: BufId, name: impl Into<String>, binary_len: usize) -> Self {
        let mut b = Self::new(id, name);
        b.encoding = TextEncoding::Binary;
        b.line_ending = LineEnding::None;
        b.binary_len = Some(binary_len.max(1));
        b.hex_mode = true;
        b
    }

    /// Carica contenuto da byte grezzi con auto-detection UTF-8 / BOM / CP437 / Binary.
    pub fn load_bytes(
        id: BufId,
        name: impl Into<String>,
        bytes: &[u8],
        binary_len: Option<usize>,
        fallback_encoding: TextEncoding,
    ) -> Self {
        if let Some(blen) = binary_len {
            let chunk = blen.max(1);
            let mut b = Self::new_binary(id, name, chunk);
            b.lines.clear();
            if bytes.is_empty() {
                b.lines.push(Line::from_raw(Vec::new()));
            } else {
                for slice in bytes.chunks(chunk) {
                    b.lines.push(Line::from_raw(slice.to_vec()));
                }
            }
            return b;
        }

        let (encoding, text_slice) = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
            (TextEncoding::Utf8Bom, &bytes[3..])
        } else {
            (TextEncoding::Utf8, bytes)
        };

        let (final_encoding, decoded): (TextEncoding, Cow<'_, str>) =
            match std::str::from_utf8(text_slice) {
                Ok(s) => (encoding, Cow::Borrowed(s)),
                Err(_) => {
                    let enc = if fallback_encoding == TextEncoding::Utf8 {
                        TextEncoding::Cp437
                    } else {
                        fallback_encoding
                    };
                    let s: String = match enc {
                        TextEncoding::Iso8859_1 | TextEncoding::Windows1252 => {
                            text_slice.iter().map(|&b| b as char).collect()
                        }
                        _ => decode_cp437(text_slice),
                    };
                    (enc, Cow::Owned(s))
                }
            };

        // Detect line ending on the first 64 KB sample (avoids full scans on 100 MB+ logs).
        let sample_end = {
            let mut n = decoded.len().min(65_536);
            while n > 0 && !decoded.is_char_boundary(n) {
                n -= 1;
            }
            n
        };
        let sample = &decoded[..sample_end];
        let line_ending = if sample.contains("\r\n") {
            LineEnding::CrLf
        } else if sample.contains('\n') {
            LineEnding::Lf
        } else if sample.contains('\r') {
            LineEnding::Cr
        } else {
            LineEnding::Lf
        };

        let raw = decoded.as_bytes();
        let est_lines = (raw.len() / 48).clamp(16, 2_000_000);
        let mut lines = Vec::with_capacity(est_lines);
        let mut start = 0usize;
        let mut i = 0usize;
        let mut ended_with_newline = false;
        while i < raw.len() {
            let b = raw[i];
            if b == b'\n' {
                let end = if i > start && raw[i - 1] == b'\r' {
                    i - 1
                } else {
                    i
                };
                lines.push(Line::new(&decoded[start..end]));
                i += 1;
                start = i;
                ended_with_newline = i == raw.len();
            } else if b == b'\r' && (i + 1 >= raw.len() || raw[i + 1] != b'\n') {
                lines.push(Line::new(&decoded[start..i]));
                i += 1;
                start = i;
                ended_with_newline = i == raw.len();
            } else {
                i += 1;
                ended_with_newline = false;
            }
        }
        if start < decoded.len() || lines.is_empty() {
            lines.push(Line::new(&decoded[start..]));
        }

        let is_large = bytes.len() >= LARGE_FILE_BYTES || lines.len() >= LARGE_FILE_LINES;
        let mut b = Self::new(id, name);
        b.lines = lines;
        b.encoding = final_encoding;
        b.line_ending = line_ending;
        b.trailing_newline = ended_with_newline;
        b.changed = false;
        b.large_file_mode = is_large;
        b.source_byte_len = bytes.len();
        b
    }

    /// Reloads buffer content from raw bytes in place, preserving `id`, `name`, `binary_len` and `tab_width`.
    pub fn reload_from_bytes(
        &mut self,
        bytes: &[u8],
        fallback_encoding: TextEncoding,
    ) {
        let fresh = Self::load_bytes(
            self.id,
            self.name.clone(),
            bytes,
            self.binary_len,
            fallback_encoding,
        );
        self.lines = fresh.lines;
        self.encoding = fresh.encoding;
        self.line_ending = fresh.line_ending;
        self.trailing_newline = fresh.trailing_newline;
        self.large_file_mode = fresh.large_file_mode;
        self.source_byte_len = fresh.source_byte_len;
        self.changed = false;
        self.undo.clear();
    }

    /// Serializes the buffer cleanly as UTF-8 text suitable for the OS clipboard.
    pub fn to_clipboard_text(&self) -> String {
        if self.encoding == TextEncoding::Binary {
            let bytes = self.to_bytes();
            return String::from_utf8(bytes)
                .unwrap_or_else(|e| aurora_core::decode_cp437(e.as_bytes()));
        }
        let sep = match self.line_ending {
            LineEnding::CrLf => "\r\n",
            LineEnding::Cr => "\r",
            _ => "\n",
        };
        let mut out = String::new();
        for (idx, line) in self.lines.iter().enumerate() {
            out.push_str(&line.text);
            if idx + 1 < self.lines.len() || self.trailing_newline {
                out.push_str(sep);
            }
        }
        out
    }

    /// Reloads buffer content from disk in place, preserving `id`, `name`, `binary_len` and `tab_width`.
    pub fn reload_from_disk(
        &mut self,
        path: &Path,
        fallback_encoding: TextEncoding,
    ) -> Result<()> {
        let fresh = Self::load_file(self.id, path, self.binary_len, fallback_encoding)?;
        self.lines = fresh.lines;
        self.encoding = fresh.encoding;
        self.line_ending = fresh.line_ending;
        self.trailing_newline = fresh.trailing_newline;
        self.large_file_mode = fresh.large_file_mode;
        self.source_byte_len = fresh.source_byte_len;
        self.changed = false;
        self.undo.clear();
        Ok(())
    }

    pub fn load_file(
        id: BufId,
        path: &Path,
        binary_len: Option<usize>,
        fallback_encoding: TextEncoding,
    ) -> Result<Self> {
        let bytes = fs::read(path).map_err(|e| AuroraError::Io(e.to_string()))?;
        Ok(Self::load_bytes(
            id,
            path.to_string_lossy().to_string(),
            &bytes,
            binary_len,
            fallback_encoding,
        ))
    }

    /// Serializza il buffer in byte preservando encoding e line endings.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        if self.encoding == TextEncoding::Binary {
            for line in &self.lines {
                if let Some(raw) = &line.raw_bytes {
                    out.extend_from_slice(raw);
                } else {
                    out.extend_from_slice(line.text.as_bytes());
                }
            }
            return out;
        }

        if self.encoding == TextEncoding::Utf8Bom {
            out.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
        }

        for (idx, line) in self.lines.iter().enumerate() {
            match self.encoding {
                TextEncoding::Iso8859_1 | TextEncoding::Windows1252 => {
                    for ch in line.text.chars() {
                        out.push(if (ch as u32) <= 0xFF { ch as u8 } else { b'?' });
                    }
                }
                TextEncoding::Cp437 | TextEncoding::Cp850 => {
                    for ch in line.text.chars() {
                        out.push(encode_cp437_char(ch));
                    }
                }
                _ => out.extend_from_slice(line.text.as_bytes()),
            }
            if idx + 1 < self.lines.len() || self.trailing_newline {
                self.line_ending.write_to(&mut out);
            }
        }
        out
    }

    pub fn save_file(&mut self, path: &Path) -> Result<()> {
        let bytes = self.to_bytes();
        fs::write(path, bytes).map_err(|e| AuroraError::Io(e.to_string()))?;
        self.changed = false;
        for l in &mut self.lines {
            l.flags.modified = false;
        }
        Ok(())
    }

    /// Saves the buffer honoring Aurora/32 `Backup`, `BackupDir`, `BackupExt`, `SaveOpt` (`t`/`e`/`x`/`z`),
    /// and optional fold-comment persistence (`FoldSign`).
    pub fn save_file_with_opts(
        &mut self,
        path: &Path,
        backup: bool,
        backup_dir: &str,
        backup_ext: &str,
        save_opt: &str,
        fold_sign: &str,
    ) -> Result<()> {
        // 1. Optional `.bak` backup of existing file on disk
        if backup && path.is_file() {
            let ext = if backup_ext.is_empty() { "bak" } else { backup_ext.trim_start_matches('.') };
            let bak_path = if !backup_dir.is_empty() {
                let fname = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "backup".into());
                let mut p = Path::new(backup_dir).join(fname);
                p.set_extension(ext);
                p
            } else {
                path.with_extension(ext)
            };
            if let Some(parent) = bak_path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let _ = fs::copy(path, &bak_path);
        }

        // 2. Apply non-binary `SaveOpt` transformations (`t` trim trailing, `e` entab)
        if self.encoding != TextEncoding::Binary {
            let trim = save_opt.chars().any(|c| c.eq_ignore_ascii_case(&'t'));
            let entab = save_opt.chars().any(|c| c.eq_ignore_ascii_case(&'e'));
            if trim || entab {
                for l in &mut self.lines {
                    if trim {
                        let trimmed_len = l.text.trim_end_matches([' ', '\t']).len();
                        l.text.truncate(trimmed_len);
                    }
                    if entab {
                        l.text = entab_string(&l.text, self.tab_width);
                    }
                }
            }
        }

        let mut bytes = self.to_bytes();

        // 3. Optional fold-marker comments (`FoldSign`, unless `SaveOpt` includes `x`)
        let omit_folds = save_opt.chars().any(|c| c.eq_ignore_ascii_case(&'x'));
        if !omit_folds
            && !fold_sign.is_empty()
            && self.encoding != TextEncoding::Binary
            && self.lines.iter().any(|l| l.flags.fold_open || l.flags.fold_closed)
        {
            let mut annotated = Vec::with_capacity(bytes.len() + 256);
            if self.encoding == TextEncoding::Utf8Bom {
                annotated.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
            }
            let n = self.lines.len();
            for (idx, line) in self.lines.iter().enumerate() {
                annotated.extend_from_slice(line.text.as_bytes());
                if line.flags.fold_closed {
                    annotated.extend_from_slice(b" //");
                    annotated.extend_from_slice(fold_sign.as_bytes());
                    annotated.extend_from_slice(b"closed");
                } else if line.flags.fold_open {
                    annotated.extend_from_slice(b" //");
                    annotated.extend_from_slice(fold_sign.as_bytes());
                    annotated.extend_from_slice(b"open");
                }
                let next_depth = if idx + 1 < n { self.lines[idx + 1].flags.fold_depth } else { 0 };
                if line.flags.fold_depth > next_depth {
                    let closes = (line.flags.fold_depth - next_depth) as usize;
                    for _ in 0..closes {
                        annotated.extend_from_slice(b" //");
                        annotated.extend_from_slice(fold_sign.as_bytes());
                        annotated.extend_from_slice(b"end");
                    }
                }
                if idx + 1 < n || self.trailing_newline {
                    self.line_ending.write_to(&mut annotated);
                }
            }
            bytes = annotated;
        }

        // 4. Optional Ctrl-Z EOF (`SaveOpt` contains `z`)
        if save_opt.chars().any(|c| c.eq_ignore_ascii_case(&'z')) && !bytes.ends_with(&[0x1A]) {
            bytes.push(0x1A);
        }

        fs::write(path, bytes).map_err(|e| AuroraError::Io(e.to_string()))?;
        self.changed = false;
        for l in &mut self.lines {
            l.flags.modified = false;
        }
        Ok(())
    }

    /// Reconstructs nested open/closed folds from persisted `FoldSign` markers on file load (`FEATURES.DOC`).
    /// Strips the marker comments from display lines without marking the buffer dirty.
    pub fn load_folds_from_markers(&mut self, fold_sign: &str) -> usize {
        if fold_sign.is_empty() || self.encoding == TextEncoding::Binary {
            return 0;
        }
        let open_tok = format!(" //{fold_sign}open");
        let closed_tok = format!(" //{fold_sign}closed");
        let end_tok = format!(" //{fold_sign}end");

        let mut stack: Vec<(usize, bool)> = Vec::new();
        let mut ranges: Vec<(usize, usize, bool)> = Vec::new();
        for (idx, line) in self.lines.iter_mut().enumerate() {
            let row_1 = idx + 1;
            let mut end_count = 0usize;
            while let Some(stripped) = line.text.strip_suffix(&end_tok) {
                line.text = stripped.to_string();
                end_count += 1;
            }
            if let Some(stripped) = line.text.strip_suffix(&closed_tok) {
                line.text = stripped.to_string();
                stack.push((row_1, true));
            } else if let Some(stripped) = line.text.strip_suffix(&open_tok) {
                line.text = stripped.to_string();
                stack.push((row_1, false));
            }
            for _ in 0..end_count {
                if let Some((start_r, is_closed)) = stack.pop()
                    && row_1 > start_r
                {
                    ranges.push((start_r, row_1, is_closed));
                }
            }
        }
        if ranges.is_empty() {
            return 0;
        }
        // Apply outermost folds first so nesting depths and closed-fold hiding are exact
        ranges.sort_by_key(|&(s, e, _)| (s, std::cmp::Reverse(e)));
        let prev_changed = self.changed;
        let count = ranges.len();
        for (s, e, closed) in ranges {
            self.create_fold(s, e, closed);
        }
        self.undo.clear();
        self.changed = prev_changed;
        count
    }

    /// Exports visible (non-folded-hidden) lines or entire buffer without fold markers.
    pub fn export_without_folds(&self, mark: Option<&Mark>) -> String {
        let (top, bot) = match mark {
            Some(m) => (m.top().clamp(1, self.lines.len()), m.bottom().clamp(1, self.lines.len())),
            None => (1, self.lines.len()),
        };
        let mut out = String::new();
        for r in top..=bot {
            if let Some(l) = self.line(r) {
                out.push_str(&l.text);
                out.push('\n');
            }
        }
        out
    }

    /// Swaps `row_1` with `row_1 + 1` inside a single undoable transaction (`<alt 5>`).
    pub fn swap_lines(&mut self, row_1: usize) -> bool {
        if row_1 == 0 || row_1 >= self.lines.len() {
            return false;
        }
        let a = self.lines[row_1 - 1].text.clone();
        let b = self.lines[row_1].text.clone();
        self.undo.begin_group();
        self.lines[row_1 - 1].text = b.clone();
        self.lines[row_1 - 1].sync_raw_bytes();
        self.lines[row_1 - 1].flags.modified = true;
        self.undo.record(UndoOp::ModifyLine {
            row_0: row_1 - 1,
            old_text: a.clone(),
            new_text: b.clone(),
        });
        self.lines[row_1].text = a.clone();
        self.lines[row_1].sync_raw_bytes();
        self.lines[row_1].flags.modified = true;
        self.undo.record(UndoOp::ModifyLine {
            row_0: row_1,
            old_text: b,
            new_text: a,
        });
        self.undo.end_group();
        self.changed = true;
        true
    }

    /// Joins `row_1 + 1` onto `row_1` at column `col_1` (padding with spaces if `col_1` is past EOL).
    pub fn join_line_at(&mut self, row_1: usize, col_1: usize) -> bool {
        if row_1 == 0 || row_1 >= self.lines.len() {
            return false;
        }
        let old = self.lines[row_1 - 1].text.clone();
        let next = self.lines.remove(row_1).text;
        let cur_len = old.chars().count();
        let pad = col_1.saturating_sub(1).saturating_sub(cur_len);
        let mut combined = old.clone();
        for _ in 0..pad {
            combined.push(' ');
        }
        combined.push_str(&next);
        self.lines[row_1 - 1].text = combined.clone();
        self.lines[row_1 - 1].sync_raw_bytes();
        self.lines[row_1 - 1].flags.modified = true;
        self.undo.begin_group();
        self.undo.record(UndoOp::DeleteLine {
            row_0: row_1,
            old_text: next,
        });
        self.undo.record(UndoOp::ModifyLine {
            row_0: row_1 - 1,
            old_text: old,
            new_text: combined,
        });
        self.undo.end_group();
        self.changed = true;
        true
    }

    /// Sets a single raw byte at `(row_1, col_0)` (used by Split Hex Nibble Entry), undoably.
    pub fn set_raw_byte(&mut self, row_1: usize, col_0: usize, byte: u8) -> bool {
        if row_1 == 0 || row_1 > self.lines.len() {
            return false;
        }
        let old_text = self.lines[row_1 - 1].text.clone();
        self.lines[row_1 - 1].set_raw_byte(col_0, byte);
        let new_text = self.lines[row_1 - 1].text.clone();
        self.undo.record(UndoOp::ModifyLine {
            row_0: row_1 - 1,
            old_text,
            new_text,
        });
        self.changed = true;
        true
    }

    #[inline]
    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    #[inline]
    pub fn line(&self, row_1: usize) -> Option<&Line> {
        if row_1 == 0 {
            return None;
        }
        self.lines.get(row_1 - 1)
    }

    #[inline]
    pub fn line_mut(&mut self, row_1: usize) -> Option<&mut Line> {
        if row_1 == 0 {
            return None;
        }
        self.lines.get_mut(row_1 - 1)
    }

    pub fn get_text(&self, row_1: usize, col_1: usize, len: Option<usize>) -> String {
        self.line(row_1)
            .map(|l| l.slice_1based(col_1, len))
            .unwrap_or_default()
    }

    fn make_line(&self, text: impl Into<String>) -> Line {
        let s = text.into();
        if self.encoding == TextEncoding::Binary {
            Line::from_raw(aurora_core::encode_cp437(&s))
        } else {
            Line::new(s)
        }
    }

    pub fn add_line(&mut self, text: impl Into<String>) {
        let s = text.into();
        let row_0 = self.lines.len();
        self.lines.push(self.make_line(s.clone()));
        self.undo.record(UndoOp::InsertLine { row_0, text: s });
        self.changed = true;
    }

    pub fn insert_line_after(&mut self, row_1: usize, text: impl Into<String>) {
        let s = text.into();
        let row_0 = row_1.min(self.lines.len());
        self.lines.insert(row_0, self.make_line(s.clone()));
        self.undo.record(UndoOp::InsertLine { row_0, text: s });
        self.changed = true;
    }

    pub fn insert_line_above(&mut self, row_1: usize, text: impl Into<String>) {
        let s = text.into();
        let row_0 = row_1.saturating_sub(1).min(self.lines.len());
        self.lines.insert(row_0, self.make_line(s.clone()));
        self.undo.record(UndoOp::InsertLine { row_0, text: s });
        self.changed = true;
    }

    pub fn delete_line(&mut self, row_1: usize) -> Option<String> {
        if row_1 == 0 || row_1 > self.lines.len() {
            return None;
        }
        let row_0 = row_1 - 1;
        if self.lines.len() == 1 {
            let old = std::mem::take(&mut self.lines[0].text);
            self.lines[0].sync_raw_bytes();
            self.undo.record(UndoOp::ModifyLine {
                row_0: 0,
                old_text: old.clone(),
                new_text: String::new(),
            });
            self.changed = true;
            return Some(old);
        }
        let removed = self.lines.remove(row_0).text;
        self.undo.record(UndoOp::DeleteLine {
            row_0,
            old_text: removed.clone(),
        });
        self.changed = true;
        Some(removed)
    }

    pub fn insert_text(&mut self, row_1: usize, col_1: usize, s: &str) {
        if let Some(line) = self.line_mut(row_1) {
            let old_text = line.text.clone();
            line.insert_text(col_1, s);
            let new_text = line.text.clone();
            self.undo.record(UndoOp::ModifyLine {
                row_0: row_1 - 1,
                old_text,
                new_text,
            });
            self.changed = true;
        }
    }

    pub fn overlay_text(&mut self, row_1: usize, col_1: usize, s: &str) {
        if let Some(line) = self.line_mut(row_1) {
            let old_text = line.text.clone();
            line.overlay_text(col_1, s);
            let new_text = line.text.clone();
            self.undo.record(UndoOp::ModifyLine {
                row_0: row_1 - 1,
                old_text,
                new_text,
            });
            self.changed = true;
        }
    }

    pub fn delete_chars(&mut self, row_1: usize, col_1: usize, count: usize) -> String {
        if let Some(line) = self.line_mut(row_1) {
            let old_text = line.text.clone();
            let removed = line.delete_chars(col_1, count);
            let new_text = line.text.clone();
            if old_text != new_text {
                self.undo.record(UndoOp::ModifyLine {
                    row_0: row_1 - 1,
                    old_text,
                    new_text,
                });
                self.changed = true;
            }
            removed
        } else {
            String::new()
        }
    }

    pub fn split_line(&mut self, row_1: usize, col_1: usize) {
        if row_1 == 0 || row_1 > self.lines.len() {
            return;
        }
        self.undo.begin_group();
        let old_text = self.lines[row_1 - 1].text.clone();
        let right = self.lines[row_1 - 1].split_at_col(col_1);
        let new_text = self.lines[row_1 - 1].text.clone();
        self.undo.record(UndoOp::ModifyLine {
            row_0: row_1 - 1,
            old_text,
            new_text,
        });
        self.insert_line_after(row_1, right);
        self.undo.end_group();
    }

    pub fn join_line(&mut self, row_1: usize) -> bool {
        if row_1 == 0 || row_1 >= self.lines.len() {
            return false;
        }
        self.undo.begin_group();
        let next = self.delete_line(row_1 + 1).unwrap_or_default();
        let old_text = self.lines[row_1 - 1].text.clone();
        self.lines[row_1 - 1].text.push_str(&next);
        self.lines[row_1 - 1].sync_raw_bytes();
        self.lines[row_1 - 1].flags.modified = true;
        let new_text = self.lines[row_1 - 1].text.clone();
        self.undo.record(UndoOp::ModifyLine {
            row_0: row_1 - 1,
            old_text,
            new_text,
        });
        self.undo.end_group();
        self.changed = true;
        true
    }

    // -----------------------------------------------------------------------
    // Undo / Redo
    // -----------------------------------------------------------------------

    pub fn undo(&mut self) -> Option<Position> {
        self.undo_with_mark().0
    }

    pub fn redo(&mut self) -> Option<Position> {
        self.redo_with_mark().0
    }

    /// Attaches cursor `before`/`after` coordinates to the latest undo group.
    pub fn attach_cursor_to_last_undo(&mut self, before: Position, after: Position) {
        self.undo.attach_cursor_to_last(before, after);
    }

    /// Undoes the latest undo group, returning optional restored cursor position
    /// and optional mark snapshot (`Some(None)` means clear active mark).
    pub fn undo_with_mark(&mut self) -> (Option<Position>, Option<Option<Mark>>) {
        let Some(group) = self.undo.pop_undo() else {
            return (None, None);
        };
        let mut cursor_pos = None;
        let mut mark_restore = None;
        for op in group.ops.into_iter().rev() {
            match op {
                UndoOp::ModifyLine { row_0, old_text, .. } => {
                    if let Some(l) = self.lines.get_mut(row_0) {
                        l.text = old_text;
                        l.sync_raw_bytes();
                        l.flags.modified = true;
                    }
                }
                UndoOp::InsertLine { row_0, .. } => {
                    if row_0 < self.lines.len() {
                        self.lines.remove(row_0);
                    }
                }
                UndoOp::DeleteLine { row_0, old_text } => {
                    let idx = row_0.min(self.lines.len());
                    let line = self.make_line(old_text);
                    self.lines.insert(idx, line);
                }
                UndoOp::CursorPos { before, .. } => {
                    cursor_pos = Some(before);
                }
                UndoOp::FoldSnapshot { before, .. } => {
                    for (line, flags) in self.lines.iter_mut().zip(before) {
                        line.flags = flags;
                    }
                }
                UndoOp::MarkSnapshot { before, .. } => {
                    mark_restore = Some(before);
                }
            }
        }
        if self.lines.is_empty() {
            self.lines.push(self.make_line(""));
        }
        self.changed = true;
        (cursor_pos, mark_restore)
    }

    /// Redoes the latest undone group, returning optional restored cursor position
    /// and optional mark snapshot (`Some(None)` means clear active mark).
    pub fn redo_with_mark(&mut self) -> (Option<Position>, Option<Option<Mark>>) {
        let Some(group) = self.undo.pop_redo() else {
            return (None, None);
        };
        let mut cursor_pos = None;
        let mut mark_restore = None;
        for op in group.ops {
            match op {
                UndoOp::ModifyLine { row_0, new_text, .. } => {
                    if let Some(l) = self.lines.get_mut(row_0) {
                        l.text = new_text;
                        l.sync_raw_bytes();
                        l.flags.modified = true;
                    }
                }
                UndoOp::InsertLine { row_0, text } => {
                    let idx = row_0.min(self.lines.len());
                    let line = self.make_line(text);
                    self.lines.insert(idx, line);
                }
                UndoOp::DeleteLine { row_0, .. } => {
                    if row_0 < self.lines.len() {
                        self.lines.remove(row_0);
                    }
                }
                UndoOp::CursorPos { after, .. } => {
                    cursor_pos = Some(after);
                }
                UndoOp::FoldSnapshot { after, .. } => {
                    for (line, flags) in self.lines.iter_mut().zip(after) {
                        line.flags = flags;
                    }
                }
                UndoOp::MarkSnapshot { after, .. } => {
                    mark_restore = Some(after);
                }
            }
        }
        if self.lines.is_empty() {
            self.lines.push(self.make_line(""));
        }
        self.changed = true;
        (cursor_pos, mark_restore)
    }

    // -----------------------------------------------------------------------
    // Folding nidificato (`createfold`, `closefold`, `openfold`, `destroyfold`, `actualrow`/`apparentrow`)
    // -----------------------------------------------------------------------

    fn capture_flags(&self) -> Vec<crate::line::LineFlags> {
        self.lines.iter().map(|l| l.flags).collect()
    }

    /// Crea un fold che copre `[top_1..=bot_1]`, incrementando la profondità sulle righe interne (undoable!).
    pub fn create_fold(&mut self, top_1: usize, bot_1: usize, closed: bool) -> bool {
        if top_1 == 0 || top_1 > bot_1 || bot_1 > self.lines.len() {
            return false;
        }
        let before = self.capture_flags();
        let header = &mut self.lines[top_1 - 1];
        if closed {
            header.flags.fold_closed = true;
            header.flags.fold_open = false;
        } else {
            header.flags.fold_open = true;
            header.flags.fold_closed = false;
        }
        for r in (top_1 + 1)..=bot_1 {
            let l = &mut self.lines[r - 1];
            l.flags.fold_depth = l.flags.fold_depth.saturating_add(1);
            if closed {
                l.flags.hidden = true;
            }
        }
        let after = self.capture_flags();
        self.undo.record(UndoOp::FoldSnapshot { before, after });
        true
    }

    pub fn close_fold(&mut self, row_1: usize) -> bool {
        if row_1 == 0 || row_1 > self.lines.len() {
            return false;
        }
        if !self.lines[row_1 - 1].flags.fold_open {
            return false;
        }
        let before = self.capture_flags();
        let base_depth = self.lines[row_1 - 1].flags.fold_depth;
        self.lines[row_1 - 1].flags.fold_open = false;
        self.lines[row_1 - 1].flags.fold_closed = true;
        for r in (row_1 + 1)..=self.lines.len() {
            if self.lines[r - 1].flags.fold_depth <= base_depth {
                break;
            }
            self.lines[r - 1].flags.hidden = true;
        }
        let after = self.capture_flags();
        self.undo.record(UndoOp::FoldSnapshot { before, after });
        true
    }

    pub fn open_fold(&mut self, row_1: usize, recursive: bool) -> bool {
        if row_1 == 0 || row_1 > self.lines.len() {
            return false;
        }
        if !self.lines[row_1 - 1].flags.fold_closed {
            return false;
        }
        let before = self.capture_flags();
        let base_depth = self.lines[row_1 - 1].flags.fold_depth;
        self.lines[row_1 - 1].flags.fold_closed = false;
        self.lines[row_1 - 1].flags.fold_open = true;
        let mut closed_sub_depth: Option<u16> = None;
        for r in (row_1 + 1)..=self.lines.len() {
            let d = self.lines[r - 1].flags.fold_depth;
            if d <= base_depth {
                break;
            }
            if recursive {
                if self.lines[r - 1].flags.fold_closed {
                    self.lines[r - 1].flags.fold_closed = false;
                    self.lines[r - 1].flags.fold_open = true;
                }
                self.lines[r - 1].flags.hidden = false;
            } else {
                if let Some(cd) = closed_sub_depth {
                    if d > cd {
                        continue;
                    }
                    closed_sub_depth = None;
                }
                self.lines[r - 1].flags.hidden = false;
                if self.lines[r - 1].flags.fold_closed {
                    closed_sub_depth = Some(d);
                }
            }
        }
        let after = self.capture_flags();
        self.undo.record(UndoOp::FoldSnapshot { before, after });
        true
    }

    pub fn destroy_fold(&mut self, row_1: usize) -> bool {
        if row_1 == 0 || row_1 > self.lines.len() {
            return false;
        }
        if !self.lines[row_1 - 1].flags.fold_open && !self.lines[row_1 - 1].flags.fold_closed {
            return false;
        }
        let before = self.capture_flags();
        let base_depth = self.lines[row_1 - 1].flags.fold_depth;
        self.lines[row_1 - 1].flags.fold_open = false;
        self.lines[row_1 - 1].flags.fold_closed = false;
        for r in (row_1 + 1)..=self.lines.len() {
            if self.lines[r - 1].flags.fold_depth <= base_depth {
                break;
            }
            self.lines[r - 1].flags.fold_depth -= 1;
            if self.lines[r - 1].flags.fold_depth == 0 {
                self.lines[r - 1].flags.hidden = false;
            }
        }
        let after = self.capture_flags();
        self.undo.record(UndoOp::FoldSnapshot { before, after });
        true
    }

    /// Counts lines hidden inside a closed fold header `row_1` (for `(N)` badge in `window.rs`).
    pub fn fold_line_count(&self, row_1: usize) -> usize {
        if row_1 == 0 || row_1 > self.lines.len() {
            return 0;
        }
        if !self.lines[row_1 - 1].flags.fold_closed && !self.lines[row_1 - 1].flags.fold_open {
            return 0;
        }
        let base_depth = self.lines[row_1 - 1].flags.fold_depth;
        let mut count = 0usize;
        for r in (row_1 + 1)..=self.lines.len() {
            if self.lines[r - 1].flags.fold_depth <= base_depth {
                break;
            }
            count += 1;
        }
        count
    }

    /// True when `row_1` is the last visible line inside an open fold (for `open_fold_bot_attr`).
    pub fn is_open_fold_bottom(&self, row_1: usize) -> bool {
        if row_1 == 0 || row_1 > self.lines.len() {
            return false;
        }
        let d = self.lines[row_1 - 1].flags.fold_depth;
        if d == 0 || self.lines[row_1 - 1].flags.hidden {
            return false;
        }
        row_1 == self.lines.len() || self.lines[row_1].flags.fold_depth < d
    }

    /// Opens all, closes all, or destroys all folds in `[top_1..=bot_1]` (undoable).
    pub fn fold_range_action(&mut self, top_1: usize, bot_1: usize, action: char) -> usize {
        if self.lines.is_empty() {
            return 0;
        }
        let t = top_1.clamp(1, self.lines.len());
        let b = bot_1.clamp(t, self.lines.len());
        let before = self.capture_flags();
        let mut changed = 0usize;
        match action.to_ascii_lowercase() {
            'o' => {
                for r in t..=b {
                    if self.lines[r - 1].flags.fold_closed {
                        self.lines[r - 1].flags.fold_closed = false;
                        self.lines[r - 1].flags.fold_open = true;
                        changed += 1;
                    }
                    if self.lines[r - 1].flags.hidden {
                        self.lines[r - 1].flags.hidden = false;
                    }
                }
            }
            'c' => {
                for r in t..=b {
                    if self.lines[r - 1].flags.fold_open {
                        let base_d = self.lines[r - 1].flags.fold_depth;
                        self.lines[r - 1].flags.fold_open = false;
                        self.lines[r - 1].flags.fold_closed = true;
                        for k in (r + 1)..=self.lines.len() {
                            if self.lines[k - 1].flags.fold_depth <= base_d {
                                break;
                            }
                            self.lines[k - 1].flags.hidden = true;
                        }
                        changed += 1;
                    }
                }
            }
            'd' => {
                for r in t..=b {
                    let f = &mut self.lines[r - 1].flags;
                    if f.fold_open || f.fold_closed || f.fold_depth > 0 || f.hidden {
                        f.fold_open = false;
                        f.fold_closed = false;
                        f.fold_depth = 0;
                        f.hidden = false;
                        changed += 1;
                    }
                }
            }
            _ => {}
        }
        if changed > 0 {
            let after = self.capture_flags();
            self.undo.record(UndoOp::FoldSnapshot { before, after });
        }
        changed
    }

    /// Finds the next fold header row after `from_row_1` (wrapping around).
    pub fn next_fold_row(&self, from_row_1: usize) -> Option<usize> {
        let n = self.lines.len();
        if n == 0 {
            return None;
        }
        for r in (from_row_1 + 1)..=n {
            let f = self.lines[r - 1].flags;
            if (f.fold_open || f.fold_closed) && !f.hidden {
                return Some(r);
            }
        }
        for r in 1..=from_row_1.min(n) {
            let f = self.lines[r - 1].flags;
            if (f.fold_open || f.fold_closed) && !f.hidden {
                return Some(r);
            }
        }
        None
    }

    /// Returns the next visible (non-hidden-in-fold) 1-based row after `row_1`.
    pub fn next_visible_row(&self, row_1: usize) -> usize {
        let max_r = self.lines.len().max(1);
        let mut r = row_1.saturating_add(1).min(max_r);
        while r < max_r && self.lines[r - 1].flags.hidden {
            r += 1;
        }
        r
    }

    /// Returns the previous visible (non-hidden-in-fold) 1-based row before `row_1`.
    pub fn prev_visible_row(&self, row_1: usize) -> usize {
        let mut r = row_1.saturating_sub(1).max(1);
        while r > 1 && self.lines[r - 1].flags.hidden {
            r -= 1;
        }
        r
    }

    /// Formats a block honoring `FormatOpt` (`j` right-justify, `k` keep spaces, `r` retain 1st-line indent).
    pub fn format_block_with_opts(
        &mut self,
        top_1: usize,
        bot_1: usize,
        left_margin: usize,
        right_margin: usize,
        format_opt: &str,
    ) -> usize {
        let top = top_1.clamp(1, self.lines.len());
        let bot = bot_1.clamp(top, self.lines.len());
        let lm = left_margin.max(1);
        let rm = right_margin.max(lm + 10);
        let max_w = rm - lm + 1;
        let justify = format_opt.chars().any(|c| c.eq_ignore_ascii_case(&'j'));
        let retain_first = format_opt.chars().any(|c| c.eq_ignore_ascii_case(&'r'));
        let keep_indent = format_opt.chars().any(|c| c.eq_ignore_ascii_case(&'k'));

        let flush_line = |words_in: &[String], indent: usize, target_w: usize, do_just: bool| -> String {
            let prefix = " ".repeat(indent);
            if !do_just || words_in.len() <= 1 {
                return format!("{prefix}{}", words_in.join(" "));
            }
            let raw_chars: usize = words_in.iter().map(|w| w.chars().count()).sum();
            let avail = target_w.saturating_sub(indent.saturating_sub(lm - 1));
            let total_spaces = avail.saturating_sub(raw_chars);
            let gaps = words_in.len() - 1;
            let base = (total_spaces / gaps).max(1);
            let extra = total_spaces % gaps;
            let mut s = prefix;
            for (i, w) in words_in.iter().enumerate() {
                s.push_str(w);
                if i < gaps {
                    let sp = base + usize::from(i < extra);
                    for _ in 0..sp {
                        s.push(' ');
                    }
                }
            }
            s
        };

        let mut out_lines: Vec<String> = Vec::new();
        let mut r = top;
        while r <= bot {
            if self.lines[r - 1].text.trim().is_empty() {
                out_lines.push(String::new());
                r += 1;
                continue;
            }
            let p_start = r;
            while r <= bot && !self.lines[r - 1].text.trim().is_empty() {
                r += 1;
            }
            let p_end = r - 1;

            let first_indent = if retain_first || keep_indent {
                let col = self.lines[p_start - 1].first_non_blank_col();
                if col > 0 { col - 1 } else { lm - 1 }
            } else {
                lm - 1
            };
            let cont_indent = if keep_indent {
                if p_end > p_start {
                    let col = self.lines[p_start].first_non_blank_col();
                    if col > 0 { col - 1 } else { first_indent }
                } else {
                    first_indent
                }
            } else {
                lm - 1
            };

            let mut words: Vec<String> = Vec::new();
            for pr in p_start..=p_end {
                for w in self.lines[pr - 1].text.split_whitespace() {
                    words.push(w.to_string());
                }
            }
            if words.is_empty() {
                out_lines.push(String::new());
                continue;
            }

            let mut cur_words: Vec<String> = Vec::new();
            let mut cur_len = 0usize;
            let mut is_first_line = true;
            for w in words {
                let wl = w.chars().count();
                let line_indent = if is_first_line { first_indent } else { cont_indent };
                let eff_max = rm.saturating_sub(line_indent).max(10).min(max_w.max(10));
                let needed = if cur_words.is_empty() { wl } else { cur_len + 1 + wl };
                if !cur_words.is_empty() && needed > eff_max {
                    out_lines.push(flush_line(&cur_words, line_indent, eff_max, justify));
                    cur_words.clear();
                    is_first_line = false;
                    cur_words.push(w);
                    cur_len = wl;
                } else {
                    cur_len = needed;
                    cur_words.push(w);
                }
            }
            if !cur_words.is_empty() {
                let line_indent = if is_first_line { first_indent } else { cont_indent };
                out_lines.push(flush_line(&cur_words, line_indent, max_w, false));
            }
        }

        if out_lines.is_empty() {
            return top;
        }

        self.undo.begin_group();
        for _ in top..=bot {
            let old = self.lines.remove(top - 1).text;
            self.undo.record(UndoOp::DeleteLine {
                row_0: top - 1,
                old_text: old,
            });
        }
        let end_row = top + out_lines.len().saturating_sub(1);
        for (i, text) in out_lines.into_iter().enumerate() {
            let mut nl = Line::new(text.clone());
            nl.flags.modified = true;
            self.lines.insert(top - 1 + i, nl);
            self.undo.record(UndoOp::InsertLine {
                row_0: top - 1 + i,
                text,
            });
        }
        self.undo.end_group();
        self.changed = true;
        end_row
    }

    /// Converte una distanza apparente (saltando le righe nascoste dai fold) nella riga reale.
    pub fn actual_row_from(&self, start_row_1: usize, delta_visible: isize) -> usize {
        if self.lines.is_empty() {
            return 1;
        }
        let mut r = start_row_1.clamp(1, self.lines.len());
        if delta_visible == 0 {
            return r;
        }
        let mut remaining = delta_visible.unsigned_abs();
        if delta_visible > 0 {
            while remaining > 0 && r < self.lines.len() {
                r += 1;
                if !self.lines[r - 1].flags.hidden {
                    remaining -= 1;
                }
            }
        } else {
            while remaining > 0 && r > 1 {
                r -= 1;
                if !self.lines[r - 1].flags.hidden {
                    remaining -= 1;
                }
            }
        }
        r
    }

    /// Conta le righe visibili tra `from_row_1` e `to_row_1`.
    pub fn apparent_row_distance(&self, from_row_1: usize, to_row_1: usize) -> isize {
        let a = from_row_1.clamp(1, self.lines.len());
        let b = to_row_1.clamp(1, self.lines.len());
        if a == b {
            return 0;
        }
        let (lo, hi, sign) = if a < b { (a, b, 1isize) } else { (b, a, -1isize) };
        let count = ((lo + 1)..=hi)
            .filter(|&r| !self.lines[r - 1].flags.hidden)
            .count() as isize;
        count * sign
    }

    // -----------------------------------------------------------------------
    // Operazioni su Blocchi (`deleteblock`, `shiftblock`, `caseblock`, `sortblock`, `fillblock`, `justblock`, `tabblock`)
    // -----------------------------------------------------------------------

    pub fn extract_mark_lines(&self, mark: &Mark) -> Vec<String> {
        let top = mark.top().clamp(1, self.lines.len());
        let bot = mark.bottom().clamp(1, self.lines.len());
        let mut out = Vec::new();
        for r in top..=bot {
            let line = &self.lines[r - 1];
            match mark.kind {
                MarkType::Line => out.push(line.text.clone()),
                MarkType::Column => {
                    let width = mark.cols();
                    out.push(line.slice_1based(mark.left(), Some(width)));
                }
                MarkType::Char | MarkType::Stream => {
                    let s_col = if r == top { mark.left() } else { 1 };
                    let e_col = if r == bot { Some(mark.right()) } else { None };
                    let len = e_col.map(|e| e.saturating_sub(s_col) + 1);
                    out.push(line.slice_1based(s_col, len));
                }
            }
        }
        out
    }

    pub fn delete_block(&mut self, mark: &Mark) {
        let top = mark.top().clamp(1, self.lines.len());
        let bot = mark.bottom().clamp(1, self.lines.len());
        self.undo.begin_group();
        match mark.kind {
            MarkType::Line => {
                for _ in top..=bot {
                    self.delete_line(top);
                }
            }
            MarkType::Column => {
                let left = mark.left();
                let width = mark.cols();
                for r in top..=bot {
                    self.delete_chars(r, left, width);
                }
            }
            MarkType::Char | MarkType::Stream => {
                if top == bot {
                    let width = mark.right().saturating_sub(mark.left()) + 1;
                    self.delete_chars(top, mark.left(), width);
                } else {
                    // Taglia parte finale della riga top, elimina righe intermedie, taglia parte iniziale di bot e unisce.
                    let top_len = self.lines[top - 1].char_len();
                    if top_len >= mark.left() {
                        self.delete_chars(top, mark.left(), top_len - mark.left() + 1);
                    }
                    self.delete_chars(bot, 1, mark.right());
                    for _ in (top + 1)..bot {
                        self.delete_line(top + 1);
                    }
                    self.join_line(top);
                }
            }
        }
        self.undo.end_group();
    }

    pub fn shift_block(&mut self, mark: &Mark, delta: isize) {
        if delta == 0 {
            return;
        }
        let top = mark.top().clamp(1, self.lines.len());
        let bot = mark.bottom().clamp(1, self.lines.len());
        self.undo.begin_group();
        for r in top..=bot {
            // WHATSNEW.DOC: shiftblock su line mark espande prima i tab reali.
            if mark.kind == MarkType::Line && self.lines[r - 1].text.contains('\t') {
                let detabbed = detab_string(&self.lines[r - 1].text, self.tab_width);
                let old = self.lines[r - 1].text.clone();
                self.lines[r - 1].text = detabbed.clone();
                self.undo.record(UndoOp::ModifyLine {
                    row_0: r - 1,
                    old_text: old,
                    new_text: detabbed,
                });
            }
            if delta > 0 {
                let pad = " ".repeat(delta as usize);
                self.insert_text(r, 1, &pad);
            } else {
                let remove = (-delta) as usize;
                let leading_spaces = self.lines[r - 1]
                    .text
                    .chars()
                    .take_while(|&c| c == ' ')
                    .count();
                let to_del = remove.min(leading_spaces);
                if to_del > 0 {
                    self.delete_chars(r, 1, to_del);
                }
            }
        }
        self.undo.end_group();
    }

    pub fn case_block(&mut self, mark: &Mark, mode: CaseMode) {
        let top = mark.top().clamp(1, self.lines.len());
        let bot = mark.bottom().clamp(1, self.lines.len());
        self.undo.begin_group();
        for r in top..=bot {
            let old = self.lines[r - 1].text.clone();
            let new_text = match mark.kind {
                MarkType::Line => transform_case(&old, mode),
                MarkType::Column => {
                    let s = self.lines[r - 1].slice_1based(mark.left(), Some(mark.cols()));
                    let t = transform_case(&s, mode);
                    let mut clone = self.lines[r - 1].clone();
                    clone.overlay_text(mark.left(), &t);
                    clone.text
                }
                MarkType::Char | MarkType::Stream => {
                    let s_col = if r == top { mark.left() } else { 1 };
                    let e_col = if r == bot {
                        mark.right()
                    } else {
                        self.lines[r - 1].char_len()
                    };
                    let len = e_col.saturating_sub(s_col) + 1;
                    let s = self.lines[r - 1].slice_1based(s_col, Some(len));
                    let t = transform_case(&s, mode);
                    let mut clone = self.lines[r - 1].clone();
                    clone.overlay_text(s_col, &t);
                    clone.text
                }
            };
            if old != new_text {
                self.lines[r - 1].text = new_text.clone();
                self.lines[r - 1].sync_raw_bytes();
                self.lines[r - 1].flags.modified = true;
                self.undo.record(UndoOp::ModifyLine {
                    row_0: r - 1,
                    old_text: old,
                    new_text,
                });
                self.changed = true;
            }
        }
        self.undo.end_group();
    }

    pub fn sort_block(&mut self, mark: &Mark, opt: SortOptions) {
        let top = mark.top().clamp(1, self.lines.len());
        let bot = mark.bottom().clamp(1, self.lines.len());
        if top >= bot {
            return;
        }
        let col_start = if mark.kind == MarkType::Column {
            mark.left()
        } else {
            1
        };
        let col_len = if mark.kind == MarkType::Column {
            Some(mark.cols())
        } else {
            None
        };

        let mut slice: Vec<String> = (top..=bot)
            .map(|r| self.lines[r - 1].text.clone())
            .collect();

        slice.sort_by(|a, b| {
            let ka = Line::new(a).slice_1based(col_start, col_len);
            let kb = Line::new(b).slice_1based(col_start, col_len);
            let ord = if opt.numeric {
                let na = ka.trim().parse::<f64>().unwrap_or(0.0);
                let nb = kb.trim().parse::<f64>().unwrap_or(0.0);
                na.partial_cmp(&nb).unwrap_or(std::cmp::Ordering::Equal)
            } else if opt.ignore_case {
                ka.to_lowercase().cmp(&kb.to_lowercase())
            } else {
                ka.cmp(&kb)
            };
            if opt.descending { ord.reverse() } else { ord }
        });

        self.undo.begin_group();
        for (i, new_text) in slice.into_iter().enumerate() {
            let r = top + i;
            let old_text = self.lines[r - 1].text.clone();
            if old_text != new_text {
                self.lines[r - 1].text = new_text.clone();
                self.lines[r - 1].sync_raw_bytes();
                self.lines[r - 1].flags.modified = true;
                self.undo.record(UndoOp::ModifyLine {
                    row_0: r - 1,
                    old_text,
                    new_text,
                });
                self.changed = true;
            }
        }
        self.undo.end_group();
    }

    pub fn fill_block(&mut self, mark: &Mark, pattern: &str) {
        if pattern.is_empty() {
            return;
        }
        let top = mark.top().clamp(1, self.lines.len());
        let bot = mark.bottom().clamp(1, self.lines.len());
        self.undo.begin_group();
        for r in top..=bot {
            let (col, width) = match mark.kind {
                MarkType::Column => (mark.left(), mark.cols()),
                MarkType::Line => (1, self.lines[r - 1].char_len().max(1)),
                MarkType::Char | MarkType::Stream => {
                    let s = if r == top { mark.left() } else { 1 };
                    let e = if r == bot {
                        mark.right()
                    } else {
                        self.lines[r - 1].char_len()
                    };
                    (s, e.saturating_sub(s) + 1)
                }
            };
            let repeated: String = pattern.chars().cycle().take(width).collect();
            self.overlay_text(r, col, &repeated);
        }
        self.undo.end_group();
    }

    pub fn justify_block(&mut self, mark: &Mark, mode: JustifyMode, left_margin: usize, right_margin: usize) {
        let top = mark.top().clamp(1, self.lines.len());
        let bot = mark.bottom().clamp(1, self.lines.len());
        let lm = left_margin.max(1);
        let rm = right_margin.max(lm);
        let width = rm - lm + 1;
        self.undo.begin_group();
        for r in top..=bot {
            let old = self.lines[r - 1].text.clone();
            let trimmed = old.trim();
            let len = trimmed.chars().count();
            let new_text = if trimmed.is_empty() {
                String::new()
            } else {
                let indent = match mode {
                    JustifyMode::Left => lm - 1,
                    JustifyMode::Right => (lm - 1) + width.saturating_sub(len),
                    JustifyMode::Center => (lm - 1) + width.saturating_sub(len) / 2,
                };
                format!("{}{}", " ".repeat(indent), trimmed)
            };
            if old != new_text {
                self.lines[r - 1].text = new_text.clone();
                self.lines[r - 1].sync_raw_bytes();
                self.lines[r - 1].flags.modified = true;
                self.undo.record(UndoOp::ModifyLine {
                    row_0: r - 1,
                    old_text: old,
                    new_text,
                });
                self.changed = true;
            }
        }
        self.undo.end_group();
    }

    pub fn tab_block(&mut self, mark: &Mark, entab: bool) {
        let top = mark.top().clamp(1, self.lines.len());
        let bot = mark.bottom().clamp(1, self.lines.len());
        self.undo.begin_group();
        for r in top..=bot {
            let old = self.lines[r - 1].text.clone();
            let new_text = if entab {
                entab_string(&old, self.tab_width)
            } else {
                detab_string(&old, self.tab_width)
            };
            if old != new_text {
                self.lines[r - 1].text = new_text.clone();
                self.lines[r - 1].sync_raw_bytes();
                self.lines[r - 1].flags.modified = true;
                self.undo.record(UndoOp::ModifyLine {
                    row_0: r - 1,
                    old_text: old,
                    new_text,
                });
                self.changed = true;
            }
        }
        self.undo.end_group();
    }

    // -----------------------------------------------------------------------
    // Ricerca e Sostituzione (`find`, `replace`) integrata con `aurora-regex`
    // -----------------------------------------------------------------------

    pub fn find(
        &self,
        needle: &str,
        start: Position,
        options: SearchOptions,
        mark_bound: Option<&Mark>,
        skip_hidden_folds: bool,
    ) -> Result<Option<BufferMatch>> {
        if self.lines.is_empty() {
            return Ok(None);
        }

        // Fast literal path (zero per-line Vec<char> allocation; blazing fast on 100 MB+ logs).
        if !options.regexp
            && !options.whole_word
            && mark_bound.is_none()
            && !needle.is_empty()
            && (!options.ignore_case || needle.is_ascii())
        {
            return Ok(self.fast_find_literal(needle, start, options, skip_hidden_folds));
        }

        let min_row = mark_bound.map(|m| m.top()).unwrap_or(1).clamp(1, self.lines.len());
        let max_row = mark_bound
            .map(|m| m.bottom())
            .unwrap_or(self.lines.len())
            .clamp(min_row, self.lines.len());

        let row_bounds = |r: usize| -> (usize, Option<usize>) {
            match mark_bound {
                Some(m) if m.kind == MarkType::Column => (m.left() - 1, Some(m.right())),
                Some(m) if m.kind == MarkType::Char || m.kind == MarkType::Stream => {
                    let bs = if r == m.top() { m.left() - 1 } else { 0 };
                    let be = if r == m.bottom() { Some(m.right()) } else { None };
                    (bs, be)
                }
                _ => (0, None),
            }
        };

        if options.reverse {
            let s_row = start.row.clamp(min_row, max_row);
            for r in (min_row..=s_row).rev() {
                if skip_hidden_folds && self.lines[r - 1].flags.hidden {
                    continue;
                }
                let (bs, be) = row_bounds(r);
                let line = &self.lines[r - 1].text;
                let from = if r == s_row {
                    start.col.saturating_sub(1)
                } else {
                    line.chars().count()
                };
                if let Some(m) = search_str(line, needle, from, bs, be, options)? {
                    return Ok(Some(BufferMatch {
                        row: r,
                        col: m.start_char + 1,
                        len_chars: m.end_char - m.start_char,
                        matched: m,
                    }));
                }
            }
        } else {
            let s_row = start.row.clamp(min_row, max_row);
            for r in s_row..=max_row {
                if skip_hidden_folds && self.lines[r - 1].flags.hidden {
                    continue;
                }
                let (bs, be) = row_bounds(r);
                let line = &self.lines[r - 1].text;
                let from = if r == s_row {
                    start.col.saturating_sub(1)
                } else {
                    bs
                };
                if let Some(m) = search_str(line, needle, from, bs, be, options)? {
                    return Ok(Some(BufferMatch {
                        row: r,
                        col: m.start_char + 1,
                        len_chars: m.end_char - m.start_char,
                        matched: m,
                    }));
                }
            }
        }

        Ok(None)
    }

    fn fast_find_literal(
        &self,
        needle: &str,
        start: Position,
        options: SearchOptions,
        skip_hidden_folds: bool,
    ) -> Option<BufferMatch> {
        let n_bytes = needle.as_bytes();
        let n_len = n_bytes.len();
        let n_chars = needle.chars().count();
        let s_row = start.row.clamp(1, self.lines.len());

        let find_in_slice = |hay: &str, from_byte: usize, reverse: bool| -> Option<usize> {
            if !options.ignore_case {
                if reverse {
                    hay[..from_byte.min(hay.len())].rfind(needle)
                } else {
                    let fb = from_byte.min(hay.len());
                    hay[fb..].find(needle).map(|rel| fb + rel)
                }
            } else {
                let hb = hay.as_bytes();
                if n_len > hb.len() {
                    return None;
                }
                if reverse {
                    let limit = from_byte.min(hb.len());
                    if limit < n_len {
                        return None;
                    }
                    let max_start = limit - n_len;
                    for i in (0..=max_start).rev() {
                        if hb[i..i + n_len].eq_ignore_ascii_case(n_bytes) {
                            return Some(i);
                        }
                    }
                    None
                } else {
                    let min_start = from_byte.min(hb.len());
                    if min_start + n_len > hb.len() {
                        return None;
                    }
                    for i in min_start..=hb.len() - n_len {
                        if hb[i..i + n_len].eq_ignore_ascii_case(n_bytes) {
                            return Some(i);
                        }
                    }
                    None
                }
            }
        };

        let make_match = |row: usize, line: &str, byte_start: usize| -> BufferMatch {
            let start_char = line[..byte_start].chars().count();
            let end_char = start_char + n_chars;
            let end_byte = byte_start + n_len;
            let mut captures = [None; 10];
            captures[0] = Some((byte_start, end_byte));
            BufferMatch {
                row,
                col: start_char + 1,
                len_chars: n_chars,
                matched: Match {
                    start_char,
                    end_char,
                    start_byte: byte_start,
                    end_byte,
                    captures,
                },
            }
        };

        if options.reverse {
            for r in (1..=s_row).rev() {
                if skip_hidden_folds && self.lines[r - 1].flags.hidden {
                    continue;
                }
                let line = &self.lines[r - 1].text;
                let limit_byte = if r == s_row {
                    let col0 = start.col.saturating_sub(1);
                    line.char_indices()
                        .nth(col0.saturating_add(n_chars))
                        .map(|(b, _)| b)
                        .unwrap_or(line.len())
                } else {
                    line.len()
                };
                if let Some(bs) = find_in_slice(line, limit_byte, true) {
                    if r == s_row {
                        let sc = line[..bs].chars().count();
                        if sc > start.col.saturating_sub(1) {
                            continue;
                        }
                    }
                    return Some(make_match(r, line, bs));
                }
            }
        } else {
            for r in s_row..=self.lines.len() {
                if skip_hidden_folds && self.lines[r - 1].flags.hidden {
                    continue;
                }
                let line = &self.lines[r - 1].text;
                let from_byte = if r == s_row {
                    let col0 = start.col.saturating_sub(1);
                    line.char_indices()
                        .nth(col0)
                        .map(|(b, _)| b)
                        .unwrap_or(line.len())
                } else {
                    0
                };
                if let Some(bs) = find_in_slice(line, from_byte, false) {
                    return Some(make_match(r, line, bs));
                }
            }
        }
        None
    }

    /// Sostituisce la prima occorrenza (o tutte se `replace_all == true`), restituendo il numero di sostituzioni.
    pub fn replace(
        &mut self,
        needle: &str,
        replacement: &str,
        start: Position,
        options: SearchOptions,
        mark_bound: Option<&Mark>,
        replace_all: bool,
    ) -> Result<(usize, Option<Position>)> {
        self.replace_with_folds(needle, replacement, start, options, mark_bound, replace_all, false)
    }

    /// Sostituisce occorrenze rispettando `skip_hidden_folds` e avanzando correttamente anche con sostituzioni vuote.
    #[allow(clippy::too_many_arguments)]
    pub fn replace_with_folds(
        &mut self,
        needle: &str,
        replacement: &str,
        start: Position,
        options: SearchOptions,
        mark_bound: Option<&Mark>,
        replace_all: bool,
        skip_hidden_folds: bool,
    ) -> Result<(usize, Option<Position>)> {
        let mut count = 0usize;
        let mut cursor = start;
        let mut last_pos = None;

        self.undo.begin_group();
        while let Some(found) = self.find(needle, cursor, options, mark_bound, skip_hidden_folds)? {
            let line_text = self.lines[found.row - 1].text.clone();
            let expanded = if options.regexp {
                found.matched.expand_replacement(&line_text, replacement)
            } else {
                replacement.to_string()
            };
            let new_len = expanded.chars().count();
            let mut new_line = line_text.clone();
            new_line.replace_range(found.matched.start_byte..found.matched.end_byte, &expanded);

            self.lines[found.row - 1].text = new_line.clone();
            self.lines[found.row - 1].sync_raw_bytes();
            self.lines[found.row - 1].flags.modified = true;
            self.undo.record(UndoOp::ModifyLine {
                row_0: found.row - 1,
                old_text: line_text,
                new_text: new_line,
            });
            self.changed = true;
            count += 1;
            last_pos = Some(Position::new(found.row, found.col));

            if !replace_all {
                break;
            }
            // Avanza oltre la sostituzione senza saltare occorrenze adiacenti quando `replacement == ""`.
            let next_col = if found.len_chars == 0 {
                found.col + new_len + 1
            } else {
                found.col + new_len
            };
            if next_col > self.lines[found.row - 1].char_len() + 1 {
                if found.row >= self.lines.len() {
                    break;
                }
                cursor = Position::new(found.row + 1, 1);
            } else {
                cursor = Position::new(found.row, next_col);
            }
        }
        self.undo.end_group();

        Ok((count, last_pos))
    }

    /// Trova tutte le occorrenze nel buffer (`findo` / `scan`).
    pub fn find_all(
        &self,
        pattern: &str,
        opt: SearchOptions,
        mark: Option<&Mark>,
    ) -> Result<Vec<BufferMatch>> {
        self.find_all_with_folds(pattern, opt, mark, false)
    }

    /// Trova tutte le occorrenze nel buffer rispettando `skip_hidden_folds`.
    pub fn find_all_with_folds(
        &self,
        pattern: &str,
        opt: SearchOptions,
        mark: Option<&Mark>,
        skip_hidden_folds: bool,
    ) -> Result<Vec<BufferMatch>> {
        let mut results = Vec::new();
        let mut cur = Position::new(1, 1);
        let mut fwd = opt;
        fwd.reverse = false;
        while let Some(m) = self.find(pattern, cur, fwd, mark, skip_hidden_folds)? {
            let m_row = m.row;
            let next_col = m.col + m.len_chars.max(1);
            let line_len = self.lines[m_row - 1].char_len();
            results.push(m);
            if next_col > line_len + 1 {
                if m_row >= self.lines.len() {
                    break;
                }
                cur = Position::new(m_row + 1, 1);
            } else {
                cur = Position::new(m_row, next_col);
            }
            if cur.row > self.lines.len() {
                break;
            }
        }
        Ok(results)
    }

    /// Trova la parentesi corrispondente a partire dalla posizione del cursore (`gotomatch`).
    /// Supporta `()`, `[]`, `{}`, `<>`.
    pub fn find_matching_bracket(&self, pos: Position) -> Option<Position> {
        let line = self.line(pos.row)?;
        let chars: Vec<char> = line.text.chars().collect();
        if pos.col == 0 || pos.col > chars.len() {
            return None;
        }
        let ch = chars[pos.col - 1];
        let (target, forward) = match ch {
            '(' => (')', true),
            '[' => (']', true),
            '{' => ('}', true),
            '<' => ('>', true),
            ')' => ('(', false),
            ']' => ('[', false),
            '}' => ('{', false),
            '>' => ('<', false),
            _ => return None,
        };

        let mut depth = 0i32;
        if forward {
            for r in pos.row..=self.lines.len() {
                let row_chars: Vec<char> = self.lines[r - 1].text.chars().collect();
                let start_c = if r == pos.row { pos.col - 1 } else { 0 };
                for (i, &c) in row_chars.iter().enumerate().skip(start_c) {
                    if c == ch {
                        depth += 1;
                    } else if c == target {
                        depth -= 1;
                        if depth == 0 {
                            return Some(Position::new(r, i + 1));
                        }
                    }
                }
            }
        } else {
            for r in (1..=pos.row).rev() {
                let row_chars: Vec<char> = self.lines[r - 1].text.chars().collect();
                if row_chars.is_empty() {
                    continue;
                }
                let end_c = if r == pos.row {
                    (pos.col - 1).min(row_chars.len() - 1)
                } else {
                    row_chars.len() - 1
                };
                for i in (0..=end_c).rev() {
                    let c = row_chars[i];
                    if c == ch {
                        depth += 1;
                    } else if c == target {
                        depth -= 1;
                        if depth == 0 {
                            return Some(Position::new(r, i + 1));
                        }
                    }
                }
            }
        }
        None
    }

    /// Reformatta / word-wrap un blocco di righe tra `left_margin` e `right_margin` (`formatblock`).
    pub fn format_block(&mut self, mark: &Mark, left_margin: usize, right_margin: usize) {
        let top = mark.top().max(1);
        let bot = mark.bottom().min(self.lines.len());
        if top > bot {
            return;
        }
        let lm = left_margin.max(1);
        let rm = right_margin.max(lm + 10);
        let max_w = rm - lm + 1;
        let indent = " ".repeat(lm - 1);

        let mut words: Vec<String> = Vec::new();
        for r in top..=bot {
            for w in self.lines[r - 1].text.split_whitespace() {
                words.push(w.to_string());
            }
        }

        let mut wrapped: Vec<String> = Vec::new();
        let mut cur = String::new();
        for w in words {
            if cur.is_empty() {
                cur.push_str(&w);
            } else if cur.chars().count() + 1 + w.chars().count() <= max_w {
                cur.push(' ');
                cur.push_str(&w);
            } else {
                wrapped.push(format!("{indent}{cur}"));
                cur = w;
            }
        }
        if !cur.is_empty() {
            wrapped.push(format!("{indent}{cur}"));
        }
        if wrapped.is_empty() {
            wrapped.push(String::new());
        }

        self.undo.begin_group();
        for _ in top..=bot {
            self.delete_line(top);
        }
        for (i, line) in wrapped.into_iter().enumerate() {
            if i == 0 && top == 1 && self.lines.len() == 1 && self.lines[0].text.is_empty() {
                self.lines[0].text = line;
                self.lines[0].flags.modified = true;
            } else {
                self.insert_line_above(top + i, line);
            }
        }
        self.undo.end_group();
        self.changed = true;
    }

    /// Salva il contenuto di un blocco marcato su disco (`saveblock`).
    pub fn save_block(&self, mark: &Mark, path: &Path) -> Result<()> {
        let lines = self.extract_mark_lines(mark);
        let sep = self.line_ending.as_bytes();
        let mut out = Vec::new();
        for (i, l) in lines.iter().enumerate() {
            out.extend_from_slice(l.as_bytes());
            if i + 1 < lines.len() {
                out.extend_from_slice(sep);
            }
        }
        std::fs::write(path, out).map_err(|e| AuroraError::Io(e.to_string()))
    }

    /// Restituisce la posizione della parola precedente (`<ctrl left>`).
    pub fn word_left(&self, pos: Position) -> Position {
        let mut r = pos.row.clamp(1, self.lines.len().max(1));
        let mut c = pos.col.max(1);
        let is_word = |ch: char| ch.is_alphanumeric() || ch == '_';
        loop {
            let chars: Vec<char> = self.lines[r - 1].text.chars().collect();
            if c <= 1 {
                if r == 1 {
                    return Position::new(1, 1);
                }
                r -= 1;
                c = self.lines[r - 1].char_len() + 1;
                continue;
            }
            let mut idx = (c - 1).min(chars.len());
            while idx > 0 && !is_word(chars[idx - 1]) {
                idx -= 1;
            }
            while idx > 0 && is_word(chars[idx - 1]) {
                idx -= 1;
            }
            return Position::new(r, idx + 1);
        }
    }

    /// Restituisce la posizione della parola successiva (`<ctrl right>`).
    pub fn word_right(&self, pos: Position) -> Position {
        let r = pos.row.clamp(1, self.lines.len().max(1));
        let chars: Vec<char> = self.lines[r - 1].text.chars().collect();
        let is_word = |ch: char| ch.is_alphanumeric() || ch == '_';
        let mut idx = (pos.col.saturating_sub(1)).min(chars.len());
        while idx < chars.len() && is_word(chars[idx]) {
            idx += 1;
        }
        while idx < chars.len() && !is_word(chars[idx]) {
            idx += 1;
        }
        if idx < chars.len() {
            Position::new(r, idx + 1)
        } else if r < self.lines.len() {
            Position::new(r + 1, 1)
        } else {
            Position::new(r, chars.len() + 1)
        }
    }
}

pub fn detab_string(s: &str, tab_width: usize) -> String {
    let tw = tab_width.max(1);
    let mut out = String::with_capacity(s.len());
    let mut col = 0usize;
    for ch in s.chars() {
        if ch == '\t' {
            let spaces = tw - (col % tw);
            for _ in 0..spaces {
                out.push(' ');
            }
            col += spaces;
        } else {
            out.push(ch);
            col += 1;
        }
    }
    out
}

pub fn entab_string(s: &str, tab_width: usize) -> String {
    let tw = tab_width.max(1);
    let mut out = String::with_capacity(s.len());
    let mut col = 0usize;
    let mut space_run = 0usize;
    for ch in s.chars() {
        if ch == ' ' {
            space_run += 1;
            col += 1;
            if col.is_multiple_of(tw) {
                if space_run > 1 {
                    out.push('\t');
                } else {
                    out.push(' ');
                }
                space_run = 0;
            }
        } else {
            for _ in 0..space_run {
                out.push(' ');
            }
            space_run = 0;
            out.push(ch);
            col = if ch == '\t' { ((col / tw) + 1) * tw } else { col + 1 };
        }
    }
    for _ in 0..space_run {
        out.push(' ');
    }
    out
}

fn transform_case(s: &str, mode: CaseMode) -> String {
    match mode {
        CaseMode::Upper => s.to_uppercase(),
        CaseMode::Lower => s.to_lowercase(),
        CaseMode::Flip => s
            .chars()
            .flat_map(|c| {
                if c.is_uppercase() {
                    c.to_lowercase().collect::<Vec<_>>()
                } else {
                    c.to_uppercase().collect::<Vec<_>>()
                }
            })
            .collect(),
        CaseMode::Capitalize => {
            let mut out = String::with_capacity(s.len());
            let mut at_word_start = true;
            for ch in s.chars() {
                if ch.is_alphabetic() {
                    if at_word_start {
                        out.extend(ch.to_uppercase());
                        at_word_start = false;
                    } else {
                        out.extend(ch.to_lowercase());
                    }
                } else {
                    out.push(ch);
                    at_word_start = true;
                }
            }
            out
        }
    }
}

fn encode_cp437_char(ch: char) -> u8 {
    if (ch as u32) < 0x80 {
        return ch as u8;
    }
    for (idx, &c) in aurora_core::CP437_HIGH.iter().enumerate() {
        if c == ch {
            return (idx + 0x80) as u8;
        }
    }
    b'?'
}
