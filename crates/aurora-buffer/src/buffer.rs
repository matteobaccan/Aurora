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

    pub fn add_line(&mut self, text: impl Into<String>) {
        let s = text.into();
        let row_0 = self.lines.len();
        self.lines.push(Line::new(s.clone()));
        self.undo.record(UndoOp::InsertLine { row_0, text: s });
        self.changed = true;
    }

    pub fn insert_line_after(&mut self, row_1: usize, text: impl Into<String>) {
        let s = text.into();
        let row_0 = row_1.min(self.lines.len());
        self.lines.insert(row_0, Line::new(s.clone()));
        self.undo.record(UndoOp::InsertLine { row_0, text: s });
        self.changed = true;
    }

    pub fn insert_line_above(&mut self, row_1: usize, text: impl Into<String>) {
        let s = text.into();
        let row_0 = row_1.saturating_sub(1).min(self.lines.len());
        self.lines.insert(row_0, Line::new(s.clone()));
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
        let group = self.undo.pop_undo()?;
        let mut cursor_pos = None;
        for op in group.ops.into_iter().rev() {
            match op {
                UndoOp::ModifyLine { row_0, old_text, .. } => {
                    if let Some(l) = self.lines.get_mut(row_0) {
                        l.text = old_text;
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
                    self.lines.insert(idx, Line::new(old_text));
                }
                UndoOp::CursorPos { before, .. } => {
                    cursor_pos = Some(before);
                }
            }
        }
        if self.lines.is_empty() {
            self.lines.push(Line::new(""));
        }
        self.changed = true;
        cursor_pos
    }

    pub fn redo(&mut self) -> Option<Position> {
        let group = self.undo.pop_redo()?;
        let mut cursor_pos = None;
        for op in group.ops {
            match op {
                UndoOp::ModifyLine { row_0, new_text, .. } => {
                    if let Some(l) = self.lines.get_mut(row_0) {
                        l.text = new_text;
                        l.flags.modified = true;
                    }
                }
                UndoOp::InsertLine { row_0, text } => {
                    let idx = row_0.min(self.lines.len());
                    self.lines.insert(idx, Line::new(text));
                }
                UndoOp::DeleteLine { row_0, .. } => {
                    if row_0 < self.lines.len() {
                        self.lines.remove(row_0);
                    }
                }
                UndoOp::CursorPos { after, .. } => {
                    cursor_pos = Some(after);
                }
            }
        }
        if self.lines.is_empty() {
            self.lines.push(Line::new(""));
        }
        self.changed = true;
        cursor_pos
    }

    // -----------------------------------------------------------------------
    // Folding nidificato (`createfold`, `closefold`, `openfold`, `destroyfold`, `actualrow`/`apparentrow`)
    // -----------------------------------------------------------------------

    /// Crea un fold che copre `[top_1..=bot_1]`, incrementando la profondità sulle righe interne.
    pub fn create_fold(&mut self, top_1: usize, bot_1: usize, closed: bool) -> bool {
        if top_1 == 0 || top_1 > bot_1 || bot_1 > self.lines.len() {
            return false;
        }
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
        true
    }

    pub fn close_fold(&mut self, row_1: usize) -> bool {
        if row_1 == 0 || row_1 > self.lines.len() {
            return false;
        }
        if !self.lines[row_1 - 1].flags.fold_open {
            return false;
        }
        let base_depth = self.lines[row_1 - 1].flags.fold_depth;
        self.lines[row_1 - 1].flags.fold_open = false;
        self.lines[row_1 - 1].flags.fold_closed = true;
        for r in (row_1 + 1)..=self.lines.len() {
            if self.lines[r - 1].flags.fold_depth <= base_depth {
                break;
            }
            self.lines[r - 1].flags.hidden = true;
        }
        true
    }

    pub fn open_fold(&mut self, row_1: usize, recursive: bool) -> bool {
        if row_1 == 0 || row_1 > self.lines.len() {
            return false;
        }
        if !self.lines[row_1 - 1].flags.fold_closed {
            return false;
        }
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
        true
    }

    pub fn destroy_fold(&mut self, row_1: usize) -> bool {
        if row_1 == 0 || row_1 > self.lines.len() {
            return false;
        }
        if !self.lines[row_1 - 1].flags.fold_open && !self.lines[row_1 - 1].flags.fold_closed {
            return false;
        }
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
        true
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
                    let max_start = from_byte.min(hb.len()).saturating_sub(n_len);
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
        let mut count = 0usize;
        let mut cursor = start;
        let mut last_pos = None;

        self.undo.begin_group();
        while let Some(found) = self.find(needle, cursor, options, mark_bound, false)? {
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
            // Avanza oltre la sostituzione per evitare loop infiniti.
            let next_col = found.col + new_len.max(1);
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
        let mut results = Vec::new();
        let mut cur = Position::new(1, 1);
        let mut fwd = opt;
        fwd.reverse = false;
        while let Some(m) = self.find(pattern, cur, fwd, mark, false)? {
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
