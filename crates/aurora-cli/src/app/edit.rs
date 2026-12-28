// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

use super::*;

impl AuroraApp {
    pub(super) fn handle_edit_key(&mut self, key: &str, ch: Option<char>) {
        self.sync_active_cursor();
        let Some(top) = self.host.wm.top_window() else { return };
        let Some(cid) = self.host.wm.get(top).and_then(|w| w.cursor_id) else { return };
        let Some(bid) = self.host.wm.get(top).and_then(|w| w.buf_id) else { return };
        let max_row = self.vm.buffers.get(bid).map(|b| b.line_count()).unwrap_or(1);
        let page = self.host.wm.get(top).map(|w| w.client_rect().height().max(1) as isize).unwrap_or(20);
        let pos = self.vm.buffers.cursor(cid).map(|c| c.pos).unwrap_or(Position::new(1, 1));
        let insert_mode = self.vm.buffers.cursor(cid).map(|c| c.insert_mode).unwrap_or(true);
        let settings = self
            .host
            .wm
            .get(top)
            .map(|w| w.settings.clone())
            .unwrap_or_default();
        let hex_nibble = self.host.wm.get(top).and_then(|w| w.hex_nibble);
        let old_vt = self.host.wm.get(top).map(|w| w.view_top).unwrap_or(1);
        let undo_before = self.vm.buffers.get(bid).map(|b| b.undo.undo_count()).unwrap_or(0);

        // Split Hex View nibble-editing mode: Tab/Shift+Tab toggles pane, 0-9A-F edits raw bytes directly!
        if settings.hex_view && key == "<tab>" || (settings.hex_view && key == "<shift tab>") {
            if let Some(w) = self.host.wm.get_mut(top) {
                w.hex_nibble = if w.hex_nibble.is_some() { None } else { Some(0) };
                let in_hex = w.hex_nibble.is_some();
                self.set_status(if in_hex { "Hex pane focus (0-9A-F to edit)" } else { "Text pane focus" });
            }
            return;
        }
        if settings.hex_view
            && let Some(nib_hi) = hex_nibble
            && let Some(c) = ch
            && let Some(digit) = c.to_digit(16)
        {
            let col_0 = pos.col.saturating_sub(1);
            let cur_byte = self
                .vm
                .buffers
                .get(bid)
                .and_then(|b| b.line(pos.row))
                .map(|l| {
                    if let Some(raw) = &l.raw_bytes {
                        raw.get(col_0).copied().unwrap_or(0x20)
                    } else {
                        l.text
                            .chars()
                            .nth(col_0)
                            .and_then(aurora_core::char_to_cp437)
                            .unwrap_or(0x20)
                    }
                })
                .unwrap_or(0x20);
            let new_byte = if nib_hi == 0 {
                ((digit as u8) << 4) | (cur_byte & 0x0F)
            } else {
                (cur_byte & 0xF0) | (digit as u8)
            };
            if let Some(b) = self.vm.buffers.get_mut(bid) {
                b.set_raw_byte(pos.row, col_0, new_byte);
            }
            if nib_hi == 0 {
                if let Some(w) = self.host.wm.get_mut(top) {
                    w.hex_nibble = Some(1);
                }
            } else {
                if let Some(w) = self.host.wm.get_mut(top) {
                    w.hex_nibble = Some(0);
                }
                if let Some(cu) = self.vm.buffers.cursor_mut(cid) {
                    cu.move_to(pos.row, pos.col + 1);
                }
            }
            self.ensure_cursor_visible();
            return;
        }

        // Two-key prefix chords (`<ctrl k>`, `<ctrl o>`, `<ctrl q>`)
        if matches!(key, "<ctrl k>" | "<ctrl o>" | "<ctrl q>") {
            self.pending_prefix = Some(key.to_string());
            self.set_status(&format!("{key} ..."));
            return;
        }

        match key {
            "<up>" => {
                if self.line_draw != LineDrawStyle::Off {
                    self.draw_line_step(bid, cid, DrawDir::Up);
                } else {
                    let target = self
                        .vm
                        .buffers
                        .get(bid)
                        .map(|b| b.prev_visible_row(pos.row))
                        .unwrap_or_else(|| pos.row.saturating_sub(1).max(1));
                    if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                        c.move_to(target, pos.col);
                    }
                }
            }
            "<down>" => {
                if self.line_draw != LineDrawStyle::Off {
                    self.draw_line_step(bid, cid, DrawDir::Down);
                } else {
                    let target = self
                        .vm
                        .buffers
                        .get(bid)
                        .map(|b| b.next_visible_row(pos.row))
                        .unwrap_or_else(|| (pos.row + 1).min(max_row));
                    if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                        c.move_to(target, pos.col);
                    }
                }
            }
            "<left>" => {
                if self.line_draw != LineDrawStyle::Off {
                    self.draw_line_step(bid, cid, DrawDir::Left);
                } else if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                    c.move_rel(0, -1, max_row);
                }
            }
            "<right>" => {
                if self.line_draw != LineDrawStyle::Off {
                    self.draw_line_step(bid, cid, DrawDir::Right);
                } else if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                    c.move_rel(0, 1, max_row);
                }
            }
            "<ctrl left>" => {
                // Exact user requirement: Ctrl+Left moves 5 characters left inside the editor!
                if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                    c.move_to(pos.row, pos.col.saturating_sub(5).max(1));
                }
            }
            "<ctrl right>" => {
                // Exact user requirement: Ctrl+Right moves 5 characters right inside the editor!
                if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                    c.move_to(pos.row, pos.col + 5);
                }
            }
            "<ctrl up>" => {
                if let Some(w) = self.host.wm.get_mut(top) {
                    w.view_top = w.view_top.saturating_sub(1).max(1);
                }
            }
            "<ctrl down>" => {
                if let Some(w) = self.host.wm.get_mut(top) {
                    w.view_top = (w.view_top + 1).min(max_row);
                }
            }
            "<ctrl f9>" => {
                // `KBD.AML` L15: adjustrow 1 — scroll cursor line to top of viewport
                if let Some(w) = self.host.wm.get_mut(top) {
                    w.view_top = pos.row.max(1);
                }
            }
            "<ctrl f10>" => {
                // `KBD.AML` L16: adjustrow (getviewrows) — scroll cursor line to bottom of viewport
                if let Some(w) = self.host.wm.get_mut(top) {
                    let vis_rows = w.client_rect().height().max(1) as usize;
                    w.view_top = pos.row.saturating_sub(vis_rows.saturating_sub(1)).max(1);
                }
            }
            "<center>" | "<ctrl alt c>" => {
                // `KBD.AML` L14: adjustrow — center cursor line vertically in viewport
                if let Some(w) = self.host.wm.get_mut(top) {
                    let vis_rows = w.client_rect().height().max(1) as usize;
                    w.view_top = pos.row.saturating_sub(vis_rows / 2).max(1);
                }
            }
            "<shift f10>" => {
                // `KBD.AML` L350: compilemacro2 (getbufname) — syntax-check active AML buffer
                self.compile_active_buffer_aml();
                return;
            }
            "<shift f11>" => {
                // `KBD.AML` L351: runmacro2 (getbufname) — run active AML buffer
                self.run_active_buffer_aml();
                return;
            }
            "<shift left>" | "<shift right>" | "<shift up>" | "<shift down>" | "<shift home>"
            | "<shift end>" | "<shift pgup>" | "<shift pgdn>" | "<ctrl shift left>"
            | "<ctrl shift right>" | "<ctrl shift home>" | "<ctrl shift end>"
            | "<ctrl shift pgup>" | "<ctrl shift pgdn>" => {
                if self.vm.buffers.current_mark_id().is_none() {
                    let before = self.vm.buffers.current_mark_for_buf(bid);
                    self.vm.buffers.start_mark(bid, MarkType::Stream, pos);
                    self.record_mark_undo(bid, before);
                }
                match key {
                    "<shift left>" => {
                        if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                            c.move_rel(0, -1, max_row);
                        }
                    }
                    "<shift right>" => {
                        if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                            c.move_rel(0, 1, max_row);
                        }
                    }
                    "<shift up>" => {
                        if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                            c.move_rel(-1, 0, max_row);
                        }
                    }
                    "<shift down>" => {
                        if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                            c.move_rel(1, 0, max_row);
                        }
                    }
                    "<shift home>" => {
                        if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                            c.move_to(pos.row, 1);
                        }
                    }
                    "<shift end>" => {
                        let len = self
                            .vm
                            .buffers
                            .get(bid)
                            .and_then(|b| b.line(pos.row))
                            .map(|l| l.char_len())
                            .unwrap_or(0);
                        if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                            c.move_to(pos.row, len + 1);
                        }
                    }
                    "<shift pgup>" => {
                        if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                            c.move_rel(-page, 0, max_row);
                        }
                    }
                    "<shift pgdn>" => {
                        if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                            c.move_rel(page, 0, max_row);
                        }
                    }
                    "<ctrl shift left>" => {
                        if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                            c.move_to(pos.row, pos.col.saturating_sub(5).max(1));
                        }
                    }
                    "<ctrl shift right>" => {
                        if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                            c.move_to(pos.row, pos.col + 5);
                        }
                    }
                    "<ctrl shift home>" => {
                        let vt = self.host.wm.get(top).map(|w| w.view_top).unwrap_or(1);
                        if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                            c.move_to(vt, 1);
                        }
                    }
                    "<ctrl shift end>" => {
                        let vb = self
                            .host
                            .wm
                            .get(top)
                            .map(|w| (w.view_top + w.client_rect().height().max(1) as usize - 1).min(max_row))
                            .unwrap_or(max_row);
                        if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                            c.move_to(vb, 1);
                        }
                    }
                    "<ctrl shift pgup>" => {
                        if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                            c.move_to(1, 1);
                        }
                    }
                    "<ctrl shift pgdn>" => {
                        if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                            c.move_to(max_row, 1);
                        }
                    }
                    _ => {}
                }
            }
            "<home>" => {
                if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                    c.move_to(pos.row, 1);
                }
            }
            "<end>" => {
                let len = self
                    .vm
                    .buffers
                    .get(bid)
                    .and_then(|b| b.line(pos.row))
                    .map(|l| l.char_len())
                    .unwrap_or(0);
                if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                    c.move_to(pos.row, len + 1);
                }
            }
            "<ctrl home>" => {
                let vt = self.host.wm.get(top).map(|w| w.view_top).unwrap_or(1);
                if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                    c.move_to(vt, 1);
                }
            }
            "<ctrl end>" => {
                let vb = self
                    .host
                    .wm
                    .get(top)
                    .map(|w| (w.view_top + w.client_rect().height().max(1) as usize - 1).min(max_row))
                    .unwrap_or(max_row);
                if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                    c.move_to(vb, 1);
                }
            }
            "<ctrl pgup>" => {
                if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                    c.move_to(1, 1);
                }
            }
            "<ctrl pgdn>" => {
                if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                    c.move_to(max_row, 1);
                }
            }
            "<f7>" => {
                let cols = self.host.wm.get(top).map(|w| w.client_rect().width().max(1) as usize).unwrap_or(40);
                if let Some(w) = self.host.wm.get_mut(top) {
                    w.view_left = w.view_left.saturating_sub(cols.saturating_sub(1)).max(1);
                }
            }
            "<f8>" => {
                let cols = self.host.wm.get(top).map(|w| w.client_rect().width().max(1) as usize).unwrap_or(40);
                if let Some(w) = self.host.wm.get_mut(top) {
                    w.view_left += cols.saturating_sub(1);
                }
            }
            "<pgup>" => {
                if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                    c.move_rel(-page, 0, max_row);
                }
            }
            "<pgdn>" => {
                if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                    c.move_rel(page, 0, max_row);
                }
            }
            "<ins>" => {
                if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                    c.insert_mode = !c.insert_mode;
                    let im = c.insert_mode;
                    if let Some(w) = self.host.wm.get_mut(top) {
                        w.settings.insert_mode = im;
                    }
                }
            }
            "<enter>" => {
                // `EXT.AML` L1768-1773: terminate word for `*`-delimited translation at EOL on Enter
                let line_len = self
                    .vm
                    .buffers
                    .get(bid)
                    .and_then(|b| b.line(pos.row))
                    .map(|l| l.char_len())
                    .unwrap_or(0);
                if settings.translate && !self.translations.is_empty() && line_len > 0 && pos.col > line_len {
                    self.try_expand_translation(bid, cid, pos, true);
                }
                let pos = self.vm.buffers.cursor(cid).map(|c| c.pos).unwrap_or(pos);
                let enter_mode = if insert_mode {
                    self.config.enter_ins
                } else {
                    self.config.enter_ovl
                };
                let indent = if settings.autoindent {
                    self.vm
                        .buffers
                        .get(bid)
                        .and_then(|b| b.line(pos.row))
                        .map(|l| leading_whitespace(&l.text))
                        .unwrap_or_default()
                } else {
                    " ".repeat(self.config.lmargin.saturating_sub(1))
                };
                match enter_mode {
                    'i' => {
                        // Insert blank line below without splitting trailing text on current line
                        if let Some(b) = self.vm.buffers.get_mut(bid) {
                            b.insert_line_after(pos.row, &indent);
                        }
                        if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                            c.move_to(pos.row + 1, 1 + indent.chars().count());
                        }
                    }
                    'n' => {
                        // Move down to start of next line without modifying text (append only at EOF)
                        let next_row = pos.row + 1;
                        let total = self.vm.buffers.get(bid).map(|b| b.line_count()).unwrap_or(1);
                        if next_row > total
                            && let Some(b) = self.vm.buffers.get_mut(bid)
                        {
                            b.insert_line_after(pos.row, "");
                        }
                        let target_col = self
                            .vm
                            .buffers
                            .get(bid)
                            .and_then(|b| b.line(next_row))
                            .map(|l| {
                                let nb = l.first_non_blank_col();
                                if nb > 0 { nb } else { self.config.lmargin.max(1) }
                            })
                            .unwrap_or(1);
                        if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                            c.move_to(next_row, target_col);
                        }
                    }
                    _ => {
                        // `'s'` Split line at cursor with AutoIndent / LMargin
                        if let Some(b) = self.vm.buffers.get_mut(bid) {
                            b.undo.begin_group();
                            b.split_line(pos.row, pos.col);
                            if !indent.is_empty() {
                                b.insert_text(pos.row + 1, 1, &indent);
                            }
                            b.undo.end_group();
                        }
                        if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                            c.move_to(pos.row + 1, 1 + indent.chars().count());
                        }
                    }
                }
            }
            "<backspace>" => {
                if pos.col > 1 {
                    let only_spaces_before = insert_mode
                        && self.config.tab_opt.to_ascii_lowercase().contains('h')
                        && self
                            .vm
                            .buffers
                            .get(bid)
                            .and_then(|b| b.line(pos.row))
                            .is_some_and(|l| {
                                pos.col - 1 <= l.char_len()
                                    && l.text.chars().take(pos.col - 1).all(|c| c == ' ')
                            });
                    if only_spaces_before {
                        let prev_col = self.config.prev_tab_col(pos.col, &settings);
                        let del_cnt = pos.col.saturating_sub(prev_col).max(1);
                        if let Some(b) = self.vm.buffers.get_mut(bid) {
                            b.delete_chars(pos.row, prev_col, del_cnt);
                        }
                        if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                            c.move_to(pos.row, prev_col);
                        }
                    } else {
                        if !insert_mode && self.config.bak_ovl {
                            // `CONFIG.AML` `BakOvl`: overstrike backspace replaces previous char with space
                            if let Some(b) = self.vm.buffers.get_mut(bid) {
                                b.overlay_text(pos.row, pos.col - 1, " ");
                            }
                        } else if let Some(b) = self.vm.buffers.get_mut(bid) {
                            b.delete_chars(pos.row, pos.col - 1, 1);
                        }
                        if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                            c.move_to(pos.row, pos.col - 1);
                        }
                    }
                } else if pos.row > 1 && self.config.bak_join {
                    let prev_len = self
                        .vm
                        .buffers
                        .get(bid)
                        .and_then(|b| b.line(pos.row - 1))
                        .map(|l| l.char_len())
                        .unwrap_or(0);
                    if let Some(b) = self.vm.buffers.get_mut(bid) {
                        b.join_line(pos.row - 1);
                    }
                    if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                        c.move_to(pos.row - 1, prev_len + 1);
                    }
                }
            }
            "<del>" => {
                let line_len = self
                    .vm
                    .buffers
                    .get(bid)
                    .and_then(|b| b.line(pos.row))
                    .map(|l| l.char_len())
                    .unwrap_or(0);
                if pos.col <= line_len {
                    if let Some(b) = self.vm.buffers.get_mut(bid) {
                        b.delete_chars(pos.row, pos.col, 1);
                    }
                } else if self.config.del_join
                    && let Some(b) = self.vm.buffers.get_mut(bid)
                {
                    b.join_line_at(pos.row, pos.col);
                }
            }
            "<tab>" => {
                if self.template_enabled && self.try_expand_template(bid, cid, pos) {
                    self.ensure_cursor_visible();
                    return;
                }
                let tab_low = self.config.tab_opt.to_ascii_lowercase();
                let ovl_move_only = tab_low.contains('o');
                if tab_low.contains('r') {
                    // `CONFIG.AML` `TabOpt` `'r'`: insert/overlay genuine ASCII 9 (`\t`) character
                    if insert_mode {
                        if let Some(b) = self.vm.buffers.get_mut(bid) {
                            b.insert_text(pos.row, pos.col, "\t");
                        }
                        if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                            c.move_to(pos.row, pos.col + 1);
                        }
                    } else if !ovl_move_only {
                        if let Some(b) = self.vm.buffers.get_mut(bid) {
                            b.overlay_text(pos.row, pos.col, "\t");
                        }
                        if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                            c.move_to(pos.row, pos.col + 1);
                        }
                    } else {
                        let next_col = self.compute_next_tab_col(bid, pos.row, pos.col, &settings);
                        if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                            c.move_to(pos.row, next_col);
                        }
                    }
                } else {
                    let next_col = self.compute_next_tab_col(bid, pos.row, pos.col, &settings);
                    let delta = next_col.saturating_sub(pos.col).max(1);
                    if insert_mode {
                        let spaces = " ".repeat(delta);
                        if let Some(b) = self.vm.buffers.get_mut(bid) {
                            b.insert_text(pos.row, pos.col, &spaces);
                        }
                    } else if !ovl_move_only {
                        let spaces = " ".repeat(delta);
                        if let Some(b) = self.vm.buffers.get_mut(bid) {
                            b.overlay_text(pos.row, pos.col, &spaces);
                        }
                    }
                    if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                        c.move_to(pos.row, pos.col + delta);
                    }
                }
            }
            "<shift tab>" => {
                let prev_col = self.config.prev_tab_col(pos.col, &settings);
                if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                    c.move_to(pos.row, prev_col);
                }
            }
            "<f2>" => {
                if let Some(b) = self.vm.buffers.get_mut(bid) {
                    b.insert_line_above(pos.row, "");
                }
            }
            "<ctrl enter>" => {
                let indent = if settings.autoindent {
                    self.vm
                        .buffers
                        .get(bid)
                        .and_then(|b| b.line(pos.row))
                        .map(|l| leading_whitespace(&l.text))
                        .unwrap_or_default()
                } else {
                    String::new()
                };
                if self.config.ins_above {
                    if let Some(b) = self.vm.buffers.get_mut(bid) {
                        b.insert_line_above(pos.row, &indent);
                    }
                    if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                        c.move_to(pos.row, 1 + indent.chars().count());
                    }
                } else {
                    if let Some(b) = self.vm.buffers.get_mut(bid) {
                        b.insert_line_after(pos.row, &indent);
                    }
                    if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                        c.move_to(pos.row + 1, 1 + indent.chars().count());
                    }
                }
            }
            "<f6>" => {
                if let Some(b) = self.vm.buffers.get_mut(bid) {
                    b.delete_chars(pos.row, pos.col, 32_000);
                }
            }
            "<alt f6>" => {
                if pos.col > 1 {
                    if let Some(b) = self.vm.buffers.get_mut(bid) {
                        b.delete_chars(pos.row, 1, pos.col - 1);
                    }
                    if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                        c.move_to(pos.row, 1);
                    }
                }
            }
            "<f3>" => {
                self.save_current_buffer();
            }
            "<ctrl x>" => {
                self.save_current_buffer();
                self.close_active_window();
                return;
            }
            "<ctrl u>" => {
                let undo_res = self.vm.buffers.get_mut(bid).map(|b| b.undo_with_mark());
                if let Some((maybe_pos, maybe_mark)) = undo_res {
                    if let Some(p) = maybe_pos
                        && let Some(c) = self.vm.buffers.cursor_mut(cid)
                    {
                        c.move_to(p.row, p.col);
                    }
                    if let Some(snap) = maybe_mark {
                        self.vm.buffers.restore_mark_snapshot(bid, snap);
                    } else {
                        self.vm.buffers.clamp_or_clear_stale_marks(bid);
                    }
                }
            }
            "<ctrl y>" => {
                let redo_res = self.vm.buffers.get_mut(bid).map(|b| b.redo_with_mark());
                if let Some((maybe_pos, maybe_mark)) = redo_res {
                    if let Some(p) = maybe_pos
                        && let Some(c) = self.vm.buffers.cursor_mut(cid)
                    {
                        c.move_to(p.row, p.col);
                    }
                    if let Some(snap) = maybe_mark {
                        self.vm.buffers.restore_mark_snapshot(bid, snap);
                    } else {
                        self.vm.buffers.clamp_or_clear_stale_marks(bid);
                    }
                }
            }
            "<ctrl backspace>" => {
                if let Some(b) = self.vm.buffers.get_mut(bid) {
                    b.delete_line(pos.row);
                    let new_max = b.line_count();
                    if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                        c.move_to(pos.row.min(new_max), 1);
                    }
                }
            }
            "<ctrl t>" => {
                // Delete right word (`KBD.AML`: `delword`)
                if let Some(line) = self.vm.buffers.get(bid).and_then(|b| b.line(pos.row)).map(|l| l.text.clone()) {
                    let chars: Vec<char> = line.chars().collect();
                    let start = pos.col.saturating_sub(1).min(chars.len());
                    if start < chars.len() {
                        let mut end = start;
                        if chars[end].is_whitespace() {
                            while end < chars.len() && chars[end].is_whitespace() {
                                end += 1;
                            }
                        } else {
                            while end < chars.len() && (chars[end].is_alphanumeric() || chars[end] == '_') {
                                end += 1;
                            }
                            if end == start {
                                end += 1;
                            }
                            while end < chars.len() && chars[end].is_whitespace() {
                                end += 1;
                            }
                        }
                        if let Some(b) = self.vm.buffers.get_mut(bid) {
                            b.delete_chars(pos.row, pos.col, end - start);
                        }
                    } else if let Some(b) = self.vm.buffers.get_mut(bid) {
                        b.join_line(pos.row);
                    }
                }
            }
            "<alt s>" => {
                let indent = if settings.autoindent {
                    self.vm
                        .buffers
                        .get(bid)
                        .and_then(|b| b.line(pos.row))
                        .map(|l| leading_whitespace(&l.text))
                        .unwrap_or_default()
                } else {
                    String::new()
                };
                if let Some(b) = self.vm.buffers.get_mut(bid) {
                    b.undo.begin_group();
                    b.split_line(pos.row, pos.col);
                    if !indent.is_empty() {
                        b.insert_text(pos.row + 1, 1, &indent);
                    }
                    b.undo.end_group();
                }
            }
            "<alt j>" => {
                if let Some(b) = self.vm.buffers.get_mut(bid) {
                    b.join_line_at(pos.row, pos.col);
                }
            }
            "<alt 4>" => {
                if let Some(b) = self.vm.buffers.get_mut(bid) {
                    let txt = b.get_text(pos.row, 1, None);
                    b.insert_line_after(pos.row, txt);
                }
            }
            "<alt 5>" => {
                if let Some(b) = self.vm.buffers.get_mut(bid) {
                    b.swap_lines(pos.row);
                }
            }
            "<alt 6>" => {
                // Center current line within LMargin..RMargin
                let mut m = aurora_buffer::Mark::new(
                    aurora_core::MarkId::new(0),
                    bid,
                    MarkType::Line,
                    Position::new(pos.row, 1),
                );
                m.extending = false;
                if let Some(b) = self.vm.buffers.get_mut(bid) {
                    b.justify_block(&m, JustifyMode::Center, self.config.lmargin, self.config.rmargin);
                }
            }
            "<alt f1>" => {
                // Toggle line comment using active syntax's EOL comment prefix (`//` fallback)
                self.toggle_comment_line(top, bid, pos.row);
            }
            "<ctrl [>" => {
                self.pending_literal = true;
                self.set_status("Enter literal key...");
                return;
            }
            "<ctrl \\>" => {
                self.highlight_word_at_cursor();
            }
            "<ctrl w>" => {
                self.toggle_window_setting('L');
            }
            "<alt i>" => {
                self.open_prompt(PromptKind::OpenAndInsert, "Open and Insert file:", "", "open");
            }
            "<alt n>" => {
                let cur = self.vm.buffers.current().map(|b| b.name.clone()).unwrap_or_default();
                self.open_prompt(PromptKind::RenameBuffer, "Rename buffer to:", &cur, "save");
            }
            "<ctrl del>" => {
                self.cycle_edit_file(true);
                return;
            }
            "<ctrl ins>" => {
                // If a block is marked, copy to clipboard; otherwise Prev File (`MENU.AML`)
                if self.vm.buffers.current_mark_id().is_some() {
                    self.clip_copy_or_cut(false, false, false);
                } else {
                    self.cycle_edit_file(false);
                    return;
                }
            }
            // --- Named Multi-Clipboard keys (`MENU.AML` -> `editClip`) ---
            "<grey+>" => self.clip_copy_or_cut(false, false, false),
            "<ctrl grey+>" => self.clip_copy_or_cut(false, true, false),
            "<grey->" | "<shift del>" => self.clip_copy_or_cut(true, false, false),
            "<ctrl grey->" => self.clip_copy_or_cut(true, true, false),
            "<grey*>" | "<shift ins>" => self.clip_paste(false, false),
            "<ctrl grey*>" => self.clip_paste(true, false),
            "<ctrl grey/>" => self.clip_clear(),
            "<ctrl c>" => self.copy_active_window(),
            "<ctrl v>" => self.open_prompt(PromptKind::MacroExpression, "Macro Expression:", "", "eval"),
            // --- Print keys ---
            "<ctrl p>" => self.print_active_buffer(false),
            "<alt p>" => self.print_active_buffer(true),
            // --- Bookmarks (`KBD.AML`) ---
            "<ctrl 2>" => self.quick_bookmark(),
            "<ctrl 6>" => self.cycle_bookmark(),
            // --- Fold keys (`KBD.AML` & `MENU.AML` -> `editFold`) ---
            "<alt 8>" => self.fold_next_line(true),
            "<alt 9>" => self.fold_next_line(false),
            "<alt \\>" => self.fold_toggle_at_cursor(),
            "<alt g>" => self.fold_remove_at_cursor(),
            "<alt f>" => self.fold_marked_block(false),
            "<alt [>" => self.fold_all_action("o"),
            "<alt ]>" => self.fold_all_action("c"),
            "<alt 0>" => self.fold_all_action("d"),
            "<alt 7>" => self.goto_next_fold(),
            // --- Search & Navigation ---
            "<f5>" | "<ctrl f>" => {
                self.open_find_dialog();
            }
            "<ctrl l>" => {
                let q = self.last_search.clone();
                if q.is_empty() {
                    self.open_find_dialog();
                } else {
                    self.run_search_with_opts(&q, self.search_opts);
                }
            }
            "<ctrl shift l>" => {
                let q = self.last_search.clone();
                if q.is_empty() {
                    self.open_find_dialog();
                } else {
                    let mut rev_opts = self.search_opts;
                    rev_opts.reverse = !rev_opts.reverse;
                    self.run_search_with_opts(&q, rev_opts);
                }
            }
            "<ctrl g>" => {
                self.open_replace_dialog();
            }
            "<ctrl i>" => {
                self.open_prompt(PromptKind::IncrementalSearch, "I-Search: ", "", "search");
            }
            "<ctrl h>" => {
                let q = self.last_search.clone();
                if q.is_empty() {
                    self.open_prompt(PromptKind::Search, "Find: ", "", "search");
                } else {
                    self.open_find_occurrences_popup(&q);
                }
            }
            "<ctrl alt f>" => {
                let q = self.last_search.clone();
                self.open_prompt(PromptKind::CountOccurrences, "Count occurrences of:", &q, "search");
            }
            "<alt f5>" => self.start_repkey_capture(),
            "<ctrl shift o>" => self.open_word_at_cursor(),
            "<ctrl space>" => self.complete_word_at_cursor(),
            "<ctrl alt up>" => {
                if let Some(b) = self.vm.buffers.get(bid) {
                    let target = find_prev_paragraph(b, pos.row);
                    if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                        c.move_to(target, 1);
                    }
                    self.set_status(&format!("Previous paragraph: L{target}"));
                }
            }
            "<ctrl alt down>" => {
                if let Some(b) = self.vm.buffers.get(bid) {
                    let target = find_next_paragraph(b, pos.row);
                    if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                        c.move_to(target, 1);
                    }
                    self.set_status(&format!("Next paragraph: L{target}"));
                }
            }
            "<ctrl j>" => {
                self.open_prompt(PromptKind::GotoLine, "Go to line (+/-N or N): ", "", "goto");
            }
            "<ctrl b>" => {
                self.goto_block_boundary(true);
            }
            "<alt f3>" | "<ctrl ]>" => {
                self.run_goto_match();
            }
            "<alt f7>" => {
                self.run_goto_error();
            }
            // --- Mark & Block ---
            "<alt l>" => self.handle_mark_toggle(bid, MarkType::Line, pos),
            "<alt b>" => self.handle_mark_toggle(bid, MarkType::Column, pos),
            "<alt a>" => self.handle_mark_toggle(bid, MarkType::Char, pos),
            "<alt 1>" => self.mark_word_at_cursor(bid, pos),
            "<alt 2>" => self.mark_to_eol(bid, pos),
            "<alt 3>" => self.mark_paragraph_at_cursor(bid, pos),
            "<alt u>" => {
                let before = self.vm.buffers.current_mark_for_buf(bid);
                if let Some(mid) = self.vm.buffers.current_mark_id() {
                    self.vm.buffers.destroy_mark(mid);
                    self.record_mark_undo(bid, before);
                    self.set_status("Unmarked");
                }
            }
            "<alt c>" => {
                if let Some(mid) = self.vm.buffers.current_mark_id() {
                    let is_line = self.vm.buffers.mark(mid).is_some_and(|m| m.kind == MarkType::Line);
                    let dest = if is_line && self.config.ins_above {
                        Position::new(pos.row.saturating_sub(1), pos.col)
                    } else {
                        pos
                    };
                    let _ = self.vm.buffers.copy_block(mid, bid, dest, false);
                    self.set_status("Block copied");
                } else if self.config.copy_line {
                    // `CONFIG.AML` `CopyLine`: copyblock without mark duplicates current line!
                    if let Some(b) = self.vm.buffers.get_mut(bid) {
                        let line = b.get_text(pos.row, 1, None);
                        if self.config.ins_above {
                            b.insert_line_above(pos.row, line);
                        } else {
                            b.insert_line_after(pos.row, line);
                        }
                    }
                    self.set_status("Line duplicated (CopyLine)");
                }
            }
            "<alt m>" => {
                if let Some(mid) = self.vm.buffers.current_mark_id() {
                    let is_line = self.vm.buffers.mark(mid).is_some_and(|m| m.kind == MarkType::Line);
                    let dest = if is_line && self.config.ins_above {
                        Position::new(pos.row.saturating_sub(1), pos.col)
                    } else {
                        pos
                    };
                    let _ = self.vm.buffers.move_block(mid, bid, dest);
                    self.set_status("Block moved");
                }
            }
            "<alt o>" => {
                if let Some(mid) = self.vm.buffers.current_mark_id() {
                    let _ = self.vm.buffers.copy_block(mid, bid, pos, true);
                    self.set_status("Block copied over");
                }
            }
            "<ctrl m>" => {
                if let Some(mid) = self.vm.buffers.current_mark_id() {
                    let _ = self.vm.buffers.move_block_over(mid, bid, pos);
                    self.set_status("Block moved over");
                }
            }
            "<alt d>" => {
                if let Some(m) = self
                    .vm
                    .buffers
                    .current_mark_id()
                    .and_then(|id| self.vm.buffers.mark(id))
                    .cloned()
                {
                    let before = self.vm.buffers.current_mark_for_buf(m.buf_id);
                    if let Some(b) = self.vm.buffers.get_mut(m.buf_id) {
                        b.undo.begin_group();
                        b.delete_block(&m);
                        b.undo.record(aurora_buffer::UndoOp::MarkSnapshot {
                            before,
                            after: None,
                        });
                        b.undo.end_group();
                    }
                    self.vm.buffers.destroy_mark(m.id);
                    self.set_status("Block deleted");
                } else if self.config.del_line {
                    // `CONFIG.AML` `DelLine`: deleteblock without mark deletes current line!
                    if let Some(b) = self.vm.buffers.get_mut(bid) {
                        b.delete_line(pos.row);
                    }
                    self.set_status("Line deleted (DelLine)");
                }
            }
            "<shift f7>" => {
                if let Some(m) = self.vm.buffers.current_mark_id().and_then(|id| self.vm.buffers.mark(id)).cloned()
                    && let Some(b) = self.vm.buffers.get_mut(bid) {
                        b.shift_block(&m, -1);
                    }
            }
            "<shift f8>" => {
                if let Some(m) = self.vm.buffers.current_mark_id().and_then(|id| self.vm.buffers.mark(id)).cloned()
                    && let Some(b) = self.vm.buffers.get_mut(bid) {
                        b.shift_block(&m, 1);
                    }
            }
            "<alt r>" => self.reformat_block(false),
            "<alt y>" => self.reformat_block(true),
            "<alt h>" => self.toggle_window_setting('H'),
            _ => {
                if let Some(c_char) = ch {
                    let is_delim = c_char.is_whitespace()
                        || matches!(c_char, ',' | '.' | ';' | ':' | '!' | '?' | ')' | ']' | '}');
                    // 1. Delimiter-triggered `TRAN.AML` (`word*` suffix) BEFORE inserting delimiter
                    if is_delim && settings.translate && !self.translations.is_empty()
                        && self.try_expand_translation(bid, cid, pos, true)
                    {
                        let new_pos = self.vm.buffers.cursor(cid).map(|c| c.pos).unwrap_or(pos);
                        let s = c_char.to_string();
                        if let Some(b) = self.vm.buffers.get_mut(bid) {
                            b.insert_text(new_pos.row, new_pos.col, &s);
                        }
                        if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                            c.move_to(new_pos.row, new_pos.col + 1);
                        }
                        self.ensure_cursor_visible();
                        return;
                    }

                    let s = c_char.to_string();
                    let closing_pair = if settings.match_char && insert_mode {
                        match c_char {
                            '(' => Some(')'),
                            '[' => Some(']'),
                            '{' => Some('}'),
                            _ => None,
                        }
                    } else {
                        None
                    };
                    if let Some(b) = self.vm.buffers.get_mut(bid) {
                        if let Some(cl) = closing_pair {
                            let pair = format!("{c_char}{cl}");
                            b.insert_text(pos.row, pos.col, &pair);
                        } else if insert_mode {
                            b.insert_text(pos.row, pos.col, &s);
                        } else {
                            b.overlay_text(pos.row, pos.col, &s);
                        }
                    }
                    if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                        c.move_to(pos.row, pos.col + 1);
                    }
                    // 2. Immediate `TRAN.AML` expansion (entries without `*` suffix) right after typing final char!
                    if !is_delim && settings.translate && !self.translations.is_empty() {
                        let after_pos = Position::new(pos.row, pos.col + 1);
                        self.try_expand_translation(bid, cid, after_pos, false);
                    }
                    // Word Wrap (`W`) and Live Word Wrap (`L`) at `RMargin`
                    if settings.word_wrap || settings.live_word_wrap {
                        self.apply_word_wrap_if_needed(bid, cid, settings.live_word_wrap);
                    }
                } else if let Some(Err(e)) = self.vm.dispatch_aml_key("edit", key, &mut self.host) {
                    self.set_status(&format!("AML key error: {e}"));
                }
            }
        }

        // Extend active mark automatically when moving cursor
        if let Some(mid) = self.vm.buffers.current_mark_id()
            && let Some(new_pos) = self.vm.buffers.cursor(cid).map(|c| c.pos)
            && let Some(m) = self.vm.buffers.mark_mut(mid)
            && m.buf_id == bid && m.extending
        {
            m.end = new_pos;
        }
        // Attach pre/post cursor position to any newly created undo group (`USER.DOX` L1531)
        if !matches!(key, "<ctrl u>" | "<ctrl y>")
            && let Some(new_pos) = self.vm.buffers.cursor(cid).map(|c| c.pos)
            && let Some(b) = self.vm.buffers.get_mut(bid)
            && b.undo.undo_count() > undo_before
        {
            b.attach_cursor_to_last_undo(pos, new_pos);
        }
        self.ensure_cursor_visible();
        // Synchronized Scrolling (`Synch`): mirror scroll delta to other synced Edit windows!
        if settings.sync_scroll
            && let Some(new_vt) = self.host.wm.get(top).map(|w| w.view_top)
            && new_vt != old_vt
        {
            let delta = new_vt as isize - old_vt as isize;
            let ids: Vec<WinId> = self.host.wm.z_order_ids().to_vec();
            for wid in ids {
                if wid != top
                    && let Some(w) = self.host.wm.get_mut(wid)
                    && w.kind == WindowKind::Edit
                    && w.settings.sync_scroll
                {
                    w.view_top = (w.view_top as isize + delta).max(1) as usize;
                }
            }
        }
    }

    pub(super) fn try_expand_translation(
        &mut self,
        bid: aurora_core::BufId,
        cid: aurora_core::CursId,
        pos: Position,
        on_delim: bool,
    ) -> bool {
        let Some(line_text) = self.vm.buffers.get(bid).and_then(|b| b.line(pos.row)).map(|l| l.text.clone()) else {
            return false;
        };
        let chars: Vec<char> = line_text.chars().collect();
        let end = (pos.col.saturating_sub(1)).min(chars.len());
        let mut start = end;
        while start > 0 && !chars[start - 1].is_whitespace() {
            start -= 1;
        }
        let word: String = chars[start..end].iter().collect();
        if word.is_empty() {
            return false;
        }
        let replacement = if on_delim {
            self.translations
                .delimited
                .get(&word)
                .or_else(|| self.translations.immediate.get(&word))
                .cloned()
        } else {
            self.translations.immediate.get(&word).cloned()
        };
        if let Some(replacement) = replacement {
            let word_len = end - start;
            if let Some(b) = self.vm.buffers.get_mut(bid) {
                b.undo.begin_group();
                b.delete_chars(pos.row, start + 1, word_len);
                b.insert_text(pos.row, start + 1, &replacement);
                b.undo.end_group();
            }
            if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                c.move_to(pos.row, start + 1 + replacement.chars().count());
            }
            return true;
        }
        // Built-in `TRAN.AML` macro translations (`dt` -> timestamp, `bip*` -> beep)
        let macro_key = if on_delim {
            format!("{word}*")
        } else {
            word.clone()
        };
        if self.translations.macro_funcs.contains(&macro_key) {
            let word_len = end - start;
            if word.eq_ignore_ascii_case("dt") {
                let stamp = format_datetime_stamp(&self.config);
                if let Some(b) = self.vm.buffers.get_mut(bid) {
                    b.undo.begin_group();
                    b.delete_chars(pos.row, start + 1, word_len);
                    b.insert_text(pos.row, start + 1, &stamp);
                    b.undo.end_group();
                }
                if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                    c.move_to(pos.row, start + 1 + stamp.chars().count());
                }
                return true;
            } else if word.eq_ignore_ascii_case("bip") {
                self.set_status("Beep! (TRAN.AML bip*)");
                return true;
            }
        }
        false
    }

    /// Authentic Aurora/32 two-press marking (`DOC/FUNCTION.DOX` `markline`/`markcolumn`/`markchar`):
    /// - 1st press: opens mark at cursor (`extending = true`, cursor movement resizes it).
    /// - 2nd press: fixes end at cursor and CLOSES mark (`extending = false`, cursor can move freely for Alt+C/M/D).
    /// - Press on closed mark of same type: adjusts end boundary to cursor (stays closed).
    pub(super) fn record_mark_undo(&mut self, bid: aurora_core::BufId, before: Option<aurora_buffer::Mark>) {
        let after = self.vm.buffers.current_mark_for_buf(bid);
        if before != after
            && let Some(b) = self.vm.buffers.get_mut(bid)
        {
            b.undo.record(aurora_buffer::UndoOp::MarkSnapshot { before, after });
        }
    }

    pub(super) fn handle_mark_toggle(&mut self, bid: aurora_core::BufId, kind: MarkType, pos: Position) {
        let before = self.vm.buffers.current_mark_for_buf(bid);
        let label = match kind {
            MarkType::Line => "Line",
            MarkType::Column => "Column",
            MarkType::Char => "Char",
            MarkType::Stream => "Stream",
        };
        if let Some(mid) = self.vm.buffers.current_mark_id() {
            let same = self
                .vm
                .buffers
                .mark(mid)
                .map(|m| (m.buf_id == bid && m.kind == kind, m.extending));
            if let Some((true, true)) = same {
                // 2nd press on an open mark -> close it!
                if let Some(m) = self.vm.buffers.mark_mut(mid) {
                    m.end = pos;
                    m.extending = false;
                }
                self.record_mark_undo(bid, before);
                self.set_status(&format!("{label} mark closed"));
                return;
            }
            if let Some((true, false)) = same {
                // Mark already closed -> adjust nearest boundary to current cursor, keep closed
                if let Some(m) = self.vm.buffers.mark_mut(mid) {
                    match kind {
                        MarkType::Line => {
                            let top = m.top();
                            let bot = m.bottom();
                            if pos.row < top {
                                m.anchor.row = pos.row;
                                m.end.row = bot;
                            } else {
                                m.anchor.row = top;
                                m.end.row = pos.row;
                            }
                        }
                        _ => {
                            m.end = pos;
                        }
                    }
                }
                self.record_mark_undo(bid, before);
                self.set_status(&format!("{label} mark adjusted"));
                return;
            }
            // Different kind or buffer -> replace old mark
            self.vm.buffers.destroy_mark(mid);
        }
        self.vm.buffers.start_mark(bid, kind, pos);
        self.record_mark_undo(bid, before);
        self.set_status(&format!("{label} mark opened"));
    }

    pub(super) fn open_window_list_popup(&mut self, action: PopupAction, title: &str) {
        let mut entries = Vec::new();
        for &wid in self.host.wm.z_order_ids().iter().rev() {
            if let Some(w) = self.host.wm.get(wid) {
                let kind_tag = match w.kind {
                    WindowKind::FileManager => "[FMGR]",
                    WindowKind::Edit => "[EDIT]",
                    WindowKind::Prompt => "[PRMT]",
                    WindowKind::Dialog => "[DLG] ",
                };
                entries.push(PopupEntry {
                    label: format!("{kind_tag} {}", w.title),
                    payload: wid.as_u32().to_string(),
                });
            }
        }
        self.popup = Some(ActivePopup {
            action,
            list: PopupList::new(title, entries, "Enter:Select  Esc:Cancel"),
        });
    }

    pub(super) fn open_find_occurrences_popup(&mut self, query: &str) {
        let mut opts = self.search_opts;
        opts.reverse = false;
        let mark_bound = if self.search_block_only {
            self.vm
                .buffers
                .current_mark_id()
                .and_then(|id| self.vm.buffers.mark(id))
                .cloned()
        } else {
            None
        };
        let hits = self
            .vm
            .buffers
            .current()
            .and_then(|b| b.find_all_with_folds(query, opts, mark_bound.as_ref(), self.search_skip_folds).ok())
            .unwrap_or_default();
        let entries: Vec<PopupEntry> = hits
            .into_iter()
            .map(|m| {
                let text = self
                    .vm
                    .buffers
                    .current()
                    .map(|b| b.get_text(m.row, 1, None))
                    .unwrap_or_default();
                PopupEntry {
                    label: format!("{:>5}:{:<3} {}", m.row, m.col, text.trim()),
                    payload: format!("{}:{}", m.row, m.col),
                }
            })
            .collect();
        let count = entries.len();
        self.popup = Some(ActivePopup {
            action: PopupAction::FindOccurrences,
            list: PopupList::new(
                format!("Occurrences of '{query}' ({count})"),
                entries,
                "Enter:Jump  Esc:Close",
            ),
        });
    }

    pub(super) fn open_scan_results_popup(&mut self, pattern: &str) {
        let root = self
            .host
            .wm
            .top_window()
            .and_then(|wid| self.fmgr_windows.get(&wid))
            .map(|fm| fm.dir.clone())
            .unwrap_or_else(|| self.start_dir.clone());
        let mut flags = String::new();
        if self.search_opts.ignore_case {
            flags.push('i');
        }
        if self.search_opts.regexp {
            flags.push('x');
        }
        if self.search_opts.whole_word {
            flags.push('w');
        }
        let hits = scan_directory(&root, pattern, &flags, 200);
        let count = hits.len();
        let entries: Vec<PopupEntry> = hits
            .into_iter()
            .map(|h| {
                let rel = h.path.strip_prefix(&root).unwrap_or(&h.path);
                PopupEntry {
                    label: format!("{}:{} {}", rel.display(), h.line, h.snippet),
                    payload: format!("{}:{}|{}", h.line, h.col, h.path.display()),
                }
            })
            .collect();
        self.popup = Some(ActivePopup {
            action: PopupAction::ScanResults,
            list: PopupList::new(
                format!("SCAN '{pattern}' ({count} hits)"),
                entries,
                "Enter:Open  Esc:Close",
            ),
        });
    }

    pub(super) fn run_shell_capture(&mut self, cmd: &str) {
        let out = if cfg!(windows) {
            std::process::Command::new("cmd").args(["/C", cmd]).output()
        } else {
            std::process::Command::new("sh").args(["-c", cmd]).output()
        };
        let text = match out {
            Ok(o) => {
                let mut t = String::from_utf8_lossy(&o.stdout).to_string();
                if !o.stderr.is_empty() {
                    if !t.is_empty() && !t.ends_with('\n') {
                        t.push('\n');
                    }
                    t.push_str(&String::from_utf8_lossy(&o.stderr));
                }
                if t.is_empty() {
                    format!("(exit code: {})", o.status.code().unwrap_or(0))
                } else {
                    t
                }
            }
            Err(e) => format!("Command failed: {e}"),
        };
        if let Ok(wid) = self.open_edit_file(Path::new(&format!("[cmd] {cmd}"))) {
            if let Some(bid) = self.host.wm.get(wid).and_then(|w| w.buf_id)
                && let Some(b) = self.vm.buffers.get_mut(bid) {
                    b.lines.clear();
                    for line in text.lines() {
                        b.lines.push(aurora_buffer::Line::new(line));
                    }
                    if b.lines.is_empty() {
                        b.lines.push(aurora_buffer::Line::new(""));
                    }
                    b.changed = false;
                }
            self.set_status(&format!("Captured output of `{cmd}`"));
        }
    }

    pub(super) fn run_goto_match(&mut self) {
        self.sync_active_cursor();
        let Some(top) = self.host.wm.top_window() else { return };
        let Some(cid) = self.host.wm.get(top).and_then(|w| w.cursor_id) else { return };
        let pos = self.vm.buffers.cursor(cid).map(|c| c.pos).unwrap_or(Position::new(1, 1));
        if let Some(target) = self.vm.buffers.current().and_then(|b| b.find_matching_bracket(pos)) {
            if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                c.move_to(target.row, target.col);
            }
            self.set_status(&format!("Matched bracket at {}:{}", target.row, target.col));
            self.ensure_cursor_visible();
        } else {
            self.set_status("No matching bracket at cursor");
        }
    }

    pub(super) fn run_goto_error(&mut self) {
        self.sync_active_cursor();
        let Some(top) = self.host.wm.top_window() else { return };
        let Some(cid) = self.host.wm.get(top).and_then(|w| w.cursor_id) else { return };
        let pos = self.vm.buffers.cursor(cid).map(|c| c.pos).unwrap_or(Position::new(1, 1));
        let line = self
            .vm
            .buffers
            .current()
            .map(|b| b.get_text(pos.row, 1, None))
            .unwrap_or_default();
        if let Some((path, lnum)) = extract_error_location(&line, &self.start_dir) {
            if let Ok(wid) = self.open_edit_file(&path) {
                self.goto_line_in_window(wid, lnum);
                self.set_status(&format!("Jumped to {}:{}", path.display(), lnum));
            }
        } else {
            self.set_status("No file:line error found on current line");
        }
    }


    pub(super) fn save_current_buffer(&mut self) {
        self.sync_active_cursor();
        let backup = self
            .host
            .wm
            .top_window()
            .and_then(|id| self.host.wm.get(id))
            .is_some_and(|w| w.settings.backup);
        let save_opt = self.config.save_opt.clone();
        let backup_dir = self.config.backup_dir.clone();
        let backup_ext = self.config.backup_ext.clone();
        let fold_sign = self.config.fold_sign.clone();
        let mut saved = None;
        let mut saved_clip: Option<(String, String)> = None;
        if let Some(b) = self.vm.buffers.current_mut() {
            if b.readonly {
                return;
            }
            let p = PathBuf::from(&b.name);
            if is_clipboard_path(&p) {
                let text = b.to_clipboard_text();
                b.changed = false;
                for l in &mut b.lines {
                    l.flags.modified = false;
                }
                saved_clip = Some((b.name.clone(), text));
            } else {
                match b.save_file_with_opts(
                    &p,
                    backup,
                    &backup_dir,
                    &backup_ext,
                    &save_opt,
                    &fold_sign,
                ) {
                    Ok(_) => {
                        saved = Some((b.id, p.clone()));
                        self.set_status(&format!("Saved {}", p.display()));
                    }
                    Err(e) => self.set_status(&format!("Save failed: {e}")),
                }
            }
        }
        if let Some((cname, text)) = saved_clip {
            self.host.set_system_clipboard(&text);
            self.set_status(&format!("Saved to OS clipboard ({cname})"));
            self.fire_event_hook("onsave", vec![AmlValue::Str(cname)]);
            return;
        }
        if let Some((bid, p)) = saved {
            if let Some(st) = file_stamp(&p) {
                self.file_stamps.insert(bid, st);
            }
            if p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.eq_ignore_ascii_case("TRAN.AML"))
            {
                self.translations = load_translation_table(&self.vm.bootpath, &self.start_dir);
                self.set_status(&format!(
                    "Saved & reloaded TRAN.AML ({} rules)",
                    self.translations.immediate.len() + self.translations.delimited.len()
                ));
            }
            self.fire_event_hook("onsave", vec![AmlValue::Str(p.to_string_lossy().to_string())]);
        }
    }

    pub(super) fn run_incremental_search(&mut self, query: &str, origin: Option<Position>) {
        if query.is_empty() {
            return;
        }
        self.sync_active_cursor();
        let Some(top) = self.host.wm.top_window() else { return };
        let Some(cid) = self.host.wm.get(top).and_then(|w| w.cursor_id) else { return };
        let start = origin.unwrap_or(Position::new(1, 1));
        let mut opt = self.search_opts;
        opt.reverse = false;
        let mark_bound = if self.search_block_only {
            self.vm
                .buffers
                .current_mark_id()
                .and_then(|id| self.vm.buffers.mark(id))
                .cloned()
        } else {
            None
        };
        if let Ok(Some(m)) = self
            .vm
            .buffers
            .current()
            .map(|b| b.find(query, start, opt, mark_bound.as_ref(), self.search_skip_folds))
            .transpose()
            .map(|o| o.flatten())
        {
            if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                c.move_to(m.row, m.col);
            }
            self.ensure_cursor_visible();
        }
    }

    pub fn save_all_modified_buffers(&mut self) {
        let save_opt = self.config.save_opt.clone();
        let backup_dir = self.config.backup_dir.clone();
        let backup_ext = self.config.backup_ext.clone();
        let fold_sign = self.config.fold_sign.clone();
        let default_backup = self.config.default_set.to_ascii_lowercase().contains('b');
        let ids: Vec<aurora_core::BufId> = self.vm.buffers.buf_ids().to_vec();
        for bid in ids {
            let mut any_win = false;
            let mut win_backup = false;
            for &wid in self.host.wm.z_order_ids() {
                if let Some(w) = self.host.wm.get(wid)
                    && w.kind == WindowKind::Edit
                    && w.buf_id == Some(bid)
                {
                    any_win = true;
                    if w.settings.backup {
                        win_backup = true;
                    }
                }
            }
            let do_backup = if any_win { win_backup } else { default_backup };
            let mut saved_path = None;
            let mut saved_clip_text = None;
            if let Some(b) = self.vm.buffers.get_mut(bid)
                && b.changed && !b.readonly {
                    let p = PathBuf::from(&b.name);
                    if is_clipboard_path(&p) {
                        saved_clip_text = Some(b.to_clipboard_text());
                        b.changed = false;
                        for l in &mut b.lines {
                            l.flags.modified = false;
                        }
                    } else if b.save_file_with_opts(&p, do_backup, &backup_dir, &backup_ext, &save_opt, &fold_sign).is_ok() {
                        saved_path = Some(p);
                    }
                }
            if let Some(text) = saved_clip_text {
                self.host.set_system_clipboard(&text);
            }
            if let Some(p) = saved_path
                && let Some(st) = file_stamp(&p)
            {
                self.file_stamps.insert(bid, st);
            }
        }
    }

    pub(super) fn request_close_active_window(&mut self) {
        if let Some(top) = self.host.wm.top_window()
            && let Some(win) = self.host.wm.get(top)
            && win.kind == WindowKind::Edit
            && let Some(bid) = win.buf_id
        {
            let other_view_open = self
                .host
                .wm
                .z_order_ids()
                .iter()
                .any(|&wid| wid != top && self.host.wm.get(wid).and_then(|w| w.buf_id) == Some(bid));
            if !other_view_open
                && let Some(buf) = self.vm.buffers.get(bid)
                && buf.changed
                && !buf.readonly
            {
                let fname = Path::new(&buf.name)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(&buf.name);
                self.confirm = Some(ConfirmState::ync(
                    ConfirmAction::CloseActiveWindow,
                    "Confirm",
                    format!("Save changes to {fname}?"),
                ));
                return;
            }
        }
        self.close_active_window();
    }

    pub fn request_quit(&mut self) {
        let mut modified_names = Vec::new();
        let mut seen_bufs = std::collections::HashSet::new();
        for &wid in self.host.wm.z_order_ids() {
            if let Some(win) = self.host.wm.get(wid)
                && win.kind == WindowKind::Edit
                && let Some(bid) = win.buf_id
                && seen_bufs.insert(bid)
                && let Some(buf) = self.vm.buffers.get(bid)
                && buf.changed
                && !buf.readonly
            {
                let fname = Path::new(&buf.name)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(&buf.name)
                    .to_string();
                modified_names.push(fname);
            }
        }
        if !modified_names.is_empty() {
            let msg = if modified_names.len() == 1 {
                format!("Save changes to {} before exit?", modified_names[0])
            } else {
                format!("{} modified file(s). Save changes before exit?", modified_names.len())
            };
            self.confirm = Some(ConfirmState::ync(
                ConfirmAction::QuitAll,
                "Confirm Exit",
                msg,
            ));
            return;
        }
        self.fire_event_hook("onexit", vec![]);
        self.should_quit = true;
    }

    pub fn toggle_line_draw(&mut self) {
        self.line_draw = if self.line_draw == LineDrawStyle::Off {
            LineDrawStyle::Single
        } else {
            LineDrawStyle::Off
        };
        self.set_status(&format!("Line Draw: {}", self.line_draw.display_name()));
    }

    pub fn toggle_toolbar(&mut self) {
        if let Some(top) = self.host.wm.top_window()
            && let Some(w) = self.host.wm.get_mut(top)
        {
            w.has_toolbar = !w.has_toolbar;
            let on = w.has_toolbar;
            w.resize_video_surface();
            self.set_status(if on { "Tool Bar ON" } else { "Tool Bar OFF" });
        }
    }

    pub(super) fn run_toolbar_action(&mut self, action: &str) {
        match action {
            "new" => {
                let _ = self.open_new_edit();
            }
            "open" => self.open_prompt(PromptKind::OpenFile, "[file/ibcenz] Open:", "", "open"),
            "save" => self.save_current_buffer(),
            "find" => self.open_find_dialog(),
            "replace" => self.open_replace_dialog(),
            "undo" => self.handle_edit_key("<ctrl u>", None),
            "redo" => self.handle_edit_key("<ctrl y>", None),
            "copy" => self.handle_edit_key("<grey+>", None),
            "paste" => self.handle_edit_key("<grey*>", None),
            "split_v" => self.split_active_window(false),
            "diff" => self.open_prompt(PromptKind::CompareWith, "Compare with file:", "", "open"),
            "palette" => self.open_palette_picker(),
            "help" => self.open_help_topics_popup(),
            _ => {}
        }
    }

    /// Splits the active window horizontally or vertically.
    /// If only one window is open, clones a second synchronized Edit view on the same buffer!
    pub fn split_active_window(&mut self, horizontal: bool) {
        if self.host.wm.window_count() == 1
            && let Some(top) = self.host.wm.top_window()
            && let Some(orig) = self.host.wm.get(top).cloned()
            && orig.kind == WindowKind::Edit
            && let Some(bid) = orig.buf_id
            && let Ok(new_cid) = self.vm.buffers.create_cursor(bid)
        {
            let new_wid = self
                .host
                .wm
                .create_window_of_kind(self.desktop_rect(), WindowKind::Edit);
            if let Some(nw) = self.host.wm.get_mut(new_wid) {
                nw.title = orig.title;
                nw.buf_id = Some(bid);
                nw.cursor_id = Some(new_cid);
                nw.syntax_obj = orig.syntax_obj;
                nw.view_top = orig.view_top;
                nw.view_left = orig.view_left;
            }
        }
        let desk = self.desktop_rect();
        self.host.wm.tile(desk, horizontal);
        self.sync_active_cursor();
        self.set_status(if horizontal {
            "Split Horizontal"
        } else {
            "Split Vertical"
        });
    }

    pub(super) fn draw_line_step(&mut self, bid: BufId, cid: aurora_core::CursId, dir: DrawDir) {
        let pos = self.vm.buffers.cursor(cid).map(|c| c.pos).unwrap_or(Position::new(1, 1));
        let (nr, nc) = match dir {
            DrawDir::Up => (pos.row.saturating_sub(1).max(1), pos.col),
            DrawDir::Down => (pos.row + 1, pos.col),
            DrawDir::Left => (pos.row, pos.col.saturating_sub(1).max(1)),
            DrawDir::Right => (pos.row, pos.col + 1),
        };
        let style = self.line_draw;
        if let Some(b) = self.vm.buffers.get_mut(bid) {
            while b.line_count() < nr {
                b.add_line("");
            }
            let char_at = |buf: &aurora_buffer::Buffer, r: usize, c: usize| -> char {
                if r == 0 || c == 0 || r > buf.line_count() {
                    return ' ';
                }
                buf.line(r)
                    .and_then(|l| l.text.chars().nth(c - 1))
                    .unwrap_or(' ')
            };
            let out_glyph = merge_with_neighbors(
                char_at(b, pos.row.saturating_sub(1), pos.col),
                char_at(b, pos.row, pos.col + 1),
                char_at(b, pos.row + 1, pos.col),
                char_at(b, pos.row, pos.col.saturating_sub(1)),
                dir,
                style,
            );
            b.undo.begin_group();
            b.overlay_text(pos.row, pos.col, &out_glyph.to_string());
            let in_glyph = merge_with_neighbors(
                char_at(b, nr.saturating_sub(1), nc),
                char_at(b, nr, nc + 1),
                char_at(b, nr + 1, nc),
                char_at(b, nr, nc.saturating_sub(1)),
                opposite(dir),
                style,
            );
            b.overlay_text(nr, nc, &in_glyph.to_string());
            b.undo.end_group();
        }
        if let Some(c) = self.vm.buffers.cursor_mut(cid) {
            c.move_to(nr, nc);
        }
    }

    pub(super) fn current_working_dir(&self) -> PathBuf {
        if let Some(top) = self.host.wm.top_window() {
            if let Some(fm) = self.fmgr_windows.get(&top) {
                return fm.dir.clone();
            }
            if let Some(bid) = self.host.wm.get(top).and_then(|w| w.buf_id)
                && let Some(b) = self.vm.buffers.get(bid)
                && let Some(parent) = Path::new(&b.name).parent()
                && parent.is_dir()
            {
                return parent.to_path_buf();
            }
        }
        self.start_dir.clone()
    }

    pub(super) fn toggle_window_setting(&mut self, flag: char) {
        let up = flag.to_ascii_uppercase();
        if up == 'D' {
            self.toggle_line_draw();
            if let Some(top) = self.host.wm.top_window()
                && let Some(w) = self.host.wm.get_mut(top)
            {
                w.settings.draw_mode = self.line_draw != LineDrawStyle::Off;
            }
            return;
        }
        if let Some(top) = self.host.wm.top_window() {
            let new_val = if let Some(w) = self.host.wm.get_mut(top) {
                let v = w.settings.toggle_flag(up);
                if up == 'H' && !v {
                    w.hex_nibble = None;
                }
                v
            } else {
                false
            };
            if up == 'T' {
                self.translations_enabled = new_val;
            }
            if up == 'U'
                && let Some(bid) = self.host.wm.get(top).and_then(|w| w.buf_id)
                && let Some(b) = self.vm.buffers.get_mut(bid)
            {
                b.undo.set_size(if new_val {
                    self.config.undo_size.max(16)
                } else {
                    0
                });
            }
            if up == 'I'
                && let Some(cid) = self.host.wm.get(top).and_then(|w| w.cursor_id)
                && let Some(c) = self.vm.buffers.cursor_mut(cid)
            {
                c.insert_mode = new_val;
            }
            let name = match up {
                'A' => "AutoIndent",
                'B' => "Backup",
                'H' => "Hex View",
                'I' => "Insert Mode",
                'L' => "Live Word Wrap",
                'M' => "Match Character",
                'S' => "Smart Tabs",
                'T' => "Translate",
                'U' => "Undo",
                'V' => "Variable Tabs",
                'W' => "Word Wrap",
                'X' => "Syntax Highlighting",
                _ => "Setting",
            };
            self.set_status(&format!("{name} {}", if new_val { "ON" } else { "OFF" }));
        }
    }

    pub(super) fn compute_next_tab_col(
        &self,
        bid: BufId,
        row: usize,
        col: usize,
        settings: &WindowSettings,
    ) -> usize {
        let prev = if row > 1 {
            self.vm.buffers.get(bid).and_then(|b| b.line(row - 1)).map(|l| l.text.as_str())
        } else {
            None
        };
        self.config.next_tab_col(col, settings, prev)
    }

    pub(super) fn apply_word_wrap_if_needed(&mut self, bid: BufId, cid: aurora_core::CursId, live: bool) {
        let rmargin = self.config.rmargin.max(20);
        let pos = self.vm.buffers.cursor(cid).map(|c| c.pos).unwrap_or(Position::new(1, 1));
        let Some(line_text) = self.vm.buffers.get(bid).and_then(|b| b.line(pos.row)).map(|l| l.text.clone()) else {
            return;
        };
        let chars: Vec<char> = line_text.chars().collect();
        if chars.len() <= rmargin {
            return;
        }
        // Find last space at or before rmargin
        let mut break_idx = rmargin.min(chars.len());
        while break_idx > 1 && !chars[break_idx - 1].is_whitespace() {
            break_idx -= 1;
        }
        if break_idx <= 1 {
            return;
        }
        let split_col = break_idx + 1;
        let lmargin_pad = " ".repeat(self.config.lmargin.saturating_sub(1));
        if let Some(b) = self.vm.buffers.get_mut(bid) {
            b.undo.begin_group();
            b.split_line(pos.row, split_col);
            // Trim trailing space on wrapped line & insert lmargin on next line
            if let Some(l) = b.line(pos.row).map(|l| l.text.clone()) {
                let trimmed = l.trim_end().to_string();
                let diff = l.chars().count().saturating_sub(trimmed.chars().count());
                if diff > 0 {
                    b.delete_chars(pos.row, trimmed.chars().count() + 1, diff);
                }
            }
            if !lmargin_pad.is_empty() {
                b.insert_text(pos.row + 1, 1, &lmargin_pad);
            }
            // Live Word Wrap: also pull following non-empty paragraph line if short
            if live && pos.row + 2 <= b.line_count() {
                let cur_next = b.get_text(pos.row + 1, 1, None);
                let after = b.get_text(pos.row + 2, 1, None);
                if !after.trim().is_empty()
                    && cur_next.chars().count() + 1 + after.trim_start().chars().count() <= rmargin
                {
                    b.join_line(pos.row + 1);
                }
            }
            b.undo.end_group();
        }
        if pos.col >= split_col
            && let Some(c) = self.vm.buffers.cursor_mut(cid)
        {
            c.move_to(pos.row + 1, lmargin_pad.len() + 1 + pos.col.saturating_sub(split_col));
        }
    }

    pub(super) fn insert_file_at_cursor(&mut self, path: &Path) {
        self.sync_active_cursor();
        let Some(top) = self.host.wm.top_window() else { return };
        let Some(bid) = self.host.wm.get(top).and_then(|w| w.buf_id) else { return };
        let Some(cid) = self.host.wm.get(top).and_then(|w| w.cursor_id) else { return };
        let pos = self.vm.buffers.cursor(cid).map(|c| c.pos).unwrap_or(Position::new(1, 1));
        if is_clipboard_path(path) {
            let text = self.host.get_system_clipboard().unwrap_or_default();
            let lines: Vec<String> = text
                .split('\n')
                .map(|l| l.trim_end_matches('\r').to_string())
                .collect();
            let count = lines.len();
            if let Some(b) = self.vm.buffers.get_mut(bid) {
                let base_row = if self.config.ins_above {
                    pos.row.saturating_sub(1)
                } else {
                    pos.row
                };
                b.undo.begin_group();
                for (i, line) in lines.iter().enumerate() {
                    b.insert_line_after(base_row + i, line.clone());
                }
                b.undo.end_group();
            }
            self.set_status(&format!(
                "Inserted {count} line(s) from OS clipboard ({})",
                path.display()
            ));
            return;
        }
        match std::fs::read(path) {
            Ok(bytes) => {
                let text = String::from_utf8(bytes)
                    .unwrap_or_else(|e| aurora_core::decode_cp437(e.as_bytes()));
                let lines: Vec<&str> = text.lines().collect();
                if let Some(b) = self.vm.buffers.get_mut(bid) {
                    let base_row = if self.config.ins_above {
                        pos.row.saturating_sub(1)
                    } else {
                        pos.row
                    };
                    b.undo.begin_group();
                    for (i, line) in lines.iter().enumerate() {
                        b.insert_line_after(base_row + i, *line);
                    }
                    b.undo.end_group();
                }
                self.set_status(&format!("Inserted {} line(s) from {}", lines.len(), path.display()));
            }
            Err(e) => self.set_status(&format!("Open & Insert error: {e}")),
        }
    }

    pub(super) fn reopen_last_closed_file(&mut self) {
        if let Some(p) = self.closed_files_stack.pop() {
            let _ = self.open_edit_file(&p);
        } else {
            self.set_status("No recently closed file");
        }
    }

    pub(super) fn cycle_edit_file(&mut self, next: bool) {
        let edit_wins: Vec<WinId> = self
            .host
            .wm
            .z_order_ids()
            .iter()
            .copied()
            .filter(|&wid| self.host.wm.get(wid).is_some_and(|w| w.kind == WindowKind::Edit))
            .collect();
        if edit_wins.len() < 2 {
            return;
        }
        let target = if next {
            edit_wins[0]
        } else {
            edit_wins[edit_wins.len() - 2]
        };
        self.bring_window_to_front_with_focus(target);
    }

    pub(super) fn open_file_list_popup(&mut self) {
        let mut entries = Vec::new();
        for &wid in self.host.wm.z_order_ids().iter().rev() {
            if let Some(w) = self.host.wm.get(wid)
                && w.kind == WindowKind::Edit
            {
                let mod_mark = w
                    .buf_id
                    .and_then(|bid| self.vm.buffers.get(bid))
                    .is_some_and(|b| b.changed);
                entries.push(PopupEntry {
                    label: format!("{} {}", if mod_mark { "*" } else { " " }, w.title),
                    payload: wid.as_u32().to_string(),
                });
            }
        }
        if entries.is_empty() {
            self.open_window_list_popup(PopupAction::FileList, "Open Files");
            return;
        }
        self.popup = Some(ActivePopup {
            action: PopupAction::FileList,
            list: PopupList::new("Open Files", entries, "Enter:Switch  Esc:Cancel"),
        });
    }

    pub(super) fn copy_active_window(&mut self) {
        let Some(top) = self.host.wm.top_window() else { return };
        let Some(orig) = self.host.wm.get(top).cloned() else { return };
        if orig.kind != WindowKind::Edit {
            return;
        }
        if let Some(bid) = orig.buf_id
            && let Ok(new_cid) = self.vm.buffers.create_cursor(bid)
        {
            if let Some(orig_cid) = orig.cursor_id
                && let Some((opos, oins)) = self
                    .vm
                    .buffers
                    .cursor(orig_cid)
                    .map(|c| (c.pos, c.insert_mode))
                && let Some(nc) = self.vm.buffers.cursor_mut(new_cid)
            {
                nc.move_to(opos.row, opos.col);
                nc.insert_mode = oins;
            }
            let new_wid = self
                .host
                .wm
                .create_window_of_kind(self.desktop_rect(), WindowKind::Edit);
            if let Some(nw) = self.host.wm.get_mut(new_wid) {
                nw.maximized = orig.maximized;
                nw.has_menubar = orig.has_menubar;
                nw.has_toolbar = orig.has_toolbar;
                nw.has_border = orig.has_border;
                nw.border = orig.border;
                nw.highlight_modified = orig.highlight_modified;
                nw.highlight_cursor_line = orig.highlight_cursor_line;
                nw.show_tab_glyph = orig.show_tab_glyph;
                nw.eot_string = orig.eot_string;
                nw.mode_flags = orig.mode_flags;
                nw.title = orig.title;
                nw.buf_id = Some(bid);
                nw.cursor_id = Some(new_cid);
                nw.syntax_obj = orig.syntax_obj;
                nw.settings = orig.settings;
                nw.view_top = orig.view_top;
                nw.view_left = orig.view_left;
            }
            self.sync_active_cursor();
            self.set_status("Copied view of current buffer");
        }
    }

    pub(super) fn mark_word_at_cursor(&mut self, bid: BufId, pos: Position) {
        let Some(line) = self.vm.buffers.get(bid).and_then(|b| b.line(pos.row)).map(|l| l.text.clone()) else {
            return;
        };
        let chars: Vec<char> = line.chars().collect();
        if chars.is_empty() {
            return;
        }
        let mut idx = pos.col.saturating_sub(1).min(chars.len().saturating_sub(1));
        let is_w = |c: char| c.is_alphanumeric() || c == '_';
        if !is_w(chars[idx]) {
            return;
        }
        let mut start = idx;
        while start > 0 && is_w(chars[start - 1]) {
            start -= 1;
        }
        while idx + 1 < chars.len() && is_w(chars[idx + 1]) {
            idx += 1;
        }
        let before = self.vm.buffers.current_mark_for_buf(bid);
        if let Some(old) = self.vm.buffers.current_mark_id() {
            self.vm.buffers.destroy_mark(old);
        }
        let mid = self
            .vm
            .buffers
            .start_mark(bid, MarkType::Char, Position::new(pos.row, start + 1));
        if let Some(m) = self.vm.buffers.mark_mut(mid) {
            m.end = Position::new(pos.row, idx + 1);
            m.extending = false;
        }
        self.record_mark_undo(bid, before);
        self.set_status("Marked word");
    }

    pub(super) fn mark_to_eol(&mut self, bid: BufId, pos: Position) {
        let len = self
            .vm
            .buffers
            .get(bid)
            .and_then(|b| b.line(pos.row))
            .map(|l| l.char_len())
            .unwrap_or(1)
            .max(pos.col);
        let before = self.vm.buffers.current_mark_for_buf(bid);
        if let Some(old) = self.vm.buffers.current_mark_id() {
            self.vm.buffers.destroy_mark(old);
        }
        let mid = self.vm.buffers.start_mark(bid, MarkType::Char, pos);
        if let Some(m) = self.vm.buffers.mark_mut(mid) {
            m.end = Position::new(pos.row, len);
            m.extending = false;
        }
        self.record_mark_undo(bid, before);
        self.set_status("Marked to EOL");
    }

    pub(super) fn mark_paragraph_at_cursor(&mut self, bid: BufId, pos: Position) {
        let Some(b) = self.vm.buffers.get(bid) else { return };
        let max_r = b.line_count();
        let mut top = pos.row;
        while top > 1 && b.line(top - 1).is_some_and(|l| !l.text.trim().is_empty()) {
            top -= 1;
        }
        let mut bot = pos.row;
        while bot < max_r && b.line(bot + 1).is_some_and(|l| !l.text.trim().is_empty()) {
            bot += 1;
        }
        let before = self.vm.buffers.current_mark_for_buf(bid);
        if let Some(old) = self.vm.buffers.current_mark_id() {
            self.vm.buffers.destroy_mark(old);
        }
        let mid = self
            .vm
            .buffers
            .start_mark(bid, MarkType::Line, Position::new(top, 1));
        if let Some(m) = self.vm.buffers.mark_mut(mid) {
            m.end = Position::new(bot, 1);
            m.extending = false;
        }
        self.record_mark_undo(bid, before);
        self.set_status(&format!("Marked paragraph (L{top}..L{bot})"));
    }

    pub(super) fn apply_block_case(&mut self, mode: CaseMode) {
        if let Some(m) = self
            .vm
            .buffers
            .current_mark_id()
            .and_then(|id| self.vm.buffers.mark(id))
            .cloned()
            && let Some(b) = self.vm.buffers.get_mut(m.buf_id)
        {
            b.case_block(&m, mode);
            self.set_status("Changed block case");
        }
    }

    pub(super) fn apply_block_justify(&mut self, mode: JustifyMode) {
        if let Some(m) = self
            .vm
            .buffers
            .current_mark_id()
            .and_then(|id| self.vm.buffers.mark(id))
            .cloned()
            && let Some(b) = self.vm.buffers.get_mut(m.buf_id)
        {
            b.justify_block(&m, mode, self.config.lmargin, self.config.rmargin);
            self.set_status("Justified block");
        }
    }

    pub(super) fn reformat_block(&mut self, right_justify: bool) {
        let mut opts = self.config.format_opt.clone();
        if right_justify && !opts.contains('j') {
            opts.push('j');
        }
        if let Some(m) = self
            .vm
            .buffers
            .current_mark_id()
            .and_then(|id| self.vm.buffers.mark(id))
            .cloned()
            && let Some(b) = self.vm.buffers.get_mut(m.buf_id)
        {
            b.format_block_with_opts(m.top(), m.bottom(), self.config.lmargin, self.config.rmargin, &opts);
            self.set_status(if right_justify {
                "Reformatted & right-justified block"
            } else {
                "Reformatted block"
            });
            return;
        }
        // `EXT.AML` `formatblock2` L1412-1417: when unmarked, auto-reformat enclosing paragraph!
        self.sync_active_cursor();
        let Some(top_win) = self.host.wm.top_window() else { return };
        let Some((bid, cid)) = self
            .host
            .wm
            .get(top_win)
            .and_then(|w| Some((w.buf_id?, w.cursor_id?)))
        else {
            return;
        };
        let cur_row = self.vm.buffers.cursor(cid).map(|c| c.pos.row).unwrap_or(1);
        if let Some(b) = self.vm.buffers.get_mut(bid) {
            let total = b.line_count();
            if total == 0
                || b.line(cur_row)
                    .map(|l| l.text.trim().is_empty())
                    .unwrap_or(true)
            {
                self.set_status("No paragraph at cursor to reformat");
                return;
            }
            let mut r1 = cur_row;
            while r1 > 1
                && !b
                    .line(r1 - 1)
                    .map(|l| l.text.trim().is_empty())
                    .unwrap_or(true)
            {
                r1 -= 1;
            }
            let mut r2 = cur_row;
            while r2 < total
                && !b
                    .line(r2 + 1)
                    .map(|l| l.text.trim().is_empty())
                    .unwrap_or(true)
            {
                r2 += 1;
            }
            b.format_block_with_opts(r1, r2, self.config.lmargin, self.config.rmargin, &opts);
            self.set_status(if right_justify {
                "Reformatted & right-justified paragraph"
            } else {
                "Reformatted paragraph"
            });
        }
    }

    pub(super) fn goto_block_boundary(&mut self, start: bool) {
        let Some(top) = self.host.wm.top_window() else { return };
        let Some(cid) = self.host.wm.get(top).and_then(|w| w.cursor_id) else { return };
        if let Some(m) = self
            .vm
            .buffers
            .current_mark_id()
            .and_then(|id| self.vm.buffers.mark(id))
            .cloned()
        {
            let (r, c) = if start {
                (m.top(), m.left())
            } else {
                (m.bottom(), m.right())
            };
            if let Some(cur) = self.vm.buffers.cursor_mut(cid) {
                cur.move_to(r, c);
            }
            self.ensure_cursor_visible();
        }
    }

    /// Exact `EXT.AML` `oncomment` / `commentline` (L1606-1626 & L2896-2913):
    /// Supports both single-prefix and paired `(c1, c2)` comments (`<!-- -->`, `{}`, `/* */`),
    /// operates on a marked block if present or the current line (advancing cursor down 1 row).
    pub(super) fn toggle_comment_line(&mut self, top: WinId, bid: BufId, row: usize) {
        let ext = self
            .vm
            .buffers
            .get(bid)
            .and_then(|b| Path::new(&b.name).extension().and_then(|e| e.to_str()))
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        let (c1, c2): (String, String) = match ext.as_str() {
            "htm" | "html" | "xml" | "svg" => ("<!-- ".into(), " -->".into()),
            "pas" | "dpr" | "pp" => ("{".into(), "}".into()),
            "css" | "scss" | "less" => ("/* ".into(), " */".into()),
            "asm" | "inc" | "s" | "sys" | "ini" | "lsp" | "el" | "scm" => (";".into(), String::new()),
            "bat" | "btm" | "cmd" => ("::".into(), String::new()),
            "sh" | "bash" | "zsh" | "py" | "yml" | "yaml" | "toml" | "mak" | "rmk" | "mk"
            | "properties" | "lnk" => ("#".into(), String::new()),
            "sql" => ("--".into(), String::new()),
            _ => {
                let syn_c1 = self
                    .host
                    .wm
                    .get(top)
                    .and_then(|w| w.syntax_obj.as_deref())
                    .and_then(|name| {
                        self.vm
                            .objects
                            .get(name)
                            .and_then(|o| o.syntax.as_ref())
                            .or_else(|| self.builtin_syntaxes.get(name))
                    })
                    .map(|s| s.eol_comment_1.clone())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "//".into());
                (syn_c1, String::new())
            }
        };

        let mark_range = self
            .vm
            .buffers
            .current_mark_id()
            .and_then(|id| self.vm.buffers.mark(id))
            .filter(|m| m.buf_id == bid)
            .map(|m| (m.top(), m.bottom()));
        let (r1, r2, advance_down) = match mark_range {
            Some((t, b)) => (t, b, false),
            None => (row, row, true),
        };

        let c1_trim = c1.trim_end();
        let c2_trim = c2.trim_start();
        let with_sp = if c2.is_empty() && !c1.ends_with(' ') {
            format!("{c1} ")
        } else {
            c1.clone()
        };

        if let Some(b) = self.vm.buffers.get_mut(bid) {
            let max_r = b.line_count();
            b.undo.begin_group();
            for r in r1..=r2.min(max_r) {
                let Some(line) = b.line(r).map(|l| l.text.clone()) else {
                    continue;
                };
                if line.trim().is_empty() {
                    continue;
                }
                let lead = leading_whitespace(&line);
                let rest = &line[lead.len()..];
                let col1 = lead.chars().count() + 1;
                if !c2.is_empty() {
                    let rest_trim = rest.trim_end();
                    if (rest_trim.starts_with(&c1) && rest_trim.ends_with(&c2))
                        || (rest_trim.starts_with(c1_trim) && rest_trim.ends_with(c2_trim))
                    {
                        let inner = rest_trim
                            .strip_prefix(&c1)
                            .or_else(|| rest_trim.strip_prefix(c1_trim))
                            .unwrap_or(rest_trim);
                        let inner = inner
                            .strip_suffix(&c2)
                            .or_else(|| inner.strip_suffix(c2_trim))
                            .unwrap_or(inner);
                        let old_len = line.chars().count();
                        b.delete_chars(r, 1, old_len);
                        b.insert_text(r, 1, &format!("{lead}{inner}"));
                    } else {
                        let old_len = line.chars().count();
                        b.delete_chars(r, 1, old_len);
                        b.insert_text(r, 1, &format!("{lead}{c1}{rest}{c2}"));
                    }
                } else if rest.starts_with(&with_sp) {
                    b.delete_chars(r, col1, with_sp.chars().count());
                } else if rest.starts_with(&c1) {
                    b.delete_chars(r, col1, c1.chars().count());
                } else {
                    b.insert_text(r, col1, &with_sp);
                }
            }
            b.undo.end_group();
        }
        if advance_down
            && let Some(cid) = self.host.wm.get(top).and_then(|w| w.cursor_id)
        {
            let max_r = self.vm.buffers.get(bid).map(|b| b.line_count()).unwrap_or(1);
            if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                c.move_rel(1, 0, max_r);
            }
        }
    }

    pub(super) fn insert_literal_char(&mut self, c: char) {
        self.sync_active_cursor();
        let Some(top) = self.host.wm.top_window() else { return };
        let Some((bid, cid)) = self.host.wm.get(top).and_then(|w| Some((w.buf_id?, w.cursor_id?))) else {
            return;
        };
        let (pos, insert_mode) = self
            .vm
            .buffers
            .cursor(cid)
            .map(|cu| (cu.pos, cu.insert_mode))
            .unwrap_or((Position::new(1, 1), true));
        if let Some(b) = self.vm.buffers.get_mut(bid) {
            let s = c.to_string();
            if insert_mode {
                b.insert_text(pos.row, pos.col, &s);
            } else {
                b.overlay_text(pos.row, pos.col, &s);
            }
            b.attach_cursor_to_last_undo(pos, Position::new(pos.row, pos.col + 1));
        }
        if let Some(cu) = self.vm.buffers.cursor_mut(cid) {
            cu.move_to(pos.row, pos.col + 1);
        }
        self.set_status(&format!("Inserted literal '{c}'"));
    }

    pub(super) fn insert_datetime_stamp(&mut self) {
        self.sync_active_cursor();
        let stamp = format_datetime_stamp(&self.config);
        let Some(top) = self.host.wm.top_window() else { return };
        let Some((bid, cid)) = self.host.wm.get(top).and_then(|w| Some((w.buf_id?, w.cursor_id?))) else {
            return;
        };
        let pos = self.vm.buffers.cursor(cid).map(|cu| cu.pos).unwrap_or(Position::new(1, 1));
        if let Some(b) = self.vm.buffers.get_mut(bid) {
            b.insert_text(pos.row, pos.col, &stamp);
        }
        if let Some(cu) = self.vm.buffers.cursor_mut(cid) {
            cu.move_to(pos.row, pos.col + stamp.chars().count());
        }
        self.set_status(&format!("Inserted timestamp: {stamp}"));
    }

    pub(super) fn expand_tabs_in_buffer(&mut self) {
        self.sync_active_cursor();
        let tw = self.config.tab_width.max(1);
        let mark = self
            .vm
            .buffers
            .current_mark_id()
            .and_then(|id| self.vm.buffers.mark(id))
            .cloned();
        if let Some(b) = self.vm.buffers.current_mut() {
            let (r1, r2) = mark
                .as_ref()
                .filter(|m| m.buf_id == b.id)
                .map(|m| (m.top(), m.bottom()))
                .unwrap_or((1, b.line_count()));
            b.undo.begin_group();
            for row in r1..=r2.min(b.line_count()) {
                let txt = b.get_text(row, 1, None);
                if txt.contains('\t') {
                    let expanded = aurora_buffer::detab_string(&txt, tw);
                    b.delete_chars(row, 1, txt.chars().count());
                    b.insert_text(row, 1, &expanded);
                }
            }
            b.undo.end_group();
            self.set_status(&format!("Expanded tabs (width {tw})"));
        }
    }

    pub(super) fn highlight_word_at_cursor(&mut self) {
        self.sync_active_cursor();
        let Some(top) = self.host.wm.top_window() else { return };
        let Some((bid, cid, syn_name)) = self
            .host
            .wm
            .get(top)
            .and_then(|w| Some((w.buf_id?, w.cursor_id?, w.syntax_obj.clone()?)))
        else {
            self.set_status("No active syntax profile for Highlight Word");
            return;
        };
        let pos = self.vm.buffers.cursor(cid).map(|c| c.pos).unwrap_or(Position::new(1, 1));
        let Some(line) = self.vm.buffers.get(bid).and_then(|b| b.line(pos.row)).map(|l| l.text.clone()) else {
            return;
        };
        let chars: Vec<char> = line.chars().collect();
        let idx = pos.col.saturating_sub(1).min(chars.len().saturating_sub(1));
        if idx >= chars.len() || !(chars[idx].is_alphanumeric() || chars[idx] == '_') {
            return;
        }
        let mut s = idx;
        while s > 0 && (chars[s - 1].is_alphanumeric() || chars[s - 1] == '_') {
            s -= 1;
        }
        let mut e = idx;
        while e + 1 < chars.len() && (chars[e + 1].is_alphanumeric() || chars[e + 1] == '_') {
            e += 1;
        }
        let word: String = chars[s..=e].iter().collect();
        let hl_attr = aurora_core::ColorAttr::from_fg_bg(14, 4); // bright yellow on red
        let syn_mut = self
            .vm
            .objects
            .get_mut(&syn_name)
            .and_then(|o| o.syntax.as_mut())
            .or_else(|| self.builtin_syntaxes.get_mut(&syn_name));
        if let Some(syn) = syn_mut {
            if syn.has_keyword(&word) {
                syn.remove_dynamic_keyword(&word);
                self.set_status(&format!("Unhighlighted '{word}'"));
            } else {
                syn.set_dynamic_keyword(&word, Some(hl_attr));
                self.set_status(&format!("Highlighted '{word}'"));
            }
        }
    }

    // --- M11: Folding ---

    pub(super) fn fold_next_line(&mut self, fold: bool) {
        let Some(top) = self.host.wm.top_window() else { return };
        let Some((bid, cid)) = self.host.wm.get(top).and_then(|w| Some((w.buf_id?, w.cursor_id?))) else {
            return;
        };
        let row = self.vm.buffers.cursor(cid).map(|c| c.pos.row).unwrap_or(1);
        if let Some(b) = self.vm.buffers.get_mut(bid) {
            if fold {
                if row < b.line_count() {
                    b.create_fold(row, row + 1, true);
                    self.set_status("Folded next line");
                }
            } else {
                b.open_fold(row, false);
                self.set_status("Unfolded line");
            }
        }
    }

    pub(super) fn fold_create_at_cursor(&mut self) {
        let Some(top) = self.host.wm.top_window() else { return };
        let Some((bid, cid)) = self.host.wm.get(top).and_then(|w| Some((w.buf_id?, w.cursor_id?))) else {
            return;
        };
        let row = self.vm.buffers.cursor(cid).map(|c| c.pos.row).unwrap_or(1);
        if let Some(b) = self.vm.buffers.get_mut(bid) {
            let end = (row + 1).min(b.line_count());
            if end > row {
                b.create_fold(row, end, false);
                self.set_status(&format!("Created open fold L{row}..L{end}"));
            }
        }
    }

    pub(super) fn fold_open_at_cursor(&mut self) {
        let Some(top) = self.host.wm.top_window() else { return };
        let Some((bid, cid)) = self.host.wm.get(top).and_then(|w| Some((w.buf_id?, w.cursor_id?))) else {
            return;
        };
        let row = self.vm.buffers.cursor(cid).map(|c| c.pos.row).unwrap_or(1);
        if let Some(b) = self.vm.buffers.get_mut(bid) {
            b.open_fold(row, false);
            self.set_status("Opened fold");
        }
    }

    pub(super) fn fold_close_at_cursor(&mut self) {
        let Some(top) = self.host.wm.top_window() else { return };
        let Some((bid, cid)) = self.host.wm.get(top).and_then(|w| Some((w.buf_id?, w.cursor_id?))) else {
            return;
        };
        let row = self.vm.buffers.cursor(cid).map(|c| c.pos.row).unwrap_or(1);
        if let Some(b) = self.vm.buffers.get_mut(bid) {
            b.close_fold(row);
            self.set_status("Closed fold");
        }
    }

    pub(super) fn fold_toggle_at_cursor(&mut self) {
        let Some(top) = self.host.wm.top_window() else { return };
        let Some((bid, cid)) = self.host.wm.get(top).and_then(|w| Some((w.buf_id?, w.cursor_id?))) else {
            return;
        };
        let row = self.vm.buffers.cursor(cid).map(|c| c.pos.row).unwrap_or(1);
        if let Some(b) = self.vm.buffers.get_mut(bid) {
            let is_closed = b.line(row).is_some_and(|l| l.flags.fold_closed);
            if is_closed {
                b.open_fold(row, false);
                self.set_status("Opened fold");
            } else {
                b.close_fold(row);
                self.set_status("Closed fold");
            }
        }
    }

    pub(super) fn fold_remove_at_cursor(&mut self) {
        let Some(top) = self.host.wm.top_window() else { return };
        let Some((bid, cid)) = self.host.wm.get(top).and_then(|w| Some((w.buf_id?, w.cursor_id?))) else {
            return;
        };
        let row = self.vm.buffers.cursor(cid).map(|c| c.pos.row).unwrap_or(1);
        if let Some(b) = self.vm.buffers.get_mut(bid) {
            b.destroy_fold(row);
            self.set_status("Removed fold");
        }
    }

    pub(super) fn fold_marked_block(&mut self, flat: bool) {
        if let Some(m) = self
            .vm
            .buffers
            .current_mark_id()
            .and_then(|id| self.vm.buffers.mark(id))
            .cloned()
            && let Some(b) = self.vm.buffers.get_mut(m.buf_id)
        {
            let top_r = m.top();
            let bot_r = m.bottom();
            if flat {
                b.fold_range_action(top_r, bot_r, 'd');
            }
            if b.create_fold(top_r, bot_r, true) {
                self.set_status(&format!("Folded lines {top_r}..{bot_r}"));
            }
        }
    }

    pub(super) fn fold_block_action(&mut self, opt: &str) {
        let ch = opt.chars().next().unwrap_or('o');
        if let Some(m) = self
            .vm
            .buffers
            .current_mark_id()
            .and_then(|id| self.vm.buffers.mark(id))
            .cloned()
            && let Some(b) = self.vm.buffers.get_mut(m.buf_id)
        {
            b.fold_range_action(m.top(), m.bottom(), ch);
            self.set_status(&format!("Applied fold action '{opt}' to block"));
        }
    }

    pub(super) fn fold_all_action(&mut self, opt: &str) {
        let ch = opt.chars().next().unwrap_or('o');
        if let Some(b) = self.vm.buffers.current_mut() {
            let max_r = b.line_count();
            b.fold_range_action(1, max_r, ch);
            let msg = match opt {
                "o" => "Opened all folds",
                "c" => "Closed all folds",
                _ => "Removed all folds",
            };
            self.set_status(msg);
        }
    }

    pub(super) fn goto_next_fold(&mut self) {
        let Some(top) = self.host.wm.top_window() else { return };
        let Some((bid, cid)) = self.host.wm.get(top).and_then(|w| Some((w.buf_id?, w.cursor_id?))) else {
            return;
        };
        let row = self.vm.buffers.cursor(cid).map(|c| c.pos.row).unwrap_or(1);
        if let Some(next_r) = self.vm.buffers.get(bid).and_then(|b| b.next_fold_row(row)) {
            if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                c.move_to(next_r, 1);
            }
            self.ensure_cursor_visible();
            self.set_status(&format!("Fold at line {next_r}"));
        } else {
            self.set_status("No fold found");
        }
    }

    // --- M11: Bookmarks ---

    pub(super) fn quick_bookmark(&mut self) {
        self.sync_active_cursor();
        let Some(top) = self.host.wm.top_window() else { return };
        let Some((bid, cid)) = self.host.wm.get(top).and_then(|w| Some((w.buf_id?, w.cursor_id?))) else {
            return;
        };
        let pos = self.vm.buffers.cursor(cid).map(|c| c.pos).unwrap_or(Position::new(1, 1));
        let existing = self
            .vm
            .buffers
            .all_bookmarks()
            .find(|bk| bk.buf_id == bid && bk.pos.row == pos.row)
            .map(|bk| bk.name.clone());
        if let Some(name) = existing {
            self.vm.buffers.destroy_bookmark(&name);
            self.set_status(&format!("Removed bookmark '{name}'"));
        } else {
            let idx = self.vm.buffers.all_bookmarks().count() + 1;
            let name = format!("q{idx}");
            self.vm.buffers.set_bookmark(name.clone(), bid, pos);
            self.set_status(&format!("Placed bookmark '{name}' at {}:{}", pos.row, pos.col));
        }
    }

    pub(super) fn place_named_bookmark(&mut self, name: &str) {
        self.sync_active_cursor();
        let Some(top) = self.host.wm.top_window() else { return };
        let Some((bid, cid)) = self.host.wm.get(top).and_then(|w| Some((w.buf_id?, w.cursor_id?))) else {
            return;
        };
        let pos = self.vm.buffers.cursor(cid).map(|c| c.pos).unwrap_or(Position::new(1, 1));
        self.vm.buffers.set_bookmark(name.to_string(), bid, pos);
        self.set_status(&format!("Bookmark '{name}' set at {}:{}", pos.row, pos.col));
    }

    pub(super) fn goto_named_bookmark(&mut self, name: &str) {
        let Some(bk) = self.vm.buffers.get_bookmark(name).cloned() else {
            self.set_status(&format!("Bookmark '{name}' not found"));
            return;
        };
        // Find window owning `bk.buf_id` (supports cross-window jumping!)
        let target_win = self
            .host
            .wm
            .z_order_ids()
            .iter()
            .copied()
            .find(|&wid| self.host.wm.get(wid).and_then(|w| w.buf_id) == Some(bk.buf_id));
        if let Some(wid) = target_win {
            self.bring_window_to_front_with_focus(wid);
            if let Some(cid) = self.host.wm.get(wid).and_then(|w| w.cursor_id)
                && let Some(c) = self.vm.buffers.cursor_mut(cid)
            {
                c.move_to(bk.pos.row, bk.pos.col);
            }
            self.ensure_cursor_visible();
            self.set_status(&format!("Jumped to bookmark '{name}' ({}:{})", bk.pos.row, bk.pos.col));
        }
    }

    pub(super) fn cycle_bookmark(&mut self) {
        let names = self.vm.buffers.bookmark_names();
        if names.is_empty() {
            self.set_status("No bookmarks set (<ctrl 2> to place)");
            return;
        }
        let idx = self.bookmark_cycle_idx % names.len();
        self.bookmark_cycle_idx = (idx + 1) % names.len();
        self.goto_named_bookmark(&names[idx]);
    }

    pub(super) fn open_bookmark_list_popup(&mut self) {
        let mut entries: Vec<PopupEntry> = self
            .vm
            .buffers
            .all_bookmarks()
            .map(|bk| {
                let bname = self
                    .vm
                    .buffers
                    .get(bk.buf_id)
                    .map(|b| {
                        Path::new(&b.name)
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or(&b.name)
                            .to_string()
                    })
                    .unwrap_or_default();
                PopupEntry {
                    label: format!("{:<10} {:<20} L{}:C{}", bk.name, bname, bk.pos.row, bk.pos.col),
                    payload: bk.name.clone(),
                }
            })
            .collect();
        entries.sort_by(|a, b| a.label.cmp(&b.label));
        if entries.is_empty() {
            self.set_status("No bookmarks set");
            return;
        }
        self.popup = Some(ActivePopup {
            action: PopupAction::BookmarkList,
            list: PopupList::new("Bookmarks", entries, "Enter:Jump  Esc:Close"),
        });
    }

    // --- M11: Named Multi-Clipboard (MarkType-preserving + Append + Over + Windows) ---

    pub(super) fn clip_copy_or_cut(&mut self, cut: bool, append: bool, to_windows: bool) {
        self.sync_active_cursor();
        let Some(top) = self.host.wm.top_window() else { return };
        let Some((bid, cid)) = self.host.wm.get(top).and_then(|w| Some((w.buf_id?, w.cursor_id?))) else {
            return;
        };
        let pos = self.vm.buffers.cursor(cid).map(|c| c.pos).unwrap_or(Position::new(1, 1));
        let (kind, lines) = if let Some(m) = self
            .vm
            .buffers
            .current_mark_id()
            .and_then(|id| self.vm.buffers.mark(id))
            .filter(|m| m.buf_id == bid)
            .cloned()
        {
            let extracted = self
                .vm
                .buffers
                .get(bid)
                .map(|b| b.extract_mark_lines(&m))
                .unwrap_or_default();
            if cut {
                let before = self.vm.buffers.current_mark_for_buf(bid);
                if let Some(b) = self.vm.buffers.get_mut(bid) {
                    b.undo.begin_group();
                    b.delete_block(&m);
                    b.undo.record(aurora_buffer::UndoOp::MarkSnapshot {
                        before,
                        after: None,
                    });
                    b.undo.end_group();
                }
                self.vm.buffers.destroy_mark(m.id);
            }
            (m.kind, extracted)
        } else {
            let line = self
                .vm
                .buffers
                .get(bid)
                .map(|b| b.get_text(pos.row, 1, None))
                .unwrap_or_default();
            if cut
                && let Some(b) = self.vm.buffers.get_mut(bid)
            {
                b.delete_line(pos.row);
            }
            let kind = if self.config.clip_line {
                MarkType::Line
            } else {
                MarkType::Stream
            };
            (kind, vec![line])
        };

        let cname = self.active_clip_name.clone();
        if to_windows {
            let joined = lines.join("\n");
            self.host.set_system_clipboard(&joined);
            self.set_status(if cut {
                "Cut to Windows/OS clipboard"
            } else {
                "Copied to Windows/OS clipboard"
            });
            return;
        }

        self.cleared_clipboards.remove(&cname);
        if append {
            if let Some(entry) = self.named_clipboards.get_mut(&cname) {
                entry.0 = MarkType::Line;
                entry.1.extend(lines.clone());
            } else {
                self.named_clipboards.insert(cname.clone(), (kind, lines.clone()));
            }
        } else {
            self.named_clipboards.insert(cname.clone(), (kind, lines.clone()));
        }

        let joined = self
            .named_clipboards
            .get(&cname)
            .map(|(_, ls)| ls.join("\n"))
            .unwrap_or_else(|| lines.join("\n"));
        self.vm.clipboards.insert(cname.clone(), joined.clone());
        self.vm.clipboards.insert(String::new(), joined.clone());
        self.host.set_system_clipboard(&joined);
        self.set_status(&format!(
            "{}{} to clipboard '{cname}'",
            if cut { "Cut" } else { "Copied" },
            if append { " (appended)" } else { "" }
        ));
    }

    pub(super) fn clip_paste(&mut self, overlay: bool, from_windows: bool) {
        self.sync_active_cursor();
        let Some(top) = self.host.wm.top_window() else { return };
        let Some((bid, cid)) = self.host.wm.get(top).and_then(|w| Some((w.buf_id?, w.cursor_id?))) else {
            return;
        };
        let pos = self.vm.buffers.cursor(cid).map(|c| c.pos).unwrap_or(Position::new(1, 1));
        let cname = self.active_clip_name.clone();

        let (kind, lines): (MarkType, Vec<String>) = if from_windows {
            let text = self.host.get_system_clipboard().unwrap_or_default();
            if text.is_empty() {
                self.set_status("Windows clipboard empty");
                return;
            }
            (
                MarkType::Stream,
                text.split('\n').map(|l| l.trim_end_matches('\r').to_string()).collect(),
            )
        } else if let Some((k, ls)) = self.named_clipboards.get(&cname).cloned() {
            (k, ls)
        } else if self.cleared_clipboards.contains(&cname) || cname != self.config.clip_name {
            self.set_status("Nothing to paste");
            return;
        } else if let Some(text) = self.host.get_system_clipboard().or_else(|| self.vm.clipboards.get("").cloned())
            && !text.is_empty()
        {
            (
                MarkType::Stream,
                text.split('\n').map(|l| l.trim_end_matches('\r').to_string()).collect(),
            )
        } else {
            self.set_status("Nothing to paste");
            return;
        };

        if lines.is_empty() {
            self.set_status("Clipboard empty");
            return;
        }

        let mut new_pos = pos;
        if let Some(b) = self.vm.buffers.get_mut(bid) {
            b.undo.begin_group();
            match kind {
                MarkType::Line => {
                    let base_row = if !overlay && self.config.ins_above {
                        pos.row.saturating_sub(1)
                    } else {
                        pos.row
                    };
                    for (i, line) in lines.iter().enumerate() {
                        if overlay && pos.row + i <= b.line_count() {
                            b.overlay_text(pos.row + i, 1, line);
                        } else {
                            b.insert_line_after(base_row + i, line.clone());
                        }
                    }
                    new_pos = Position::new(base_row + lines.len(), 1);
                }
                MarkType::Column => {
                    for (i, seg) in lines.iter().enumerate() {
                        let r = pos.row + i;
                        while b.line_count() < r {
                            b.add_line("");
                        }
                        if overlay {
                            b.overlay_text(r, pos.col, seg);
                        } else {
                            b.insert_text(r, pos.col, seg);
                        }
                    }
                    new_pos = Position::new(pos.row, pos.col + lines[0].chars().count());
                }
                MarkType::Char | MarkType::Stream => {
                    if lines.len() == 1 {
                        if overlay {
                            b.overlay_text(pos.row, pos.col, &lines[0]);
                        } else {
                            b.insert_text(pos.row, pos.col, &lines[0]);
                        }
                        new_pos = Position::new(pos.row, pos.col + lines[0].chars().count());
                    } else if overlay {
                        for (i, seg) in lines.iter().enumerate() {
                            let r = pos.row + i;
                            while b.line_count() < r {
                                b.add_line("");
                            }
                            b.overlay_text(r, if i == 0 { pos.col } else { 1 }, seg);
                        }
                        let last_r = pos.row + lines.len() - 1;
                        new_pos = Position::new(last_r, lines[lines.len() - 1].chars().count() + 1);
                    } else {
                        b.split_line(pos.row, pos.col);
                        b.insert_text(pos.row, pos.col, &lines[0]);
                        for (i, mid) in lines[1..lines.len() - 1].iter().enumerate() {
                            b.insert_line_after(pos.row + i, mid.clone());
                        }
                        let last_row = pos.row + lines.len() - 1;
                        let last_line = &lines[lines.len() - 1];
                        b.insert_text(last_row, 1, last_line);
                        new_pos = Position::new(last_row, last_line.chars().count() + 1);
                    }
                }
            }
            b.undo.end_group();
        }
        if let Some(c) = self.vm.buffers.cursor_mut(cid) {
            c.move_to(new_pos.row, new_pos.col);
        }
        self.set_status(if overlay {
            "Pasted over from clipboard"
        } else {
            "Pasted from clipboard"
        });
    }

    pub(super) fn clip_clear(&mut self) {
        let cname = self.active_clip_name.clone();
        self.named_clipboards.remove(&cname);
        self.vm.clipboards.remove(&cname);
        self.vm.clipboards.remove("");
        self.cleared_clipboards.insert(cname.clone());
        self.set_status(&format!("Cleared clipboard '{cname}'"));
    }

    pub(super) fn open_clipboard_viewer_popup(&mut self) {
        let cname = self.active_clip_name.clone();
        self.open_clipview(&cname, false);
    }

    pub(crate) fn open_clipview(&mut self, name: &str, is_os: bool) {
        let (kind_label, lines) = if is_os {
            let text = self.host.get_system_clipboard().unwrap_or_default();
            if text.is_empty() {
                ("Empty".to_string(), Vec::new())
            } else {
                let ls: Vec<String> = text
                    .split('\n')
                    .map(|l| l.trim_end_matches('\r').to_string())
                    .collect();
                ("OS".to_string(), ls)
            }
        } else if let Some((kind, ls)) = self.named_clipboards.get(name) {
            (format!("{kind:?}"), ls.clone())
        } else {
            ("Empty".to_string(), Vec::new())
        };
        self.active_tool = Some(InteractiveTool::ClipView(ClipViewState {
            clip_name: name.to_string(),
            is_os,
            kind_label,
            lines,
            scroll_row: 0,
            scroll_col: 0,
            cursor_row: 0,
        }));
    }

    pub(super) fn open_clipboard_switcher_popup(&mut self) {
        let mut entries = Vec::new();
        let os_text = self.host.get_system_clipboard().unwrap_or_default();
        if os_text.is_empty() {
            entries.push(PopupEntry {
                label: "^:c        (OS/Windows, empty)".into(),
                payload: "^:c".into(),
            });
        } else {
            let ls: Vec<&str> = os_text.split('\n').collect();
            let preview = ls.first().map(|s| s.trim()).unwrap_or("");
            entries.push(PopupEntry {
                label: format!("{:<10} (OS/Windows, {} lines) {preview}", "^:c", ls.len()),
                payload: "^:c".into(),
            });
        }
        let active = self.active_clip_name.clone();
        if !self.named_clipboards.contains_key(&active) {
            entries.push(PopupEntry {
                label: format!("{active:<10} (empty)"),
                payload: active,
            });
        }
        let mut named: Vec<PopupEntry> = self
            .named_clipboards
            .iter()
            .map(|(name, (kind, lines))| {
                let preview = lines.first().map(|s| s.trim()).unwrap_or("");
                PopupEntry {
                    label: format!("{name:<10} ({:?}, {} lines) {preview}", kind, lines.len()),
                    payload: name.clone(),
                }
            })
            .collect();
        named.sort_by(|a, b| a.label.cmp(&b.label));
        entries.extend(named);
        self.popup = Some(ActivePopup {
            action: PopupAction::ClipboardViewer,
            list: PopupList::new("Select Clipboard to View", entries, "Enter=View  Esc=Close"),
        });
    }

    // --- M11: Print Engine ---

    pub(super) fn print_active_buffer(&mut self, block_only: bool) {
        self.sync_active_cursor();
        let Some(b) = self.vm.buffers.current() else {
            self.set_status("No active buffer to print");
            return;
        };
        let owned_lines: Vec<String> = if block_only {
            if let Some(m) = self
                .vm
                .buffers
                .current_mark_id()
                .and_then(|id| self.vm.buffers.mark(id))
                .filter(|m| m.buf_id == b.id)
            {
                b.extract_mark_lines(m)
            } else {
                self.set_status("No marked block to print");
                return;
            }
        } else {
            b.lines.iter().map(|l| l.text.clone()).collect()
        };
        let refs: Vec<&str> = owned_lines.iter().map(|s| s.as_str()).collect();
        let output = format_print_pages(&b.name, &refs, &self.host.print_cfg);
        let dev_path = PathBuf::from(&self.host.print_cfg.device);
        let full = if dev_path.is_absolute() {
            dev_path
        } else {
            self.start_dir.join(dev_path)
        };
        match std::fs::write(&full, &output) {
            Ok(_) => self.set_status(&format!(
                "Printed {} line(s) to {}",
                owned_lines.len(),
                full.display()
            )),
            Err(e) => self.set_status(&format!("Print error: {e}")),
        }
    }

    pub(super) fn print_formfeed(&mut self) {
        let dev_path = PathBuf::from(&self.host.print_cfg.device);
        let full = if dev_path.is_absolute() {
            dev_path
        } else {
            self.start_dir.join(dev_path)
        };
        match std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&full)
            .and_then(|mut f| std::io::Write::write_all(&mut f, b"\x0C"))
        {
            Ok(_) => self.set_status(&format!("Sent formfeed to {}", full.display())),
            Err(e) => self.set_status(&format!("Formfeed error: {e}")),
        }
    }

    pub(super) fn open_print_settings_dialog(&mut self) {
        let c = &self.host.print_cfg;
        self.form_dialog = Some(FormDialog::print_settings(
            &c.device,
            c.page_lines,
            &c.header,
            &c.footer,
            c.has_opt('h'),
            c.has_opt('f'),
            c.has_opt('p'),
            c.has_opt('l'),
            c.has_opt('e'),
        ));
    }

    pub fn open_margins_tabs_dialog(&mut self) {
        let vt = self
            .config
            .var_tabs
            .iter()
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join(" ");
        self.form_dialog = Some(FormDialog::margins_tabs(
            self.config.lmargin,
            self.config.rmargin,
            self.config.tab_width,
            &vt,
            &self.config.tab_opt,
            &self.config.format_opt,
        ));
    }

    // --- M12 / M14: Complete 62+ Built-in Macro Suite + AML Dialog Bridge + Keyboard Styles ---

    pub(super) fn insert_text_at_active_cursor(&mut self, text: &str) {
        if let Some(pr) = &mut self.prompt {
            let mut chars: Vec<char> = pr.input.chars().collect();
            let pos = pr.cursor.min(chars.len());
            let ins: Vec<char> = text.chars().collect();
            let n = ins.len();
            chars.splice(pos..pos, ins);
            pr.input = chars.into_iter().collect();
            pr.cursor = pos + n;
            return;
        }
        self.sync_active_cursor();
        if let Some(top) = self.host.wm.top_window()
            && let Some(win) = self.host.wm.get(top)
            && win.kind == WindowKind::Edit
            && let (Some(bid), Some(cid)) = (win.buf_id, win.cursor_id)
        {
            let pos = self.vm.buffers.cursor(cid).map(|c| c.pos).unwrap_or(Position::new(1, 1));
            if let Some(b) = self.vm.buffers.get_mut(bid) {
                b.insert_text(pos.row, pos.col, text);
            }
            if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                c.move_to(pos.row, pos.col + text.chars().count());
            }
            self.ensure_cursor_visible();
        }
    }

    pub(super) fn try_expand_template(&mut self, bid: BufId, cid: aurora_core::CursId, pos: Position) -> bool {
        let Some(line) = self.vm.buffers.get(bid).and_then(|b| b.line(pos.row)).map(|l| l.text.clone()) else {
            return false;
        };
        let indent = leading_whitespace(&line);
        let word = line.trim();
        let Some(lines) = expand_code_template(word, &indent) else {
            return false;
        };
        if let Some(b) = self.vm.buffers.get_mut(bid) {
            b.undo.begin_group();
            let old_len = line.chars().count();
            b.delete_chars(pos.row, 1, old_len);
            b.insert_text(pos.row, 1, &lines[0]);
            for (i, l) in lines[1..].iter().enumerate() {
                b.insert_line_after(pos.row + i, l.clone());
            }
            b.undo.end_group();
        }
        if let Some(c) = self.vm.buffers.cursor_mut(cid) {
            c.move_to(pos.row + 1, indent.chars().count() + 5);
        }
        self.set_status(&format!("Expanded template '{word}'"));
        true
    }

    pub fn run_count_occurrences(&mut self, query: &str) {
        self.sync_active_cursor();
        let mark_bound = if self.search_block_only {
            self.vm
                .buffers
                .current_mark_id()
                .and_then(|id| self.vm.buffers.mark(id))
                .cloned()
        } else {
            None
        };
        let hits = self
            .vm
            .buffers
            .current()
            .and_then(|b| b.find_all_with_folds(query, self.search_opts, mark_bound.as_ref(), self.search_skip_folds).ok())
            .unwrap_or_default();
        let unique_lines: std::collections::HashSet<usize> = hits.iter().map(|m| m.row).collect();
        self.set_status(&format!(
            "'{query}': {} occurrence(s) on {} line(s)",
            hits.len(),
            unique_lines.len()
        ));
    }

    // -----------------------------------------------------------------------
    // Milestone M16: EXT.AML Commands, Syntax Switcher, FMGR Formatting & Alarms
    // -----------------------------------------------------------------------

    pub fn start_repkey_capture(&mut self) {
        self.repkey_recording = true;
        self.repkey_sequence.clear();
        self.set_status("Enter keys to repeat, then <esc>:");
    }

    pub fn open_word_at_cursor(&mut self) {
        self.sync_active_cursor();
        let Some(top) = self.host.wm.top_window() else { return };
        let Some((bid, cid)) = self
            .host
            .wm
            .get(top)
            .and_then(|w| Some((w.buf_id?, w.cursor_id?)))
        else {
            return;
        };
        let pos = self
            .vm
            .buffers
            .cursor(cid)
            .map(|c| c.pos)
            .unwrap_or(Position::new(1, 1));
        let (line_text, base_dir) = match self.vm.buffers.get(bid) {
            Some(b) => {
                let dir = Path::new(&b.name)
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .map(|p| p.to_path_buf())
                    .unwrap_or_else(|| self.start_dir.clone());
                (
                    b.line(pos.row).map(|l| l.text.clone()).unwrap_or_default(),
                    dir,
                )
            }
            None => return,
        };
        let Some((token, line_no)) = extract_word_path_at_cursor(&line_text, pos.col) else {
            self.set_status("No filename under cursor");
            return;
        };
        let cand_raw = PathBuf::from(&token);
        let resolved = if cand_raw.is_absolute() && cand_raw.is_file() {
            Some(cand_raw)
        } else if base_dir.join(&token).is_file() {
            Some(base_dir.join(&token))
        } else if self.start_dir.join(&token).is_file() {
            Some(self.start_dir.join(&token))
        } else {
            None
        };
        if let Some(path) = resolved {
            match self.open_edit_file(&path) {
                Ok(new_wid) => {
                    if let Some(ln) = line_no {
                        self.goto_line_in_window(new_wid, ln);
                        self.set_status(&format!("Opened {} at L{ln}", path.display()));
                    } else {
                        self.set_status(&format!("Opened {}", path.display()));
                    }
                }
                Err(e) => self.set_status(&format!("Open error: {e}")),
            }
        } else {
            self.set_status(&format!("File not found: {token}"));
        }
    }

    pub fn case_word_at_cursor(&mut self) {
        self.sync_active_cursor();
        let Some(top) = self.host.wm.top_window() else { return };
        let Some((bid, cid)) = self
            .host
            .wm
            .get(top)
            .and_then(|w| Some((w.buf_id?, w.cursor_id?)))
        else {
            return;
        };
        let pos = self
            .vm
            .buffers
            .cursor(cid)
            .map(|c| c.pos)
            .unwrap_or(Position::new(1, 1));
        if let Some(b) = self.vm.buffers.get_mut(bid) {
            if let Some(mode) = cycle_word_case(b, pos) {
                self.set_status(&format!("Word case -> {mode}"));
            } else {
                self.set_status("No word at cursor");
            }
        }
    }

    pub fn quote_block_or_paragraph(&mut self) {
        self.sync_active_cursor();
        let Some(top) = self.host.wm.top_window() else { return };
        let Some((bid, cid)) = self
            .host
            .wm
            .get(top)
            .and_then(|w| Some((w.buf_id?, w.cursor_id?)))
        else {
            return;
        };
        let pos = self
            .vm
            .buffers
            .cursor(cid)
            .map(|c| c.pos)
            .unwrap_or(Position::new(1, 1));
        let cur_mark = self
            .vm
            .buffers
            .current_mark_id()
            .and_then(|id| self.vm.buffers.mark(id))
            .cloned();
        if let Some(b) = self.vm.buffers.get_mut(bid) {
            let n = quote_lines_or_paragraph(b, cur_mark.as_ref(), pos, ">");
            if n == 0 {
                self.set_status("Nothing to quote");
            } else {
                self.set_status(&format!("Quoted {n} line(s)"));
            }
        }
    }

    pub fn join_line_fixed_cmd(&mut self) {
        self.sync_active_cursor();
        let Some(top) = self.host.wm.top_window() else { return };
        let Some((bid, cid)) = self
            .host
            .wm
            .get(top)
            .and_then(|w| Some((w.buf_id?, w.cursor_id?)))
        else {
            return;
        };
        let pos = self
            .vm
            .buffers
            .cursor(cid)
            .map(|c| c.pos)
            .unwrap_or(Position::new(1, 1));
        if let Some(b) = self.vm.buffers.get_mut(bid) {
            if join_line_fixed(b, pos) {
                self.set_status("Joined line (normalized space)");
            } else {
                self.set_status("Nothing below to join");
            }
        }
    }

    pub fn complete_word_at_cursor(&mut self) {
        self.sync_active_cursor();
        let Some(top) = self.host.wm.top_window() else { return };
        let Some((bid, cid)) = self
            .host
            .wm
            .get(top)
            .and_then(|w| Some((w.buf_id?, w.cursor_id?)))
        else {
            return;
        };
        let pos = self
            .vm
            .buffers
            .cursor(cid)
            .map(|c| c.pos)
            .unwrap_or(Position::new(1, 1));

        // Cycle existing completion if active on same buffer & row
        if let Some((s_bid, start_pos, cur_len, candidates, idx)) = self.word_complete_state.take()
            && s_bid == bid
            && start_pos.row == pos.row
            && !candidates.is_empty()
        {
            let next_idx = (idx + 1) % candidates.len();
            let next_word = candidates[next_idx].clone();
            let new_len = next_word.chars().count();
            if let Some(b) = self.vm.buffers.get_mut(bid) {
                b.undo.begin_group();
                b.delete_chars(start_pos.row, start_pos.col, cur_len);
                b.insert_text(start_pos.row, start_pos.col, &next_word);
                b.undo.end_group();
            }
            if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                c.move_to(start_pos.row, start_pos.col + new_len);
            }
            let total = candidates.len();
            self.word_complete_state = Some((bid, start_pos, new_len, candidates, next_idx));
            self.set_status(&format!(
                "Complete ({}/{total}): {next_word} — <ctrl space> for next",
                next_idx + 1
            ));
            return;
        }

        // Start a fresh completion from the identifier prefix immediately before the cursor
        let Some(line) = self
            .vm
            .buffers
            .get(bid)
            .and_then(|b| b.line(pos.row))
            .map(|l| l.text.clone())
        else {
            return;
        };
        let chars: Vec<char> = line.chars().collect();
        let end_idx = pos.col.saturating_sub(1).min(chars.len());
        let mut start_idx = end_idx;
        while start_idx > 0 && (chars[start_idx - 1].is_alphanumeric() || chars[start_idx - 1] == '_') {
            start_idx -= 1;
        }
        let prefix: String = chars[start_idx..end_idx].iter().collect();
        if prefix.is_empty() {
            self.set_status("Complete: move after a word prefix first");
            return;
        }
        let prefix_len = end_idx - start_idx;
        let start_col = start_idx + 1;

        let all_ids = self.vm.buffers.buf_ids().to_vec();
        let mut bufs: Vec<&aurora_buffer::Buffer> = Vec::with_capacity(all_ids.len());
        let mut active_idx = 0usize;
        for id in all_ids {
            if let Some(b) = self.vm.buffers.get(id) {
                if id == bid {
                    active_idx = bufs.len();
                }
                bufs.push(b);
            }
        }
        let candidates = collect_word_completions(&bufs, active_idx, &prefix);
        if candidates.is_empty() {
            self.set_status(&format!("No completions for '{prefix}'"));
            return;
        }
        let first = candidates[0].clone();
        let new_len = first.chars().count();
        if let Some(b) = self.vm.buffers.get_mut(bid) {
            b.undo.begin_group();
            b.delete_chars(pos.row, start_col, prefix_len);
            b.insert_text(pos.row, start_col, &first);
            b.undo.end_group();
        }
        if let Some(c) = self.vm.buffers.cursor_mut(cid) {
            c.move_to(pos.row, start_col + new_len);
        }
        let total = candidates.len();
        self.word_complete_state = Some((bid, Position::new(pos.row, start_col), new_len, candidates, 0));
        self.set_status(&format!(
            "Complete (1/{total}): {first} — <ctrl space> for next"
        ));
    }

    pub fn check_alarms_at(&mut self, hhmm: &str) -> Vec<String> {
        let mut fired = Vec::new();
        self.alarms.retain(|(t, msg)| {
            if t.trim() == hhmm {
                fired.push(format!("ALARM [{hhmm}]: {msg}"));
                false
            } else {
                true
            }
        });
        if let Some(last) = fired.last() {
            self.set_status(last);
        }
        fired
    }

    /// `KBD.AML` `<shift f10>`: syntax-checks the active buffer as AML and jumps to any error line.
    pub fn compile_active_buffer_aml(&mut self) {
        self.sync_active_cursor();
        let Some(top) = self.host.wm.top_window() else { return };
        let Some((name, src)) = self
            .host
            .wm
            .get(top)
            .and_then(|w| w.buf_id)
            .and_then(|bid| self.vm.buffers.get(bid))
            .map(|b| {
                let text = b
                    .lines
                    .iter()
                    .map(|l| l.text.as_str())
                    .collect::<Vec<_>>()
                    .join("\n");
                (b.name.clone(), text)
            })
        else {
            return;
        };
        match aurora_aml::parse_source(&name, &src) {
            Ok(ast) => self.set_status(&format!(
                "AML syntax OK: {name} ({} top-level statement(s))",
                ast.stmts.len()
            )),
            Err(e) => {
                let msg = e.to_string();
                if let Some((_, line)) = extract_error_location(&msg, &self.start_dir) {
                    self.goto_line_in_window(top, line);
                }
                self.set_status(&format!("AML compile error: {msg}"));
            }
        }
    }

    /// `KBD.AML` `<shift f11>`: executes the active buffer directly as an AML macro.
    pub fn run_active_buffer_aml(&mut self) {
        self.sync_active_cursor();
        let Some(top) = self.host.wm.top_window() else { return };
        let Some((name, src)) = self
            .host
            .wm
            .get(top)
            .and_then(|w| w.buf_id)
            .and_then(|bid| self.vm.buffers.get(bid))
            .map(|b| {
                let text = b
                    .lines
                    .iter()
                    .map(|l| l.text.as_str())
                    .collect::<Vec<_>>()
                    .join("\n");
                (b.name.clone(), text)
            })
        else {
            return;
        };
        let msg_before = self.host.messages.len();
        match self.vm.eval_source(&name, &src, &mut self.host) {
            Ok(val) => {
                if self.host.messages.len() > msg_before
                    && let Some(last_say) = self.host.messages.last().cloned()
                {
                    self.set_status(&last_say);
                } else {
                    self.set_status(&format!("AML result: {}", val.to_aml_string()));
                }
            }
            Err(e) => self.set_status(&format!("AML run error: {e}")),
        }
    }

    /// Opens `TRAN.AML` for editing (creating a starter template if missing); saving hot-reloads translations.
    pub fn open_edit_translations(&mut self) {
        let local_tran = self.start_dir.join("TRAN.AML");
        let boot_tran = self.vm.bootpath.join("TRAN.AML");
        let path = if local_tran.is_file() {
            local_tran
        } else if boot_tran.is_file() {
            boot_tran
        } else {
            let starter = "// Aurora-RS Translation Table (TRAN.AML)\n\
                           // Immediate: set \"abbr\" \"expansion\"\n\
                           // Delimiter-triggered: set \"abbr*\" \"expansion\"\n\
                           set \"adn\"       \"and\"\n\
                           set \"teh\"       \"the\"\n\
                           set \"asap\"      \"as soon as possible\"\n\
                           set \"aurora\"    \"The Aurora Editor\"\n";
            let _ = std::fs::write(&local_tran, starter);
            local_tran
        };
        let _ = self.open_edit_file(&path);
    }

    pub fn perform_save_as(&mut self, full: &Path, append: bool) {
        if is_clipboard_path(full) {
            let label = full.to_string_lossy().to_string();
            let text = self.vm.buffers.current().map(|b| b.to_clipboard_text());
            if let Some(t) = text {
                if append {
                    let existing = self.host.get_system_clipboard().unwrap_or_default();
                    let combined = if existing.is_empty() {
                        t
                    } else if existing.ends_with('\n') {
                        format!("{existing}{t}")
                    } else {
                        format!("{existing}\n{t}")
                    };
                    self.host.set_system_clipboard(&combined);
                    self.set_status(&format!("Appended buffer to OS clipboard ({label})"));
                } else {
                    if let Some(b) = self.vm.buffers.current_mut() {
                        b.name = label.clone();
                        b.changed = false;
                        for l in &mut b.lines {
                            l.flags.modified = false;
                        }
                    }
                    if let Some(top) = self.host.wm.top_window()
                        && let Some(w) = self.host.wm.get_mut(top)
                    {
                        w.title = label.clone();
                        w.syntax_obj = None;
                    }
                    self.host.set_system_clipboard(&t);
                    self.set_status(&format!("Saved to OS clipboard ({label})"));
                }
            }
            return;
        }
        if append {
            if let Some(b) = self.vm.buffers.current() {
                let eol = b.line_ending.as_bytes();
                let mut bytes = Vec::new();
                for l in &b.lines {
                    bytes.extend_from_slice(l.text.as_bytes());
                    bytes.extend_from_slice(eol);
                }
                match std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(full)
                    .and_then(|mut f| std::io::Write::write_all(&mut f, &bytes))
                {
                    Ok(_) => self.set_status(&format!("Appended buffer to {}", full.display())),
                    Err(e) => self.set_status(&format!("Append error: {e}")),
                }
            }
            return;
        }
        if let Some(b) = self.vm.buffers.current_mut() {
            b.name = full.to_string_lossy().to_string();
        }
        let title = self.config.format_title_name(&full.to_string_lossy());
        let syn_obj = self.resolve_syntax_for_path(full);
        if let Some(top) = self.host.wm.top_window()
            && let Some(w) = self.host.wm.get_mut(top)
        {
            w.title = title;
            w.syntax_obj = syn_obj;
        }
        self.save_current_buffer();
    }

    pub(super) fn perform_save_block(&mut self, full: &Path, append: bool) {
        if let Some(m) = self
            .vm
            .buffers
            .current_mark_id()
            .and_then(|id| self.vm.buffers.mark(id))
            .cloned()
        {
            if is_clipboard_path(full) {
                let label = full.to_string_lossy().to_string();
                let block_text = self.vm.buffers.get(m.buf_id).map(|b| {
                    let sep = match b.line_ending {
                        LineEnding::CrLf => "\r\n",
                        LineEnding::Cr => "\r",
                        _ => "\n",
                    };
                    b.extract_mark_lines(&m).join(sep)
                });
                if let Some(bt) = block_text {
                    let out = if append {
                        let existing = self.host.get_system_clipboard().unwrap_or_default();
                        if existing.is_empty() {
                            bt
                        } else if existing.ends_with('\n') {
                            format!("{existing}{bt}")
                        } else {
                            format!("{existing}\n{bt}")
                        }
                    } else {
                        bt
                    };
                    self.host.set_system_clipboard(&out);
                    self.set_status(&format!(
                        "{} block to OS clipboard ({label})",
                        if append { "Appended" } else { "Saved" }
                    ));
                }
                return;
            }
            if let Some(b) = self.vm.buffers.get(m.buf_id) {
                let eol = b.line_ending.as_bytes();
                let mut bytes = Vec::new();
                for line in b.extract_mark_lines(&m) {
                    bytes.extend_from_slice(line.as_bytes());
                    bytes.extend_from_slice(eol);
                }
                let res = if append {
                    std::fs::OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(full)
                        .and_then(|mut f| std::io::Write::write_all(&mut f, &bytes))
                } else {
                    std::fs::write(full, &bytes)
                };
                match res {
                    Ok(_) => self.set_status(&format!(
                        "{} block to {}",
                        if append { "Appended" } else { "Saved" },
                        full.display()
                    )),
                    Err(e) => self.set_status(&format!("Save block error: {e}")),
                }
            }
        } else {
            self.set_status("No marked block to save");
        }
    }

}
