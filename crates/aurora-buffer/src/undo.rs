// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Stack Undo/Redo multi-livello con grouping programmabile (`undobegin`/`undoend`/`undocursor`).

use crate::line::LineFlags;
use crate::mark::Mark;
use aurora_core::Position;

/// Singola operazione atomica reversibile sul buffer.
#[derive(Debug, Clone)]
pub enum UndoOp {
    /// Una riga è stata modificata (indice 0-based, vecchio testo, nuovo testo).
    ModifyLine {
        row_0: usize,
        old_text: String,
        new_text: String,
    },
    /// Una riga è stata inserita all'indice 0-based `row_0`.
    InsertLine {
        row_0: usize,
        text: String,
    },
    /// Una riga è stata eliminata dall'indice 0-based `row_0`.
    DeleteLine {
        row_0: usize,
        old_text: String,
    },
    /// Snapshot posizione cursore salvato con `undocursor`.
    CursorPos {
        before: Position,
        after: Position,
    },
    /// Snapshot dei flag fold per rendere undoable tutte le operazioni di folding (`USER.DOX` L1946).
    FoldSnapshot {
        before: Vec<LineFlags>,
        after: Vec<LineFlags>,
    },
    /// Snapshot of the active mark on this buffer (`USER.DOX` L1515: block marking is undoable).
    MarkSnapshot {
        before: Option<Mark>,
        after: Option<Mark>,
    },
}

/// Gruppo atomico di operazioni undo (un'operazione singola o un blocco `undobegin`..`undoend`).
#[derive(Debug, Clone, Default)]
pub struct UndoGroup {
    pub ops: Vec<UndoOp>,
}

/// Gestore Undo/Redo per singolo buffer.
#[derive(Debug, Clone)]
pub struct UndoStack {
    undo: Vec<UndoGroup>,
    redo: Vec<UndoGroup>,
    max_entries: usize,
    group_depth: usize,
    pending: Option<UndoGroup>,
    enabled: bool,
}

impl Default for UndoStack {
    fn default() -> Self {
        Self::new(10_000)
    }
}

impl UndoStack {
    pub fn new(max_entries: usize) -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            max_entries,
            group_depth: 0,
            pending: None,
            enabled: max_entries > 0,
        }
    }

    pub fn set_size(&mut self, max_entries: usize) {
        self.max_entries = max_entries;
        self.enabled = max_entries > 0;
        if !self.enabled {
            self.clear();
        } else if self.undo.len() > max_entries {
            let excess = self.undo.len() - max_entries;
            self.undo.drain(0..excess);
        }
    }

    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.pending = None;
        self.group_depth = 0;
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo_count(&self) -> usize {
        self.undo.len()
    }

    pub fn begin_group(&mut self) {
        if !self.enabled {
            return;
        }
        if self.group_depth == 0 {
            self.pending = Some(UndoGroup::default());
        }
        self.group_depth += 1;
    }

    pub fn end_group(&mut self) {
        if !self.enabled || self.group_depth == 0 {
            return;
        }
        self.group_depth -= 1;
        if self.group_depth == 0
            && let Some(group) = self.pending.take()
                && !group.ops.is_empty() {
                    self.push_group(group);
                }
    }

    pub fn record(&mut self, op: UndoOp) {
        if !self.enabled {
            return;
        }
        if self.group_depth > 0 {
            if let Some(g) = &mut self.pending {
                g.ops.push(op);
            }
        } else {
            self.push_group(UndoGroup { ops: vec![op] });
        }
    }

    fn push_group(&mut self, group: UndoGroup) {
        self.redo.clear();
        if self.undo.len() >= self.max_entries && self.max_entries > 0 {
            self.undo.remove(0);
        }
        self.undo.push(group);
    }

    pub fn pop_undo(&mut self) -> Option<UndoGroup> {
        let g = self.undo.pop()?;
        self.redo.push(g.clone());
        Some(g)
    }

    /// Attaches a `CursorPos` snapshot to the most recently recorded undo group
    /// if it does not already carry one (`USER.DOX` L1531).
    pub fn attach_cursor_to_last(&mut self, before: Position, after: Position) {
        if let Some(last) = self.undo.last_mut()
            && !last.ops.iter().any(|op| matches!(op, UndoOp::CursorPos { .. }))
        {
            last.ops.push(UndoOp::CursorPos { before, after });
        }
    }

    pub fn pop_redo(&mut self) -> Option<UndoGroup> {
        let g = self.redo.pop()?;
        self.undo.push(g.clone());
        Some(g)
    }
}
