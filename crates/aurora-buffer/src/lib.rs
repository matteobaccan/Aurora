// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Motore multi-buffer, cursori, bookmark, marcature, blocchi, undo/redo, folding e hex mode.

pub mod buffer;
pub mod cursor;
pub mod diff;
pub mod line;
pub mod mark;
pub mod print;
pub mod undo;

pub use aurora_core::{BookId, BufId, CursId, LineEnding, MarkId, Position, Result, TextEncoding};
pub use buffer::{
    Buffer, BufferMatch, CaseMode, JustifyMode, LARGE_FILE_BYTES, LARGE_FILE_LINES, SortOptions,
    detab_string, entab_string,
};
pub use cursor::{Bookmark, Cursor};
pub use diff::{DiffResult, DiffRow, DiffRowKind, diff_lines};
pub use line::{Line, LineFlags};
pub use mark::{Mark, MarkType};
pub use print::{PrintConfig, format_print_pages};
pub use undo::{UndoGroup, UndoOp, UndoStack};

use aurora_core::AuroraError;
use std::collections::HashMap;
use std::path::Path;

/// Registro globale multi-buffer di Aurora (`currbuf`, `gotobuf`, `findbuf`, `createcursor`, `setbook`, `usemark`).
#[derive(Debug, Default)]
pub struct BufferManager {
    buffers: HashMap<BufId, Buffer>,
    order: Vec<BufId>,
    current_buf: Option<BufId>,
    next_buf_id: u32,

    cursors: HashMap<CursId, Cursor>,
    current_cursor: Option<CursId>,
    next_curs_id: u32,

    marks: HashMap<MarkId, Mark>,
    current_mark: Option<MarkId>,
    next_mark_id: u32,

    bookmarks: HashMap<String, Bookmark>,
    next_book_id: u32,
}

impl BufferManager {
    pub fn new() -> Self {
        Self {
            next_buf_id: 1,
            next_curs_id: 1,
            next_mark_id: 1,
            next_book_id: 1,
            ..Default::default()
        }
    }

    pub fn create_buf(&mut self, name: impl Into<String>) -> BufId {
        let id = BufId::new(self.next_buf_id);
        self.next_buf_id += 1;
        let buf = Buffer::new(id, name);
        self.buffers.insert(id, buf);
        self.order.push(id);
        self.current_buf = Some(id);
        id
    }

    pub fn create_binary_buf(&mut self, name: impl Into<String>, binary_len: usize) -> BufId {
        let id = BufId::new(self.next_buf_id);
        self.next_buf_id += 1;
        let buf = Buffer::new_binary(id, name, binary_len);
        self.buffers.insert(id, buf);
        self.order.push(id);
        self.current_buf = Some(id);
        id
    }

    pub fn load_file(
        &mut self,
        path: &Path,
        binary_len: Option<usize>,
        fallback_encoding: TextEncoding,
    ) -> Result<BufId> {
        let id = BufId::new(self.next_buf_id);
        let buf = Buffer::load_file(id, path, binary_len, fallback_encoding)?;
        self.next_buf_id += 1;
        self.buffers.insert(id, buf);
        self.order.push(id);
        self.current_buf = Some(id);
        Ok(id)
    }

    pub fn destroy_buf(&mut self, id: BufId) -> bool {
        if self.buffers.remove(&id).is_none() {
            return false;
        }
        self.order.retain(|&b| b != id);
        self.cursors.retain(|_, c| c.buf_id != id);
        self.marks.retain(|_, m| m.buf_id != id);
        self.bookmarks.retain(|_, bk| bk.buf_id != id);
        if self.current_buf == Some(id) {
            self.current_buf = self.order.last().copied();
        }
        true
    }

    pub fn current_buf_id(&self) -> Option<BufId> {
        self.current_buf
    }

    pub fn set_current_buf(&mut self, id: BufId) -> bool {
        if self.buffers.contains_key(&id) {
            self.current_buf = Some(id);
            true
        } else {
            false
        }
    }

    pub fn get(&self, id: BufId) -> Option<&Buffer> {
        self.buffers.get(&id)
    }

    pub fn get_mut(&mut self, id: BufId) -> Option<&mut Buffer> {
        self.buffers.get_mut(&id)
    }

    pub fn current(&self) -> Option<&Buffer> {
        self.current_buf.and_then(|id| self.buffers.get(&id))
    }

    pub fn current_mut(&mut self) -> Option<&mut Buffer> {
        self.current_buf.and_then(|id| self.buffers.get_mut(&id))
    }

    pub fn find_by_name(&self, name: &str) -> Option<BufId> {
        self.buffers
            .values()
            .find(|b| b.name.eq_ignore_ascii_case(name))
            .map(|b| b.id)
    }

    pub fn buf_ids(&self) -> &[BufId] {
        &self.order
    }

    pub fn prev_buf_id(&self, id: BufId) -> Option<BufId> {
        let pos = self.order.iter().position(|&b| b == id)?;
        if pos > 0 {
            Some(self.order[pos - 1])
        } else {
            None
        }
    }

    pub fn next_buf_id(&self, id: BufId) -> Option<BufId> {
        let pos = self.order.iter().position(|&b| b == id)?;
        self.order.get(pos + 1).copied()
    }

    // --- Cursori ---

    pub fn create_cursor(&mut self, buf_id: BufId) -> Result<CursId> {
        if !self.buffers.contains_key(&buf_id) {
            return Err(AuroraError::NotFound(format!("Buffer {:?}", buf_id)));
        }
        let id = CursId::new(self.next_curs_id);
        self.next_curs_id += 1;
        self.cursors.insert(id, Cursor::new(id, buf_id));
        self.current_cursor = Some(id);
        Ok(id)
    }

    pub fn destroy_cursor(&mut self, id: CursId) -> bool {
        let removed = self.cursors.remove(&id).is_some();
        if self.current_cursor == Some(id) {
            self.current_cursor = self.cursors.keys().next().copied();
        }
        removed
    }

    pub fn prev_cursor_id(&self, id: CursId) -> Option<CursId> {
        let mut ids: Vec<u32> = self.cursors.keys().map(|c| c.as_u32()).collect();
        ids.sort();
        let pos = ids.iter().position(|&c| c == id.as_u32())?;
        if pos > 0 {
            Some(CursId::new(ids[pos - 1]))
        } else {
            None
        }
    }

    pub fn cursor(&self, id: CursId) -> Option<&Cursor> {
        self.cursors.get(&id)
    }

    pub fn cursor_mut(&mut self, id: CursId) -> Option<&mut Cursor> {
        self.cursors.get_mut(&id)
    }

    pub fn current_cursor_id(&self) -> Option<CursId> {
        self.current_cursor
    }

    pub fn set_current_cursor(&mut self, id: CursId) -> bool {
        if let Some(c) = self.cursors.get(&id) {
            self.current_cursor = Some(id);
            self.current_buf = Some(c.buf_id);
            true
        } else {
            false
        }
    }

    // --- Marcature ---

    pub fn start_mark(&mut self, buf_id: BufId, kind: MarkType, pos: Position) -> MarkId {
        let id = MarkId::new(self.next_mark_id);
        self.next_mark_id += 1;
        self.marks.insert(id, Mark::new(id, buf_id, kind, pos));
        self.current_mark = Some(id);
        id
    }

    pub fn mark(&self, id: MarkId) -> Option<&Mark> {
        self.marks.get(&id)
    }

    pub fn mark_mut(&mut self, id: MarkId) -> Option<&mut Mark> {
        self.marks.get_mut(&id)
    }

    pub fn current_mark_id(&self) -> Option<MarkId> {
        self.current_mark
    }

    pub fn set_current_mark(&mut self, id: MarkId) -> bool {
        if self.marks.contains_key(&id) {
            self.current_mark = Some(id);
            true
        } else {
            false
        }
    }

    pub fn prev_mark_id(&self, id: MarkId) -> Option<MarkId> {
        let mut ids: Vec<u32> = self.marks.keys().map(|m| m.as_u32()).collect();
        ids.sort();
        let pos = ids.iter().position(|&m| m == id.as_u32())?;
        if pos > 0 {
            Some(MarkId::new(ids[pos - 1]))
        } else {
            None
        }
    }

    pub fn copy_mark(&mut self, id: MarkId) -> Option<MarkId> {
        let mut m = self.marks.get(&id)?.clone();
        let new_id = MarkId::new(self.next_mark_id);
        self.next_mark_id += 1;
        m.id = new_id;
        self.marks.insert(new_id, m);
        self.current_mark = Some(new_id);
        Some(new_id)
    }

    pub fn destroy_mark(&mut self, id: MarkId) -> bool {
        let removed = self.marks.remove(&id).is_some();
        if self.current_mark == Some(id) {
            self.current_mark = None;
        }
        removed
    }

    /// Sposta il blocco marcato `mark_id` nella posizione `dest_pos` del buffer `dest_buf` (`moveblock`).
    pub fn move_block(&mut self, mark_id: MarkId, dest_buf: BufId, dest_pos: Position) -> Result<()> {
        let mark = self
            .marks
            .get(&mark_id)
            .cloned()
            .ok_or_else(|| AuroraError::NotFound("Mark not found".into()))?;
        self.copy_block(mark_id, dest_buf, dest_pos, false)?;
        let adjusted_mark = if mark.buf_id == dest_buf && mark.kind == MarkType::Line && dest_pos.row < mark.top() {
            let delta = mark.bottom() - mark.top() + 1;
            let mut m2 = mark.clone();
            m2.anchor.row += delta;
            m2.end.row += delta;
            m2
        } else {
            mark.clone()
        };
        if let Some(src) = self.buffers.get_mut(&adjusted_mark.buf_id) {
            src.delete_block(&adjusted_mark);
        }
        self.destroy_mark(mark_id);
        Ok(())
    }

    /// Copia il blocco marcato `mark_id` nella posizione `dest_pos` del buffer `dest_buf` (`copyblock` / `copyblockover`).
    pub fn copy_block(
        &mut self,
        mark_id: MarkId,
        dest_buf: BufId,
        dest_pos: Position,
        overlay: bool,
    ) -> Result<()> {
        let mark = self
            .marks
            .get(&mark_id)
            .cloned()
            .ok_or_else(|| AuroraError::NotFound("Mark not found".into()))?;
        let lines = self
            .buffers
            .get(&mark.buf_id)
            .ok_or_else(|| AuroraError::NotFound("Source buffer not found".into()))?
            .extract_mark_lines(&mark);
        let dst = self
            .buffers
            .get_mut(&dest_buf)
            .ok_or_else(|| AuroraError::NotFound("Destination buffer not found".into()))?;

        dst.undo.begin_group();
        match mark.kind {
            MarkType::Line => {
                for (i, text) in lines.into_iter().enumerate() {
                    dst.insert_line_after(dest_pos.row + i, text);
                }
            }
            MarkType::Column => {
                for (i, text) in lines.into_iter().enumerate() {
                    let r = dest_pos.row + i;
                    while dst.line_count() < r {
                        dst.add_line("");
                    }
                    if overlay {
                        dst.overlay_text(r, dest_pos.col, &text);
                    } else {
                        dst.insert_text(r, dest_pos.col, &text);
                    }
                }
            }
            MarkType::Char | MarkType::Stream => {
                if lines.len() == 1 {
                    if overlay {
                        dst.overlay_text(dest_pos.row, dest_pos.col, &lines[0]);
                    } else {
                        dst.insert_text(dest_pos.row, dest_pos.col, &lines[0]);
                    }
                } else if !lines.is_empty() {
                    dst.split_line(dest_pos.row, dest_pos.col);
                    dst.insert_text(dest_pos.row, dest_pos.col, &lines[0]);
                    for mid in &lines[1..lines.len() - 1] {
                        dst.insert_line_after(dest_pos.row, mid.clone());
                    }
                    let last_row = dest_pos.row + lines.len() - 1;
                    dst.insert_text(last_row, 1, &lines[lines.len() - 1]);
                }
            }
        }
        dst.undo.end_group();
        Ok(())
    }

    // --- Bookmark ---

    pub fn set_bookmark(&mut self, name: impl Into<String>, buf_id: BufId, pos: Position) -> BookId {
        let name = name.into();
        if let Some(existing) = self.bookmarks.get_mut(&name) {
            existing.buf_id = buf_id;
            existing.pos = pos;
            return existing.id;
        }
        let id = BookId::new(self.next_book_id);
        self.next_book_id += 1;
        self.bookmarks.insert(
            name.clone(),
            Bookmark {
                id,
                name,
                buf_id,
                pos,
            },
        );
        id
    }

    pub fn get_bookmark(&self, name: &str) -> Option<&Bookmark> {
        self.bookmarks.get(name)
    }

    pub fn destroy_bookmark(&mut self, name: &str) -> bool {
        self.bookmarks.remove(name).is_some()
    }

    pub fn bookmark_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.bookmarks.keys().cloned().collect();
        names.sort();
        names
    }

    pub fn all_bookmarks(&self) -> impl Iterator<Item = &Bookmark> {
        self.bookmarks.values()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurora_regex::SearchOptions;

    #[test]
    fn editing_split_join_and_undo_redo_grouping() {
        let mut buf = Buffer::new(BufId::new(1), "test.txt");
        buf.insert_text(1, 1, "Hello World");
        assert_eq!(buf.get_text(1, 1, None), "Hello World");

        buf.split_line(1, 7);
        assert_eq!(buf.line_count(), 2);
        assert_eq!(buf.get_text(1, 1, None), "Hello ");
        assert_eq!(buf.get_text(2, 1, None), "World");

        // Un solo undo annulla l'intero split_line (gruppato)!
        buf.undo();
        assert_eq!(buf.line_count(), 1);
        assert_eq!(buf.get_text(1, 1, None), "Hello World");

        buf.redo();
        assert_eq!(buf.line_count(), 2);
        assert_eq!(buf.get_text(2, 1, None), "World");

        assert!(buf.join_line(1));
        assert_eq!(buf.line_count(), 1);
        assert_eq!(buf.get_text(1, 1, None), "Hello World");
    }

    #[test]
    fn tabs_apparent_actual_and_entab_detab() {
        let line = Line::new("\tabc");
        assert_eq!(line.apparent_col(1, 4), 1);
        assert_eq!(line.apparent_col(2, 4), 5);
        assert_eq!(line.actual_col(5, 4), 2);
        assert_eq!(detab_string("\tabc", 4), "    abc");
        assert_eq!(entab_string("    abc", 4), "\tabc");
    }

    #[test]
    fn nested_folding_and_row_mapping() {
        let mut buf = Buffer::new(BufId::new(1), "fold.txt");
        buf.insert_text(1, 1, "top");
        buf.add_line("outer-1");
        buf.add_line("inner-head");
        buf.add_line("inner-body");
        buf.add_line("outer-end");
        buf.add_line("after");

        assert!(buf.create_fold(3, 4, true)); // inner chiuso
        assert!(buf.create_fold(1, 5, false)); // outer aperto
        assert!(buf.line(4).unwrap().flags.hidden);
        assert!(!buf.line(5).unwrap().flags.hidden);

        // Chiude outer -> nasconde 2..=5, visibili solo riga 1 e riga 6
        assert!(buf.close_fold(1));
        assert_eq!(buf.actual_row_from(1, 1), 6);
        assert_eq!(buf.apparent_row_distance(1, 6), 1);

        // Apre outer non-ricorsivo -> riga 4 (inner-body) resta nascosta!
        assert!(buf.open_fold(1, false));
        assert!(!buf.line(3).unwrap().flags.hidden);
        assert!(buf.line(4).unwrap().flags.hidden);
        assert!(!buf.line(5).unwrap().flags.hidden);
    }

    #[test]
    fn column_mark_sort_case_and_copy() {
        let mut mgr = BufferManager::new();
        let b1 = mgr.create_buf("a.txt");
        {
            let b = mgr.get_mut(b1).unwrap();
            b.insert_text(1, 1, "item 30");
            b.add_line("item 05");
            b.add_line("item 12");
        }
        let m = mgr.start_mark(b1, MarkType::Column, Position::new(1, 6));
        mgr.mark_mut(m).unwrap().end = Position::new(3, 7);

        let mark_copy = mgr.mark(m).unwrap().clone();
        mgr.get_mut(b1)
            .unwrap()
            .sort_block(&mark_copy, SortOptions { numeric: true, ..Default::default() });
        assert_eq!(mgr.get(b1).unwrap().get_text(1, 1, None), "item 05");
        assert_eq!(mgr.get(b1).unwrap().get_text(2, 1, None), "item 12");
        assert_eq!(mgr.get(b1).unwrap().get_text(3, 1, None), "item 30");

        let m_line = mgr.start_mark(b1, MarkType::Line, Position::new(1, 1));
        mgr.mark_mut(m_line).unwrap().end = Position::new(1, 1);
        let ml = mgr.mark(m_line).unwrap().clone();
        mgr.get_mut(b1).unwrap().case_block(&ml, CaseMode::Upper);
        assert_eq!(mgr.get(b1).unwrap().get_text(1, 1, None), "ITEM 05");
    }

    #[test]
    fn find_and_replace_with_aurora_regexp() {
        let mut buf = Buffer::new(BufId::new(1), "re.txt");
        buf.insert_text(1, 1, "alpha beta");
        buf.add_line("gamma delta");

        let opt = SearchOptions::from_aml_flags("x");
        let (n, _) = buf
            .replace(
                "{[a-z]#} +{[a-z]#}",
                r"\2:\1",
                Position::new(1, 1),
                opt,
                None,
                true,
            )
            .unwrap();
        assert_eq!(n, 2);
        assert_eq!(buf.get_text(1, 1, None), "beta:alpha");
        assert_eq!(buf.get_text(2, 1, None), "delta:gamma");
    }

    #[test]
    fn encoding_cp437_crlf_and_binary_roundtrip() {
        let raw_cp437 = b"Titolo \xC4\xC4\r\nPer\xA2\r\n";
        let buf = Buffer::load_bytes(BufId::new(1), "old.dox", raw_cp437, None, TextEncoding::Cp437);
        assert_eq!(buf.encoding, TextEncoding::Cp437);
        assert_eq!(buf.line_ending, LineEnding::CrLf);
        assert_eq!(buf.get_text(1, 1, None), "Titolo ──");
        assert_eq!(buf.to_bytes(), raw_cp437);

        let bin = [0x00u8, 0xFF, 0x10, 0x20, 0xAB, 0xCD];
        let bbuf = Buffer::load_bytes(BufId::new(2), "a.bin", &bin, Some(4), TextEncoding::Binary);
        assert_eq!(bbuf.line_count(), 2);
        assert_eq!(bbuf.to_bytes(), bin);
    }

    #[test]
    fn all_block_operations_cursor_stack_and_bookmarks() {
        let mut mgr = BufferManager::new();
        let b1 = mgr.create_buf("ops.txt");
        let c1 = mgr.create_cursor(b1).unwrap();
        {
            let b = mgr.get_mut(b1).unwrap();
            b.insert_text(1, 1, "\thello");
            b.add_line("world");
            b.add_line("rust");
        }

        // Cursor stack & lastpos
        {
            let c = mgr.cursor_mut(c1).unwrap();
            c.move_to(2, 3);
            c.push();
            c.move_to(3, 1);
            c.goto_last_pos();
            assert_eq!(c.pos, Position::new(2, 3));
            c.move_to(1, 1);
            assert!(c.pop());
            assert_eq!(c.pos, Position::new(2, 3));
        }

        // Bookmarks
        mgr.set_bookmark("m1", b1, Position::new(3, 2));
        assert_eq!(mgr.get_bookmark("m1").unwrap().pos, Position::new(3, 2));
        assert!(mgr.destroy_bookmark("m1"));
        assert!(mgr.get_bookmark("m1").is_none());

        // Shift block su line mark espande prima i tab (WHATSNEW.DOC)
        let m_line = mgr.start_mark(b1, MarkType::Line, Position::new(1, 1));
        let ml = mgr.mark(m_line).unwrap().clone();
        mgr.get_mut(b1).unwrap().shift_block(&ml, 2);
        assert_eq!(mgr.get(b1).unwrap().get_text(1, 1, None), "      hello");
        mgr.get_mut(b1).unwrap().shift_block(&ml, -4);
        assert_eq!(mgr.get(b1).unwrap().get_text(1, 1, None), "  hello");

        // Justify center & fillblock
        mgr.get_mut(b1).unwrap().justify_block(&ml, JustifyMode::Center, 1, 11);
        assert_eq!(mgr.get(b1).unwrap().get_text(1, 1, None), "   hello");

        let m_col = mgr.start_mark(b1, MarkType::Column, Position::new(2, 1));
        mgr.mark_mut(m_col).unwrap().end = Position::new(3, 4);
        let mc = mgr.mark(m_col).unwrap().clone();
        mgr.get_mut(b1).unwrap().fill_block(&mc, "=-");
        assert_eq!(mgr.get(b1).unwrap().get_text(2, 1, None), "=-=-d");
        assert_eq!(mgr.get(b1).unwrap().get_text(3, 1, None), "=-=-");

        // Delete block char-mark multi-linea
        let m_ch = mgr.start_mark(b1, MarkType::Char, Position::new(2, 3));
        mgr.mark_mut(m_ch).unwrap().end = Position::new(3, 2);
        let mch = mgr.mark(m_ch).unwrap().clone();
        mgr.get_mut(b1).unwrap().delete_block(&mch);
        assert_eq!(mgr.get(b1).unwrap().line_count(), 2);
        assert_eq!(mgr.get(b1).unwrap().get_text(2, 1, None), "=-=-");
    }

    #[test]
    fn side_by_side_diff_and_hunk_navigation() {
        let left = vec!["alpha", "beta", "gamma", "delta", "epsilon"];
        let right = vec!["alpha", "BETA_MOD", "gamma", "extra_line", "delta", "epsilon"];
        let d = diff_lines("a.txt", &left, "b.txt", &right);
        assert_eq!(d.equal, 4);
        assert_eq!(d.modified, 1);
        assert_eq!(d.added, 1);
        assert_eq!(d.removed, 0);
        assert_eq!(d.diff_count(), 2);
        let h1 = d.next_hunk(0).unwrap();
        assert_eq!(d.rows[h1].kind, DiffRowKind::Modified);
        let h2 = d.next_hunk(h1).unwrap();
        assert_eq!(d.rows[h2].kind, DiffRowKind::Added);
        assert_eq!(d.prev_hunk(h2), Some(h1));
    }

    #[test]
    fn large_file_mode_fast_load_and_literal_search() {
        // Generate 110,000 lines (> LARGE_FILE_LINES) and verify fast load + literal search
        let mut raw = String::with_capacity(3_000_000);
        for i in 1..=110_000usize {
            if i == 98_765 {
                raw.push_str("log_entry: CRITICAL_NEEDLE_98765 happened\n");
            } else {
                raw.push_str("log_entry: normal operational message line\n");
            }
        }
        let buf = Buffer::load_bytes(
            BufId::new(1),
            "huge.log",
            raw.as_bytes(),
            None,
            TextEncoding::Utf8,
        );
        assert!(buf.large_file_mode);
        assert_eq!(buf.line_count(), 110_000);

        let opt_ci = aurora_regex::SearchOptions::from_aml_flags("i");
        let hit = buf
            .find("critical_needle_98765", Position::new(1, 1), opt_ci, None, false)
            .unwrap()
            .expect("must find needle in 110k-line buffer");
        assert_eq!(hit.row, 98_765);
        assert_eq!(hit.col, 12);

        let opt_rev = aurora_regex::SearchOptions::from_aml_flags("r");
        let hit_rev = buf
            .find("CRITICAL_NEEDLE_98765", Position::new(110_000, 1), opt_rev, None, false)
            .unwrap()
            .expect("must find needle in reverse");
        assert_eq!(hit_rev.row, 98_765);
    }
}
