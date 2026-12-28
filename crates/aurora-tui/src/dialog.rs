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
fn popup_rect(
    sw: i32,
    sh: i32,
    popup: &PopupList,
    offset: (i32, i32),
) -> Option<(i32, i32, i32, i32, i32)> {
    if sw < 24 || sh < 8 {
        return None;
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
    let max_x1 = (sw - box_w).max(0);
    let max_y1 = (sh - box_h).max(0);
    let x1 = ((sw - box_w) / 2 + offset.0).clamp(0, max_x1);
    let y1 = ((sh - box_h) / 2 + offset.1).clamp(0, max_y1);
    Some((x1, y1, box_w, box_h, vis_rows))
}

/// Returns true when `(x, y)` lies on the top border / title bar of a `PopupList`.
pub fn is_on_popup_titlebar(
    sw: i32,
    sh: i32,
    popup: &PopupList,
    offset: (i32, i32),
    x: i32,
    y: i32,
) -> bool {
    let Some((x1, y1, box_w, _, _)) = popup_rect(sw, sh, popup, offset) else {
        return false;
    };
    y == y1 && x >= x1 && x < x1 + box_w
}

/// Renders a modal `PopupList` shifted by `offset` (clamped inside screen bounds).
pub fn render_popup_list_at(
    screen: &mut VirtualScreen,
    popup: &mut PopupList,
    palette: &AuroraPalette,
    offset: (i32, i32),
) {
    let sw = screen.width as i32;
    let sh = screen.height as i32;
    let Some((x1, y1, box_w, box_h, vis_rows)) = popup_rect(sw, sh, popup, offset) else {
        return;
    };
    let has_footer = !popup.footer.is_empty();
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

/// Renders a centered modal `PopupList` (zero offset wrapper around `render_popup_list_at`).
pub fn render_popup_list(screen: &mut VirtualScreen, popup: &mut PopupList, palette: &AuroraPalette) {
    render_popup_list_at(screen, popup, palette, (0, 0));
}

fn prompt_rect(sw: i32, sh: i32, offset: (i32, i32)) -> Option<(i32, i32, i32, i32)> {
    if sw < 30 || sh < 8 {
        return None;
    }
    let box_w = 64.min(sw - 4);
    let box_h = 7; // Exact 7 rows matching alt+e.png & open binary.png
    let max_x1 = (sw - box_w).max(0);
    let max_y1 = (sh - box_h).max(0);
    let x1 = ((sw - box_w) / 2 + offset.0).clamp(0, max_x1);
    let y1 = ((sh - box_h) / 2 + offset.1).clamp(0, max_y1);
    Some((x1, y1, box_w, box_h))
}

/// Returns true when `(x, y)` lies on the top border / title bar of the centered Prompt dialog.
pub fn is_on_prompt_titlebar(sw: i32, sh: i32, offset: (i32, i32), x: i32, y: i32) -> bool {
    let Some((x1, y1, box_w, _)) = prompt_rect(sw, sh, offset) else {
        return false;
    };
    y == y1 && x >= x1 && x < x1 + box_w
}

/// Renders the floating Prompt dialog with explicit cursor index, `PromptStyle`, and `offset`.
#[allow(clippy::too_many_arguments)]
pub fn render_prompt_dialog_styled_at(
    screen: &mut VirtualScreen,
    title: &str,
    label: &str,
    input: &str,
    cursor_idx: usize,
    style: char,
    palette: &AuroraPalette,
    offset: (i32, i32),
) {
    let sw = screen.width as i32;
    let sh = screen.height as i32;
    if sw < 24 || sh < 4 {
        return;
    }

    if style == 'c' || style == '1' || style == '2' {
        let field_attr = palette.get(palette_slot::FIELD);
        let bar_attr = palette.get(palette_slot::DIALOG_BG);
        let hist_attr = palette.get(palette_slot::FIELD_HIST_TAB);
        let y = if style == 'c' { 1.min(sh - 1) } else { (sh / 2).max(1) };
        let label_s = format!(" {label} ");
        let lw = label_s.chars().count() as i32;
        if style == '2' && y + 1 < sh {
            for x in 0..sw {
                screen.set_cell(x, y, ' ', bar_attr);
                screen.set_cell(x, y + 1, ' ', field_attr);
            }
            screen.write_str(0, y, &label_s, bar_attr);
            let chars: Vec<char> = input.chars().collect();
            let cpos = cursor_idx.min(chars.len());
            let fw = (sw - 4).max(8) as usize;
            let start = cpos.saturating_sub(fw.saturating_sub(1));
            let vis: String = chars[start..].iter().take(fw).collect();
            screen.write_str(0, y + 1, &vis, field_attr);
            screen.write_str(sw - 3, y + 1, " ▲ ", hist_attr);
            let cx = (cpos - start).min(fw.saturating_sub(1)) as u16;
            screen.cursor_pos = Some((cx, (y + 1) as u16));
        } else {
            for x in 0..sw {
                screen.set_cell(x, y, ' ', field_attr);
            }
            screen.write_str(0, y, &label_s, bar_attr);
            let fx = lw.min(sw - 8);
            let fw = (sw - fx - 3).max(4) as usize;
            let chars: Vec<char> = input.chars().collect();
            let cpos = cursor_idx.min(chars.len());
            let start = cpos.saturating_sub(fw.saturating_sub(1));
            let vis: String = chars[start..].iter().take(fw).collect();
            screen.write_str(fx, y, &vis, field_attr);
            screen.write_str(sw - 3, y, " ▲ ", hist_attr);
            let cx = (fx + (cpos - start).min(fw.saturating_sub(1)) as i32) as u16;
            screen.cursor_pos = Some((cx, y as u16));
        }
        return;
    }

    let Some((x1, y1, box_w, box_h)) = prompt_rect(sw, sh, offset) else {
        return;
    };
    let x2 = x1 + box_w - 1;
    let y2 = y1 + box_h - 1;

    let bg_attr = palette.get(palette_slot::DIALOG_BG);
    let label_attr = palette.get(palette_slot::DIALOG_ACTIVE_FIELD);
    let border_attr = palette.get(palette_slot::DIALOG_BORDER);
    let field_attr = palette.get(palette_slot::FIELD);
    let hist_attr = palette.get(palette_slot::FIELD_HIST_TAB);
    let btn_attr = palette.get(palette_slot::BUTTON);
    let btn_hk = ColorAttr::from_fg_bg(4, btn_attr.bg());
    let shadow_attr = ColorAttr::from_fg_bg(0, 0);
    let btn_shadow = ColorAttr::from_fg_bg(0, bg_attr.bg());
    let b = BorderStyle::SINGLE;

    for y in (y1 + 1)..=(y2 + 1) {
        screen.set_cell(x2 + 1, y, ' ', shadow_attr);
        screen.set_cell(x2 + 2, y, ' ', shadow_attr);
    }
    for x in (x1 + 2)..=(x2 + 2) {
        screen.set_cell(x, y2 + 1, ' ', shadow_attr);
    }
    for y in y1..=y2 {
        for x in x1..=x2 {
            screen.set_cell(x, y, ' ', bg_attr);
        }
    }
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

    screen.set_cell(x1 + 1, y1, '─', ColorAttr::from_fg_bg(14, bg_attr.bg()));
    let title_str = format!(" {title} ");
    let tx = x1 + ((box_w - title_str.chars().count() as i32) / 2).max(2);
    screen.write_str(tx, y1, &title_str, border_attr);

    let field_x = x1 + 3;
    let field_w = (box_w - 19).max(16);
    let label_clipped: String = label.chars().take(field_w as usize).collect();
    screen.write_str(field_x, y1 + 2, &label_clipped, label_attr);

    let field_y = y1 + 3;
    for dx in 0..field_w {
        screen.set_cell(field_x + dx, field_y, ' ', field_attr);
    }
    let chars: Vec<char> = input.chars().collect();
    let cpos = cursor_idx.min(chars.len());
    let fw = field_w as usize;
    let visible_start = cpos.saturating_sub(fw.saturating_sub(1));
    let visible_str: String = chars[visible_start..].iter().take(fw).collect();
    screen.write_str(field_x, field_y, &visible_str, field_attr);
    let cursor_x = field_x + (cpos - visible_start).min(fw.saturating_sub(1)) as i32;
    if cursor_x < field_x + field_w {
        let under = chars.get(cpos).copied().unwrap_or('▄');
        let cur_ch = if cpos == chars.len() { '▄' } else { under };
        screen.set_cell(cursor_x, field_y, cur_ch, ColorAttr::from_fg_bg(14, field_attr.bg()));
    }
    screen.cursor_pos = Some((cursor_x.min(field_x + field_w - 1) as u16, field_y as u16));

    let hist_x = field_x + field_w;
    screen.write_str(hist_x, field_y, " ▲ ", hist_attr);

    let btn_x = x2 - 10;
    let btn_w = 8;
    draw_dialog_button(screen, btn_x, y1 + 2, btn_w, "Ok", 0, btn_attr, btn_hk, btn_shadow);
    draw_dialog_button(screen, btn_x, y1 + 4, btn_w, "Cancel", 0, btn_attr, btn_hk, btn_shadow);
}

/// Renders the floating Prompt dialog with explicit cursor index & Aurora/32 `PromptStyle`
/// (`'d'` = 7-row centered dialog, `'c'` = command-line Row 1 bar, `'1'` = 1-line box, `'2'` = 2-line box).
#[allow(clippy::too_many_arguments)]
pub fn render_prompt_dialog_styled(
    screen: &mut VirtualScreen,
    title: &str,
    label: &str,
    input: &str,
    cursor_idx: usize,
    style: char,
    palette: &AuroraPalette,
) {
    render_prompt_dialog_styled_at(screen, title, label, input, cursor_idx, style, palette, (0, 0));
}

/// Mouse hit-test target inside the centered Prompt dialog (`style == 'd'`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptHit {
    Field(usize),
    HistoryTab,
    Ok,
    Cancel,
    Outside,
}

pub fn hit_test_prompt_dialog(sw: i32, sh: i32, x: i32, y: i32) -> PromptHit {
    if sw < 30 || sh < 8 {
        return PromptHit::Outside;
    }
    let box_w = 64.min(sw - 4);
    let box_h = 7;
    let x1 = (sw - box_w) / 2;
    let y1 = (sh - box_h) / 2;
    let x2 = x1 + box_w - 1;
    let field_x = x1 + 3;
    let field_w = (box_w - 19).max(16);
    let field_y = y1 + 3;
    let hist_x = field_x + field_w;
    let btn_x = x2 - 10;
    let btn_w = 8;
    if y == field_y && x >= field_x && x < field_x + field_w {
        PromptHit::Field((x - field_x) as usize)
    } else if y == field_y && x >= hist_x && x < hist_x + 3 {
        PromptHit::HistoryTab
    } else if y == y1 + 2 && x >= btn_x && x < btn_x + btn_w {
        PromptHit::Ok
    } else if y == y1 + 4 && x >= btn_x && x < btn_x + btn_w {
        PromptHit::Cancel
    } else {
        PromptHit::Outside
    }
}

/// Renders the classic 7-row centered Aurora Prompt dialog box (default cursor at end).
pub fn render_prompt_dialog(
    screen: &mut VirtualScreen,
    title: &str,
    label: &str,
    input: &str,
    palette: &AuroraPalette,
) {
    render_prompt_dialog_styled(
        screen,
        title,
        label,
        input,
        input.chars().count(),
        'd',
        palette,
    );
}

/// Renders a centered Aurora confirmation dialog with custom button labels (2–4 buttons).
pub fn render_confirm_dialog_buttons(
    screen: &mut VirtualScreen,
    title: &str,
    message: &str,
    labels: &[&str],
    selected_btn: usize,
    palette: &AuroraPalette,
) {
    let sw = screen.width as i32;
    let sh = screen.height as i32;
    if sw < 34 || sh < 8 || labels.is_empty() {
        return;
    }
    let btn_w = labels
        .iter()
        .map(|l| l.chars().count() as i32 + 2)
        .max()
        .unwrap_or(8)
        .max(8);
    let gap = 2;
    let n = labels.len() as i32;
    let total_w = n * btn_w + (n - 1) * gap;
    let msg_lines: Vec<&str> = if message.is_empty() {
        vec![""]
    } else {
        message.lines().collect()
    };
    let max_line_w = msg_lines
        .iter()
        .map(|l| l.chars().count() as i32)
        .max()
        .unwrap_or(0);
    let shown_lines = msg_lines.len().min((sh - 8).max(1) as usize).max(1) as i32;
    let box_w = ((max_line_w + 6).max(total_w + 6).max(40)).min(sw - 4);
    let box_h = 6 + shown_lines;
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

    for y in (y1 + 1)..=(y2 + 1) {
        screen.set_cell(x2 + 1, y, ' ', shadow_attr);
        screen.set_cell(x2 + 2, y, ' ', shadow_attr);
    }
    for x in (x1 + 2)..=(x2 + 2) {
        screen.set_cell(x, y2 + 1, ' ', shadow_attr);
    }
    for y in y1..=y2 {
        for x in x1..=x2 {
            screen.set_cell(x, y, ' ', bg_attr);
        }
    }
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
    screen.set_cell(x1 + 1, y1, '─', ColorAttr::from_fg_bg(14, bg_attr.bg()));
    let title_str = format!(" {title} ");
    let tx = x1 + ((box_w - title_str.chars().count() as i32) / 2).max(2);
    screen.write_str(tx, y1, &title_str, border_attr);

    for (i, line) in msg_lines.iter().take(shown_lines as usize).enumerate() {
        let clipped: String = line.chars().take((box_w - 4).max(1) as usize).collect();
        let mx = x1 + ((box_w - clipped.chars().count() as i32) / 2).max(2);
        screen.write_str(mx, y1 + 2 + i as i32, &clipped, msg_attr);
    }

    let btn_y = y1 + 3 + shown_lines;
    let start_x = x1 + ((box_w - total_w) / 2).max(2);
    for (idx, lbl) in labels.iter().enumerate() {
        let bx = start_x + (idx as i32) * (btn_w + gap);
        let is_sel = idx == selected_btn;
        let attr = if is_sel { btn_act } else { btn_norm };
        let hk = if is_sel { btn_act_hk } else { btn_hk };
        draw_dialog_button(screen, bx, btn_y, btn_w, lbl, 0, attr, hk, btn_shadow);
    }
    screen.cursor_pos = None;
}

/// Mouse hit-test on a confirmation dialog, returning the clicked button index (0..labels.len()).
pub fn hit_test_confirm_dialog(
    sw: i32,
    sh: i32,
    message: &str,
    labels: &[&str],
    x: i32,
    y: i32,
) -> Option<usize> {
    if sw < 34 || sh < 8 || labels.is_empty() {
        return None;
    }
    let btn_w = labels
        .iter()
        .map(|l| l.chars().count() as i32 + 2)
        .max()
        .unwrap_or(8)
        .max(8);
    let gap = 2;
    let n = labels.len() as i32;
    let total_w = n * btn_w + (n - 1) * gap;
    let msg_lines: Vec<&str> = if message.is_empty() {
        vec![""]
    } else {
        message.lines().collect()
    };
    let max_line_w = msg_lines
        .iter()
        .map(|l| l.chars().count() as i32)
        .max()
        .unwrap_or(0);
    let shown_lines = msg_lines.len().min((sh - 8).max(1) as usize).max(1) as i32;
    let box_w = ((max_line_w + 6).max(total_w + 6).max(40)).min(sw - 4);
    let box_h = 6 + shown_lines;
    let x1 = (sw - box_w) / 2;
    let y1 = (sh - box_h) / 2;
    if y != y1 + 3 + shown_lines {
        return None;
    }
    let start_x = x1 + ((box_w - total_w) / 2).max(2);
    for idx in 0..labels.len() {
        let bx = start_x + (idx as i32) * (btn_w + gap);
        if x >= bx && x < bx + btn_w {
            return Some(idx);
        }
    }
    None
}

/// Renders a classic centered Aurora Yes/No/Cancel confirmation dialog box (`yncbox` style).
pub fn render_confirm_dialog(
    screen: &mut VirtualScreen,
    title: &str,
    message: &str,
    selected_btn: usize,
    palette: &AuroraPalette,
) {
    render_confirm_dialog_buttons(
        screen,
        title,
        message,
        &["Yes", "No", "Cancel"],
        selected_btn,
        palette,
    );
}

/// Mouse hit-test on a `PopupList`, returning the clicked entry index if inside the list body.
pub fn hit_test_popup_list(sw: i32, sh: i32, popup: &PopupList, x: i32, y: i32) -> Option<usize> {
    if sw < 24 || sh < 8 || popup.entries.is_empty() {
        return None;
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
    if x > x1 && x < x2 && y > y1 && y <= y1 + vis_rows {
        let idx = popup.scroll_top + (y - y1 - 1) as usize;
        if idx < popup.entries.len() {
            return Some(idx);
        }
    }
    None
}

/// Mouse hit-test on a `FormDialog`, returning the focused widget if clicked.
pub fn hit_test_form_dialog(
    sw: i32,
    sh: i32,
    form: &FormDialog,
    x: i32,
    y: i32,
) -> Option<FormFocus> {
    let (x1, y1, box_w, box_h) = form_rect(sw, sh, form, (0, 0))?;
    let x2 = x1 + box_w - 1;
    let y2 = y1 + box_h - 1;
    if x < x1 || x > x2 || y < y1 || y > y2 {
        return None;
    }
    let mut cur_y = y1 + 2;
    for idx in 0..form.fields.len() {
        if y == cur_y {
            return Some(FormFocus::Field(idx));
        }
        cur_y += 2;
    }
    let col_w = (box_w - 4) / 2;
    for idx in 0..form.checks.len() {
        let row = (idx / 2) as i32;
        let col = (idx % 2) as i32;
        let cx = x1 + 2 + col * col_w;
        let cy = cur_y + row;
        if y == cy && x >= cx && x < cx + col_w {
            return Some(FormFocus::Check(idx));
        }
    }
    cur_y += form.checks.len().div_ceil(2) as i32;
    if let Some(lb) = &form.listbox {
        let vis = lb.height.clamp(2, 8) as i32;
        if y >= cur_y && y < cur_y + vis && x >= x1 + 2 && x < x2 - 1 {
            return Some(FormFocus::Listbox);
        }
    }
    let btn_y = y2 - 2;
    if !form.custom_buttons.is_empty() {
        let gap = 2;
        let widths: Vec<i32> = form
            .custom_buttons
            .iter()
            .map(|lbl| (lbl.chars().count() as i32 + 2).max(8))
            .collect();
        let total_w: i32 =
            widths.iter().sum::<i32>() + (widths.len().saturating_sub(1) as i32) * gap;
        let mut bx = x1 + ((box_w - total_w) / 2).max(2);
        for (idx, bw) in widths.iter().enumerate() {
            if y == btn_y && x >= bx && x < bx + *bw {
                return Some(FormFocus::Button(idx));
            }
            bx += *bw + gap;
        }
        return None;
    }
    let ok_x = x1 + (box_w / 2) - 11;
    let can_x = x1 + (box_w / 2) + 2;
    if y == btn_y && x >= ok_x && x < ok_x + 9 {
        return Some(FormFocus::OkButton);
    }
    if y == btn_y && x >= can_x && x < can_x + 10 {
        return Some(FormFocus::CancelButton);
    }
    None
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

// ===========================================================================
// Interactive Aurora/32 Form Dialogs (Find, Find & Replace, Sort Options)
// ===========================================================================

/// Text input field inside a `FormDialog`.
#[derive(Debug, Clone)]
pub struct FormField {
    pub label: String,
    pub value: String,
}

/// Boolean checkbox option inside a `FormDialog`.
#[derive(Debug, Clone)]
pub struct FormCheck {
    pub label: String,
    pub checked: bool,
    pub hotkey: char,
}

/// Scrollable listbox inside a `FormDialog` (bridged from AML `listbox`).
#[derive(Debug, Clone)]
pub struct FormListbox {
    pub items: Vec<String>,
    pub selected: usize,
    pub scroll_top: usize,
    pub height: usize,
}

/// Which widget inside a `FormDialog` currently holds focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormFocus {
    Field(usize),
    Check(usize),
    Listbox,
    Button(usize),
    OkButton,
    CancelButton,
}

/// Kind of built-in Aurora form dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormKind {
    Find,
    Replace,
    Sort,
    Print,
    FmgrAttrs,
    FmgrOptions,
    MarginsTabs,
    ConfigSection(u8),
    AmlCustom,
}

/// Interactive Aurora/32 form dialog with text inputs, checkboxes, and shadowed Ok/Cancel buttons.
#[derive(Debug, Clone)]
pub struct FormDialog {
    pub kind: FormKind,
    pub title: String,
    pub fields: Vec<FormField>,
    pub checks: Vec<FormCheck>,
    pub listbox: Option<FormListbox>,
    pub custom_buttons: Vec<String>,
    pub focus: FormFocus,
}

impl FormDialog {
    pub fn find(
        needle: &str,
        ignore_case: bool,
        regexp: bool,
        whole_word: bool,
        reverse: bool,
        block_only: bool,
    ) -> Self {
        Self {
            kind: FormKind::Find,
            title: "Find".into(),
            fields: vec![FormField {
                label: "Find:".into(),
                value: needle.into(),
            }],
            checks: vec![
                FormCheck { label: "Ignore case".into(), checked: ignore_case, hotkey: 'i' },
                FormCheck { label: "Regular expr".into(), checked: regexp, hotkey: 'x' },
                FormCheck { label: "Whole words".into(), checked: whole_word, hotkey: 'w' },
                FormCheck { label: "Reverse".into(), checked: reverse, hotkey: 'r' },
                FormCheck { label: "Marked block".into(), checked: block_only, hotkey: 'b' },
                FormCheck { label: "Skip folds".into(), checked: false, hotkey: 's' },
            ],
            listbox: None,
            custom_buttons: Vec::new(),
            focus: FormFocus::Field(0),
        }
    }

    pub fn replace(
        needle: &str,
        replacement: &str,
        ignore_case: bool,
        regexp: bool,
        whole_word: bool,
        block_only: bool,
        replace_all: bool,
    ) -> Self {
        Self {
            kind: FormKind::Replace,
            title: "Find and Replace".into(),
            fields: vec![
                FormField {
                    label: "Find:".into(),
                    value: needle.into(),
                },
                FormField {
                    label: "Replace:".into(),
                    value: replacement.into(),
                },
            ],
            checks: vec![
                FormCheck { label: "Ignore case".into(), checked: ignore_case, hotkey: 'i' },
                FormCheck { label: "Regular expr".into(), checked: regexp, hotkey: 'x' },
                FormCheck { label: "Whole words".into(), checked: whole_word, hotkey: 'w' },
                FormCheck { label: "Marked block".into(), checked: block_only, hotkey: 'b' },
                FormCheck { label: "Replace all".into(), checked: replace_all, hotkey: 'a' },
                FormCheck { label: "Skip folds".into(), checked: false, hotkey: 's' },
            ],
            listbox: None,
            custom_buttons: Vec::new(),
            focus: FormFocus::Field(0),
        }
    }

    pub fn sort(ignore_case: bool, descending: bool, numeric: bool) -> Self {
        Self {
            kind: FormKind::Sort,
            title: "Sort Block Options".into(),
            fields: vec![],
            checks: vec![
                FormCheck { label: "Ignore case".into(), checked: ignore_case, hotkey: 'i' },
                FormCheck { label: "Descending order".into(), checked: descending, hotkey: 'd' },
                FormCheck { label: "Numeric compare".into(), checked: numeric, hotkey: 'n' },
            ],
            listbox: None,
            custom_buttons: Vec::new(),
            focus: FormFocus::Check(0),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn print_settings(
        device: &str,
        page_lines: usize,
        header: &str,
        footer: &str,
        opt_hdr: bool,
        opt_ftr: bool,
        opt_page: bool,
        opt_lnum: bool,
        opt_eject: bool,
    ) -> Self {
        Self {
            kind: FormKind::Print,
            title: "Printer Settings".into(),
            fields: vec![
                FormField { label: "Device:".into(), value: device.into() },
                FormField { label: "PageLen:".into(), value: page_lines.to_string() },
                FormField { label: "Header:".into(), value: header.into() },
                FormField { label: "Footer:".into(), value: footer.into() },
            ],
            checks: vec![
                FormCheck { label: "Header".into(), checked: opt_hdr, hotkey: 'h' },
                FormCheck { label: "Footer".into(), checked: opt_ftr, hotkey: 'f' },
                FormCheck { label: "Page nums".into(), checked: opt_page, hotkey: 'p' },
                FormCheck { label: "Line nums".into(), checked: opt_lnum, hotkey: 'l' },
                FormCheck { label: "Formfeed".into(), checked: opt_eject, hotkey: 'e' },
            ],
            listbox: None,
            custom_buttons: Vec::new(),
            focus: FormFocus::Field(0),
        }
    }

    pub fn fmgr_attrs(readonly: bool, hidden: bool, system: bool, archive: bool) -> Self {
        Self {
            kind: FormKind::FmgrAttrs,
            title: "File Attributes".into(),
            fields: vec![],
            checks: vec![
                FormCheck { label: "Read-Only".into(), checked: readonly, hotkey: 'r' },
                FormCheck { label: "Hidden".into(), checked: hidden, hotkey: 'h' },
                FormCheck { label: "System".into(), checked: system, hotkey: 's' },
                FormCheck { label: "Archive".into(), checked: archive, hotkey: 'a' },
            ],
            listbox: None,
            custom_buttons: Vec::new(),
            focus: FormFocus::Check(0),
        }
    }

    pub fn margins_tabs(
        lmargin: usize,
        rmargin: usize,
        tab_width: usize,
        var_tabs: &str,
        tab_opt: &str,
        format_opt: &str,
    ) -> Self {
        Self {
            kind: FormKind::MarginsTabs,
            title: "Margins and Tabs".into(),
            fields: vec![
                FormField { label: "LMargin:".into(), value: lmargin.to_string() },
                FormField { label: "RMargin:".into(), value: rmargin.to_string() },
                FormField { label: "TabWidth:".into(), value: tab_width.to_string() },
                FormField { label: "VarTabs:".into(), value: var_tabs.into() },
                FormField { label: "TabOpt:".into(), value: tab_opt.into() },
                FormField { label: "FormatOpt:".into(), value: format_opt.into() },
            ],
            checks: vec![],
            listbox: None,
            custom_buttons: Vec::new(),
            focus: FormFocus::Field(0),
        }
    }

    /// Cycles focus forward (Tab / Down).
    pub fn focus_next(&mut self) {
        let first_btn = if !self.custom_buttons.is_empty() {
            FormFocus::Button(0)
        } else {
            FormFocus::OkButton
        };
        let first_any = if !self.fields.is_empty() {
            FormFocus::Field(0)
        } else if !self.checks.is_empty() {
            FormFocus::Check(0)
        } else if self.listbox.is_some() {
            FormFocus::Listbox
        } else {
            first_btn
        };
        self.focus = match self.focus {
            FormFocus::Field(i) => {
                if i + 1 < self.fields.len() {
                    FormFocus::Field(i + 1)
                } else if !self.checks.is_empty() {
                    FormFocus::Check(0)
                } else if self.listbox.is_some() {
                    FormFocus::Listbox
                } else {
                    first_btn
                }
            }
            FormFocus::Check(i) => {
                if i + 1 < self.checks.len() {
                    FormFocus::Check(i + 1)
                } else if self.listbox.is_some() {
                    FormFocus::Listbox
                } else {
                    first_btn
                }
            }
            FormFocus::Listbox => first_btn,
            FormFocus::Button(i) => {
                if i + 1 < self.custom_buttons.len() {
                    FormFocus::Button(i + 1)
                } else {
                    first_any
                }
            }
            FormFocus::OkButton => FormFocus::CancelButton,
            FormFocus::CancelButton => first_any,
        };
    }

    /// Cycles focus backward (Shift+Tab / Up).
    pub fn focus_prev(&mut self) {
        let last_btn = if !self.custom_buttons.is_empty() {
            FormFocus::Button(self.custom_buttons.len() - 1)
        } else {
            FormFocus::CancelButton
        };
        let after_checks = if self.listbox.is_some() {
            FormFocus::Listbox
        } else {
            last_btn
        };
        self.focus = match self.focus {
            FormFocus::Field(0) => last_btn,
            FormFocus::Field(i) => FormFocus::Field(i - 1),
            FormFocus::Check(0) => {
                if !self.fields.is_empty() {
                    FormFocus::Field(self.fields.len() - 1)
                } else {
                    last_btn
                }
            }
            FormFocus::Check(i) => FormFocus::Check(i - 1),
            FormFocus::Listbox => {
                if !self.checks.is_empty() {
                    FormFocus::Check(self.checks.len() - 1)
                } else if !self.fields.is_empty() {
                    FormFocus::Field(self.fields.len() - 1)
                } else {
                    last_btn
                }
            }
            FormFocus::Button(0) => {
                if self.listbox.is_some() {
                    FormFocus::Listbox
                } else if !self.checks.is_empty() {
                    FormFocus::Check(self.checks.len() - 1)
                } else if !self.fields.is_empty() {
                    FormFocus::Field(self.fields.len() - 1)
                } else {
                    last_btn
                }
            }
            FormFocus::Button(i) => FormFocus::Button(i - 1),
            FormFocus::OkButton => after_checks,
            FormFocus::CancelButton => FormFocus::OkButton,
        };
    }

    pub fn toggle_focused_check(&mut self) {
        if let FormFocus::Check(i) = self.focus
            && let Some(c) = self.checks.get_mut(i)
        {
            c.checked = !c.checked;
        }
    }
}

fn form_rect(
    sw: i32,
    sh: i32,
    form: &FormDialog,
    offset: (i32, i32),
) -> Option<(i32, i32, i32, i32)> {
    if sw < 36 || sh < 10 {
        return None;
    }
    let box_w = 56.min(sw - 4);
    let field_rows = (form.fields.len() as i32) * 2;
    let check_rows = form.checks.len().div_ceil(2) as i32;
    let listbox_rows = if let Some(lb) = &form.listbox {
        lb.height.clamp(2, 8) as i32 + 1
    } else {
        0
    };
    let box_h = (4 + field_rows + check_rows + listbox_rows + 3).min(sh - 2);
    let max_x1 = (sw - box_w).max(0);
    let max_y1 = (sh - box_h).max(0);
    let x1 = ((sw - box_w) / 2 + offset.0).clamp(0, max_x1);
    let y1 = ((sh - box_h) / 2 + offset.1).clamp(0, max_y1);
    Some((x1, y1, box_w, box_h))
}

/// Returns true when `(x, y)` lies on the top border / title bar of a `FormDialog`.
pub fn is_on_form_titlebar(
    sw: i32,
    sh: i32,
    form: &FormDialog,
    offset: (i32, i32),
    x: i32,
    y: i32,
) -> bool {
    let Some((x1, y1, box_w, _)) = form_rect(sw, sh, form, offset) else {
        return false;
    };
    y == y1 && x >= x1 && x < x1 + box_w
}

/// Renders an Aurora/32 `FormDialog` shifted by `offset` (clamped inside screen bounds).
pub fn render_form_dialog_at(
    screen: &mut VirtualScreen,
    form: &FormDialog,
    palette: &AuroraPalette,
    offset: (i32, i32),
) {
    let sw = screen.width as i32;
    let sh = screen.height as i32;
    let Some((x1, y1, box_w, box_h)) = form_rect(sw, sh, form, offset) else {
        return;
    };
    let x2 = x1 + box_w - 1;
    let y2 = y1 + box_h - 1;

    let bg_attr = palette.get(palette_slot::DIALOG_BG);
    let border_attr = palette.get(palette_slot::DIALOG_BORDER);
    let active_lbl = palette.get(palette_slot::DIALOG_ACTIVE_FIELD);
    let field_attr = palette.get(palette_slot::FIELD);
    let sel_chk_attr = palette.get(palette_slot::EDIT_MENU_HILITE);
    let btn_norm = palette.get(palette_slot::BUTTON);
    let btn_act = palette.get(palette_slot::BUTTON_ACTIVE);
    let btn_hk = ColorAttr::from_fg_bg(4, btn_norm.bg());
    let btn_act_hk = ColorAttr::from_fg_bg(14, btn_act.bg());
    let shadow_attr = ColorAttr::from_fg_bg(0, 0);
    let btn_shadow = ColorAttr::from_fg_bg(0, bg_attr.bg());
    let b = BorderStyle::SINGLE;

    // Drop shadow
    for y in (y1 + 1)..=(y2 + 1) {
        screen.set_cell(x2 + 1, y, ' ', shadow_attr);
        screen.set_cell(x2 + 2, y, ' ', shadow_attr);
    }
    for x in (x1 + 2)..=(x2 + 2) {
        screen.set_cell(x, y2 + 1, ' ', shadow_attr);
    }

    // Fill background + border
    for y in y1..=y2 {
        for x in x1..=x2 {
            screen.set_cell(x, y, ' ', bg_attr);
        }
    }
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
    let title_str = format!(" {} ", form.title);
    let tx = x1 + ((box_w - title_str.chars().count() as i32) / 2).max(2);
    screen.write_str(tx, y1, &title_str, border_attr);

    let mut cur_y = y1 + 2;
    let mut cursor_xy = None;

    // Text fields
    let field_x = x1 + 12;
    let field_w = (x2 - 2 - field_x).max(10);
    for (idx, field) in form.fields.iter().enumerate() {
        let focused = form.focus == FormFocus::Field(idx);
        let lbl_attr = if focused { active_lbl } else { bg_attr };
        screen.write_str(x1 + 2, cur_y, &field.label, lbl_attr);
        for dx in 0..field_w {
            screen.set_cell(field_x + dx, cur_y, ' ', field_attr);
        }
        let chars: Vec<char> = field.value.chars().collect();
        let max_vis = field_w as usize;
        let start = chars.len().saturating_sub(max_vis.saturating_sub(1));
        for (i, &ch) in chars[start..].iter().enumerate() {
            if (i as i32) < field_w {
                screen.set_cell(field_x + i as i32, cur_y, ch, field_attr);
            }
        }
        if focused {
            let cx = field_x + ((chars.len() - start) as i32).min(field_w - 1);
            screen.set_cell(cx, cur_y, ' ', ColorAttr::from_fg_bg(0, 14));
            cursor_xy = Some((cx as u16, cur_y as u16));
        }
        cur_y += 2;
    }

    // Checkboxes (2 columns)
    let col_w = (box_w - 4) / 2;
    for (idx, chk) in form.checks.iter().enumerate() {
        let row = (idx / 2) as i32;
        let col = (idx % 2) as i32;
        let cx = x1 + 2 + col * col_w;
        let cy = cur_y + row;
        if cy < y2 - 2 {
            let focused = form.focus == FormFocus::Check(idx);
            let attr = if focused { sel_chk_attr } else { bg_attr };
            let mark = if chk.checked { 'x' } else { ' ' };
            let txt = format!("[{mark}] {}", chk.label);
            let clipped: String = txt.chars().take((col_w - 1).max(4) as usize).collect();
            screen.write_str(cx, cy, &clipped, attr);
        }
    }
    cur_y += form.checks.len().div_ceil(2) as i32;

    // Optional scrollable listbox (AML `listbox`)
    if let Some(lb) = &form.listbox {
        let vis = lb.height.clamp(2, 8);
        let inner_w = (x2 - 1 - (x1 + 2)).max(4) as usize;
        let mut scroll_top = lb.scroll_top;
        if lb.selected < scroll_top {
            scroll_top = lb.selected;
        } else if lb.selected >= scroll_top + vis {
            scroll_top = lb.selected + 1 - vis;
        }
        let focused = form.focus == FormFocus::Listbox;
        for dy in 0..vis {
            let sy = cur_y + dy as i32;
            if sy >= y2 - 2 {
                break;
            }
            let idx = scroll_top + dy;
            let is_sel = idx == lb.selected && !lb.items.is_empty();
            let row_attr = if is_sel && focused {
                sel_chk_attr
            } else {
                field_attr
            };
            for dx in 0..(inner_w as i32) {
                screen.set_cell(x1 + 2 + dx, sy, ' ', row_attr);
            }
            if let Some(item) = lb.items.get(idx) {
                let txt: String = format!(" {item}").chars().take(inner_w).collect();
                screen.write_str(x1 + 2, sy, &txt, row_attr);
            }
        }
    }

    // Buttons at y2 - 2
    let btn_y = y2 - 2;
    if !form.custom_buttons.is_empty() {
        let gap = 2;
        let widths: Vec<i32> = form
            .custom_buttons
            .iter()
            .map(|lbl| (lbl.chars().count() as i32 + 2).max(8))
            .collect();
        let total_w: i32 =
            widths.iter().sum::<i32>() + (widths.len().saturating_sub(1) as i32) * gap;
        let mut bx = x1 + ((box_w - total_w) / 2).max(2);
        for (idx, (lbl, bw)) in form.custom_buttons.iter().zip(widths.iter()).enumerate() {
            let sel = form.focus == FormFocus::Button(idx)
                || (idx == 0 && matches!(form.focus, FormFocus::Field(_)));
            draw_dialog_button(
                screen,
                bx,
                btn_y,
                *bw,
                lbl,
                0,
                if sel { btn_act } else { btn_norm },
                if sel { btn_act_hk } else { btn_hk },
                btn_shadow,
            );
            bx += *bw + gap;
        }
        screen.cursor_pos = cursor_xy;
        return;
    }
    let ok_x = x1 + (box_w / 2) - 11;
    let can_x = x1 + (box_w / 2) + 2;
    let ok_sel = form.focus == FormFocus::OkButton || matches!(form.focus, FormFocus::Field(_));
    let can_sel = form.focus == FormFocus::CancelButton;
    draw_dialog_button(
        screen,
        ok_x,
        btn_y,
        9,
        "Ok",
        0,
        if ok_sel { btn_act } else { btn_norm },
        if ok_sel { btn_act_hk } else { btn_hk },
        btn_shadow,
    );
    draw_dialog_button(
        screen,
        can_x,
        btn_y,
        10,
        "Cancel",
        0,
        if can_sel { btn_act } else { btn_norm },
        if can_sel { btn_act_hk } else { btn_hk },
        btn_shadow,
    );
    screen.cursor_pos = cursor_xy;
}

/// Renders a centered Aurora/32 `FormDialog` (zero offset wrapper around `render_form_dialog_at`).
pub fn render_form_dialog(
    screen: &mut VirtualScreen,
    form: &FormDialog,
    palette: &AuroraPalette,
) {
    render_form_dialog_at(screen, form, palette, (0, 0));
}

// ===========================================================================
// Interactive 256-Character CP437 / ASCII Chart (`Ctrl+F11`)
// ===========================================================================

/// Interactive 16×16 CP437 / ASCII character picker dialog.
#[derive(Debug, Clone)]
pub struct AsciiChartDialog {
    pub selected: u8,
}

impl Default for AsciiChartDialog {
    fn default() -> Self {
        Self { selected: 0xDA } // '┌' default highlight
    }
}

impl AsciiChartDialog {
    pub fn move_delta(&mut self, dr: i32, dc: i32) {
        let r = (self.selected as i32 / 16 + dr).rem_euclid(16);
        let c = (self.selected as i32 % 16 + dc).rem_euclid(16);
        self.selected = (r * 16 + c) as u8;
    }

    pub fn selected_char(&self) -> char {
        aurora_core::cp437_to_char(self.selected)
    }
}

/// Renders the centered 16×16 CP437 / ASCII Chart dialog.
pub fn render_ascii_chart(
    screen: &mut VirtualScreen,
    chart: &AsciiChartDialog,
    palette: &AuroraPalette,
) {
    let sw = screen.width as i32;
    let sh = screen.height as i32;
    if sw < 42 || sh < 22 {
        return;
    }
    let box_w = 56.min(sw - 2);
    let box_h = 21.min(sh - 2);
    let x1 = (sw - box_w) / 2;
    let y1 = (sh - box_h) / 2;
    let x2 = x1 + box_w - 1;
    let y2 = y1 + box_h - 1;

    let bg_attr = palette.get(palette_slot::DIALOG_BG);
    let border_attr = palette.get(palette_slot::DIALOG_BORDER);
    let sel_attr = palette.get(palette_slot::EDIT_MENU_HILITE);
    let info_attr = palette.get(palette_slot::FIELD);
    let hdr_attr = ColorAttr::from_fg_bg(4, bg_attr.bg());
    let shadow_attr = ColorAttr::from_fg_bg(0, 0);
    let b = BorderStyle::SINGLE;

    for y in (y1 + 1)..=(y2 + 1) {
        screen.set_cell(x2 + 1, y, ' ', shadow_attr);
        screen.set_cell(x2 + 2, y, ' ', shadow_attr);
    }
    for x in (x1 + 2)..=(x2 + 2) {
        screen.set_cell(x, y2 + 1, ' ', shadow_attr);
    }
    for y in y1..=y2 {
        for x in x1..=x2 {
            screen.set_cell(x, y, ' ', bg_attr);
        }
    }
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
    let title = " ASCII / CP437 Chart ";
    let tx = x1 + (box_w - title.len() as i32) / 2;
    screen.write_str(tx, y1, title, border_attr);

    // Column hex headers 0..F
    screen.write_str(x1 + 5, y1 + 1, " 0  1  2  3  4  5  6  7  8  9  A  B  C  D  E  F", hdr_attr);

    for row in 0..16i32 {
        let cy = y1 + 2 + row;
        if cy >= y2 - 1 {
            break;
        }
        screen.write_str(x1 + 2, cy, &format!("{:X}0", row), hdr_attr);
        for col in 0..16i32 {
            let code = (row * 16 + col) as u8;
            let ch = aurora_core::cp437_to_char(code);
            let glyph = if ch.is_control() { '·' } else { ch };
            let cx = x1 + 5 + col * 3;
            let attr = if code == chart.selected { sel_attr } else { bg_attr };
            screen.set_cell(cx, cy, ' ', attr);
            screen.set_cell(cx + 1, cy, glyph, attr);
            screen.set_cell(cx + 2, cy, ' ', attr);
        }
    }

    // Bottom info bar inside dialog
    let ch = chart.selected_char();
    let glyph = if ch.is_control() { '·' } else { ch };
    let info = format!(
        " Dec:{:3}  Hex:0x{:02X}  Char:'{}'  |  Enter=Insert  Esc=Close",
        chart.selected, chart.selected, glyph
    );
    let inner_w = (box_w - 2) as usize;
    for dx in 0..inner_w {
        screen.set_cell(x1 + 1 + dx as i32, y2 - 1, ' ', info_attr);
    }
    let clipped: String = info.chars().take(inner_w).collect();
    screen.write_str(x1 + 1, y2 - 1, &clipped, info_attr);
    screen.cursor_pos = None;
}

// ===========================================================================
// Side-by-Side Diff Viewer (`File -> Compare` / `aurora --diff`)
// ===========================================================================

/// Interactive synchronized side-by-side diff viewer state.
#[derive(Debug, Clone)]
pub struct DiffViewState {
    pub diff: aurora_buffer::DiffResult,
    pub scroll_top: usize,
    pub scroll_left: usize,
    pub cursor_row: usize,
}

impl DiffViewState {
    pub fn new(diff: aurora_buffer::DiffResult) -> Self {
        let first_hunk = diff.next_hunk(0).unwrap_or(0);
        Self {
            diff,
            scroll_top: first_hunk.saturating_sub(3),
            scroll_left: 0,
            cursor_row: first_hunk,
        }
    }

    pub fn ensure_visible(&mut self, vis_rows: usize) {
        let vr = vis_rows.max(1);
        if self.cursor_row < self.scroll_top {
            self.scroll_top = self.cursor_row;
        } else if self.cursor_row >= self.scroll_top + vr {
            self.scroll_top = self.cursor_row + 1 - vr;
        }
    }
}

/// Renders a full-screen borderless Aurora VGA side-by-side diff view.
pub fn render_diff_view(
    screen: &mut VirtualScreen,
    state: &mut DiffViewState,
    palette: &AuroraPalette,
) {
    let w = screen.width as i32;
    let h = screen.height as i32;
    if w < 20 || h < 5 {
        return;
    }

    let title_attr = palette.get(palette_slot::EDIT_TITLE);
    let sub_attr = palette.get(palette_slot::EDIT_MENU);
    let eq_attr = palette.get(palette_slot::EDIT_TEXT);
    let cur_attr = palette.get(palette_slot::EDIT_CURSOR_LINE);
    let add_attr = ColorAttr::from_fg_bg(15, 2); // white on green
    let rem_attr = ColorAttr::from_fg_bg(15, 4); // white on red
    let mod_attr = ColorAttr::from_fg_bg(14, 3); // yellow on cyan
    let div_attr = ColorAttr::from_fg_bg(11, eq_attr.bg());
    let lnum_attr = ColorAttr::from_fg_bg(7, eq_attr.bg());

    // Row 0: Title (left) + summary counters (right-aligned so always visible!)
    for x in 0..w {
        screen.set_cell(x, 0, ' ', title_attr);
    }
    let short_name = |s: &str| -> String {
        std::path::Path::new(s)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(s)
            .to_string()
    };
    let right_stat = format!(
        " +{} -{} ~{}  Row {}/{} ",
        state.diff.added,
        state.diff.removed,
        state.diff.modified,
        (state.cursor_row + 1).min(state.diff.rows.len().max(1)),
        state.diff.rows.len(),
    );
    let r_len = right_stat.chars().count() as i32;
    let left_budget = (w - r_len).max(1) as usize;
    let left_title: String = format!(
        "─ Compare: {} <> {}",
        short_name(&state.diff.left_title),
        short_name(&state.diff.right_title),
    )
    .chars()
    .take(left_budget)
    .collect();
    screen.write_str(0, 0, &left_title, title_attr);
    screen.write_str((w - r_len).max(0), 0, &right_stat, title_attr);

    // Row 1: Pane headers + navigation hints
    let mid_x = w / 2;
    for x in 0..w {
        screen.set_cell(x, 1, ' ', sub_attr);
    }
    let left_hdr: String = format!(" LEFT: {}", state.diff.left_title)
        .chars()
        .take(mid_x as usize)
        .collect();
    let right_hdr: String = format!(
        " RIGHT: {}   [n/p=Diff  Arrows=Scroll  Esc=Close]",
        state.diff.right_title
    )
    .chars()
    .take((w - mid_x - 1).max(0) as usize)
    .collect();
    screen.write_str(0, 1, &left_hdr, sub_attr);
    screen.set_cell(mid_x, 1, '│', sub_attr);
    screen.write_str(mid_x + 1, 1, &right_hdr, sub_attr);

    let vis_rows = (h - 2).max(1) as usize;
    state.ensure_visible(vis_rows);

    let pane_w = (mid_x - 6).max(1) as usize;
    let right_pane_w = (w - mid_x - 7).max(1) as usize;

    for row_off in 0..vis_rows {
        let y = 2 + row_off as i32;
        let idx = state.scroll_top + row_off;
        if let Some(drow) = state.diff.rows.get(idx) {
            let is_cur = idx == state.cursor_row;
            let (l_attr, r_attr) = match drow.kind {
                aurora_buffer::DiffRowKind::Equal => {
                    let a = if is_cur { cur_attr } else { eq_attr };
                    (a, a)
                }
                aurora_buffer::DiffRowKind::Added => (eq_attr, add_attr),
                aurora_buffer::DiffRowKind::Removed => (rem_attr, eq_attr),
                aurora_buffer::DiffRowKind::Modified => (mod_attr, mod_attr),
            };
            let marker = if is_cur { '►' } else { '│' };

            // Left pane
            for x in 0..mid_x {
                screen.set_cell(x, y, ' ', l_attr);
            }
            let lnum = drow
                .left_line
                .map(|n| format!("{n:>4} "))
                .unwrap_or_else(|| "     ".into());
            screen.write_str(0, y, &lnum, if is_cur { cur_attr } else { lnum_attr });
            let ltxt: String = drow
                .left_text
                .chars()
                .skip(state.scroll_left)
                .take(pane_w)
                .collect();
            screen.write_str(5, y, &ltxt, l_attr);

            // Divider
            screen.set_cell(
                mid_x,
                y,
                marker,
                if is_cur {
                    ColorAttr::from_fg_bg(14, div_attr.bg())
                } else {
                    div_attr
                },
            );

            // Right pane
            for x in (mid_x + 1)..w {
                screen.set_cell(x, y, ' ', r_attr);
            }
            let rnum = drow
                .right_line
                .map(|n| format!("{n:>4} "))
                .unwrap_or_else(|| "     ".into());
            screen.write_str(mid_x + 1, y, &rnum, if is_cur { cur_attr } else { lnum_attr });
            let rtxt: String = drow
                .right_text
                .chars()
                .skip(state.scroll_left)
                .take(right_pane_w)
                .collect();
            screen.write_str(mid_x + 6, y, &rtxt, r_attr);
        } else {
            for x in 0..w {
                screen.set_cell(x, y, ' ', eq_attr);
            }
            screen.set_cell(mid_x, y, '│', div_attr);
        }
    }
    screen.cursor_pos = None;
}
