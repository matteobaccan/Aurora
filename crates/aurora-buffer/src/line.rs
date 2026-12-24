// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Struttura di una riga di buffer con flag di modifica, stato fold e conversione colonne/tab.

/// Flag associati a una singola riga di testo (`lineflag` in AML).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LineFlags {
    /// Riga modificata rispetto all'ultimo salvataggio (`'m'`).
    pub modified: bool,
    /// Inizio di un fold aperto (`'f'`).
    pub fold_open: bool,
    /// Inizio di un fold chiuso (`'c'`).
    pub fold_closed: bool,
    /// Profondità di annidamento fold (0 = top-level).
    pub fold_depth: u16,
    /// Riga attualmente nascosta dentro un fold chiuso.
    pub hidden: bool,
    /// Marcatura file manager (`'*'` in fmgr).
    pub marked: bool,
}

/// Singola riga di testo nel buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    /// Byte grezzi preservati in modalità binaria/hex (quando presente ha priorità al salvataggio).
    pub raw_bytes: Option<Vec<u8>>,
    pub flags: LineFlags,
    /// Stato lexer syntax-highlighting a fine riga (cache per `aurora-syntax`).
    pub syntax_end_state: u32,
}

impl Line {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            raw_bytes: None,
            flags: LineFlags::default(),
            syntax_end_state: 0,
        }
    }

    pub fn from_raw(bytes: Vec<u8>) -> Self {
        let text = aurora_core::decode_cp437(&bytes);
        Self {
            text,
            raw_bytes: Some(bytes),
            flags: LineFlags::default(),
            syntax_end_state: 0,
        }
    }

    /// Lunghezza in caratteri (equivalente a `getlinelen`).
    pub fn char_len(&self) -> usize {
        self.text.chars().count()
    }

    /// Prima colonna non spazio (1-based, 0 se riga vuota o solo spazi — `getlinebeg`).
    pub fn first_non_blank_col(&self) -> usize {
        for (idx, ch) in self.text.chars().enumerate() {
            if ch != ' ' && ch != '\t' {
                return idx + 1;
            }
        }
        0
    }

    /// Converte una colonna reale (1-based, indice char) in colonna apparente (1-based, espandendo i tab).
    pub fn apparent_col(&self, actual_col_1: usize, tab_width: usize) -> usize {
        let tw = tab_width.max(1);
        let target = actual_col_1.saturating_sub(1);
        let mut vis = 0usize;
        let mut idx = 0usize;
        for ch in self.text.chars() {
            if idx >= target {
                break;
            }
            if ch == '\t' {
                vis = ((vis / tw) + 1) * tw;
            } else {
                vis += 1;
            }
            idx += 1;
        }
        if target > idx {
            vis += target - idx;
        }
        vis + 1
    }

    /// Converte una colonna apparente (1-based) in colonna reale (1-based).
    pub fn actual_col(&self, apparent_col_1: usize, tab_width: usize) -> usize {
        let tw = tab_width.max(1);
        let target_vis = apparent_col_1.saturating_sub(1);
        let mut vis = 0usize;
        let mut idx = 0usize;
        for ch in self.text.chars() {
            let next_vis = if ch == '\t' {
                ((vis / tw) + 1) * tw
            } else {
                vis + 1
            };
            if target_vis < next_vis {
                return idx + 1;
            }
            vis = next_vis;
            idx += 1;
        }
        idx + (target_vis - vis) + 1
    }

    /// Estrae sottostringa 1-based (`col_1`, opzionalmente `len` caratteri).
    pub fn slice_1based(&self, col_1: usize, len: Option<usize>) -> String {
        let start = col_1.saturating_sub(1);
        let iter = self.text.chars().skip(start);
        match len {
            Some(n) => iter.take(n).collect(),
            None => iter.collect(),
        }
    }

    /// Synchronizes `raw_bytes` from `text` via the CP437 256-byte bijection whenever `raw_bytes` is active.
    /// Fixes P0 binary save data-loss where edits to `/b<N>` buffers were discarded on save.
    pub fn sync_raw_bytes(&mut self) {
        if self.raw_bytes.is_some() {
            self.raw_bytes = Some(aurora_core::encode_cp437(&self.text));
        }
    }

    /// Sets a single raw byte at 0-based column `col_0` (used by Split Hex Nibble Entry),
    /// keeping `raw_bytes` and `text` in 1-to-1 sync.
    pub fn set_raw_byte(&mut self, col_0: usize, byte: u8) {
        let mut bytes = self
            .raw_bytes
            .take()
            .unwrap_or_else(|| aurora_core::encode_cp437(&self.text));
        if col_0 >= bytes.len() {
            bytes.resize(col_0 + 1, b' ');
        }
        bytes[col_0] = byte;
        self.text = aurora_core::decode_cp437(&bytes);
        self.raw_bytes = Some(bytes);
        self.flags.modified = true;
    }

    /// Inserisce `s` alla colonna 1-based (espandendo virtual space con spazi se oltre fine riga).
    pub fn insert_text(&mut self, col_1: usize, s: &str) {
        let target_char = col_1.saturating_sub(1);
        let cur_chars = self.char_len();
        if target_char > cur_chars {
            for _ in 0..(target_char - cur_chars) {
                self.text.push(' ');
            }
            self.text.push_str(s);
        } else {
            let byte_idx = char_to_byte_idx(&self.text, target_char);
            self.text.insert_str(byte_idx, s);
        }
        self.sync_raw_bytes();
        self.flags.modified = true;
    }

    /// Sovrascrive `s` alla colonna 1-based (`ovltext`).
    pub fn overlay_text(&mut self, col_1: usize, s: &str) {
        let target_char = col_1.saturating_sub(1);
        let s_len = s.chars().count();
        let cur_chars = self.char_len();
        if target_char >= cur_chars {
            self.insert_text(col_1, s);
            return;
        }
        let start_b = char_to_byte_idx(&self.text, target_char);
        let end_char = (target_char + s_len).min(cur_chars);
        let end_b = char_to_byte_idx(&self.text, end_char);
        self.text.replace_range(start_b..end_b, s);
        self.sync_raw_bytes();
        self.flags.modified = true;
    }

    /// Cancella `count` caratteri a partire dalla colonna 1-based (`delchar`).
    pub fn delete_chars(&mut self, col_1: usize, count: usize) -> String {
        if count == 0 {
            return String::new();
        }
        let start_char = col_1.saturating_sub(1);
        let cur_chars = self.char_len();
        if start_char >= cur_chars {
            return String::new();
        }
        let end_char = (start_char + count).min(cur_chars);
        let start_b = char_to_byte_idx(&self.text, start_char);
        let end_b = char_to_byte_idx(&self.text, end_char);
        let removed = self.text[start_b..end_b].to_string();
        self.text.replace_range(start_b..end_b, "");
        self.sync_raw_bytes();
        self.flags.modified = true;
        removed
    }

    /// Divide la riga alla colonna 1-based, restituendo la porzione destra.
    pub fn split_at_col(&mut self, col_1: usize) -> String {
        let split_char = col_1.saturating_sub(1);
        let cur_chars = self.char_len();
        if split_char >= cur_chars {
            return String::new();
        }
        let byte_idx = char_to_byte_idx(&self.text, split_char);
        let right = self.text.split_off(byte_idx);
        self.sync_raw_bytes();
        self.flags.modified = true;
        right
    }
}

pub(crate) fn char_to_byte_idx(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map(|(b, _)| b)
        .unwrap_or(s.len())
}
