// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Tipi fondamentali condivisi tra tutti i sottosistemi di Aurora-RS.

pub mod palette;
pub mod settings;
pub use palette::{AuroraPalette, PALETTE_LEN, VGA_RGB, slot as palette_slot};
pub use settings::{EditorConfig, WindowSettings};

use std::fmt;

macro_rules! define_id {
    ($name:ident, $doc:expr) => {
        #[doc = $doc]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(pub u32);

        impl $name {
            #[inline]
            pub const fn new(raw: u32) -> Self {
                Self(raw)
            }

            #[inline]
            pub const fn as_u32(self) -> u32 {
                self.0
            }
        }
    };
}

define_id!(BufId, "Identificativo univoco di un buffer di testo (1-based).");
define_id!(WinId, "Identificativo univoco di una finestra TUI (1-based).");
define_id!(CursId, "Identificativo univoco di un cursore (1-based).");
define_id!(MarkId, "Identificativo univoco di una marcatura/blocco (1-based).");
define_id!(BookId, "Identificativo univoco di un bookmark.");
define_id!(ObjId, "Identificativo univoco di un oggetto AML.");
define_id!(TimerId, "Identificativo univoco di un timer/allarme.");

/// Posizione 1-based nel buffer (come da convenzione AML).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Position {
    pub row: usize,
    pub col: usize,
}

impl Position {
    #[inline]
    pub const fn new(row: usize, col: usize) -> Self {
        Self { row, col }
    }
}

/// Attributo colore classico VGA/Aurora a 1 byte (`(bg << 4) | fg`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ColorAttr(pub u8);

impl Default for ColorAttr {
    fn default() -> Self {
        Self::from_fg_bg(7, 0)
    }
}

impl ColorAttr {
    #[inline]
    pub const fn from_fg_bg(fg: u8, bg: u8) -> Self {
        Self(((bg & 0x0F) << 4) | (fg & 0x0F))
    }

    #[inline]
    pub const fn fg(self) -> u8 {
        self.0 & 0x0F
    }

    #[inline]
    pub const fn bg(self) -> u8 {
        (self.0 >> 4) & 0x0F
    }
}

/// Encoding del contenuto di un buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TextEncoding {
    #[default]
    Utf8,
    Utf8Bom,
    Cp437,
    Cp850,
    Windows1252,
    Iso8859_1,
    Utf16Le,
    Utf16Be,
    Binary,
}

/// Delimitatore di fine riga (supporta anche delimitatori personalizzati 1-2 byte come Aurora/32).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LineEnding {
    #[default]
    Lf,
    CrLf,
    Cr,
    Custom1(u8),
    Custom2(u8, u8),
    None,
}

impl LineEnding {
    pub fn as_bytes(&self) -> &[u8] {
        match self {
            Self::Lf => b"\n",
            Self::CrLf => b"\r\n",
            Self::Cr => b"\r",
            Self::None => b"",
            Self::Custom1(_) | Self::Custom2(_, _) => b"",
        }
    }

    pub fn write_to(&self, out: &mut Vec<u8>) {
        match *self {
            Self::Lf => out.push(b'\n'),
            Self::CrLf => out.extend_from_slice(b"\r\n"),
            Self::Cr => out.push(b'\r'),
            Self::Custom1(a) => out.push(a),
            Self::Custom2(a, b) => {
                out.push(a);
                out.push(b);
            }
            Self::None => {}
        }
    }
}

/// Tipo di errore base di Aurora-RS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuroraError {
    Io(String),
    InvalidArg(String),
    NotFound(String),
    Unsupported(String),
    Syntax { file: String, line: usize, col: usize, message: String },
    Runtime(String),
}

impl fmt::Display for AuroraError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(msg) => write!(f, "I/O error: {msg}"),
            Self::InvalidArg(msg) => write!(f, "Invalid argument: {msg}"),
            Self::NotFound(msg) => write!(f, "Not found: {msg}"),
            Self::Unsupported(msg) => write!(f, "Unsupported: {msg}"),
            Self::Syntax { file, line, col, message } => {
                write!(f, "{file}({line}:{col}): {message}")
            }
            Self::Runtime(msg) => write!(f, "Runtime error: {msg}"),
        }
    }
}

impl std::error::Error for AuroraError {}

pub type Result<T> = std::result::Result<T, AuroraError>;

/// Tabella CP437 (0x80..=0xFF) -> Unicode, utile per file legacy `.AML`, `.DOX` e bordi TUI.
pub const CP437_HIGH: [char; 128] = [
    'Ç', 'ü', 'é', 'â', 'ä', 'à', 'å', 'ç', 'ê', 'ë', 'è', 'ï', 'î', 'ì', 'Ä', 'Å',
    'É', 'æ', 'Æ', 'ô', 'ö', 'ò', 'û', 'ù', 'ÿ', 'Ö', 'Ü', '¢', '£', '¥', '₧', 'ƒ',
    'á', 'í', 'ó', 'ú', 'ñ', 'Ñ', 'ª', 'º', '¿', '⌐', '¬', '½', '¼', '¡', '«', '»',
    '░', '▒', '▓', '│', '┤', '╡', '╢', '╖', '╕', '╣', '║', '╗', '╝', '╜', '╛', '┐',
    '└', '┴', '┬', '├', '─', '┼', '╞', '╟', '╚', '╔', '╩', '╦', '╠', '═', '╬', '╧',
    '╨', '╤', '╥', '╙', '╘', '╒', '╓', '╫', '╪', '┘', '┌', '█', '▄', '▌', '▐', '▀',
    'α', 'ß', 'Γ', 'π', 'Σ', 'σ', 'µ', 'τ', 'Φ', 'Θ', 'Ω', 'δ', '∞', 'φ', 'ε', '∩',
    '≡', '±', '≥', '≤', '⌠', '⌡', '÷', '≈', '°', '∙', '·', '√', 'ⁿ', '²', '■', '\u{00A0}',
];

/// Converte un singolo byte CP437 nel corrispondente carattere Unicode.
#[inline]
pub fn cp437_to_char(byte: u8) -> char {
    if byte < 0x80 {
        byte as char
    } else {
        CP437_HIGH[(byte - 0x80) as usize]
    }
}

/// Decodifica uno slice di byte CP437 in `String` UTF-8.
pub fn decode_cp437(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| cp437_to_char(b)).collect()
}

/// Converte un carattere Unicode nel corrispondente byte CP437 (inversa esatta di `cp437_to_char` per tutti i 256 byte).
#[inline]
pub fn char_to_cp437(ch: char) -> Option<u8> {
    let code = ch as u32;
    if code < 0x80 {
        return Some(code as u8);
    }
    for (idx, &c) in CP437_HIGH.iter().enumerate() {
        if c == ch {
            return Some((idx + 0x80) as u8);
        }
    }
    None
}

/// Codifica una stringa di caratteri CP437 decodificati nei 256 byte originali (lossless per `char`/`setpalette`).
pub fn encode_cp437_lossless(s: &str) -> Vec<u8> {
    s.chars()
        .map(|ch| char_to_cp437(ch).unwrap_or((ch as u32 & 0xFF) as u8))
        .collect()
}

/// Alias breve per `encode_cp437_lossless`.
#[inline]
pub fn encode_cp437(s: &str) -> Vec<u8> {
    encode_cp437_lossless(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_attr_roundtrip() {
        let attr = ColorAttr::from_fg_bg(0x0E, 0x01);
        assert_eq!(attr.fg(), 0x0E);
        assert_eq!(attr.bg(), 0x01);
        assert_eq!(attr.0, 0x1E);
    }

    #[test]
    fn cp437_box_drawing_and_accents() {
        assert_eq!(cp437_to_char(0xC4), '─');
        assert_eq!(cp437_to_char(0xCD), '═');
        assert_eq!(cp437_to_char(0xDA), '┌');
        assert_eq!(cp437_to_char(0x82), 'é');
        assert_eq!(decode_cp437(b"A\xC4B"), "A─B");
    }

    #[test]
    fn cp437_full_256_byte_bijection() {
        for b in 0u8..=255u8 {
            let ch = cp437_to_char(b);
            assert_eq!(char_to_cp437(ch), Some(b), "CP437 round-trip failed for byte 0x{b:02X}");
        }
        let all: Vec<u8> = (0u8..=255u8).collect();
        let decoded = decode_cp437(&all);
        assert_eq!(encode_cp437_lossless(&decoded), all);
    }

    #[test]
    fn default_palette_matches_color_aml_74_slots() {
        let p = AuroraPalette::default_blue_green();
        assert_eq!(p.len(), PALETTE_LEN);
        assert_eq!(p.get(palette_slot::SCREEN_BG), ColorAttr::from_fg_bg(9, 7));
        assert_eq!(p.get(palette_slot::EDIT_TEXT), ColorAttr::from_fg_bg(15, 1));
        assert_eq!(p.get(palette_slot::EDIT_CURSOR_LINE), ColorAttr::from_fg_bg(14, 1));
        assert_eq!(p.get(palette_slot::EDIT_MARK), ColorAttr::from_fg_bg(15, 3));
        assert_eq!(p.get(palette_slot::EDIT_TITLE), ColorAttr::from_fg_bg(11, 9));
        assert_eq!(p.get(palette_slot::EDIT_CONTROLS), ColorAttr::from_fg_bg(14, 0));
        assert_eq!(p.get(palette_slot::EDIT_MENU), ColorAttr::from_fg_bg(0, 7));
        assert_eq!(p.get(palette_slot::EDIT_MENU_HOTKEY), ColorAttr::from_fg_bg(4, 0));
        assert_eq!(p.get(palette_slot::EDIT_MENU_HILITE), ColorAttr::from_fg_bg(0, 10));
        assert_eq!(p.get(palette_slot::FMGR_TEXT), ColorAttr::from_fg_bg(15, 2));
        assert_eq!(p.get(palette_slot::DIALOG_BG), ColorAttr::from_fg_bg(0, 7));
        assert_eq!(p.get(palette_slot::LISTBOX_SCROLL), ColorAttr::from_fg_bg(0, 7));
        // Menu hotkey composition preserves menu background
        assert_eq!(
            p.menu_hotkey_on(palette_slot::EDIT_MENU_HOTKEY, p.get(palette_slot::EDIT_MENU)),
            ColorAttr::from_fg_bg(4, 7)
        );
        assert_eq!(
            p.menu_hotkey_on(palette_slot::EDIT_MENU_HOTKEY, p.get(palette_slot::EDIT_MENU_HILITE)),
            ColorAttr::from_fg_bg(4, 10)
        );
    }

    #[test]
    fn line_ending_bytes() {
        let mut buf = Vec::new();
        LineEnding::CrLf.write_to(&mut buf);
        LineEnding::Custom2(0x1E, 0x1F).write_to(&mut buf);
        assert_eq!(buf, b"\r\n\x1E\x1F");
    }
}
