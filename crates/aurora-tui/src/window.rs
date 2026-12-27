// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Sistema Finestre MDI di Aurora/32: z-order, bordi, ombre, titoli, scrollbar,
//! buffer windows (con syntax highlighting, mark, fold, hex) e video windows.

use crate::default_menus::{default_edit_menubar, default_fmgr_menubar, default_menus};
use crate::menu::{ActiveMenuState, MenuColors, UiMenu, render_menubar, render_pulldown};
use crate::screen::{Cell, VirtualScreen};
use aurora_buffer::{Buffer, BufferManager, Mark};
use aurora_core::{
    AuroraPalette, BufId, ColorAttr, CursId, Position, WinId, WindowSettings, palette_slot,
};
use aurora_syntax::{LineLexState, SyntaxDef};
use std::collections::HashMap;

/// Tipo di finestra MDI per l'applicazione 100% fedele degli slot di `AuroraPalette` (`COLOR.AML`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WindowKind {
    #[default]
    Edit,
    FileManager,
    Prompt,
    Dialog,
}

/// Stile dei bordi di una finestra MDI (`setborder`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BorderStyle {
    pub tl: char,
    pub tr: char,
    pub bl: char,
    pub br: char,
    pub top: char,
    pub bot: char,
    pub left: char,
    pub right: char,
}

impl BorderStyle {
    pub const SINGLE: Self = Self {
        tl: '┌',
        tr: '┐',
        bl: '└',
        br: '┘',
        top: '─',
        bot: '─',
        left: '│',
        right: '│',
    };

    pub const DOUBLE: Self = Self {
        tl: '╔',
        tr: '╗',
        bl: '╚',
        br: '╝',
        top: '═',
        bot: '═',
        left: '║',
        right: '║',
    };
}

/// Regione della finestra restituita da hit-testing (`getregion`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowRegion {
    Outside,
    Client,
    TitleBar,
    BorderTop,
    BorderBottom,
    BorderLeft,
    BorderRight,
    CornerTopLeft,
    CornerTopRight,
    CornerBottomLeft,
    CornerBottomRight,
    ScrollVert,
    ScrollHorz,
    CloseButton,
    MaximizeButton,
}

/// Rettangolo virtuale inclusivo `(x1, y1)..=(x2, y2)` (0-based).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x1: i32,
    pub y1: i32,
    pub x2: i32,
    pub y2: i32,
}

impl Rect {
    pub fn width(&self) -> i32 {
        (self.x2 - self.x1 + 1).max(0)
    }

    pub fn height(&self) -> i32 {
        (self.y2 - self.y1 + 1).max(0)
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x1 && x <= self.x2 && y >= self.y1 && y <= self.y2
    }
}

/// Finestra MDI di Aurora (`createwindow`..`destroywindow`).
#[derive(Debug, Clone)]
pub struct Window {
    pub id: WinId,
    pub kind: WindowKind,
    pub parent: Option<WinId>,
    pub rect: Rect,
    pub saved_rect: Option<Rect>,
    pub visible: bool,
    pub maximized: bool,
    pub minimized: bool,
    pub saved_min_rect: Option<Rect>,
    pub has_border: bool,
    pub has_shadow: bool,
    pub has_vscroll: bool,
    pub has_hscroll: bool,
    pub has_menubar: bool,
    pub has_toolbar: bool,
    /// When `true` on a maximized window, the Title & Status Bar renders at the bottom (`y2`) instead of row `0`.
    pub south_status: bool,
    pub border: BorderStyle,
    pub title: String,
    pub status_msg: String,
    pub fmgr_status_right: String,
    pub eot_string: String,
    pub mode_flags: String,
    pub fmgr_drives: Vec<String>,
    pub settings: WindowSettings,
    /// When `Some(0)` or `Some(1)`, cursor is editing high/low hex nibble in Split Hex View (`a.asm:32790`).
    pub hex_nibble: Option<u8>,
    pub flag_paint_event: bool,
    pub flag_status_event: bool,
    pub resizable: bool,
    pub title_controls: String,
    /// Vertical cursor column highlight (`MACRO/VCURSOR.AML`)
    pub vcursor_highlight: bool,
    /// Highlight modified lines using `modified_attr` / `cursor_modified_attr` (`FEATURES.DOC`)
    pub highlight_modified: bool,
    /// Highlight the active cursor line (`CONFIG.AML` `CurHigh`)
    pub highlight_cursor_line: bool,
    /// Display ASCII 9 tab characters using the CP437 `'○'` glyph (`CONFIG.AML` `TabOpt` `'a'`)
    pub show_tab_glyph: bool,
    /// Optional live `HH:MM` clock shown in Edit Row 0 (`MACRO/WINCLOCK.AML`)
    pub win_clock: Option<String>,
    pub event_obj: String,
    pub cursor_id: Option<CursId>,
    pub buf_id: Option<BufId>,
    pub syntax_obj: Option<String>,
    pub view_top: usize,
    pub view_left: usize,
    // Palette risolta per tutti i componenti della finestra (`COLOR.AML`)
    pub border_attr: ColorAttr,
    pub corner_attr: ColorAttr,
    pub title_attr: ColorAttr,
    pub control_attr: ColorAttr,
    pub text_attr: ColorAttr,
    pub modified_attr: ColorAttr,
    pub cursor_line_attr: ColorAttr,
    pub cursor_modified_attr: ColorAttr,
    pub mark_attr: ColorAttr,
    pub eot_attr: ColorAttr,
    pub closed_fold_attr: ColorAttr,
    pub open_fold_top_attr: ColorAttr,
    pub open_fold_bot_attr: ColorAttr,
    pub scroll_attr: ColorAttr,
    pub inactive_border_attr: ColorAttr,
    pub inactive_corner_attr: ColorAttr,
    pub inactive_title_attr: ColorAttr,
    pub inactive_scroll_attr: ColorAttr,
    /// Griglia libera per finestre video (non-buffer, es. dialoghi e menu).
    pub video_cells: Vec<Cell>,
    pub video_cursor: (u16, u16),
}

impl Window {
    pub fn new(id: WinId, rect: Rect) -> Self {
        Self::with_palette(id, rect, WindowKind::Edit, &AuroraPalette::default())
    }

    pub fn with_palette(id: WinId, rect: Rect, kind: WindowKind, pal: &AuroraPalette) -> Self {
        let mut w = Self {
            id,
            kind,
            parent: None,
            rect,
            saved_rect: None,
            visible: true,
            maximized: false,
            minimized: false,
            saved_min_rect: None,
            has_border: true,
            has_shadow: true,
            has_vscroll: true,
            has_hscroll: false,
            has_menubar: false,
            has_toolbar: false,
            south_status: false,
            border: BorderStyle::SINGLE,
            title: String::new(),
            status_msg: String::new(),
            fmgr_status_right: String::new(),
            eot_string: String::from("------ End of Text ------"),
            mode_flags: String::from("A U"),
            fmgr_drives: Vec::new(),
            settings: WindowSettings::default(),
            hex_nibble: None,
            flag_paint_event: false,
            flag_status_event: false,
            resizable: true,
            title_controls: String::new(),
            vcursor_highlight: false,
            highlight_modified: true,
            highlight_cursor_line: true,
            show_tab_glyph: false,
            win_clock: None,
            event_obj: String::from(match kind {
                WindowKind::Edit => "edit",
                WindowKind::FileManager => "fmgr",
                WindowKind::Prompt => "prompt",
                WindowKind::Dialog => "dialog",
            }),
            cursor_id: None,
            buf_id: None,
            syntax_obj: None,
            view_top: 1,
            view_left: 1,
            border_attr: ColorAttr::default(),
            corner_attr: ColorAttr::default(),
            title_attr: ColorAttr::default(),
            control_attr: ColorAttr::default(),
            text_attr: ColorAttr::default(),
            modified_attr: ColorAttr::default(),
            cursor_line_attr: ColorAttr::default(),
            cursor_modified_attr: ColorAttr::default(),
            mark_attr: ColorAttr::default(),
            eot_attr: ColorAttr::default(),
            closed_fold_attr: ColorAttr::default(),
            open_fold_top_attr: ColorAttr::default(),
            open_fold_bot_attr: ColorAttr::default(),
            scroll_attr: ColorAttr::default(),
            inactive_border_attr: ColorAttr::default(),
            inactive_corner_attr: ColorAttr::default(),
            inactive_title_attr: ColorAttr::default(),
            inactive_scroll_attr: ColorAttr::default(),
            video_cells: Vec::new(),
            video_cursor: (0, 0),
        };
        w.apply_palette(pal);
        w.resize_video_surface();
        w
    }

    /// Applica esattamente tutti gli slot della `AuroraPalette` (`COLOR.AML`) in base al `WindowKind`.
    pub fn apply_palette(&mut self, pal: &AuroraPalette) {
        match self.kind {
            WindowKind::Edit => {
                self.text_attr = pal.get(palette_slot::EDIT_TEXT);
                self.modified_attr = pal.get(palette_slot::EDIT_MODIFIED);
                self.cursor_line_attr = pal.get(palette_slot::EDIT_CURSOR_LINE);
                self.cursor_modified_attr = pal.get(palette_slot::EDIT_CURSOR_MODIFIED);
                self.mark_attr = pal.get(palette_slot::EDIT_MARK);
                self.eot_attr = pal.get(palette_slot::EDIT_EOT);
                self.closed_fold_attr = pal.get(palette_slot::EDIT_CLOSED_FOLD);
                self.open_fold_top_attr = pal.get(palette_slot::EDIT_OPEN_FOLD_TOP);
                self.open_fold_bot_attr = pal.get(palette_slot::EDIT_OPEN_FOLD_BOT);
                self.border_attr = pal.get(palette_slot::EDIT_BORDER);
                self.corner_attr = pal.get(palette_slot::EDIT_CORNER);
                self.title_attr = pal.get(palette_slot::EDIT_TITLE);
                self.control_attr = pal.get(palette_slot::EDIT_CONTROLS);
                self.scroll_attr = pal.get(palette_slot::EDIT_SCROLL);
                self.inactive_border_attr = pal.get(palette_slot::EDIT_INACTIVE_BORDER);
                self.inactive_corner_attr = pal.get(palette_slot::EDIT_INACTIVE_CORNER);
                self.inactive_title_attr = pal.get(palette_slot::EDIT_INACTIVE_TITLE);
                self.inactive_scroll_attr = pal.get(palette_slot::EDIT_INACTIVE_SCROLL);
            }
            WindowKind::FileManager => {
                self.text_attr = pal.get(palette_slot::FMGR_TEXT);
                self.modified_attr = pal.get(palette_slot::FMGR_TEXT);
                self.cursor_line_attr = pal.get(palette_slot::FMGR_CURSOR_LINE);
                self.cursor_modified_attr = pal.get(palette_slot::FMGR_FILE_MARK_CURSOR);
                self.mark_attr = pal.get(palette_slot::FMGR_FILE_MARK);
                self.eot_attr = pal.get(palette_slot::FMGR_TEXT);
                self.closed_fold_attr = pal.get(palette_slot::FMGR_TEXT);
                self.open_fold_top_attr = pal.get(palette_slot::FMGR_TEXT);
                self.open_fold_bot_attr = pal.get(palette_slot::FMGR_TEXT);
                self.border_attr = pal.get(palette_slot::FMGR_BORDER);
                self.corner_attr = pal.get(palette_slot::FMGR_CORNER);
                self.title_attr = pal.get(palette_slot::FMGR_TITLE);
                self.control_attr = pal.get(palette_slot::FMGR_CONTROLS);
                self.scroll_attr = pal.get(palette_slot::FMGR_SCROLL);
                self.inactive_border_attr = pal.get(palette_slot::FMGR_INACTIVE_BORDER);
                self.inactive_corner_attr = pal.get(palette_slot::FMGR_INACTIVE_CORNER);
                self.inactive_title_attr = pal.get(palette_slot::FMGR_INACTIVE_TITLE);
                self.inactive_scroll_attr = pal.get(palette_slot::FMGR_INACTIVE_SCROLL);
            }
            WindowKind::Prompt => {
                self.text_attr = pal.get(palette_slot::PROMPT_TEXT);
                self.modified_attr = self.text_attr;
                self.cursor_line_attr = self.text_attr;
                self.cursor_modified_attr = self.text_attr;
                self.mark_attr = pal.get(palette_slot::PROMPT_HILITE);
                self.eot_attr = self.text_attr;
                self.border_attr = pal.get(palette_slot::PROMPT_BORDER);
                self.corner_attr = self.border_attr;
                self.title_attr = pal.get(palette_slot::PROMPT_TITLE);
                self.control_attr = pal.get(palette_slot::PROMPT_CONTROLS);
                self.scroll_attr = self.border_attr;
                self.inactive_border_attr = self.border_attr;
                self.inactive_corner_attr = self.corner_attr;
                self.inactive_title_attr = self.title_attr;
                self.inactive_scroll_attr = self.scroll_attr;
            }
            WindowKind::Dialog => {
                self.text_attr = pal.get(palette_slot::DIALOG_BG);
                self.modified_attr = self.text_attr;
                self.cursor_line_attr = pal.get(palette_slot::DIALOG_ACTIVE_FIELD);
                self.cursor_modified_attr = self.cursor_line_attr;
                self.mark_attr = pal.get(palette_slot::FIELD_HILITE);
                self.eot_attr = self.text_attr;
                self.border_attr = pal.get(palette_slot::DIALOG_BORDER);
                self.corner_attr = self.border_attr;
                self.title_attr = pal.get(palette_slot::DIALOG_BG);
                self.control_attr = pal.get(palette_slot::DIALOG_CONTROL);
                self.scroll_attr = pal.get(palette_slot::LISTBOX_SCROLL);
                self.inactive_border_attr = self.border_attr;
                self.inactive_corner_attr = self.corner_attr;
                self.inactive_title_attr = self.title_attr;
                self.inactive_scroll_attr = self.scroll_attr;
            }
        }
    }

    pub fn client_rect(&self) -> Rect {
        if self.minimized {
            return Rect { x1: 0, y1: 0, x2: -1, y2: -1 };
        }
        let menu_offset = if self.has_menubar { 1 } else { 0 };
        let tool_offset = if self.has_toolbar { 1 } else { 0 };
        let ruler_offset = if self.kind == WindowKind::Edit && self.settings.show_ruler { 1 } else { 0 };
        let drive_offset = if self.kind == WindowKind::FileManager && !self.fmgr_drives.is_empty() {
            1
        } else {
            0
        };
        if self.maximized {
            if self.south_status {
                Rect {
                    x1: self.rect.x1,
                    y1: self.rect.y1 + menu_offset + tool_offset + ruler_offset + drive_offset,
                    x2: self.rect.x2,
                    y2: self.rect.y2 - 1,
                }
            } else {
                Rect {
                    x1: self.rect.x1,
                    y1: self.rect.y1 + 1 + menu_offset + tool_offset + ruler_offset + drive_offset,
                    x2: self.rect.x2,
                    y2: self.rect.y2,
                }
            }
        } else if self.has_border {
            Rect {
                x1: self.rect.x1 + 1,
                y1: self.rect.y1 + 1 + menu_offset + tool_offset + ruler_offset + drive_offset,
                x2: self.rect.x2 - 1,
                y2: self.rect.y2 - 1,
            }
        } else {
            Rect {
                x1: self.rect.x1,
                y1: self.rect.y1 + menu_offset + tool_offset + ruler_offset + drive_offset,
                x2: self.rect.x2,
                y2: self.rect.y2,
            }
        }
    }

    /// Applies classic Aurora/32 `EditStyle` / `FmgrStyle` window chrome flags
    /// (`m`=menubar, `t`=toolbar, `r`=ruler, `0`=borderless, `1`=single border,
    /// `2`=double border, `v`=vertical scrollbar, `h`=horizontal scrollbar).
    pub fn apply_style_flags(&mut self, style: &str, has_bar_available: bool) {
        let s = style.to_ascii_lowercase();
        self.has_menubar = has_bar_available && s.contains('m');
        self.has_toolbar = s.contains('t');
        self.south_status = s.contains('s') && !s.contains('n');
        if self.kind == WindowKind::Edit && s.contains('r') {
            self.settings.show_ruler = true;
        }
        if s.contains('0') {
            self.has_border = false;
        } else if s.contains('2') {
            self.has_border = true;
            self.border = BorderStyle::DOUBLE;
        } else if s.contains('1') {
            self.has_border = true;
            self.border = BorderStyle::SINGLE;
        }
        if s.contains('v') {
            self.has_vscroll = true;
        }
        if s.contains('h') {
            self.has_hscroll = true;
        }
    }

    /// Row coordinate of the optional interactive toolbar (`Window -> Tool Bar` / `Ctrl+F8`).
    pub fn toolbar_y(&self) -> Option<i32> {
        if !self.has_toolbar {
            return None;
        }
        let base = if (self.maximized && !self.south_status) || (!self.maximized && self.has_border) {
            self.rect.y1 + 1
        } else {
            self.rect.y1
        };
        Some(base + if self.has_menubar { 1 } else { 0 })
    }

    pub fn resize_video_surface(&mut self) {
        let cr = self.client_rect();
        let len = (cr.width() as usize) * (cr.height() as usize);
        self.video_cells = vec![
            Cell {
                ch: ' ',
                attr: self.text_attr,
            };
            len
        ];
    }

    pub fn video_write_str(&mut self, s: &str, attr: Option<ColorAttr>) {
        let cr = self.client_rect();
        let w = cr.width() as usize;
        let h = cr.height() as usize;
        if w == 0 || h == 0 {
            return;
        }
        let a = attr.unwrap_or(self.text_attr);
        let (mut cx, mut cy) = (self.video_cursor.0 as usize, self.video_cursor.1 as usize);
        for ch in s.chars() {
            if ch == '\n' {
                cx = 0;
                cy += 1;
                continue;
            }
            if cy < h && cx < w {
                self.video_cells[cy * w + cx] = Cell { ch, attr: a };
            }
            cx += 1;
        }
        self.video_cursor = (cx as u16, cy as u16);
    }

    /// Hit-testing `getregion` per coordinate virtuali `(x, y)`.
    pub fn hit_test(&self, x: i32, y: i32) -> WindowRegion {
        if !self.visible || !self.rect.contains(x, y) {
            return WindowRegion::Outside;
        }
        if self.maximized {
            let status_y = if self.south_status {
                self.rect.y2
            } else {
                self.rect.y1
            };
            if y == status_y {
                if x == self.rect.x1 + 1 {
                    return WindowRegion::CloseButton;
                }
                if x >= self.rect.x2 - 1 {
                    return WindowRegion::MaximizeButton;
                }
                return WindowRegion::TitleBar;
            }
            return WindowRegion::Client;
        }
        if self.minimized {
            return WindowRegion::TitleBar;
        }
        if !self.has_border {
            return WindowRegion::Client;
        }
        let r = self.rect;
        if y == r.y1 {
            if x == r.x1 {
                WindowRegion::CornerTopLeft
            } else if x == r.x2 {
                WindowRegion::CornerTopRight
            } else if x == r.x1 + 2 {
                WindowRegion::CloseButton
            } else {
                WindowRegion::TitleBar
            }
        } else if y == r.y2 {
            if x == r.x1 {
                WindowRegion::CornerBottomLeft
            } else if x == r.x2 {
                WindowRegion::CornerBottomRight
            } else if self.has_hscroll {
                WindowRegion::ScrollHorz
            } else {
                WindowRegion::BorderBottom
            }
        } else if x == r.x1 {
            WindowRegion::BorderLeft
        } else if x == r.x2 {
            if self.has_vscroll {
                WindowRegion::ScrollVert
            } else {
                WindowRegion::BorderRight
            }
        } else {
            WindowRegion::Client
        }
    }
}

/// Gestore MDI delle finestre e compositore su `VirtualScreen`.
#[derive(Debug, Default)]
pub struct WindowManager {
    windows: HashMap<WinId, Window>,
    /// Z-order dal fondo (indice 0) alla cima (ultimo elemento = finestra attiva).
    z_order: Vec<WinId>,
    next_id: u32,
    pub bg_char: char,
    pub palette: AuroraPalette,
    pub edit_menubar: Option<UiMenu>,
    pub fmgr_menubar: Option<UiMenu>,
    pub menus: HashMap<String, UiMenu>,
    pub active_menu: Option<ActiveMenuState>,
}

impl WindowManager {
    pub fn new() -> Self {
        Self {
            windows: HashMap::new(),
            z_order: Vec::new(),
            next_id: 1,
            bg_char: '░',
            palette: AuroraPalette::default(),
            edit_menubar: Some(default_edit_menubar()),
            fmgr_menubar: Some(default_fmgr_menubar()),
            menus: default_menus(),
            active_menu: None,
        }
    }

    pub fn set_palette(&mut self, palette: AuroraPalette) {
        self.palette = palette;
        for w in self.windows.values_mut() {
            w.apply_palette(&self.palette);
        }
    }

    pub fn create_window(&mut self, rect: Rect) -> WinId {
        self.create_window_of_kind(rect, WindowKind::Edit)
    }

    pub fn create_window_of_kind(&mut self, rect: Rect, kind: WindowKind) -> WinId {
        let id = WinId::new(self.next_id);
        self.next_id += 1;
        self.windows
            .insert(id, Window::with_palette(id, rect, kind, &self.palette));
        self.z_order.push(id);
        id
    }

    pub fn destroy_window(&mut self, id: WinId) -> bool {
        if self.windows.remove(&id).is_none() {
            return false;
        }
        self.z_order.retain(|&w| w != id);
        true
    }

    pub fn get(&self, id: WinId) -> Option<&Window> {
        self.windows.get(&id)
    }

    pub fn get_mut(&mut self, id: WinId) -> Option<&mut Window> {
        self.windows.get_mut(&id)
    }

    pub fn top_window(&self) -> Option<WinId> {
        self.z_order.last().copied()
    }

    pub fn bottom_window(&self) -> Option<WinId> {
        self.z_order.first().copied()
    }

    pub fn z_order_ids(&self) -> &[WinId] {
        &self.z_order
    }

    pub fn window_count(&self) -> usize {
        self.z_order.len()
    }

    /// Porta la finestra più in fondo in cima (`nextwindow` / `Ctrl+A`).
    pub fn next_window(&mut self) -> Option<WinId> {
        if self.z_order.len() <= 1 {
            return self.top_window();
        }
        let first = self.z_order.remove(0);
        self.z_order.push(first);
        Some(first)
    }

    /// Porta la finestra in cima sul fondo, attivando la precedente (`prevwindow`).
    pub fn prev_window(&mut self) -> Option<WinId> {
        if self.z_order.len() <= 1 {
            return self.top_window();
        }
        let top = self.z_order.pop()?;
        self.z_order.insert(0, top);
        self.top_window()
    }

    /// Dispone le finestre visibili a cascata (`cascade`).
    pub fn cascade(&mut self, area: Rect) {
        let vis: Vec<WinId> = self
            .z_order
            .iter()
            .copied()
            .filter(|id| self.windows.get(id).is_some_and(|w| w.visible))
            .collect();
        for (i, id) in vis.into_iter().enumerate() {
            let off = (i as i32) * 2;
            let x1 = (area.x1 + off).min((area.x2 - 15).max(area.x1));
            let y1 = (area.y1 + off / 2).min((area.y2 - 6).max(area.y1));
            if let Some(win) = self.windows.get_mut(&id) {
                win.maximized = false;
                win.has_border = true;
                win.has_vscroll = true;
                win.has_hscroll = true;
                win.rect = Rect {
                    x1,
                    y1,
                    x2: area.x2,
                    y2: area.y2,
                };
                win.has_shadow = true;
                win.resize_video_surface();
            }
        }
    }

    /// Minimizes or restores a window (`minimize` / `restore`).
    pub fn toggle_minimize(&mut self, id: WinId, area: Rect) {
        let min_count = self
            .windows
            .values()
            .filter(|w| w.minimized && w.id != id)
            .count() as i32;
        if let Some(win) = self.windows.get_mut(&id) {
            if win.minimized {
                win.minimized = false;
                if let Some(saved) = win.saved_min_rect.take() {
                    win.rect = saved;
                } else {
                    win.rect = area;
                }
            } else {
                win.saved_min_rect = Some(win.rect);
                win.minimized = true;
                win.maximized = false;
                let mw = 22.min(area.width());
                let mx1 = (area.x1 + min_count * (mw + 1)).min((area.x2 - mw + 1).max(area.x1));
                win.rect = Rect {
                    x1: mx1,
                    y1: area.y2,
                    x2: (mx1 + mw - 1).min(area.x2),
                    y2: area.y2,
                };
            }
            win.resize_video_surface();
        }
    }

    /// Returns direct children of `parent` (`getchild`).
    pub fn children_of(&self, parent: WinId) -> Vec<WinId> {
        self.z_order
            .iter()
            .copied()
            .filter(|id| self.windows.get(id).is_some_and(|w| w.parent == Some(parent)))
            .collect()
    }

    /// Moves `id` immediately after `after_id` in z-order (`setnextwin`).
    pub fn set_next_win(&mut self, after_id: WinId, id: WinId) -> bool {
        if !self.windows.contains_key(&id) || !self.windows.contains_key(&after_id) || id == after_id {
            return false;
        }
        self.z_order.retain(|&w| w != id);
        if let Some(pos) = self.z_order.iter().position(|&w| w == after_id) {
            self.z_order.insert(pos + 1, id);
            true
        } else {
            self.z_order.push(id);
            false
        }
    }

    /// Moves `id` immediately before `before_id` in z-order (`setprevwin`).
    pub fn set_prev_win(&mut self, before_id: WinId, id: WinId) -> bool {
        if !self.windows.contains_key(&id) || !self.windows.contains_key(&before_id) || id == before_id {
            return false;
        }
        self.z_order.retain(|&w| w != id);
        if let Some(pos) = self.z_order.iter().position(|&w| w == before_id) {
            self.z_order.insert(pos, id);
            true
        } else {
            self.z_order.insert(0, id);
            false
        }
    }

    /// Official Aurora/32 `getregion` integer code (`FUNCTION.DOX` L4190).
    pub fn aurora_region_code(&self, id: WinId, x: i32, y: i32) -> i32 {
        let Some(win) = self.windows.get(&id) else {
            return 0;
        };
        match win.hit_test(x, y) {
            WindowRegion::Outside => 0,
            WindowRegion::Client => 1,
            WindowRegion::BorderTop => 2,
            WindowRegion::BorderBottom => 3,
            WindowRegion::BorderLeft => 4,
            WindowRegion::BorderRight => 5,
            WindowRegion::CornerTopLeft => 6,
            WindowRegion::CornerTopRight => 7,
            WindowRegion::CornerBottomLeft => 8,
            WindowRegion::CornerBottomRight => 9,
            WindowRegion::TitleBar => 11,
            WindowRegion::ScrollVert => 21,
            WindowRegion::ScrollHorz => 31,
            WindowRegion::CloseButton => 51,
            WindowRegion::MaximizeButton => 52,
        }
    }

    /// Massimizza o ripristina una finestra (`maximize` / `restore`).
    pub fn toggle_maximize(&mut self, id: WinId, area: Rect) {
        if let Some(win) = self.windows.get_mut(&id) {
            if win.maximized {
                let fallback = Rect {
                    x1: area.x1 + 2,
                    y1: area.y1 + 1,
                    x2: (area.x2 - 2).max(area.x1 + 20),
                    y2: (area.y2 - 1).max(area.y1 + 8),
                };
                win.maximized = false;
                win.has_border = true;
                win.has_shadow = true;
                win.has_vscroll = true;
                win.has_hscroll = true;
                win.rect = win.saved_rect.take().unwrap_or(fallback);
            } else {
                win.saved_rect = Some(win.rect);
                win.maximized = true;
                win.has_border = false;
                win.has_shadow = false;
                win.rect = area;
            }
            win.resize_video_surface();
        }
    }

    /// Interactive toolbar buttons `(label, action_id)` modeled after `MENU.AML` `menubar "" 2`.
    pub fn toolbar_buttons() -> &'static [(&'static str, &'static str)] {
        &[
            ("New", "new"),
            ("Open", "open"),
            ("Save", "save"),
            ("Find", "find"),
            ("Repl", "replace"),
            ("Undo", "undo"),
            ("Redo", "redo"),
            ("Copy", "copy"),
            ("Paste", "paste"),
            ("Split", "split_v"),
            ("Diff", "diff"),
            ("Palette", "palette"),
            ("Help", "help"),
        ]
    }

    /// Returns the toolbar action id clicked at screen coordinate `x`, if any.
    pub fn toolbar_action_at(&self, win: &Window, x: i32) -> Option<&'static str> {
        if !win.has_toolbar {
            return None;
        }
        let mut cx = if win.maximized || !win.has_border {
            win.rect.x1
        } else {
            win.rect.x1 + 1
        };
        for &(label, action) in Self::toolbar_buttons() {
            let bw = label.len() as i32 + 2; // `[Label]`
            if x >= cx && x < cx + bw {
                return Some(action);
            }
            cx += bw + 1;
        }
        None
    }

    /// Restituisce l'indice della voce di menubar cliccata alla coordinata `x`.
    pub fn menubar_item_at(&self, win: &Window, x: i32) -> Option<usize> {
        let bar = match win.kind {
            WindowKind::FileManager => self.fmgr_menubar.as_ref()?,
            _ => self.edit_menubar.as_ref()?,
        };
        let mut cur_x = if win.maximized || !win.has_border {
            win.rect.x1
        } else {
            win.rect.x1 + 1
        };
        for (i, item) in bar.items.iter().enumerate() {
            let w = item.parsed.display.chars().count() as i32 + 2;
            if x >= cur_x && x < cur_x + w {
                return Some(i);
            }
            cur_x += w;
        }
        None
    }

    /// Restituisce il drive cliccato sulla barra `<♦>  <C>  <D> ...` (`browse.png`).
    /// Restituisce `Some("")` per `<♦>` (refresh) o `Some("C")` per un drive.
    pub fn drive_at(&self, win: &Window, x: i32) -> Option<String> {
        if win.kind != WindowKind::FileManager || win.fmgr_drives.is_empty() {
            return None;
        }
        let dx1 = if win.maximized || !win.has_border {
            win.rect.x1
        } else {
            win.rect.x1 + 1
        };
        let mut cx = dx1;
        if x >= cx && x < cx + 3 {
            return Some(String::new());
        }
        cx += 5;
        for drv in &win.fmgr_drives {
            let item_w = drv.chars().count() as i32 + 2;
            if x >= cx && x < cx + item_w {
                return Some(drv.clone());
            }
            cx += item_w + 2;
        }
        None
    }

    pub fn bring_to_front(&mut self, id: WinId) -> bool {
        if !self.windows.contains_key(&id) {
            return false;
        }
        self.z_order.retain(|&w| w != id);
        self.z_order.push(id);
        true
    }

    pub fn window_at(&self, x: i32, y: i32) -> Option<(WinId, WindowRegion)> {
        for &id in self.z_order.iter().rev() {
            if let Some(w) = self.windows.get(&id) {
                let reg = w.hit_test(x, y);
                if reg != WindowRegion::Outside {
                    return Some((id, reg));
                }
            }
        }
        None
    }

    /// Dispongo le finestre visibili a mosaico orizzontale o verticale (`tilewindow`).
    pub fn tile(&mut self, area: Rect, horizontal: bool) {
        let vis: Vec<WinId> = self
            .z_order
            .iter()
            .copied()
            .filter(|id| self.windows.get(id).is_some_and(|w| w.visible))
            .collect();
        let n = vis.len() as i32;
        if n == 0 {
            return;
        }
        for (i, id) in vis.into_iter().enumerate() {
            let idx = i as i32;
            let rect = if horizontal {
                let h = area.height() / n;
                let y1 = area.y1 + idx * h;
                let y2 = if idx == n - 1 { area.y2 } else { y1 + h - 1 };
                Rect {
                    x1: area.x1,
                    y1,
                    x2: area.x2,
                    y2,
                }
            } else {
                let w = area.width() / n;
                let x1 = area.x1 + idx * w;
                let x2 = if idx == n - 1 { area.x2 } else { x1 + w - 1 };
                Rect {
                    x1,
                    y1: area.y1,
                    x2,
                    y2: area.y2,
                }
            };
            if let Some(win) = self.windows.get_mut(&id) {
                win.maximized = false;
                win.has_border = true;
                win.has_shadow = false;
                win.has_vscroll = true;
                win.has_hscroll = true;
                win.rect = rect;
                win.resize_video_surface();
            }
        }
    }

    /// Compone tutte le finestre visibili in z-order sul `VirtualScreen` usando 100% i colori di `AuroraPalette`!
    pub fn render<'a>(
        &self,
        screen: &mut VirtualScreen,
        buffers: &BufferManager,
        syntax_lookup: &dyn Fn(&str) -> Option<&'a SyntaxDef>,
    ) {
        if !screen.display_enabled {
            return;
        }
        screen.clear(self.bg_char, self.palette.get(palette_slot::SCREEN_BG));
        screen.cursor_pos = None;

        let top_id = self.top_window();
        let mut active_pulldown: Option<(i32, i32, &UiMenu, usize, MenuColors)> = None;

        for &id in &self.z_order {
            let Some(win) = self.windows.get(&id) else {
                continue;
            };
            if !win.visible {
                continue;
            }
            let is_active = Some(id) == top_id;
            render_window(screen, win, is_active, buffers, syntax_lookup);

            let show_bar = win.has_menubar || (is_active && self.active_menu.is_some());
            if show_bar {
                let bar = match win.kind {
                    WindowKind::FileManager => self.fmgr_menubar.as_ref(),
                    _ => self.edit_menubar.as_ref(),
                };
                if let Some(bar) = bar {
                    let bar_y = if (win.maximized && !win.south_status) || (!win.maximized && win.has_border) {
                        win.rect.y1 + 1
                    } else {
                        win.rect.y1
                    };
                    let bar_x = if win.maximized || !win.has_border {
                        win.rect.x1
                    } else {
                        win.rect.x1 + 1
                    };
                    let bar_w = if win.maximized || !win.has_border {
                        win.rect.width()
                    } else {
                        win.rect.width() - 2
                    };
                    let mcolors = match win.kind {
                        WindowKind::FileManager => MenuColors::for_fmgr(&self.palette, is_active),
                        _ => MenuColors::for_edit(&self.palette, is_active),
                    };
                    let sel_bar = if is_active {
                        self.active_menu.as_ref().map(|m| m.bar_index)
                    } else {
                        None
                    };
                    let positions = render_menubar(screen, bar_x, bar_y, bar_w, bar, sel_bar, mcolors);
                    if is_active
                        && let Some(am) = &self.active_menu
                            && am.pulldown_open {
                                let mname = am
                                    .active_menu_name
                                    .as_deref()
                                    .or_else(|| bar.items.get(am.bar_index).and_then(|i| i.submenu.as_deref()));
                                if let Some(menu) = mname.and_then(|n| self.menus.get(n)) {
                                    let px = positions.get(am.bar_index).copied().unwrap_or(bar_x);
                                    active_pulldown = Some((px, bar_y + 1, menu, am.item_index, mcolors));
                                }
                            }
                }
            }

            // Optional interactive Toolbar (`Window -> Tool Bar` / `Ctrl+F8`, `MENU.AML` menubar 2)
            if let Some(ty) = win.toolbar_y() {
                let tx1 = if win.maximized || !win.has_border {
                    win.rect.x1
                } else {
                    win.rect.x1 + 1
                };
                let tw = if win.maximized || !win.has_border {
                    win.rect.width()
                } else {
                    win.rect.width() - 2
                };
                let tb_attr = ColorAttr::from_fg_bg(0, 7); // black on silver
                let btn_attr = ColorAttr::from_fg_bg(15, 1); // white on deep blue
                for ox in 0..tw {
                    screen.set_cell(tx1 + ox, ty, ' ', tb_attr);
                }
                let mut cx = tx1;
                for &(label, _) in Self::toolbar_buttons() {
                    let text = format!("[{label}]");
                    let bw = text.len() as i32;
                    if cx + bw > tx1 + tw {
                        break;
                    }
                    screen.write_str(cx, ty, &text, btn_attr);
                    cx += bw + 1;
                }
            }

            // Classic Aurora File Manager Drive Bar (`<♦>  <C>  <E>  <M>  <T>  <U>`, browse.png!)
            if win.kind == WindowKind::FileManager && !win.fmgr_drives.is_empty() {
                let dy = (if win.maximized && win.south_status {
                    win.rect.y1
                } else {
                    win.rect.y1 + 1
                }) + if win.has_menubar { 1 } else { 0 }
                    + if win.has_toolbar { 1 } else { 0 };
                let dx1 = if win.maximized || !win.has_border {
                    win.rect.x1
                } else {
                    win.rect.x1 + 1
                };
                let dw = if win.maximized || !win.has_border {
                    win.rect.width()
                } else {
                    win.rect.width() - 2
                };
                let bar_attr = self.palette.get(palette_slot::FMGR_MENU); // black on gray
                let hk_attr = ColorAttr::from_fg_bg(
                    self.palette.get(palette_slot::FMGR_MENU_HOTKEY).fg(),
                    bar_attr.bg(),
                ); // red on gray
                let diamond_attr = ColorAttr::from_fg_bg(14, bar_attr.bg()); // yellow on gray
                for ox in 0..dw {
                    screen.set_cell(dx1 + ox, dy, ' ', bar_attr);
                }
                let mut cx = dx1;
                // `<♦>` button flush left (exact match with browse.png!)
                if cx + 3 <= dx1 + dw {
                    screen.set_cell(cx, dy, '<', bar_attr);
                    screen.set_cell(cx + 1, dy, '♦', diamond_attr);
                    screen.set_cell(cx + 2, dy, '>', bar_attr);
                    cx += 5;
                }
                for drv in &win.fmgr_drives {
                    let item_w = drv.chars().count() as i32 + 2;
                    if cx + item_w > dx1 + dw {
                        break;
                    }
                    screen.set_cell(cx, dy, '<', bar_attr);
                    for (ci, ch) in drv.chars().enumerate() {
                        screen.set_cell(cx + 1 + ci as i32, dy, ch, hk_attr);
                    }
                    screen.set_cell(cx + item_w - 1, dy, '>', bar_attr);
                    cx += item_w + 2;
                }
            }
        }

        // Il menu a tendina attivo viene disegnato sempre sopra tutte le finestre!
        if let Some((px, py, menu, sel_idx, mcolors)) = active_pulldown {
            render_pulldown(screen, px, py, menu, sel_idx, mcolors);
        }
    }
}

fn render_window<'a>(
    screen: &mut VirtualScreen,
    win: &Window,
    is_active: bool,
    buffers: &BufferManager,
    syntax_lookup: &dyn Fn(&str) -> Option<&'a SyntaxDef>,
) {
    let r = win.rect;
    let b = if is_active {
        BorderStyle::DOUBLE
    } else {
        win.border
    };
    let border_attr = if is_active { win.border_attr } else { win.inactive_border_attr };
    let corner_attr = if is_active { win.corner_attr } else { win.inactive_corner_attr };
    let title_attr = if is_active { win.title_attr } else { win.inactive_title_attr };

    // 1. Ombra (stile Aurora: 2 colonne a destra, 1 riga sotto; solo se non massimizzata)
    if win.has_shadow && !win.maximized {
        for y in (r.y1 + 1)..=(r.y2 + 1) {
            screen.apply_shadow(r.x2 + 1, y);
            screen.apply_shadow(r.x2 + 2, y);
        }
        for x in (r.x1 + 2)..=(r.x2 + 2) {
            screen.apply_shadow(x, r.y2 + 1);
        }
    }

    // 2. Barra titolo / bordi
    if win.maximized {
        let status_y = if win.south_status { r.y2 } else { r.y1 };
        // Exact Aurora/32 maximized full-width Title + Live Status Bar (top or south row!)
        for x in r.x1..=r.x2 {
            screen.set_cell(x, status_y, ' ', title_attr);
        }
        // Left close dash `─`
        screen.set_cell(r.x1 + 1, status_y, '─', ColorAttr::from_fg_bg(7, title_attr.bg()));

        // Right-side Edit live status indicators (exact match with edit.png, alt+b.png, binary edit.png!)
        let mut right_start = r.x2 - 2;
        if win.kind == WindowKind::FileManager && !win.fmgr_status_right.is_empty() {
            let rw = win.fmgr_status_right.chars().count() as i32;
            let rx = (r.x2 - 2 - rw).max(r.x1 + 4);
            right_start = rx;
            screen.write_str(rx, status_y, &win.fmgr_status_right, title_attr);
        } else if win.kind == WindowKind::Edit
            && let Some(buf) = win.buf_id.and_then(|bid| buffers.get(bid)) {
                let (cursor_pos, insert_mode) = win
                    .cursor_id
                    .and_then(|cid| buffers.cursor(cid))
                    .map(|c| (c.pos, c.insert_mode))
                    .unwrap_or((Position::new(1, 1), true));
                let total_lines = buf.line_count();
                let char_tag = if let Some(line) = buf.line(cursor_pos.row) {
                    if let Some(raw) = &line.raw_bytes {
                        if cursor_pos.col >= 1 && cursor_pos.col <= raw.len() {
                            format!("[{:02X}]", raw[cursor_pos.col - 1])
                        } else {
                            "[EL]".to_string()
                        }
                    } else {
                        let chars: Vec<char> = line.text.chars().collect();
                        if cursor_pos.col >= 1 && cursor_pos.col <= chars.len() {
                            let code = chars[cursor_pos.col - 1] as u32;
                            format!("[{:02X}]", code & 0xFF)
                        } else {
                            "[EL]".to_string()
                        }
                    }
                } else {
                    "[EL]".to_string()
                };
                let ins_ch = if insert_mode { 'I' } else { 'O' };
                let mod_ch = if buf.changed { '*' } else { ' ' };
                let clk = win
                    .win_clock
                    .as_deref()
                    .map(|c| format!("{c}  "))
                    .unwrap_or_default();
                let right_status = format!(
                    "{clk}{mod_ch} {}   {ins_ch}   {char_tag}  C {:<4} L {:<5} of {:<5} ",
                    win.mode_flags, cursor_pos.col, cursor_pos.row, total_lines
                );
                let rw = right_status.chars().count() as i32;
                let rx = (r.x2 - 2 - rw).max(r.x1 + 4);
                right_start = rx;
                screen.write_str(rx, status_y, &right_status, title_attr);
            }

        // Left title / status message (smart left-truncation with `...` so filename is ALWAYS visible!)
        let title_text = if !win.status_msg.is_empty() {
            &win.status_msg
        } else {
            &win.title
        };
        if !title_text.is_empty() {
            let max_left = (right_start - (r.x1 + 3) - 1).max(4) as usize;
            let chars: Vec<char> = title_text.chars().collect();
            let display = if chars.len() <= max_left {
                title_text.to_string()
            } else if max_left > 3 {
                let tail: String = chars[chars.len() - (max_left - 3)..].iter().collect();
                format!("...{tail}")
            } else {
                chars.iter().take(max_left).collect()
            };
            screen.write_str(r.x1 + 3, status_y, &display, title_attr);
        }

        // Yellow maximize/restore triangle `▼` at far right (exact match with all 11 screenshots!)
        if r.x2 >= r.x1 + 2 {
            screen.set_cell(r.x2 - 1, status_y, '▼', ColorAttr::from_fg_bg(14, title_attr.bg()));
        }
    } else if win.minimized {
        // Minimized 1-row strip at bottom of desktop
        for x in r.x1..=r.x2 {
            screen.set_cell(x, r.y1, ' ', title_attr);
        }
        let fname = std::path::Path::new(&win.title)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&win.title);
        let lbl: String = format!(" [{fname}] ").chars().take(r.width() as usize).collect();
        screen.write_str(r.x1, r.y1, &lbl, title_attr);
        return;
    } else if win.has_border {
        screen.set_cell(r.x1, r.y1, b.tl, corner_attr);
        screen.set_cell(r.x2, r.y1, b.tr, corner_attr);
        screen.set_cell(r.x1, r.y2, b.bl, corner_attr);
        screen.set_cell(r.x2, r.y2, b.br, corner_attr);
        for x in (r.x1 + 1)..r.x2 {
            screen.set_cell(x, r.y1, b.top, border_attr);
            screen.set_cell(x, r.y2, b.bot, border_attr);
        }
        for y in (r.y1 + 1)..r.y2 {
            screen.set_cell(r.x1, y, b.left, border_attr);
            screen.set_cell(r.x2, y, b.right, border_attr);
        }

        // Controllo chiusura `[■]` con `control_attr` + titolo con `title_attr`
        if r.width() > 6 {
            screen.write_str(r.x1 + 1, r.y1, "[■]", win.control_attr);
            let title_text = if !win.status_msg.is_empty() {
                &win.status_msg
            } else {
                &win.title
            };
            if !title_text.is_empty() {
                let max_t = (r.width() - 6).max(0) as usize;
                let clipped: String = title_text.chars().take(max_t).collect();
                screen.write_str(r.x1 + 5, r.y1, &format!(" {clipped} "), title_attr);
            }
        }
        // Restored Edit window compact status on bottom border (when no hscroll or right side)
        if win.kind == WindowKind::Edit
            && r.width() > 26
            && let Some(buf) = win.buf_id.and_then(|bid| buffers.get(bid))
        {
            let pos = win
                .cursor_id
                .and_then(|cid| buffers.cursor(cid))
                .map(|c| c.pos)
                .unwrap_or(Position::new(1, 1));
            let stat = format!(" C{} L{}/{} ", pos.col, pos.row, buf.line_count());
            let sx = (r.x2 - stat.len() as i32 - 1).max(r.x1 + 2);
            screen.write_str(sx, r.y2, &stat, title_attr);
        }
    }

    // Optional Column Ruler row (`Ruler`, M12)
    if win.kind == WindowKind::Edit && win.settings.show_ruler {
        let cr_now = win.client_rect();
        let ry = cr_now.y1 - 1;
        let ruler_attr = ColorAttr::from_fg_bg(14, 3); // yellow on cyan
        for dx in 0..cr_now.width() {
            let col_1 = win.view_left + dx as usize;
            let ch = if col_1.is_multiple_of(10) {
                char::from_digit(((col_1 / 10) % 10) as u32, 10).unwrap_or('0')
            } else if col_1.is_multiple_of(5) {
                '+'
            } else {
                '·'
            };
            screen.set_cell(cr_now.x1 + dx, ry, ch, ruler_attr);
        }
    }

    // 3. Client area: Buffer o Video window
    let cr = win.client_rect();
    if cr.width() <= 0 || cr.height() <= 0 {
        return;
    }

    if let Some(buf_id) = win.buf_id
        && let Some(buf) = buffers.get(buf_id) {
            let cursor_pos = win
                .cursor_id
                .and_then(|cid| buffers.cursor(cid))
                .map(|c| c.pos)
                .unwrap_or(Position::new(1, 1));
            let active_mark = buffers
                .current_mark_id()
                .and_then(|mid| buffers.mark(mid))
                .filter(|m| m.buf_id == buf_id);
            let syn = win.syntax_obj.as_deref().and_then(syntax_lookup);
            render_buffer_client(screen, win, buf, cursor_pos, active_mark, is_active, syn);
            return;
        }

    // Video window
    let w = cr.width() as usize;
    let h = cr.height() as usize;
    for y in 0..h {
        for x in 0..w {
            if let Some(&cell) = win.video_cells.get(y * w + x) {
                screen.set_cell(cr.x1 + x as i32, cr.y1 + y as i32, cell.ch, cell.attr);
            }
        }
    }
}

fn render_buffer_client(
    screen: &mut VirtualScreen,
    win: &Window,
    buf: &Buffer,
    cursor_pos: Position,
    active_mark: Option<&Mark>,
    is_active: bool,
    syntax: Option<&SyntaxDef>,
) {
    let cr = win.client_rect();
    let vis_rows = cr.height() as usize;
    let vis_cols = cr.width() as usize;

    // Riempi lo sfondo della client area
    for dy in 0..vis_rows {
        for dx in 0..vis_cols {
            screen.set_cell(cr.x1 + dx as i32, cr.y1 + dy as i32, ' ', win.text_attr);
        }
    }

    // Scrollbar verticale + end-caps `▲`/`▼` (solo in finestre con bordo non massimizzate)
    if win.has_border && !win.maximized && win.has_vscroll && vis_rows >= 2 {
        let s_attr = if is_active { win.scroll_attr } else { win.inactive_scroll_attr };
        let total = buf.line_count().max(1);
        let thumb = ((win.view_top.saturating_sub(1) * (vis_rows - 1)) / total)
            .min(vis_rows - 1);
        for dy in 0..vis_rows {
            let ch = if dy == 0 && vis_rows >= 4 {
                '▲'
            } else if dy == vis_rows - 1 && vis_rows >= 4 {
                '▼'
            } else if dy == thumb {
                '█'
            } else {
                '░'
            };
            screen.set_cell(win.rect.x2, cr.y1 + dy as i32, ch, s_attr);
        }
    }

    // Horizontal scrollbar (`◄ ░ █ ░ ►`, M12) on non-maximized bordered windows
    if win.has_border && !win.maximized && win.has_hscroll && vis_cols >= 12 {
        let s_attr = if is_active { win.scroll_attr } else { win.inactive_scroll_attr };
        let bar_w = (vis_cols / 2).max(6);
        let thumb = ((win.view_left.saturating_sub(1) * (bar_w - 1)) / 200).min(bar_w - 1);
        for dx in 0..bar_w {
            let ch = if dx == 0 {
                '◄'
            } else if dx == bar_w - 1 {
                '►'
            } else if dx == thumb {
                '█'
            } else {
                '░'
            };
            screen.set_cell(win.rect.x1 + 1 + dx as i32, win.rect.y2, ch, s_attr);
        }
    }

    // Exact Aurora `scan_back_lines` (M10): compute multi-line comment state above `view_top`!
    let eff_syntax = if win.settings.syntax_highlight {
        syntax
    } else {
        None
    };
    let mut lex_state = LineLexState::Normal;
    let start_row_1 = win.view_top.max(1);
    if let Some(syn) = eff_syntax
        && syn.scan_back_lines > 0
        && start_row_1 > 1
    {
        let scan_start = start_row_1.saturating_sub(syn.scan_back_lines.min(500)).max(1);
        for sr in scan_start..start_row_1 {
            if let Some(sl) = buf.line(sr) {
                let exp = aurora_buffer::detab_string(&sl.text, buf.tab_width);
                lex_state = syn.advance_lex_state(&exp, lex_state);
            }
        }
    }

    let split_hex_active = win.settings.hex_view || (buf.hex_mode && buf.binary_len.is_none());
    let hex_text_cols = ((vis_cols.saturating_sub(3)) / 4).max(1);

    let mut row_1 = start_row_1;
    for dy in 0..vis_rows {
        while row_1 <= buf.line_count() && buf.lines[row_1 - 1].flags.hidden {
            row_1 += 1;
        }
        let sy = cr.y1 + dy as i32;
        if row_1 > buf.line_count() {
            if row_1 == buf.line_count() + 1 && !win.eot_string.is_empty() {
                let clipped: String = win.eot_string.chars().take(vis_cols).collect();
                screen.write_str(cr.x1, sy, &clipped, win.eot_attr);
            }
            row_1 += 1;
            continue;
        }

        let line = &buf.lines[row_1 - 1];
        let is_curs_row = row_1 == cursor_pos.row;
        let is_fold_top = line.flags.fold_open;
        let is_fold_bot = !line.flags.fold_closed && buf.is_open_fold_bottom(row_1);
        let is_mod = win.highlight_modified && line.flags.modified;
        let show_curs = is_curs_row && win.highlight_cursor_line;
        let base_attr = if line.flags.fold_closed {
            win.closed_fold_attr
        } else if show_curs && is_mod {
            win.cursor_modified_attr
        } else if show_curs {
            win.cursor_line_attr
        } else if is_fold_top {
            win.open_fold_top_attr
        } else if is_fold_bot {
            win.open_fold_bot_attr
        } else if is_mod {
            win.modified_attr
        } else {
            win.text_attr
        };

        let mark_cell_attr = if is_curs_row {
            // Exact match with `alt+l end.png`: yellow text on cyan mark background on cursor line!
            ColorAttr::from_fg_bg(win.cursor_line_attr.fg(), win.mark_attr.bg())
        } else {
            win.mark_attr
        };

        for dx in 0..vis_cols {
            let col_1 = win.view_left + dx;
            let cell_attr = if active_mark.is_some_and(|m| m.contains(row_1, col_1)) {
                mark_cell_attr
            } else if win.vcursor_highlight && !is_curs_row && col_1 == cursor_pos.col {
                ColorAttr::from_fg_bg(base_attr.fg(), 3) // subtle cyan vertical guide
            } else {
                base_attr
            };
            screen.set_cell(cr.x1 + dx as i32, sy, ' ', cell_attr);
        }

        if split_hex_active {
            // Authentic Aurora/32 Window-Level Split Hex View (`a.asm:32790-32930`):
            // Left pane: `hex_text_cols` CP437 chars | `│` | Right pane: `3 * hex_text_cols` uppercase hex bytes
            let raw_owned;
            let raw: &[u8] = if let Some(rb) = &line.raw_bytes {
                rb.as_slice()
            } else {
                raw_owned = aurora_core::encode_cp437(&line.text);
                &raw_owned
            };
            let start_c = win.view_left.saturating_sub(1);
            let div_x = cr.x1 + hex_text_cols as i32;
            screen.set_cell(div_x, sy, '│', ColorAttr::from_fg_bg(11, base_attr.bg()));
            let cross_attr = ColorAttr::from_fg_bg(0, 14); // black on yellow cross-highlight
            for dx in 0..hex_text_cols {
                let ci = start_c + dx;
                if ci >= raw.len() {
                    break;
                }
                let b = raw[ci];
                let is_cur_byte = is_curs_row && (ci + 1) == cursor_pos.col;
                let col_1 = ci + 1;
                let in_mark = active_mark.is_some_and(|m| m.contains(row_1, col_1));
                let l_attr = if is_cur_byte && win.hex_nibble.is_some() {
                    cross_attr
                } else if in_mark {
                    mark_cell_attr
                } else {
                    base_attr
                };
                let r_attr = if is_cur_byte {
                    cross_attr
                } else if in_mark {
                    mark_cell_attr
                } else {
                    base_attr
                };
                screen.set_cell(cr.x1 + dx as i32, sy, cp437_display_glyph(b), l_attr);
                let hx = div_x + 2 + (dx as i32) * 3;
                if hx + 1 < cr.x1 + vis_cols as i32 {
                    let hex_s = format!("{b:02X}");
                    screen.write_str(hx, sy, &hex_s, r_attr);
                }
            }
            if is_active && is_curs_row {
                let ci = cursor_pos.col.saturating_sub(1);
                if ci >= start_c && ci - start_c < hex_text_cols {
                    let dx = (ci - start_c) as i32;
                    let cx = match win.hex_nibble {
                        None => cr.x1 + dx,
                        Some(nib) => div_x + 2 + dx * 3 + (nib.min(1) as i32),
                    };
                    if cx < cr.x1 + vis_cols as i32 {
                        screen.cursor_pos = Some((cx as u16, sy as u16));
                    }
                }
            }
        } else if buf.binary_len.is_some() {
            // Fixed-record binary edit mode (`/b16`, exact match with `binary edit.png`!)
            let raw = line.raw_bytes.as_deref().unwrap_or(line.text.as_bytes());
            let start_c = win.view_left.saturating_sub(1);
            for dx in 0..vis_cols {
                let ci = start_c + dx;
                if ci >= raw.len() {
                    break;
                }
                let b = raw[ci];
                let ch = cp437_display_glyph(b);
                let col_1 = ci + 1;
                let in_mark = active_mark.is_some_and(|m| m.contains(row_1, col_1));
                let attr = if in_mark { mark_cell_attr } else { base_attr };
                screen.set_cell(cr.x1 + dx as i32, sy, ch, attr);
            }
        } else {
            let expanded = if win.show_tab_glyph && line.text.contains('\t') {
                let tw = buf.tab_width.max(1);
                let mut out = String::with_capacity(line.text.len() + 8);
                let mut col = 0usize;
                for ch in line.text.chars() {
                    if ch == '\t' {
                        let step = tw - (col % tw);
                        out.push('○');
                        for _ in 1..step {
                            out.push(' ');
                        }
                        col += step;
                    } else {
                        out.push(ch);
                        col += 1;
                    }
                }
                out
            } else {
                aurora_buffer::detab_string(&line.text, buf.tab_width)
            };
            let spans = if let Some(syn) = eff_syntax {
                let (sp, next_st) = syn.highlight_line(&expanded, lex_state, base_attr);
                lex_state = next_st;
                // Respect `'c'` (`show_on_cursor_line`) and `'d'` (`show_in_closed_folds`)!
                if (is_curs_row && !syn.options.show_on_cursor_line)
                    || (line.flags.fold_closed && !syn.options.show_in_closed_folds)
                {
                    Vec::new()
                } else {
                    sp
                }
            } else {
                Vec::new()
            };

            let chars: Vec<char> = expanded.chars().collect();
            let start_c = win.view_left.saturating_sub(1);
            for dx in 0..vis_cols {
                let ci = start_c + dx;
                if ci >= chars.len() {
                    break;
                }
                let col_1 = ci + 1;
                let in_mark = active_mark.is_some_and(|m| m.contains(row_1, col_1));
                let mut attr = if in_mark { mark_cell_attr } else { base_attr };
                if !in_mark || eff_syntax.is_some_and(|s| s.options.show_in_block) {
                    for sp in &spans {
                        if ci >= sp.start_char && ci < sp.end_char {
                            attr = if in_mark {
                                ColorAttr::from_fg_bg(sp.color.fg(), win.mark_attr.bg())
                            } else {
                                sp.color
                            };
                            break;
                        }
                    }
                }
                screen.set_cell(cr.x1 + dx as i32, sy, chars[ci], attr);
            }

            // Closed fold `(N)` folded-line count badge (`a.asm:34317-34365`)
            if line.flags.fold_closed {
                let folded_n = buf.fold_line_count(row_1);
                if folded_n > 0 {
                    let badge = format!(" ({folded_n}) ");
                    let bx = (cr.x1 + vis_cols as i32 - badge.len() as i32).max(cr.x1);
                    screen.write_str(bx, sy, &badge, win.closed_fold_attr);
                }
            }
        }

        if !split_hex_active && is_active && is_curs_row && win.kind != WindowKind::FileManager {
            let app_col = line.apparent_col(cursor_pos.col, buf.tab_width);
            if app_col >= win.view_left {
                let cx = app_col - win.view_left;
                if cx < vis_cols {
                    screen.cursor_pos = Some(((cr.x1 + cx as i32) as u16, sy as u16));
                }
            }
        }

        row_1 += 1;
    }
}

/// Maps any byte `0x00..=0xFF` to its classic visible DOS CP437 glyph (exact match with `binary edit.png`:
/// `0x0D` -> `♪`, `0x0A` -> `◙`, `0x09` -> `○`, etc.).
fn cp437_display_glyph(b: u8) -> char {
    const CTRL_GLYPHS: [char; 32] = [
        ' ', '☺', '☻', '♥', '♦', '♣', '♠', '•', '◘', '○', '◙', '♂', '♀', '♪', '♫', '☼',
        '►', '◄', '↕', '‼', '¶', '§', '▬', '↨', '↑', '↓', '→', '←', '∟', '↔', '▲', '▼',
    ];
    if b < 32 {
        CTRL_GLYPHS[b as usize]
    } else if b == 0x7F {
        '⌂'
    } else {
        aurora_core::cp437_to_char(b)
    }
}
