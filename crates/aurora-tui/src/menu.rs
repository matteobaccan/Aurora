// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Motore Menu, MenuBar, ToolBar e Pulldown Menu 100% fedele a `MENU.AML` e `COLOR.AML`.
//!
//! Supporta:
//! - Parsing esatto delle etichette Aurora (`&` hotkey, `&&` letterale `&`, `"-"` / `"─"` / `"Ä"` separatori)
//! - Navigazione completa da tastiera (Up/Down con salto separatori e wrap, Left/Right tra menu bar,
//!   Home/End, attivazione diretta via hotkey, Enter, Esc)
//! - Rendering 100% coerente con i colori di `AuroraPalette` (slot 18/20/21 per edit, 40/42/43 per fmgr).

use crate::screen::VirtualScreen;
use aurora_core::{AuroraPalette, ColorAttr, palette_slot};

/// Etichetta menu parsata secondo le convenzioni di Aurora/32.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedMenuLabel {
    /// Testo visibile (senza i `&` di hotkey e con `&&` ridotto a `&`).
    pub display: String,
    /// Indice carattere (0-based in `display`) della lettera hotkey, se presente.
    pub hotkey_index: Option<usize>,
    /// Carattere hotkey normalizzato in minuscolo per matching tasti.
    pub hotkey_char: Option<char>,
    /// True se la voce è un separatore orizzontale (`"-"`, `"─"`, `"Ä"`).
    pub is_separator: bool,
}

/// Parsa un'etichetta di `MENU.AML`:
/// - `"-"` / `"─"` / `"Ä"` (CP437 0xC4) -> separatore
/// - `&x` -> hotkey `x`
/// - `&&` -> carattere letterale `&`
pub fn parse_menu_label(raw: &str) -> ParsedMenuLabel {
    let trimmed = raw.trim();
    if trimmed == "-" || trimmed == "─" || trimmed == "Ä" || trimmed == "\u{00C4}" {
        return ParsedMenuLabel {
            display: String::new(),
            hotkey_index: None,
            hotkey_char: None,
            is_separator: true,
        };
    }

    let mut display = String::with_capacity(raw.len());
    let mut hotkey_index = None;
    let mut hotkey_char = None;
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '&' {
            if i + 1 < chars.len() && chars[i + 1] == '&' {
                display.push('&');
                i += 2;
                continue;
            }
            if i + 1 < chars.len() {
                if hotkey_index.is_none() {
                    hotkey_index = Some(display.chars().count());
                    hotkey_char = Some(chars[i + 1].to_ascii_lowercase());
                }
                display.push(chars[i + 1]);
                i += 2;
                continue;
            }
        }
        display.push(chars[i]);
        i += 1;
    }

    ParsedMenuLabel {
        display,
        hotkey_index,
        hotkey_char,
        is_separator: false,
    }
}

/// Singola voce di un menu o menubar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiMenuItem {
    pub raw_label: String,
    pub parsed: ParsedMenuLabel,
    /// Nome del sottomenu da aprire, se l'azione è una stringa (es. `"editFile"` o `"editMark"`).
    pub submenu: Option<String>,
    /// Identificativo/descrizione dell'azione AML da eseguire (o indice nell'array `RuntimeMenuItem`).
    pub action_index: usize,
    pub disabled: bool,
}

impl UiMenuItem {
    pub fn new(raw_label: impl Into<String>, submenu: Option<String>, action_index: usize) -> Self {
        let raw = raw_label.into();
        let parsed = parse_menu_label(&raw);
        Self {
            raw_label: raw,
            parsed,
            submenu,
            action_index,
            disabled: false,
        }
    }
}

/// Definizione completa di un menu a tendina o popup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiMenu {
    pub name: String,
    pub items: Vec<UiMenuItem>,
}

impl UiMenu {
    pub fn new(name: impl Into<String>, items: Vec<UiMenuItem>) -> Self {
        Self {
            name: name.into(),
            items,
        }
    }

    pub fn max_item_width(&self) -> usize {
        self.items
            .iter()
            .filter(|i| !i.parsed.is_separator)
            .map(|i| i.parsed.display.chars().count())
            .max()
            .unwrap_or(8)
    }

    pub fn find_hotkey(&self, ch: char) -> Option<usize> {
        let target = ch.to_ascii_lowercase();
        self.items
            .iter()
            .position(|it| !it.parsed.is_separator && !it.disabled && it.parsed.hotkey_char == Some(target))
    }
}

/// Set di colori menu estratto direttamente da `AuroraPalette`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuColors {
    pub normal: ColorAttr,
    pub hotkey: ColorAttr,
    pub hilite: ColorAttr,
    pub hilite_hotkey: ColorAttr,
    pub border: ColorAttr,
}

impl MenuColors {
    pub fn for_edit(palette: &AuroraPalette, active: bool) -> Self {
        let normal = if active {
            palette.get(palette_slot::EDIT_MENU)
        } else {
            palette.get(palette_slot::EDIT_INACTIVE_MENU)
        };
        let hilite = palette.get(palette_slot::EDIT_MENU_HILITE);
        Self {
            normal,
            hotkey: palette.menu_hotkey_on(palette_slot::EDIT_MENU_HOTKEY, normal),
            hilite,
            hilite_hotkey: palette.menu_hotkey_on(palette_slot::EDIT_MENU_HOTKEY, hilite),
            border: normal,
        }
    }

    pub fn for_fmgr(palette: &AuroraPalette, active: bool) -> Self {
        let normal = if active {
            palette.get(palette_slot::FMGR_MENU)
        } else {
            palette.get(palette_slot::FMGR_INACTIVE_MENU)
        };
        let hilite = palette.get(palette_slot::FMGR_MENU_HILITE);
        Self {
            normal,
            hotkey: palette.menu_hotkey_on(palette_slot::FMGR_MENU_HOTKEY, normal),
            hilite,
            hilite_hotkey: palette.menu_hotkey_on(palette_slot::FMGR_MENU_HOTKEY, hilite),
            border: normal,
        }
    }
}

/// Stato interattivo di un menu a tendina / barra menu aperta.
#[derive(Debug, Clone)]
pub struct ActiveMenuState {
    pub bar_index: usize,
    pub pulldown_open: bool,
    pub item_index: usize,
    pub active_menu_name: Option<String>,
}

impl Default for ActiveMenuState {
    fn default() -> Self {
        Self {
            bar_index: 0,
            pulldown_open: false,
            item_index: 0,
            active_menu_name: None,
        }
    }
}

impl ActiveMenuState {
    /// Sposta la selezione verso il basso saltando i separatori (con wrap).
    pub fn move_down(&mut self, menu: &UiMenu) {
        let n = menu.items.len();
        if n == 0 {
            return;
        }
        for step in 1..=n {
            let idx = (self.item_index + step) % n;
            if !menu.items[idx].parsed.is_separator {
                self.item_index = idx;
                return;
            }
        }
    }

    /// Sposta la selezione verso l'alto saltando i separatori (con wrap).
    pub fn move_up(&mut self, menu: &UiMenu) {
        let n = menu.items.len();
        if n == 0 {
            return;
        }
        for step in 1..=n {
            let idx = (self.item_index + n - step) % n;
            if !menu.items[idx].parsed.is_separator {
                self.item_index = idx;
                return;
            }
        }
    }

    pub fn move_bar_right(&mut self, bar: &UiMenu) {
        if !bar.items.is_empty() {
            self.bar_index = (self.bar_index + 1) % bar.items.len();
            self.item_index = 0;
            self.active_menu_name = bar.items[self.bar_index].submenu.clone();
        }
    }

    pub fn move_bar_left(&mut self, bar: &UiMenu) {
        if !bar.items.is_empty() {
            self.bar_index = (self.bar_index + bar.items.len() - 1) % bar.items.len();
            self.item_index = 0;
            self.active_menu_name = bar.items[self.bar_index].submenu.clone();
        }
    }

    pub fn select_by_hotkey(&mut self, menu: &UiMenu, ch: char) -> Option<usize> {
        let idx = menu.find_hotkey(ch)?;
        self.item_index = idx;
        Some(idx)
    }
}

/// Disegna una barra menu orizzontale (`menubar "" 1`) su una riga dello schermo virtuale,
/// restituendo la coordinata X di inizio di ogni voce (per ancorare esattamente il pulldown!).
pub fn render_menubar(
    screen: &mut VirtualScreen,
    x1: i32,
    y: i32,
    width: i32,
    bar: &UiMenu,
    selected_idx: Option<usize>,
    colors: MenuColors,
) -> Vec<i32> {
    for dx in 0..width {
        screen.set_cell(x1 + dx, y, ' ', colors.normal);
    }
    let mut positions = Vec::with_capacity(bar.items.len());
    let mut cx = x1 + 1;
    for (idx, item) in bar.items.iter().enumerate() {
        positions.push(cx);
        let is_sel = selected_idx == Some(idx);
        let base_attr = if is_sel { colors.hilite } else { colors.normal };
        let hk_attr = if is_sel {
            colors.hilite_hotkey
        } else {
            colors.hotkey
        };
        if cx < x1 + width {
            screen.set_cell(cx, y, ' ', base_attr);
            cx += 1;
        }
        for (ci, ch) in item.parsed.display.chars().enumerate() {
            if cx >= x1 + width {
                break;
            }
            let attr = if item.parsed.hotkey_index == Some(ci) {
                hk_attr
            } else {
                base_attr
            };
            screen.set_cell(cx, y, ch, attr);
            cx += 1;
        }
        if cx < x1 + width {
            screen.set_cell(cx, y, ' ', base_attr);
            cx += 1;
        }
    }
    positions
}

/// Disegna un menu a tendina / popup con cornice singola, separatori `├───┤`, hotkey e ombra.
pub fn render_pulldown(
    screen: &mut VirtualScreen,
    x: i32,
    y: i32,
    menu: &UiMenu,
    selected_idx: usize,
    colors: MenuColors,
) {
    let inner_w = menu.max_item_width() as i32;
    let total_w = inner_w + 2;
    let total_h = menu.items.len() as i32 + 2;
    let x2 = x + total_w - 1;
    let y2 = y + total_h - 1;

    // Ombra
    for sy in (y + 1)..=(y2 + 1) {
        screen.apply_shadow(x2 + 1, sy);
        screen.apply_shadow(x2 + 2, sy);
    }
    for sx in (x + 2)..=(x2 + 2) {
        screen.apply_shadow(sx, y2 + 1);
    }

    // Bordo superiore e inferiore
    screen.set_cell(x, y, '┌', colors.border);
    screen.set_cell(x2, y, '┐', colors.border);
    screen.set_cell(x, y2, '└', colors.border);
    screen.set_cell(x2, y2, '┘', colors.border);
    for sx in (x + 1)..x2 {
        screen.set_cell(sx, y, '─', colors.border);
        screen.set_cell(sx, y2, '─', colors.border);
    }

    // Voci del menu
    for (idx, item) in menu.items.iter().enumerate() {
        let row_y = y + 1 + idx as i32;
        if item.parsed.is_separator {
            screen.set_cell(x, row_y, '├', colors.border);
            for sx in (x + 1)..x2 {
                screen.set_cell(sx, row_y, '─', colors.border);
            }
            screen.set_cell(x2, row_y, '┤', colors.border);
        } else {
            screen.set_cell(x, row_y, '│', colors.border);
            screen.set_cell(x2, row_y, '│', colors.border);
            let is_sel = idx == selected_idx;
            let base_attr = if is_sel { colors.hilite } else { colors.normal };
            let hk_attr = if is_sel {
                colors.hilite_hotkey
            } else {
                colors.hotkey
            };
            let chars: Vec<char> = item.parsed.display.chars().collect();
            for col in 0..(inner_w as usize) {
                let ch = chars.get(col).copied().unwrap_or(' ');
                let attr = if item.parsed.hotkey_index == Some(col) {
                    hk_attr
                } else {
                    base_attr
                };
                screen.set_cell(x + 1 + col as i32, row_y, ch, attr);
            }
        }
    }
}
