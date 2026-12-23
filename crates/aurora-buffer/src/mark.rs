// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Marcature (Marks) di Aurora: `line`, `column`, `char`, `stream`.

use aurora_core::{BufId, ColorAttr, MarkId, Position};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MarkType {
    /// `'l'` — Marcatura di righe intere.
    Line,
    /// `'k'` — Marcatura rettangolare per colonne.
    Column,
    /// `'c'` — Marcatura a carattere.
    Char,
    /// `'s'` — Marcatura stream (CUA).
    Stream,
}

impl MarkType {
    pub fn as_aml_char(self) -> char {
        match self {
            Self::Line => 'l',
            Self::Column => 'k',
            Self::Char => 'c',
            Self::Stream => 's',
        }
    }
}

/// Marcatura attiva su un buffer (coordinate 1-based come in AML).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    pub id: MarkId,
    pub buf_id: BufId,
    pub kind: MarkType,
    pub anchor: Position,
    pub end: Position,
    pub extending: bool,
    pub color: Option<ColorAttr>,
}

impl Mark {
    pub fn new(id: MarkId, buf_id: BufId, kind: MarkType, pos: Position) -> Self {
        Self {
            id,
            buf_id,
            kind,
            anchor: pos,
            end: pos,
            extending: true,
            color: None,
        }
    }

    pub fn top(&self) -> usize {
        self.anchor.row.min(self.end.row)
    }

    pub fn bottom(&self) -> usize {
        self.anchor.row.max(self.end.row)
    }

    pub fn left(&self) -> usize {
        match self.kind {
            MarkType::Line => 1,
            MarkType::Column => self.anchor.col.min(self.end.col),
            MarkType::Char | MarkType::Stream => {
                if self.anchor.row < self.end.row {
                    self.anchor.col
                } else if self.end.row < self.anchor.row {
                    self.end.col
                } else {
                    self.anchor.col.min(self.end.col)
                }
            }
        }
    }

    pub fn right(&self) -> usize {
        match self.kind {
            MarkType::Line => usize::MAX,
            MarkType::Column => self.anchor.col.max(self.end.col),
            MarkType::Char | MarkType::Stream => {
                if self.anchor.row < self.end.row {
                    self.end.col
                } else if self.end.row < self.anchor.row {
                    self.anchor.col
                } else {
                    self.anchor.col.max(self.end.col)
                }
            }
        }
    }

    pub fn rows(&self) -> usize {
        self.bottom().saturating_sub(self.top()) + 1
    }

    pub fn cols(&self) -> usize {
        if self.kind == MarkType::Line {
            0
        } else {
            self.right().saturating_sub(self.left()) + 1
        }
    }

    /// Verifica se la posizione 1-based `(row, col)` rientra nel mark (`inmark?`).
    pub fn contains(&self, row: usize, col: usize) -> bool {
        let top = self.top();
        let bot = self.bottom();
        if row < top || row > bot {
            return false;
        }
        match self.kind {
            MarkType::Line => true,
            MarkType::Column => col >= self.left() && col <= self.right(),
            MarkType::Char | MarkType::Stream => {
                let (s, e) = if self.anchor <= self.end {
                    (self.anchor, self.end)
                } else {
                    (self.end, self.anchor)
                };
                let p = Position::new(row, col);
                p >= s && p <= e
            }
        }
    }
}
