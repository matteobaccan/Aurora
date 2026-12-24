// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Classic Aurora/32 modal Dialog Boxes, floating Prompt Boxes (`alt+e.png`, `open binary.png`),
//! and scrollable Popup Lists (`macro.png`, `winlist`, `filelist`, `findo`, `SCAN` results).

use crate::screen::VirtualScreen;
use crate::window::BorderStyle;
use aurora_core::{AuroraPalette, ColorAttr, palette_slot};

/// Single entry inside a modal popup list.
#[derive(Debug, Clone)]
pub struct PopupEntry {
    pub label: String,
    pub payload: String,
}

/// Interactive modal popup list rendered over the MDI desktop (`macro.png` style).
#[derive(Debug, Clone)]
pub struct PopupList {
    pub title: String,
    pub entries: Vec<PopupEntry>,
    pub selected: usize,
    pub scroll_top: usize,
    pub footer: String,
}

impl PopupList {
    pub fn new(title: impl Into<String>, entries: Vec<PopupEntry>, footer: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            entries,
            selected: 0,
            scroll_top: 0,
            footer: footer.into(),
        }
    }

    pub fn move_up(&mut self) {
        if self.entries.is_empty() {
            return;
        }
        if self.selected > 0 {
            self.selected -= 1;
        } else {
            self.selected = self.entries.len() - 1;
        }
    }

    pub fn move_down(&mut self) {
        if self.entries.is_empty() {
            return;
        }
        self.selected = (self.selected + 1) % self.entries.len();
    }

    pub fn page_up(&mut self, page: usize) {
        self.selected = self.selected.saturating_sub(page.max(1));
    }

    pub fn page_down(&mut self, page: usize) {
        if !self.entries.is_empty() {
            self.selected = (self.selected + page.max(1)).min(self.entries.len() - 1);
        }
    }

    pub fn selected_entry(&self) -> Option<&PopupEntry> {
        self.entries.get(self.selected)
    }
}

/// Renders a centered modal `PopupList` cloning `macro.png` 1-to-1:
/// - Light gray `#C0C0C0` interior, single-line border, solid black drop shadow
/// - Active item highlighted in black on brightgreen (`#000000` on `#00FF00`)
/// - Vertical scrollbar (`▲` / `█` / `░` / `▼`)
/// - Bottom help bar inside dialog in white on deep blue (`#FFFFFF` on `#000080`).
pub fn render_popup_list(screen: &mut VirtualScreen, popup: &mut PopupList, palette: &AuroraPalette) {
    let sw = screen.width as i32;
    let sh = screen.height as i32;
    if sw < 24 || sh < 8 {
        return;
    }

    let max_label = popup
        .entries
        .iter()
        .map(|e| e.label.chars().count())
        .max()
        .unwrap_or(28);
    let box_w = ((max_label
        .max(popup.title.chars().count() + 6)
        .max(popup.footer.chars().count() + 2)
        + 4) as i32)
        .clamp(40, sw - 4);
    let max_vis = (sh - 6).max(3);
    let vis_rows = (popup.entries.len().clamp(3, max_vis as usize) as i32).min(max_vis);
    let has_footer = !popup.footer.is_empty();
    let box_h = vis_rows + 2 + if has_footer { 1 } else { 0 };

    let x1 = (sw - box_w) / 2;
    let y1 = (sh - box_h) / 2;
    let x2 = x1 + box_w - 1;
    let y2 = y1 + box_h - 1;

    let vr = vis_rows as usize;
    if popup.selected < popup.scroll_top {
        popup.scroll_top = popup.selected;
    } else if popup.selected >= popup.scroll_top + vr {
        popup.scroll_top = popup.selected + 1 - vr;
    }

    let bg_attr = palette.get(palette_slot::DIALOG_BG); // black on gray
    let border_attr = palette.get(palette_slot::DIALOG_BORDER); // white on gray
    let sel_attr = palette.get(palette_slot::EDIT_MENU_HILITE); // black on brightgreen (exact match with macro.png!)
    let scroll_attr = palette.get(palette_slot::LISTBOX_SCROLL); // black on gray
    let footer_attr = palette.get(palette_slot::FIELD); // white on deep blue (exact match with macro.png!)
    let shadow_attr = ColorAttr::from_fg_bg(0, 0);
    let b = BorderStyle::SINGLE;

    // Solid black drop shadow (2 cols right, 1 row bottom)
    for y in (y1 + 1)..=(y2 + 1) {
        screen.set_cell(x2 + 1, y, ' ', shadow_attr);
        screen.set_cell(x2 + 2, y, ' ', shadow_attr);
    }
    for x in (x1 + 2)..=(x2 + 2) {
        screen.set_cell(x, y2 + 1, ' ', shadow_attr);
    }

    // Fill gray background
    for y in y1..=y2 {
        for x in x1..=x2 {
            screen.set_cell(x, y, ' ', bg_attr);
        }
    }

    // Single-line border
    screen.set_cell(x1, y1, b.tl, border_attr);
    screen.set_cell(x2, y1, b.tr, border_attr);
    screen.set_cell(x1, y2, b.bl, border_attr);
    screen.set_cell(x2, y2, b.br, border_attr);
    for x in (x1 + 1)..x2 {
        screen.set_cell(x, y1, b.top, border_attr);
        screen.set_cell(x, y2, b.bot, border_attr);
    }
    for y in (y1 + 1)..y2 {
        screen.set_cell(x1, y, b.left, border_attr);
        screen.set_cell(x2, y, b.right, border_attr);
    }

    // Close dash `─` on top-left & title + yellow `▼` on top-right (exact match with macro.png)
    screen.set_cell(x1 + 1, y1, '─', bg_attr);
    let title_str = format!(" {} ", popup.title);
    let title_clipped: String = title_str.chars().take((box_w - 6).max(1) as usize).collect();
    screen.write_str(x1 + 3, y1, &title_clipped, bg_attr);
    screen.set_cell(x2 - 2, y1, '▼', ColorAttr::from_fg_bg(14, bg_attr.bg()));

    // Items
    let inner_w = (box_w - 3).max(1) as usize; // leave 1 col for scrollbar
    if popup.entries.is_empty() {
        screen.write_str(x1 + 2, y1 + 1, "(none)", bg_attr);
    } else {
        for dy in 0..vr {
            let idx = popup.scroll_top + dy;
            let sy = y1 + 1 + dy as i32;
            if let Some(entry) = popup.entries.get(idx) {
                let is_sel = idx == popup.selected;
                let attr = if is_sel { sel_attr } else { bg_attr };
                for dx in 0..inner_w {
                    screen.set_cell(x1 + 1 + dx as i32, sy, ' ', attr);
                }
                let text: String = format!(" {}", entry.label).chars().take(inner_w).collect();
                screen.write_str(x1 + 1, sy, &text, attr);
            }
        }
        // Vertical scrollbar (`▲`, `█`/`░`, `▼`)
        let sb_x = x2 - 1;
        if vr >= 3 {
            screen.set_cell(sb_x, y1 + 1, '▲', scroll_attr);
            screen.set_cell(sb_x, y1 + vr as i32, '▼', scroll_attr);
            let track = (vr - 2).max(1);
            let thumb = (popup.selected * (track - 1)) / popup.entries.len().saturating_sub(1).max(1);
            for dy in 0..track {
                let ch = if dy == thumb { '█' } else { '░' };
                screen.set_cell(sb_x, y1 + 2 + dy as i32, ch, scroll_attr);
            }
        }
    }

    // Bottom blue help bar inside dialog (`Enter=Run Ins=Add ...`)
    if has_footer {
        let fy = y2 - 1;
        for x in (x1 + 1)..x2 {
            screen.set_cell(x, fy, ' ', footer_attr);
        }
        let foot: String = format!(" {}", popup.footer)
            .chars()
            .take((box_w - 2).max(1) as usize)
            .collect();
        screen.write_str(x1 + 1, fy, &foot, footer_attr);
    }
}

/// Renders the classic centered floating Aurora Prompt Dialog Box (`alt+e.png` and `open binary.png`):
/// - Gray `#C0C0C0` box with white single-line border, centered ` Prompt ` title, solid black shadow
/// - White label on gray (e.g. `[file/ibcenz] Open:`)
/// - Deep blue input field (`white on blue`) with yellow block cursor + green ` ▲ ` history tab
/// - Shadowed green `  Ok  ` and `Cancel` buttons with dark-red hotkey letters on the right.
pub fn render_prompt_dialog(
    screen: &mut VirtualScreen,
    title: &str,
    label: &str,
    input: &str,
    palette: &AuroraPalette,
) {
    let sw = screen.width as i32;
    let sh = screen.height as i32;
    if sw < 30 || sh < 8 {
        return;
    }

    let box_w = 64.min(sw - 4);
    let box_h = 7; // Exact 7 rows matching alt+e.png & open binary.png (keeps bottom border below Cancel shadow!)
    let x1 = (sw - box_w) / 2;
    let y1 = (sh - box_h) / 2;
    let x2 = x1 + box_w - 1;
    let y2 = y1 + box_h - 1;

    let bg_attr = palette.get(palette_slot::DIALOG_BG); // black on gray
    let label_attr = palette.get(palette_slot::DIALOG_ACTIVE_FIELD); // white on gray
    let border_attr = palette.get(palette_slot::DIALOG_BORDER); // white on gray
    let field_attr = palette.get(palette_slot::FIELD); // white on blue
    let hist_attr = palette.get(palette_slot::FIELD_HIST_TAB); // black on green
    let btn_attr = palette.get(palette_slot::BUTTON); // black on green
    let btn_hk = ColorAttr::from_fg_bg(4, btn_attr.bg()); // red on green
    let shadow_attr = ColorAttr::from_fg_bg(0, 0);
    let btn_shadow = ColorAttr::from_fg_bg(0, bg_attr.bg()); // black half-block on gray
    let b = BorderStyle::SINGLE;

    // Solid black drop shadow
    for y in (y1 + 1)..=(y2 + 1) {
        screen.set_cell(x2 + 1, y, ' ', shadow_attr);
        screen.set_cell(x2 + 2, y, ' ', shadow_attr);
    }
    for x in (x1 + 2)..=(x2 + 2) {
        screen.set_cell(x, y2 + 1, ' ', shadow_attr);
    }

    // Fill gray background
    for y in y1..=y2 {
        for x in x1..=x2 {
            screen.set_cell(x, y, ' ', bg_attr);
        }
    }

    // Single-line white border
    screen.set_cell(x1, y1, b.tl, border_attr);
    screen.set_cell(x2, y1, b.tr, border_attr);
    screen.set_cell(x1, y2, b.bl, border_attr);
    screen.set_cell(x2, y2, b.br, border_attr);
    for x in (x1 + 1)..x2 {
        screen.set_cell(x, y1, b.top, border_attr);
        screen.set_cell(x, y2, b.bot, border_attr);
    }
    for y in (y1 + 1)..y2 {
        screen.set_cell(x1, y, b.left, border_attr);
        screen.set_cell(x2, y, b.right, border_attr);
    }

    // Top-left close dash & centered title (` Prompt `)
    screen.set_cell(x1 + 1, y1, '─', ColorAttr::from_fg_bg(14, bg_attr.bg()));
    let title_str = format!(" {title} ");
    let tx = x1 + ((box_w - title_str.chars().count() as i32) / 2).max(2);
    screen.write_str(tx, y1, &title_str, border_attr);

    // Label on row y1 + 2 (matching alt+e.png spacing)
    let field_x = x1 + 3;
    let field_w = (box_w - 19).max(16);
    let label_clipped: String = label.chars().take(field_w as usize).collect();
    screen.write_str(field_x, y1 + 2, &label_clipped, label_attr);

    // Blue input field on row y1 + 3 + green ` ▲ ` history tab
    let field_y = y1 + 3;
    for dx in 0..field_w {
        screen.set_cell(field_x + dx, field_y, ' ', field_attr);
    }
    let chars: Vec<char> = input.chars().collect();
    let visible_start = chars.len().saturating_sub((field_w - 1) as usize);
    let visible_str: String = chars[visible_start..].iter().collect();
    screen.write_str(field_x, field_y, &visible_str, field_attr);
    let cursor_x = field_x + visible_str.chars().count() as i32;
    if cursor_x < field_x + field_w {
        screen.set_cell(cursor_x, field_y, '▄', ColorAttr::from_fg_bg(14, field_attr.bg()));
    }
    screen.cursor_pos = Some((cursor_x.min(field_x + field_w - 1) as u16, field_y as u16));

    // Green history tab ` ▲ `
    let hist_x = field_x + field_w;
    screen.write_str(hist_x, field_y, " ▲ ", hist_attr);

    // Right-side shadowed green `  Ok  ` (row y1+2) and `Cancel` (row y1+4) buttons
    let btn_x = x2 - 10;
    let btn_w = 8;
    // Ok button
    draw_dialog_button(screen, btn_x, y1 + 2, btn_w, "Ok", 0, btn_attr, btn_hk, btn_shadow);
    // Cancel button
    draw_dialog_button(screen, btn_x, y1 + 4, btn_w, "Cancel", 0, btn_attr, btn_hk, btn_shadow);
}

/// Renders a classic centered Aurora Yes/No/Cancel confirmation dialog box (`yncbox` style):
/// - Gray `#C0C0C0` box, white single-line border, solid black drop shadow
/// - Centered title (` Confirm `), white-on-gray message
/// - Three shadowed green buttons (`Yes`, `No`, `Cancel`); active button uses `BUTTON_ACTIVE` (white on green).
pub fn render_confirm_dialog(
    screen: &mut VirtualScreen,
    title: &str,
    message: &str,
    selected_btn: usize,
    palette: &AuroraPalette,
) {
    let sw = screen.width as i32;
    let sh = screen.height as i32;
    if sw < 36 || sh < 8 {
        return;
    }

    let box_w = ((message.chars().count() as i32 + 8).clamp(44, sw - 4)).max(36);
    let box_h = 7;
    let x1 = (sw - box_w) / 2;
    let y1 = (sh - box_h) / 2;
    let x2 = x1 + box_w - 1;
    let y2 = y1 + box_h - 1;

    let bg_attr = palette.get(palette_slot::DIALOG_BG);
    let msg_attr = palette.get(palette_slot::DIALOG_ACTIVE_FIELD);
    let border_attr = palette.get(palette_slot::DIALOG_BORDER);
    let btn_norm = palette.get(palette_slot::BUTTON);
    let btn_act = palette.get(palette_slot::BUTTON_ACTIVE);
    let btn_hk = ColorAttr::from_fg_bg(4, btn_norm.bg());
    let btn_act_hk = ColorAttr::from_fg_bg(14, btn_act.bg());
    let shadow_attr = ColorAttr::from_fg_bg(0, 0);
    let btn_shadow = ColorAttr::from_fg_bg(0, bg_attr.bg());
    let b = BorderStyle::SINGLE;

    // Solid black drop shadow
    for y in (y1 + 1)..=(y2 + 1) {
        screen.set_cell(x2 + 1, y, ' ', shadow_attr);
        screen.set_cell(x2 + 2, y, ' ', shadow_attr);
    }
    for x in (x1 + 2)..=(x2 + 2) {
        screen.set_cell(x, y2 + 1, ' ', shadow_attr);
    }

    // Fill gray background
    for y in y1..=y2 {
        for x in x1..=x2 {
            screen.set_cell(x, y, ' ', bg_attr);
        }
    }

    // Border
    screen.set_cell(x1, y1, b.tl, border_attr);
    screen.set_cell(x2, y1, b.tr, border_attr);
    screen.set_cell(x1, y2, b.bl, border_attr);
    screen.set_cell(x2, y2, b.br, border_attr);
    for x in (x1 + 1)..x2 {
        screen.set_cell(x, y1, b.top, border_attr);
        screen.set_cell(x, y2, b.bot, border_attr);
    }
    for y in (y1 + 1)..y2 {
        screen.set_cell(x1, y, b.left, border_attr);
        screen.set_cell(x2, y, b.right, border_attr);
    }

    // Title
    screen.set_cell(x1 + 1, y1, '─', ColorAttr::from_fg_bg(14, bg_attr.bg()));
    let title_str = format!(" {title} ");
    let tx = x1 + ((box_w - title_str.chars().count() as i32) / 2).max(2);
    screen.write_str(tx, y1, &title_str, border_attr);

    // Centered message on row y1 + 2
    let clipped: String = message.chars().take((box_w - 4).max(1) as usize).collect();
    let mx = x1 + ((box_w - clipped.chars().count() as i32) / 2).max(2);
    screen.write_str(mx, y1 + 2, &clipped, msg_attr);

    // Three centered buttons on row y1 + 4: Yes (0), No (1), Cancel (2)
    let labels = ["Yes", "No", "Cancel"];
    let btn_w = 8;
    let gap = 3;
    let total_w = 3 * btn_w + 2 * gap;
    let start_x = x1 + ((box_w - total_w) / 2).max(2);
    for (idx, lbl) in labels.iter().enumerate() {
        let bx = start_x + (idx as i32) * (btn_w + gap);
        let is_sel = idx == selected_btn;
        let attr = if is_sel { btn_act } else { btn_norm };
        let hk = if is_sel { btn_act_hk } else { btn_hk };
        draw_dialog_button(screen, bx, y1 + 4, btn_w, lbl, 0, attr, hk, btn_shadow);
    }
    screen.cursor_pos = None;
}

#[allow(clippy::too_many_arguments)]
fn draw_dialog_button(
    screen: &mut VirtualScreen,
    x: i32,
    y: i32,
    width: i32,
    text: &str,
    hotkey_idx: usize,
    attr: ColorAttr,
    hk_attr: ColorAttr,
    shadow_attr: ColorAttr,
) {
    for dx in 0..width {
        screen.set_cell(x + dx, y, ' ', attr);
    }
    let pad = ((width - text.chars().count() as i32) / 2).max(0);
    for (i, ch) in text.chars().enumerate() {
        let a = if i == hotkey_idx { hk_attr } else { attr };
        screen.set_cell(x + pad + i as i32, y, ch, a);
    }
    // Classic Aurora 3D button drop shadow (`▄` on right, `▀` underneath)
    screen.set_cell(x + width, y, '▄', shadow_attr);
    for dx in 1..=width {
        screen.set_cell(x + dx, y + 1, '▀', shadow_attr);
    }
}
