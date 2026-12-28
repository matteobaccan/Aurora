// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Virtual Screen double-buffered con diff cella-per-cella e palette VGA a 16 colori.

use aurora_core::{ColorAttr, cp437_to_char};

/// Singola cella dello schermo virtuale TUI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub ch: char,
    pub attr: ColorAttr,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            ch: ' ',
            attr: ColorAttr::from_fg_bg(7, 0),
        }
    }
}

/// Aggiornamento differenziale di una singola cella fisica `(x, y)` (0-based).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellDiff {
    pub x: u16,
    pub y: u16,
    pub cell: Cell,
}

/// Schermo virtuale pannabile con front-buffer e back-buffer.
#[derive(Debug, Clone)]
pub struct VirtualScreen {
    pub width: u16,
    pub height: u16,
    pub view_x: u16,
    pub view_y: u16,
    pub view_width: u16,
    pub view_height: u16,
    back: Vec<Cell>,
    front: Vec<Cell>,
    pub cursor_pos: Option<(u16, u16)>,
    pub display_enabled: bool,
}

impl VirtualScreen {
    pub fn new(width: u16, height: u16) -> Self {
        let w = width.max(1);
        let h = height.max(1);
        let len = (w as usize) * (h as usize);
        Self {
            width: w,
            height: h,
            view_x: 0,
            view_y: 0,
            view_width: w,
            view_height: h,
            back: vec![Cell::default(); len],
            front: vec![
                Cell {
                    ch: '\0',
                    attr: ColorAttr(0xFF),
                };
                len
            ],
            cursor_pos: None,
            display_enabled: true,
        }
    }

    pub fn resize(&mut self, width: u16, height: u16) {
        let w = width.max(1);
        let h = height.max(1);
        self.width = w;
        self.height = h;
        self.view_width = w;
        self.view_height = h;
        let len = (w as usize) * (h as usize);
        self.back = vec![Cell::default(); len];
        self.front = vec![
            Cell {
                ch: '\0',
                attr: ColorAttr(0xFF),
            };
            len
        ];
    }

    pub fn clear(&mut self, ch: char, attr: ColorAttr) {
        let safe = sanitize_display_char(ch);
        self.back.fill(Cell { ch: safe, attr });
    }

    #[inline]
    pub fn set_cell(&mut self, x: i32, y: i32, ch: char, attr: ColorAttr) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let idx = (y as usize) * (self.width as usize) + (x as usize);
        self.back[idx] = Cell {
            ch: sanitize_display_char(ch),
            attr,
        };
    }

    #[inline]
    pub fn get_cell(&self, x: u16, y: u16) -> Option<Cell> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let idx = (y as usize) * (self.width as usize) + (x as usize);
        Some(self.back[idx])
    }

    pub fn write_str(&mut self, x: i32, y: i32, s: &str, attr: ColorAttr) {
        for (i, ch) in s.chars().enumerate() {
            self.set_cell(x + i as i32, y, ch, attr);
        }
    }

    /// Applica un'ombreggiatura scura (stile Aurora `setshadow`) su una cella già disegnata.
    pub fn apply_shadow(&mut self, x: i32, y: i32) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let idx = (y as usize) * (self.width as usize) + (x as usize);
        self.back[idx].attr = ColorAttr::from_fg_bg(8, 0);
    }

    pub fn pan(&mut self, dx: i32, dy: i32) {
        let max_x = self.width.saturating_sub(self.view_width) as i32;
        let max_y = self.height.saturating_sub(self.view_height) as i32;
        self.view_x = (self.view_x as i32 + dx).clamp(0, max_x) as u16;
        self.view_y = (self.view_y as i32 + dy).clamp(0, max_y) as u16;
    }

    /// Calcola il diff fra back-buffer e front-buffer nella viewport visibile e aggiorna front.
    pub fn compute_diff(&mut self) -> Vec<CellDiff> {
        let mut diffs = Vec::new();
        let vh = self.view_height.min(self.height.saturating_sub(self.view_y));
        let vw = self.view_width.min(self.width.saturating_sub(self.view_x));
        for vy in 0..vh {
            let sy = (self.view_y + vy) as usize;
            for vx in 0..vw {
                let sx = (self.view_x + vx) as usize;
                let idx = sy * (self.width as usize) + sx;
                if self.back[idx] != self.front[idx] {
                    self.front[idx] = self.back[idx];
                    diffs.push(CellDiff {
                        x: vx,
                        y: vy,
                        cell: self.back[idx],
                    });
                }
            }
        }
        diffs
    }

    /// Esporta lo schermo come righe di testo (utilissimo per snapshot test headless!).
    pub fn snapshot_text(&self) -> Vec<String> {
        let mut rows = Vec::with_capacity(self.height as usize);
        for y in 0..self.height as usize {
            let start = y * (self.width as usize);
            let s: String = self.back[start..start + self.width as usize]
                .iter()
                .map(|c| c.ch)
                .collect();
            rows.push(s);
        }
        rows
    }
}

/// Converte un carattere di bordo CP437 o ASCII di Aurora nel glifo Unicode corrispondente.
pub fn normalize_border_char(ch: char) -> char {
    if (ch as u32) >= 0x80 && (ch as u32) <= 0xFF {
        cp437_to_char(ch as u8)
    } else {
        ch
    }
}

/// Converts control, C1, and zero-width formatting characters into safe 1-column display glyphs
/// so raw binary bytes can never corrupt the terminal cursor or emit stray ANSI escape sequences.
#[inline]
pub fn sanitize_display_char(ch: char) -> char {
    const CTRL_GLYPHS: [char; 32] = [
        ' ', '☺', '☻', '♥', '♦', '♣', '♠', '•', '◘', '○', '◙', '♂', '♀', '♪', '♫', '☼',
        '►', '◄', '↕', '‼', '¶', '§', '▬', '↨', '↑', '↓', '→', '←', '∟', '↔', '▲', '▼',
    ];
    let code = ch as u32;
    if code < 32 {
        CTRL_GLYPHS[code as usize]
    } else if code == 0x7F {
        '⌂'
    } else if ch.is_control() {
        '·'
    } else if matches!(ch, '\u{200B}'..='\u{200F}' | '\u{FEFF}' | '\u{00AD}') {
        ' '
    } else {
        ch
    }
}
