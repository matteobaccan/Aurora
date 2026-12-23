// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Cursori e Bookmark di Aurora (`createcursor`, `pushcursor`/`popcursor`, `lastpos`, `setbook`).

use aurora_core::{BookId, BufId, ColorAttr, CursId, Position, WinId};

/// Cursore associato a un buffer (un buffer può avere più cursori per finestre/split).
#[derive(Debug, Clone)]
pub struct Cursor {
    pub id: CursId,
    pub buf_id: BufId,
    pub win_id: Option<WinId>,
    pub pos: Position,
    pub last_pos: Position,
    pub insert_mode: bool,
    pub color: Option<ColorAttr>,
    stack: Vec<Position>,
}

impl Cursor {
    pub fn new(id: CursId, buf_id: BufId) -> Self {
        let p = Position::new(1, 1);
        Self {
            id,
            buf_id,
            win_id: None,
            pos: p,
            last_pos: p,
            insert_mode: true,
            color: None,
            stack: Vec::new(),
        }
    }

    pub fn move_to(&mut self, row: usize, col: usize) {
        let new_pos = Position::new(row.max(1), col.max(1));
        if new_pos != self.pos {
            self.last_pos = self.pos;
            self.pos = new_pos;
        }
    }

    pub fn move_rel(&mut self, drow: isize, dcol: isize, max_row: usize) {
        let r = (self.pos.row as isize + drow).clamp(1, max_row.max(1) as isize) as usize;
        let c = (self.pos.col as isize + dcol).max(1) as usize;
        self.move_to(r, c);
    }

    pub fn goto_last_pos(&mut self) {
        std::mem::swap(&mut self.pos, &mut self.last_pos);
    }

    pub fn push(&mut self) {
        self.stack.push(self.pos);
    }

    pub fn pop(&mut self) -> bool {
        if let Some(p) = self.stack.pop() {
            self.last_pos = self.pos;
            self.pos = p;
            true
        } else {
            false
        }
    }
}

/// Bookmark posizionato in un buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bookmark {
    pub id: BookId,
    pub name: String,
    pub buf_id: BufId,
    pub pos: Position,
}
