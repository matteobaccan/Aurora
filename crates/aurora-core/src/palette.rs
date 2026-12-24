// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Palette ufficiale di Aurora/32 (74 slot 1-based come definiti in `COLOR.AML` e `PALETTE/*.AML`)
//! e tabella colori RGB VGA classica a 16 colori per coerenza visiva al 100% su qualsiasi terminale.

use crate::ColorAttr;

/// Numero standard di slot nella palette di Aurora/32 (`COLOR.AML`: slot 1..=74).
pub const PALETTE_LEN: usize = 74;

/// Exact 16-color Win32 Console / Aurora/32 VGA RGB palette matching Aurora/32 screenshots:
/// 0=black, 1=blue (#000080), 2=green (#008000), 3=cyan (#008080), 4=red (#800000),
/// 5=magenta (#800080), 6=brown (#808000), 7=gray (#C0C0C0), 8=darkgray (#808080),
/// 9=brightblue (#0000FF), 10=brightgreen (#00FF00), 11=brightcyan (#00FFFF),
/// 12=brightred (#FF0000), 13=brightmagenta (#FF00FF), 14=yellow (#FFFF00), 15=white (#FFFFFF).
pub const VGA_RGB: [(u8, u8, u8); 16] = [
    (0x00, 0x00, 0x00), //  0 black
    (0x00, 0x00, 0x80), //  1 blue (deep Aurora navy blue)
    (0x00, 0x80, 0x00), //  2 green (deep Aurora File Manager green)
    (0x00, 0x80, 0x80), //  3 cyan (Aurora block/mark teal)
    (0x80, 0x00, 0x00), //  4 red (menu hotkey dark red)
    (0x80, 0x00, 0x80), //  5 magenta
    (0x80, 0x80, 0x00), //  6 brown / olive
    (0xC0, 0xC0, 0xC0), //  7 gray (silver menu & dialog chrome)
    (0x80, 0x80, 0x80), //  8 darkgray
    (0x00, 0x00, 0xFF), //  9 brightblue (Edit window title bar)
    (0x00, 0xFF, 0x00), // 10 brightgreen (FMGR cursor & active menu highlight)
    (0x00, 0xFF, 0xFF), // 11 brightcyan (Edit title bar text & End of Text)
    (0xFF, 0x00, 0x00), // 12 brightred
    (0xFF, 0x00, 0xFF), // 13 brightmagenta
    (0xFF, 0xFF, 0x00), // 14 yellow (Edit cursor line & window controls)
    (0xFF, 0xFF, 0xFF), // 15 white
];

/// Indici 1-based ufficiali della palette di Aurora/32 (`COLOR.AML`).
pub mod slot {
    pub const SCREEN_BG: usize = 1;

    // Edit windows (2..=30)
    pub const EDIT_TEXT: usize = 2;
    pub const EDIT_MODIFIED: usize = 3;
    pub const EDIT_CURSOR_LINE: usize = 4;
    pub const EDIT_CURSOR_MODIFIED: usize = 5;
    pub const EDIT_MARK: usize = 6;
    pub const EDIT_EOT: usize = 7;
    pub const EDIT_SEARCH_HILITE: usize = 8;
    pub const EDIT_SEARCH_IN_MARK: usize = 9;
    pub const EDIT_CLOSED_FOLD: usize = 10;
    pub const EDIT_OPEN_FOLD_TOP: usize = 11;
    pub const EDIT_OPEN_FOLD_BOT: usize = 12;
    pub const EDIT_BORDER: usize = 13;
    pub const EDIT_BORDER_FLASH: usize = 14;
    pub const EDIT_CORNER: usize = 15;
    pub const EDIT_TITLE: usize = 16;
    pub const EDIT_CONTROLS: usize = 17;
    pub const EDIT_MENU: usize = 18;
    pub const EDIT_MENU_FLASH: usize = 19;
    pub const EDIT_MENU_HOTKEY: usize = 20;
    pub const EDIT_MENU_HILITE: usize = 21;
    pub const EDIT_SCROLL: usize = 22;
    pub const EDIT_INACTIVE_BORDER: usize = 23;
    pub const EDIT_INACTIVE_CORNER: usize = 24;
    pub const EDIT_INACTIVE_TITLE: usize = 25;
    pub const EDIT_INACTIVE_MENU: usize = 26;
    pub const EDIT_INACTIVE_SCROLL: usize = 27;

    // File manager windows (31..=50)
    pub const FMGR_TEXT: usize = 31;
    pub const FMGR_CURSOR_LINE: usize = 32;
    pub const FMGR_FILE_MARK: usize = 33;
    pub const FMGR_FILE_MARK_CURSOR: usize = 34;
    pub const FMGR_BORDER: usize = 35;
    pub const FMGR_BORDER_FLASH: usize = 36;
    pub const FMGR_CORNER: usize = 37;
    pub const FMGR_TITLE: usize = 38;
    pub const FMGR_CONTROLS: usize = 39;
    pub const FMGR_MENU: usize = 40;
    pub const FMGR_MENU_FLASH: usize = 41;
    pub const FMGR_MENU_HOTKEY: usize = 42;
    pub const FMGR_MENU_HILITE: usize = 43;
    pub const FMGR_SCROLL: usize = 44;
    pub const FMGR_INACTIVE_BORDER: usize = 45;
    pub const FMGR_INACTIVE_CORNER: usize = 46;
    pub const FMGR_INACTIVE_TITLE: usize = 47;
    pub const FMGR_INACTIVE_MENU: usize = 48;
    pub const FMGR_INACTIVE_SCROLL: usize = 49;

    // Prompts (51..=57)
    pub const PROMPT_TEXT: usize = 51;
    pub const PROMPT_HILITE: usize = 52;
    pub const PROMPT_BORDER: usize = 53;
    pub const PROMPT_FLASH: usize = 54;
    pub const PROMPT_TITLE: usize = 55;
    pub const PROMPT_CONTROLS: usize = 56;

    // Dialog boxes (58..=74)
    pub const DIALOG_BG: usize = 58;
    pub const DIALOG_ACTIVE_FIELD: usize = 59;
    pub const DIALOG_HOTKEY: usize = 60;
    pub const DIALOG_BORDER: usize = 61;
    pub const DIALOG_FLASH: usize = 62;
    pub const DIALOG_CONTROL: usize = 63;
    pub const BUTTON: usize = 64;
    pub const BUTTON_ACTIVE: usize = 65;
    pub const FIELD: usize = 66;
    pub const FIELD_HILITE: usize = 67;
    pub const FIELD_HIST_TAB: usize = 68;
    pub const GROUPBOX: usize = 69;
    pub const GROUPBOX_ACTIVE: usize = 70;
    pub const LISTBOX: usize = 71;
    pub const LISTBOX_ACTIVE: usize = 72;
    pub const LISTBOX_INACTIVE: usize = 73;
    pub const LISTBOX_SCROLL: usize = 74;
}

/// Palette completa di Aurora/32 (indicizzata 1-based con `get(slot)` e `set(slot, attr)`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuroraPalette {
    slots: Vec<ColorAttr>,
}

impl Default for AuroraPalette {
    /// Valori esatti di default da `D:\a\COLOR.AML` (Blue-green theme).
    fn default() -> Self {
        Self::default_blue_green()
    }
}

impl AuroraPalette {
    /// Palette predefinita esatta di `D:\a\COLOR.AML` (tutti i 74 slot).
    pub fn default_blue_green() -> Self {
        const C: fn(u8, u8) -> ColorAttr = ColorAttr::from_fg_bg;
        let slots = vec![
            C(9, 7),   //  1 screen background: brightblue on gray
            C(15, 1),  //  2 edit text: white on blue
            C(15, 1),  //  3 edit modified text: white on blue
            C(14, 1),  //  4 edit cursor line: yellow on blue
            C(14, 1),  //  5 edit cursor line & modified: yellow on blue
            C(15, 3),  //  6 edit text highlight (mark): white on cyan
            C(11, 1),  //  7 edit end-of-text line: brightcyan on blue
            C(15, 2),  //  8 edit search highlight: white on green
            C(15, 5),  //  9 edit search highlight in mark: white on magenta
            C(10, 1),  // 10 edit closed fold: brightgreen on blue
            C(8, 10),  // 11 edit open fold top mark: darkgray on brightgreen
            C(0, 2),   // 12 edit open fold bot mark: black on green
            C(8, 7),   // 13 edit border: darkgray on gray
            C(8, 10),  // 14 edit border flash: darkgray on brightgreen
            C(7, 8),   // 15 edit corner: gray on darkgray
            C(11, 9),  // 16 edit title bar: brightcyan on brightblue
            C(14, 0),  // 17 edit title bar controls: yellow on black
            C(0, 7),   // 18 edit menu: black on gray
            C(10, 7),  // 19 edit menu flash: brightgreen on gray
            C(4, 0),   // 20 edit menu char highlight: red on black
            C(0, 10),  // 21 edit menu bar highlight: black on brightgreen
            C(0, 7),   // 22 edit scroll bar: black on gray
            C(8, 7),   // 23 edit inactive border: darkgray on gray
            C(8, 7),   // 24 edit inactive corner: darkgray on gray
            C(7, 9),   // 25 edit inactive title: gray on brightblue
            C(0, 7),   // 26 edit inactive menu: black on gray
            C(8, 7),   // 27 edit inactive scroll: darkgray on gray
            C(0, 0),   // 28 user-defined
            C(0, 0),   // 29 user-defined
            C(0, 0),   // 30 user-defined
            C(15, 2),  // 31 fmgr text: white on green
            C(0, 10),  // 32 fmgr cursor line: black on brightgreen
            C(0, 2),   // 33 fmgr file-mark: black on green
            C(0, 10),  // 34 fmgr file-mark & cursor: black on brightgreen
            C(8, 7),   // 35 fmgr border: darkgray on gray
            C(8, 10),  // 36 fmgr border flash: darkgray on brightgreen
            C(7, 8),   // 37 fmgr corner: gray on darkgray
            C(15, 2),  // 38 fmgr title bar: white on green
            C(14, 0),  // 39 fmgr title bar controls: yellow on black
            C(0, 7),   // 40 fmgr menu: black on gray
            C(10, 7),  // 41 fmgr menu flash: brightgreen on gray
            C(4, 0),   // 42 fmgr menu char highlight: red on black
            C(0, 10),  // 43 fmgr menu bar highlight: black on brightgreen
            C(0, 7),   // 44 fmgr scroll: black on gray
            C(8, 7),   // 45 fmgr inactive border
            C(8, 7),   // 46 fmgr inactive corner
            C(7, 2),   // 47 fmgr inactive title: gray on green
            C(0, 7),   // 48 fmgr inactive menu
            C(8, 7),   // 49 fmgr inactive scroll
            C(0, 0),   // 50 fmgr user-defined
            C(15, 15), // 51 prompt text (-1 sentinel / white on white)
            C(0, 7),   // 52 prompt text highlight: black on gray
            C(15, 15), // 53 prompt border
            C(10, 7),  // 54 prompt flash: brightgreen on gray
            C(15, 15), // 55 prompt title
            C(15, 15), // 56 prompt controls
            C(0, 0),   // 57 prompt user-defined
            C(0, 7),   // 58 dialog box: black on gray
            C(15, 7),  // 59 dialog box active field: white on gray
            C(4, 0),   // 60 dialog box char highlight: red on black
            C(15, 7),  // 61 dialog box border: white on gray
            C(10, 7),  // 62 dialog box flash: brightgreen on gray
            C(14, 0),  // 63 dialog box control: yellow on black
            C(0, 2),   // 64 button: black on green
            C(15, 2),  // 65 button active: white on green
            C(15, 1),  // 66 edit field: white on blue
            C(15, 3),  // 67 edit field highlight: white on cyan
            C(0, 2),   // 68 edit field history tab: black on green
            C(0, 3),   // 69 group box: black on cyan
            C(15, 3),  // 70 group box active: white on cyan
            C(0, 3),   // 71 list box: black on cyan
            C(10, 1),  // 72 list box active: brightgreen on blue
            C(10, 3),  // 73 list box inactive: brightgreen on cyan
            C(0, 7),   // 74 list box scroll bar: black on gray
        ];
        Self { slots }
    }

    pub fn from_raw_bytes(bytes: &[u8]) -> Self {
        let mut p = Self::default_blue_green();
        p.set_range(1, bytes);
        p
    }

    /// Legge uno slot 1-based (`getpalette idx`).
    pub fn get(&self, slot_1: usize) -> ColorAttr {
        if slot_1 == 0 || slot_1 > self.slots.len() {
            ColorAttr::default()
        } else {
            self.slots[slot_1 - 1]
        }
    }

    /// Imposta uno slot 1-based.
    pub fn set(&mut self, slot_1: usize, attr: ColorAttr) {
        if slot_1 == 0 {
            return;
        }
        if slot_1 > self.slots.len() {
            self.slots.resize(slot_1, ColorAttr::default());
        }
        self.slots[slot_1 - 1] = attr;
    }

    /// Imposta una sequenza di attributi a partire da `start_slot_1` (`setpalette`).
    pub fn set_range(&mut self, start_slot_1: usize, attrs: &[u8]) {
        if start_slot_1 == 0 {
            return;
        }
        let end = start_slot_1 - 1 + attrs.len();
        if end > self.slots.len() {
            self.slots.resize(end, ColorAttr::default());
        }
        for (i, &b) in attrs.iter().enumerate() {
            self.slots[start_slot_1 - 1 + i] = ColorAttr(b);
        }
    }

    pub fn as_bytes(&self) -> Vec<u8> {
        self.slots.iter().map(|c| c.0).collect()
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// Compone il colore hotkey di un menu preservando lo sfondo del menu (in Aurora lo slot 20 è `red on black`
    /// e viene applicato solo il foreground sul background dell'item normale o evidenziato).
    pub fn menu_hotkey_on(&self, hotkey_slot: usize, item_attr: ColorAttr) -> ColorAttr {
        let hk = self.get(hotkey_slot);
        ColorAttr::from_fg_bg(hk.fg(), item_attr.bg())
    }

    /// Classic Aurora/32 `PALETTE/FLUORESC.AML` (Fluorescent dark theme, exact 74 VGA slots).
    pub fn fluorescent() -> Self {
        Self::from_raw_bytes(&[
            0x77, 0x07, 0x07, 0x0E, 0x0E, 0x70, 0x0A, 0x2F, 0x5F, 0x0A, 0xA8, 0x20, 0xA8, 0x28,
            0x87, 0xD0, 0x0E, 0x70, 0x7A, 0x04, 0xA0, 0x70, 0x28, 0x78, 0x50, 0x70, 0x78, 0x00,
            0x00, 0x00, 0x07, 0x7A, 0x0A, 0x2A, 0xD8, 0x58, 0x87, 0x20, 0x0E, 0x70, 0x7A, 0x04,
            0xA0, 0x70, 0x58, 0x78, 0x78, 0x20, 0x78, 0x00, 0xFF, 0xFF, 0xFF, 0xA0, 0xFF, 0x0E,
            0x00, 0x70, 0x7F, 0x04, 0x7F, 0x7A, 0x0E, 0x20, 0x2F, 0x07, 0x70, 0x20, 0x07, 0x0F,
            0x07, 0xA0, 0x0F, 0x70,
        ])
    }

    /// Classic Aurora/32 `PALETTE/GREENCH.AML` (Green Chrome dark theme, exact 74 VGA slots).
    pub fn green_chrome() -> Self {
        Self::from_raw_bytes(&[
            0x78, 0x07, 0x07, 0x0E, 0x0E, 0x87, 0x02, 0x5F, 0x2F, 0x0A, 0xA8, 0x20, 0x78, 0xA8,
            0x87, 0x87, 0x0A, 0x70, 0x7A, 0x0A, 0x20, 0x70, 0x78, 0x78, 0x87, 0x70, 0x78, 0x00,
            0x00, 0x00, 0x07, 0x8A, 0x0A, 0x2A, 0x78, 0xA8, 0x87, 0x20, 0x0A, 0x70, 0x7A, 0x0A,
            0x20, 0x70, 0x78, 0x78, 0x27, 0x70, 0x78, 0x00, 0x87, 0x70, 0x80, 0x7A, 0x87, 0x0A,
            0x00, 0x70, 0x7F, 0x0A, 0x7F, 0x7A, 0x0A, 0x20, 0x2F, 0x07, 0x82, 0x20, 0x07, 0x0F,
            0x07, 0x20, 0x0F, 0x70,
        ])
    }

    /// Classic Aurora/32 `PALETTE/REDBLUE.AML` (Red-Blue dark cyan theme, exact 74 VGA slots).
    pub fn red_blue() -> Self {
        Self::from_raw_bytes(&[
            0x33, 0x03, 0x03, 0x0E, 0x0E, 0x70, 0x0B, 0x2F, 0x5F, 0x0A, 0xA8, 0x20, 0x78, 0xE8,
            0x87, 0xCF, 0x0E, 0x70, 0x7A, 0x04, 0xA0, 0x70, 0x78, 0x78, 0xC7, 0x70, 0x78, 0x00,
            0x00, 0x00, 0x03, 0x1B, 0x0A, 0x1A, 0x78, 0xE8, 0x87, 0x1B, 0x0E, 0x70, 0x7A, 0x04,
            0xA0, 0x70, 0x78, 0x78, 0x17, 0x70, 0x78, 0x00, 0xFF, 0x70, 0xFF, 0x7A, 0xFF, 0xFF,
            0x00, 0x70, 0x7F, 0x04, 0x7F, 0x7A, 0x0E, 0x20, 0x2F, 0x1F, 0x3F, 0x20, 0x30, 0x3F,
            0x30, 0x1A, 0x3A, 0x70,
        ])
    }

    /// Classic Aurora/32 `PALETTE/WIMBLEDN.AML` (Wimbledon dark-blue/magenta theme, exact 74 VGA slots).
    pub fn wimbledon() -> Self {
        Self::from_raw_bytes(&[
            0x33, 0x03, 0x03, 0x0E, 0x0E, 0x3F, 0x0B, 0x2F, 0x5F, 0x0A, 0xA8, 0x20, 0x78, 0xA8,
            0x87, 0x1B, 0x0E, 0x70, 0x7A, 0x04, 0xA0, 0x70, 0x78, 0x78, 0x17, 0x70, 0x78, 0x00,
            0x00, 0x00, 0x07, 0x5F, 0x0A, 0x5A, 0x78, 0xA8, 0x87, 0x5F, 0x0E, 0x70, 0x7A, 0x04,
            0xA0, 0x70, 0x78, 0x78, 0x57, 0x70, 0x78, 0x00, 0xFF, 0x3F, 0xFF, 0x7A, 0xFF, 0xFF,
            0x00, 0x70, 0x7F, 0x04, 0x7F, 0x7A, 0x0E, 0x20, 0x2F, 0x1F, 0x3F, 0x20, 0x30, 0x3F,
            0x30, 0x1A, 0x3A, 0x70,
        ])
    }

    /// Classic high-contrast Monochrome theme (white/silver on black).
    pub fn monochrome() -> Self {
        Self::from_raw_bytes(&[
            0x07, 0x07, 0x0F, 0x0F, 0x0F, 0x70, 0x08, 0x70, 0x0F, 0x0F, 0x70, 0x07, 0x70, 0x70,
            0x70, 0x70, 0x0F, 0x70, 0x0F, 0x0F, 0x0F, 0x70, 0x07, 0x07, 0x07, 0x70, 0x07, 0x00,
            0x00, 0x00, 0x07, 0x70, 0x0F, 0x70, 0x70, 0x70, 0x70, 0x70, 0x0F, 0x70, 0x0F, 0x0F,
            0x0F, 0x70, 0x07, 0x07, 0x07, 0x70, 0x07, 0x00, 0xFF, 0x70, 0xFF, 0x70, 0xFF, 0xFF,
            0x00, 0x70, 0x7F, 0x0F, 0x7F, 0x70, 0x0F, 0x0F, 0x70, 0x0F, 0x70, 0x0F, 0x07, 0x0F,
            0x07, 0x70, 0x0F, 0x70,
        ])
    }

    /// Returns the catalog of built-in classic Aurora/32 palettes `(id, label, description)`.
    pub fn builtin_themes() -> &'static [(&'static str, &'static str, &'static str)] {
        &[
            ("blugreen", "Blue-Green (Default)", "Classic Aurora/32 COLOR.AML / BLUGREEN.AML"),
            ("fluoresc", "Fluorescent", "Classic Aurora/32 PALETTE/FLUORESC.AML (dark + magenta/green)"),
            ("greench", "Green Chrome", "Classic Aurora/32 PALETTE/GREENCH.AML (dark + chrome/green)"),
            ("redblue", "Red-Blue", "Classic Aurora/32 PALETTE/REDBLUE.AML (dark cyan + red/blue)"),
            ("wimbledn", "Wimbledon", "Classic Aurora/32 PALETTE/WIMBLEDN.AML (cyan/black + purple)"),
            ("mono", "Monochrome", "High-contrast black & white terminal palette"),
        ]
    }

    /// Loads one of the built-in palettes by short id (case-insensitive).
    pub fn by_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "blugreen" | "default" | "color" => Some(Self::default_blue_green()),
            "fluoresc" | "fluorescent" => Some(Self::fluorescent()),
            "greench" | "green" | "greenchrome" => Some(Self::green_chrome()),
            "redblue" | "red-blue" => Some(Self::red_blue()),
            "wimbledn" | "wimbledon" => Some(Self::wimbledon()),
            "mono" | "monochrome" => Some(Self::monochrome()),
            _ => None,
        }
    }
}
