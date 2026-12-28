// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Backend terminale multipiattaforma (ANSI/VT100 + `HeadlessBackend` per test) e mapping eventi AML.

use crate::screen::CellDiff;
use aurora_core::{ColorAttr, Result};
use std::io::{self, Write};

/// Evento di input normalizzato nel modello AML (`<ctrl n>`, `<f10>`, `<lbutton>`, ecc.).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputEvent {
    Key { aml_name: String, ch: Option<char> },
    Mouse { aml_name: String, x: u16, y: u16 },
    Resize { cols: u16, rows: u16 },
}

/// Astrazione del backend terminale.
pub trait TerminalBackend {
    fn size(&self) -> (u16, u16);
    fn enter(&mut self) -> Result<()>;
    fn leave(&mut self) -> Result<()>;
    fn present(&mut self, diffs: &[CellDiff], cursor: Option<(u16, u16)>) -> Result<()>;
    fn set_title(&mut self, title: &str) -> Result<()>;
    fn beep(&mut self) -> Result<()>;
}

/// Backend in memoria per test automatici senza TTY.
#[derive(Debug, Default)]
pub struct HeadlessBackend {
    pub cols: u16,
    pub rows: u16,
    pub title: String,
    pub last_diff_count: usize,
    pub total_presents: usize,
    pub beeps: usize,
}

impl HeadlessBackend {
    pub fn new(cols: u16, rows: u16) -> Self {
        Self {
            cols,
            rows,
            ..Default::default()
        }
    }
}

impl TerminalBackend for HeadlessBackend {
    fn size(&self) -> (u16, u16) {
        (self.cols, self.rows)
    }
    fn enter(&mut self) -> Result<()> {
        Ok(())
    }
    fn leave(&mut self) -> Result<()> {
        Ok(())
    }
    fn present(&mut self, diffs: &[CellDiff], _cursor: Option<(u16, u16)>) -> Result<()> {
        self.last_diff_count = diffs.len();
        self.total_presents += 1;
        Ok(())
    }
    fn set_title(&mut self, title: &str) -> Result<()> {
        self.title = title.to_string();
        Ok(())
    }
    fn beep(&mut self) -> Result<()> {
        self.beeps += 1;
        Ok(())
    }
}

/// Backend ANSI/VT100 portabile su Windows Terminal, Linux e macOS tramite `stdout` bufferizzato.
pub struct AnsiTerminalBackend {
    cols: u16,
    rows: u16,
}

impl AnsiTerminalBackend {
    pub fn new(cols: u16, rows: u16) -> Self {
        Self { cols, rows }
    }
}

impl TerminalBackend for AnsiTerminalBackend {
    fn size(&self) -> (u16, u16) {
        (self.cols, self.rows)
    }

    fn enter(&mut self) -> Result<()> {
        let mut out = io::stdout().lock();
        // Alternate screen + disable line wrap (prevents bottom-right scroll) + hide cursor + mouse SGR 1006
        write!(out, "\x1b[?1049h\x1b[?7l\x1b[?25l\x1b[?1000h\x1b[?1006h")
            .and_then(|_| out.flush())
            .map_err(|e| aurora_core::AuroraError::Io(e.to_string()))
    }

    fn leave(&mut self) -> Result<()> {
        let mut out = io::stdout().lock();
        write!(out, "\x1b[?1006l\x1b[?1000l\x1b[0m\x1b[?7h\x1b[?25h\x1b[?1049l")
            .and_then(|_| out.flush())
            .map_err(|e| aurora_core::AuroraError::Io(e.to_string()))
    }

    fn present(&mut self, diffs: &[CellDiff], cursor: Option<(u16, u16)>) -> Result<()> {
        let buf = format_present_ansi(diffs, cursor);
        let mut out = io::stdout().lock();
        out.write_all(buf.as_bytes())
            .and_then(|_| out.flush())
            .map_err(|e| aurora_core::AuroraError::Io(e.to_string()))
    }

    fn set_title(&mut self, title: &str) -> Result<()> {
        let mut out = io::stdout().lock();
        write!(out, "\x1b]0;{title}\x07")
            .and_then(|_| out.flush())
            .map_err(|e| aurora_core::AuroraError::Io(e.to_string()))
    }

    fn beep(&mut self) -> Result<()> {
        let mut out = io::stdout().lock();
        write!(out, "\x07")
            .and_then(|_| out.flush())
            .map_err(|e| aurora_core::AuroraError::Io(e.to_string()))
    }
}

/// Formats a batch of differential cell updates into a TrueColor ANSI escape sequence string.
/// Sanitizes control/zero-width glyphs and resets cursor tracking after potentially wide characters
/// so binary data never corrupts the terminal background or shifts columns.
pub fn format_present_ansi(diffs: &[CellDiff], cursor: Option<(u16, u16)>) -> String {
    let mut buf = String::with_capacity(diffs.len() * 12 + 32);
    let mut last_attr: Option<ColorAttr> = None;
    let mut last_pos: Option<(u16, u16)> = None;

    buf.push_str("\x1b[?25l");
    for d in diffs {
        let contiguous = last_pos == Some((d.x.saturating_sub(1), d.y)) && d.x > 0;
        if !contiguous {
            buf.push_str(&format!("\x1b[{};{}H", d.y + 1, d.x + 1));
        }
        if last_attr != Some(d.cell.attr) {
            buf.push_str(&vga_attr_to_truecolor_sgr(d.cell.attr));
            last_attr = Some(d.cell.attr);
        }
        let ch = crate::screen::sanitize_display_char(d.cell.ch);
        buf.push(ch);
        last_pos = if is_potentially_wide(ch) {
            None
        } else {
            Some((d.x, d.y))
        };
    }

    if let Some((cx, cy)) = cursor {
        buf.push_str(&format!("\x1b[{};{}H\x1b[?25h", cy + 1, cx + 1));
    }
    buf
}

#[inline]
fn is_potentially_wide(ch: char) -> bool {
    matches!(
        ch as u32,
        0x1100..=0x115F
            | 0x2E80..=0x9FFF
            | 0xAC00..=0xD7A3
            | 0xF900..=0xFAFF
            | 0xFE10..=0xFE6F
            | 0xFF00..=0xFF60
            | 0xFFE0..=0xFFE6
            | 0x1F000..=0x1FFFF
    )
}

/// Converte un attributo colore VGA a 16 colori di Aurora nella sequenza SGR ANSI standard.
pub fn vga_attr_to_sgr(attr: ColorAttr) -> String {
    // Mappa ordine VGA (0=black,1=blue,2=green,3=cyan,4=red,5=magenta,6=brown,7=gray, 8..15 bright)
    const FG: [u8; 16] = [30, 34, 32, 36, 31, 35, 33, 37, 90, 94, 92, 96, 91, 95, 93, 97];
    const BG: [u8; 16] = [40, 44, 42, 46, 41, 45, 43, 47, 100, 104, 102, 106, 101, 105, 103, 107];
    format!("\x1b[{};{}m", FG[attr.fg() as usize], BG[attr.bg() as usize])
}

/// Converte un attributo colore VGA a 16 colori di Aurora in TrueColor 24-bit SGR esatto (`VGA_RGB`),
/// garantendo colori identici al 100% su qualsiasi terminale indipendentemente dal tema dell'utente!
pub fn vga_attr_to_truecolor_sgr(attr: ColorAttr) -> String {
    let (fr, fg, fb) = aurora_core::VGA_RGB[attr.fg() as usize];
    let (br, bg, bb) = aurora_core::VGA_RGB[attr.bg() as usize];
    format!("\x1b[38;2;{fr};{fg};{fb};48;2;{br};{bg};{bb}m")
}
