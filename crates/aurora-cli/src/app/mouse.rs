// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

use super::*;

impl AuroraApp {
    pub(super) fn handle_mouse(&mut self, event: &str, x: i32, y: i32) {
        let sw = self.host.screen.width as i32;
        let sh = self.host.screen.height as i32;

        if self.diff_view.is_some() {
            if event == "<wheelup>" {
                self.handle_diff_key("<up>", None);
            } else if event == "<wheeldown>" {
                self.handle_diff_key("<down>", None);
            }
            return;
        }
        if self.modal_drag_grab.is_some() {
            if event == "<lrelease>" || event == "<lbuttonup>" {
                self.modal_drag_grab = None;
                return;
            }
            if event == "<lmouse>" || event == "<mmouse>" {
                if let Some((gx, gy)) = self.modal_drag_grab {
                    self.modal_offset = (x - gx, y - gy);
                }
                return;
            }
        }
        // Modal mouse clicks: Confirm dialog (2-4 custom buttons)
        if let Some(cf) = self.confirm.clone() {
            if event == "<lbutton>" {
                let lbls: Vec<&str> = cf.buttons.iter().map(|s| s.as_str()).collect();
                if let Some(btn) = hit_test_confirm_dialog(sw, sh, &cf.message, &lbls, x, y) {
                    if let Some(c) = &mut self.confirm {
                        c.selected_btn = btn;
                    }
                    self.handle_confirm_key("<enter>", None);
                }
            }
            return;
        }
        // Modal mouse clicks: FormDialog
        if let Some(form) = self.form_dialog.clone() {
            if event == "<lbutton>" {
                if is_on_form_titlebar(sw, sh, &form, self.modal_offset, x, y) {
                    self.modal_drag_grab = Some((x - self.modal_offset.0, y - self.modal_offset.1));
                    return;
                }
                if let Some(hit) = hit_test_form_dialog(
                    sw,
                    sh,
                    &form,
                    x - self.modal_offset.0,
                    y - self.modal_offset.1,
                ) {
                    match hit {
                        FormFocus::Field(i) => {
                            if let Some(f) = &mut self.form_dialog {
                                f.focus = FormFocus::Field(i);
                            }
                        }
                        FormFocus::Check(i) => {
                            if let Some(f) = &mut self.form_dialog {
                                f.focus = FormFocus::Check(i);
                                f.toggle_focused_check();
                            }
                        }
                        FormFocus::Listbox => {
                            if let Some(f) = &mut self.form_dialog {
                                f.focus = FormFocus::Listbox;
                            }
                        }
                        FormFocus::Button(i) => {
                            let is_cancel = form.custom_buttons.get(i).is_some_and(|b| {
                                b.eq_ignore_ascii_case("cancel") || b.eq_ignore_ascii_case("abort")
                            });
                            if is_cancel {
                                self.form_dialog = None;
                            } else if let Some(f) = self.form_dialog.take() {
                                self.submit_form_dialog(f);
                            }
                        }
                        FormFocus::OkButton => {
                            if let Some(f) = self.form_dialog.take() {
                                self.submit_form_dialog(f);
                            }
                        }
                        FormFocus::CancelButton => {
                            self.form_dialog = None;
                        }
                    }
                }
            }
            return;
        }
        // Modal mouse clicks: ASCII Chart (16x16 grid)
        if let Some(chart) = &mut self.ascii_chart {
            if event == "<lbutton>" || event == "<ldouble>" {
                let box_w = 56.min(sw - 4);
                let box_h = 20.min(sh - 2);
                let x1 = (sw - box_w) / 2;
                let y1 = (sh - box_h) / 2;
                let row = y - (y1 + 2);
                let col = (x - (x1 + 5)) / 3;
                if (0..16).contains(&row) && (0..16).contains(&col) {
                    chart.selected = (row * 16 + col) as u8;
                    if event == "<ldouble>" {
                        self.handle_ascii_chart_key("<enter>");
                    }
                }
            }
            return;
        }
        // Modal mouse clicks: PopupList
        if let Some(pop) = self.popup.clone() {
            if event == "<wheelup>" {
                self.handle_popup_key("<up>");
            } else if event == "<wheeldown>" {
                self.handle_popup_key("<down>");
            } else if event == "<lbutton>"
                && is_on_popup_titlebar(sw, sh, &pop.list, self.modal_offset, x, y)
            {
                self.modal_drag_grab = Some((x - self.modal_offset.0, y - self.modal_offset.1));
            } else if (event == "<lbutton>" || event == "<ldouble>")
                && let Some(idx) = hit_test_popup_list(
                    sw,
                    sh,
                    &pop.list,
                    x - self.modal_offset.0,
                    y - self.modal_offset.1,
                )
            {
                if let Some(p) = &mut self.popup {
                    p.list.selected = idx;
                }
                if event == "<ldouble>" {
                    self.handle_popup_key("<enter>");
                }
            }
            return;
        }
        // Modal mouse clicks: Prompt dialog (`Ok`, `Cancel`, `▲` history tab, input cursor)
        if let Some(pr) = self.prompt.clone() {
            if event == "<lbutton>" {
                if self.config.prompt_style == 'd'
                    && is_on_prompt_titlebar(sw, sh, self.modal_offset, x, y)
                {
                    self.modal_drag_grab = Some((x - self.modal_offset.0, y - self.modal_offset.1));
                    return;
                }
                match hit_test_prompt_dialog(
                    sw,
                    sh,
                    x - self.modal_offset.0,
                    y - self.modal_offset.1,
                ) {
                    PromptHit::Ok => self.handle_prompt_key("<enter>", None),
                    PromptHit::Cancel => self.handle_prompt_key("<esc>", None),
                    PromptHit::HistoryTab => self.open_prompt_history_popup(&pr.history_key),
                    PromptHit::Field(c) => {
                        if let Some(p) = &mut self.prompt {
                            p.cursor = c.min(p.input.chars().count());
                        }
                    }
                    PromptHit::Outside => {}
                }
            }
            return;
        }
        // Pulldown menu mouse selection
        if let Some(st) = self.host.wm.active_menu.clone() {
            if event == "<lbutton>" {
                let is_fmgr = self.active_window_kind() == Some(WindowKind::FileManager);
                let bar = if is_fmgr {
                    self.host.wm.fmgr_menubar.clone()
                } else {
                    self.host.wm.edit_menubar.clone()
                };
                if let Some(bar) = bar {
                    if let Some(top) = self.host.wm.top_window()
                        && let Some(win) = self.host.wm.get(top)
                        && y == win.rect.y1 + 1
                        && let Some(bidx) = self.host.wm.menubar_item_at(win, x)
                    {
                        self.open_menubar(bidx);
                        return;
                    }
                    let mname = st
                        .active_menu_name
                        .as_deref()
                        .or_else(|| bar.items.get(st.bar_index).and_then(|i| i.submenu.as_deref()))
                        .unwrap_or("");
                    if let Some(m) = self.host.wm.menus.get(mname).cloned() {
                        let top_y = self
                            .host
                            .wm
                            .top_window()
                            .and_then(|id| self.host.wm.get(id))
                            .map(|w| w.rect.y1 + 2)
                            .unwrap_or(2);
                        let rel = y - (top_y + 1);
                        if rel >= 0 && (rel as usize) < m.items.len() {
                            let idx = rel as usize;
                            if !m.items[idx].parsed.is_separator {
                                if let Some(sub) = &m.items[idx].submenu {
                                    let mut nst = st;
                                    nst.active_menu_name = Some(sub.clone());
                                    nst.item_index = 0;
                                    self.host.wm.active_menu = Some(nst);
                                } else {
                                    self.host.wm.active_menu = None;
                                    self.execute_menu_action(&m.name, idx);
                                }
                                return;
                            }
                        }
                    }
                }
                self.host.wm.active_menu = None;
            }
            return;
        }

        // Live AML runtime `MOUSE.AML` override dispatch (when no modal dialog/menu is active)
        self.sync_fmgr_mirror();
        let aml_obj = if self.active_window_kind() == Some(WindowKind::FileManager) {
            "fmgr"
        } else {
            "edit"
        };
        if self.vm.has_runtime_key_override(aml_obj, event)
            && let Some(res) = self.vm.dispatch_aml_key(aml_obj, event, &mut self.host)
        {
            if let Err(e) = res {
                self.set_status(&format!("AML mouse error: {e}"));
            }
            self.drain_aml_app_actions();
            self.ensure_cursor_visible();
            return;
        }
        // Release mouse drag (accept BOTH `<lrelease>` and `<lbuttonup>` — P0 fix + MOUSE.AML stopmark!)
        if event == "<lrelease>" || event == "<lbuttonup>" {
            if let Some(MouseDrag::Mark {
                bid,
                started: true,
                before_mark,
                ..
            }) = self.drag_state.take()
            {
                if let Some(mid) = self.vm.buffers.current_mark_id()
                    && let Some(m) = self.vm.buffers.mark_mut(mid)
                {
                    m.extending = false;
                }
                self.record_mark_undo(bid, before_mark);
            } else {
                self.drag_state = None;
            }
            return;
        }
        // Right-click (`MOUSE.AML`: client area -> menubar, title bar -> File Manager)
        if event == "<rbutton>" {
            if let Some((_, reg)) = self.host.wm.window_at(x, y) {
                if reg == WindowRegion::TitleBar {
                    let dir = self.current_working_dir();
                    let _ = self.open_file_manager(&dir);
                } else {
                    self.open_menubar(0);
                }
            }
            return;
        }
        if event == "<lmouse>" || event == "<mmouse>" {
            if let Some(drag) = self.drag_state.clone() {
                let desk = self.desktop_rect();
                match drag {
                    MouseDrag::Mark {
                        win_id,
                        bid,
                        anchor,
                        started,
                        before_mark,
                    } => {
                        if let Some(win) = self.host.wm.get(win_id).cloned() {
                            let cr = win.client_rect();
                            let max_r = self.vm.buffers.get(bid).map(|b| b.line_count()).unwrap_or(1);
                            let drag_row = (win.view_top as i32 + (y - cr.y1)).clamp(1, max_r as i32) as usize;
                            let drag_col = (win.view_left as i32 + (x - cr.x1)).max(1) as usize;
                            let target = Position::new(drag_row, drag_col);
                            if !started && target != anchor {
                                if let Some(old) = self.vm.buffers.current_mark_id() {
                                    self.vm.buffers.destroy_mark(old);
                                }
                                let kind = match self.config.mou_mark {
                                    'k' => MarkType::Column,
                                    'l' => MarkType::Line,
                                    _ => MarkType::Stream,
                                };
                                let mid = self.vm.buffers.start_mark(bid, kind, anchor);
                                if let Some(m) = self.vm.buffers.mark_mut(mid) {
                                    m.end = target;
                                }
                                self.drag_state = Some(MouseDrag::Mark {
                                    win_id,
                                    bid,
                                    anchor,
                                    started: true,
                                    before_mark,
                                });
                            } else if started
                                && let Some(mid) = self.vm.buffers.current_mark_id()
                                && let Some(m) = self.vm.buffers.mark_mut(mid)
                            {
                                m.end = target;
                            }
                            if let Some(cid) = win.cursor_id
                                && let Some(c) = self.vm.buffers.cursor_mut(cid)
                            {
                                c.move_to(drag_row, drag_col);
                            }
                        }
                    }
                    MouseDrag::Move { win_id, grab_dx, grab_dy } => {
                        if let Some(w) = self.host.wm.get_mut(win_id)
                            && !w.maximized
                        {
                            let ww = w.rect.width();
                            let wh = w.rect.height();
                            let nx1 = (x - grab_dx).clamp(desk.x1, (desk.x2 - ww + 1).max(desk.x1));
                            let ny1 = (y - grab_dy).clamp(desk.y1, (desk.y2 - wh + 1).max(desk.y1));
                            w.rect = Rect {
                                x1: nx1,
                                y1: ny1,
                                x2: nx1 + ww - 1,
                                y2: ny1 + wh - 1,
                            };
                        }
                    }
                    MouseDrag::Resize { win_id, edge } => {
                        if let Some(w) = self.host.wm.get_mut(win_id)
                            && !w.maximized
                        {
                            match edge {
                                ResizeEdge::Right => w.rect.x2 = x.clamp(w.rect.x1 + 18, desk.x2),
                                ResizeEdge::Left => w.rect.x1 = x.clamp(desk.x1, w.rect.x2 - 18),
                                ResizeEdge::Bottom => w.rect.y2 = y.clamp(w.rect.y1 + 6, desk.y2),
                                ResizeEdge::Top => w.rect.y1 = y.clamp(desk.y1, w.rect.y2 - 6),
                                ResizeEdge::BottomRight => {
                                    w.rect.x2 = x.clamp(w.rect.x1 + 18, desk.x2);
                                    w.rect.y2 = y.clamp(w.rect.y1 + 6, desk.y2);
                                }
                                ResizeEdge::BottomLeft => {
                                    w.rect.x1 = x.clamp(desk.x1, w.rect.x2 - 18);
                                    w.rect.y2 = y.clamp(w.rect.y1 + 6, desk.y2);
                                }
                                ResizeEdge::TopRight => {
                                    w.rect.x2 = x.clamp(w.rect.x1 + 18, desk.x2);
                                    w.rect.y1 = y.clamp(desk.y1, w.rect.y2 - 6);
                                }
                                ResizeEdge::TopLeft => {
                                    w.rect.x1 = x.clamp(desk.x1, w.rect.x2 - 18);
                                    w.rect.y1 = y.clamp(desk.y1, w.rect.y2 - 6);
                                }
                            }
                            w.resize_video_surface();
                        }
                    }
                }
            }
            return;
        }
        if event == "<wheelup>" {
            self.handle_normal_key("<up>", None);
            return;
        }
        if event == "<wheeldown>" {
            self.handle_normal_key("<down>", None);
            return;
        }
        if !matches!(
            event,
            "<lbutton>" | "<ldouble>" | "<ltriple>" | "<ctrl lbutton>" | "<shift lbutton>"
        ) {
            if let Some(Err(e)) = self.vm.dispatch_aml_key(aml_obj, event, &mut self.host) {
                self.set_status(&format!("AML mouse error: {e}"));
            }
            return;
        }
        if let Some((wid, reg)) = self.host.wm.window_at(x, y) {
            self.bring_window_to_front_with_focus(wid);
            if reg == WindowRegion::CloseButton {
                self.request_close_active_window();
                return;
            }
            if reg == WindowRegion::MaximizeButton {
                let r = self.desktop_rect();
                self.host.wm.toggle_maximize(wid, r);
                return;
            }
            if let Some(win) = self.host.wm.get(wid).cloned() {
                // Double-click titlebar restores minimized or toggles maximize
                if reg == WindowRegion::TitleBar && event == "<ldouble>" {
                    let r = self.desktop_rect();
                    if win.minimized {
                        self.host.wm.toggle_minimize(wid, r);
                    } else {
                        self.host.wm.toggle_maximize(wid, r);
                    }
                    return;
                }
                // Start MDI Move / 4-Edge & 4-Corner Resize drag on restored windows
                if !win.maximized && event == "<lbutton>" {
                    if reg == WindowRegion::TitleBar {
                        self.drag_state = Some(MouseDrag::Move {
                            win_id: wid,
                            grab_dx: x - win.rect.x1,
                            grab_dy: y - win.rect.y1,
                        });
                        return;
                    }
                    let edge_opt = match reg {
                        WindowRegion::CornerBottomRight => Some(ResizeEdge::BottomRight),
                        WindowRegion::CornerBottomLeft => Some(ResizeEdge::BottomLeft),
                        WindowRegion::CornerTopRight => Some(ResizeEdge::TopRight),
                        WindowRegion::CornerTopLeft => Some(ResizeEdge::TopLeft),
                        WindowRegion::BorderLeft => Some(ResizeEdge::Left),
                        WindowRegion::BorderRight => Some(ResizeEdge::Right),
                        WindowRegion::BorderTop => Some(ResizeEdge::Top),
                        WindowRegion::BorderBottom => Some(ResizeEdge::Bottom),
                        _ => None,
                    };
                    if let Some(edge) = edge_opt {
                        self.drag_state = Some(MouseDrag::Resize { win_id: wid, edge });
                        return;
                    }
                }
                // Interactive vertical scrollbar click
                if reg == WindowRegion::ScrollVert {
                    let top_y = win.rect.y1 + 1;
                    let bot_y = win.rect.y2 - 1;
                    let span = (bot_y - top_y).max(1);
                    let total = win
                        .buf_id
                        .and_then(|b| self.vm.buffers.get(b))
                        .map(|b| b.line_count())
                        .unwrap_or(1);
                    let target_row = if y <= top_y {
                        win.view_top.saturating_sub(1).max(1)
                    } else if y >= bot_y {
                        (win.view_top + 1).min(total)
                    } else {
                        let frac = ((y - top_y) as usize).min(span as usize);
                        (1 + (frac * total.saturating_sub(1)) / (span as usize)).clamp(1, total)
                    };
                    if let Some(w) = self.host.wm.get_mut(wid) {
                        w.view_top = target_row;
                    }
                    if let Some(cid) = win.cursor_id
                        && let Some(c) = self.vm.buffers.cursor_mut(cid)
                    {
                        c.move_to(target_row, c.pos.col);
                    }
                    return;
                }
                // Interactive horizontal scrollbar click
                if reg == WindowRegion::ScrollHorz {
                    let left_x = win.rect.x1 + 1;
                    let right_x = win.rect.x2 - 1;
                    let target_col = if x <= left_x {
                        win.view_left.saturating_sub(4).max(1)
                    } else if x >= right_x {
                        win.view_left + 4
                    } else {
                        1 + ((x - left_x) as usize) * 2
                    };
                    if let Some(w) = self.host.wm.get_mut(wid) {
                        w.view_left = target_col;
                    }
                    return;
                }
                // Click sulla riga menubar: apre esattamente la voce cliccata (rispetta `south_status`)!
                let bar_y = if (win.maximized && !win.south_status) || (!win.maximized && win.has_border) {
                    win.rect.y1 + 1
                } else {
                    win.rect.y1
                };
                if win.has_menubar && y == bar_y {
                    let bar_idx = self.host.wm.menubar_item_at(&win, x).unwrap_or(0);
                    self.open_menubar(bar_idx);
                    return;
                }
                // Click sulla Toolbar interattiva (`Window -> Tool Bar` / `Ctrl+F8`)
                if let Some(ty) = win.toolbar_y()
                    && y == ty
                    && let Some(action) = self.host.wm.toolbar_action_at(&win, x)
                {
                    self.run_toolbar_action(action);
                    return;
                }
                // Click sulla barra drive del File Manager (`<♦>  <C>  <D> ...`)
                let drv_y = (if win.maximized && win.south_status {
                    win.rect.y1
                } else {
                    win.rect.y1 + 1
                }) + if win.has_menubar { 1 } else { 0 }
                    + if win.has_toolbar { 1 } else { 0 };
                if win.kind == WindowKind::FileManager
                    && !win.fmgr_drives.is_empty()
                    && y == drv_y
                    && let Some(drv) = self.host.wm.drive_at(&win, x)
                {
                    if drv.is_empty() {
                        if let Some(cur_dir) = self.fmgr_windows.get(&wid).map(|f| f.dir.clone()) {
                            self.fmgr_enter_dir(wid, &cur_dir);
                        }
                    } else {
                        let target = if cfg!(windows) {
                            PathBuf::from(format!("{drv}:\\"))
                        } else {
                            PathBuf::from(&drv)
                        };
                        self.fmgr_enter_dir(wid, &target);
                    }
                    return;
                }
                let cr = win.client_rect();
                if cr.contains(x, y) {
                    let click_row = win.view_top + (y - cr.y1) as usize;
                    let mut click_col = win.view_left + (x - cr.x1) as usize;
                    let max_r = win
                        .buf_id
                        .and_then(|b| self.vm.buffers.get(b))
                        .map(|b| b.line_count())
                        .unwrap_or(1);
                    let clamped_row = click_row.min(max_r);

                    // Split Hex View click-to-pane (`MOUSE.AML:77-83`)
                    if win.kind == WindowKind::Edit && win.settings.hex_view {
                        let vis_cols = cr.width().max(1) as usize;
                        let hex_text_cols = ((vis_cols.saturating_sub(3)) / 4).max(1) as i32;
                        let div_x = cr.x1 + hex_text_cols;
                        if x > div_x {
                            let byte_idx = ((x - div_x - 2).max(0) / 3) as usize;
                            click_col = win.view_left + byte_idx;
                            if let Some(w) = self.host.wm.get_mut(wid) {
                                w.hex_nibble = Some(0);
                            }
                        } else if let Some(w) = self.host.wm.get_mut(wid) {
                            w.hex_nibble = None;
                        }
                    }

                    if let Some(cid) = win.cursor_id
                        && let Some(c) = self.vm.buffers.cursor_mut(cid)
                    {
                        c.move_to(clamped_row, click_col);
                    }
                    if win.kind == WindowKind::Edit
                        && let Some(bid) = win.buf_id
                    {
                        if event == "<ltriple>" {
                            // `MOUSE.AML` L156-162: triple-click marks word
                            self.mark_word_at_cursor(bid, Position::new(clamped_row, click_col));
                        } else if event == "<ldouble>" {
                            // `MOUSE.AML` L138-150: double-click marks according to `MouMarkD` (`l`/`k`/`s`)
                            let before = self.vm.buffers.current_mark_for_buf(bid);
                            if let Some(old_mid) = self.vm.buffers.current_mark_id() {
                                self.vm.buffers.destroy_mark(old_mid);
                            }
                            let mtype = match self.config.mou_mark_d {
                                'k' => MarkType::Column,
                                's' => MarkType::Stream,
                                _ => MarkType::Line,
                            };
                            let p = Position::new(clamped_row, click_col);
                            let mid = self.vm.buffers.start_mark(bid, mtype, p);
                            if let Some(m) = self.vm.buffers.mark_mut(mid) {
                                m.extending = false;
                            }
                            self.record_mark_undo(bid, before);
                        } else if event == "<lbutton>" {
                            let before_mark = self.vm.buffers.current_mark_for_buf(bid);
                            self.drag_state = Some(MouseDrag::Mark {
                                win_id: wid,
                                bid,
                                anchor: Position::new(clamped_row, click_col),
                                started: false,
                                before_mark,
                            });
                        }
                    }
                    if win.kind == WindowKind::FileManager {
                        if event == "<ctrl lbutton>" {
                            if let Some(cid) = win.cursor_id {
                                self.fmgr_toggle_mark_at_cursor(wid, cid, max_r);
                            }
                        } else if event == "<shift lbutton>"
                            && let Some(prev_r) = self.last_fmgr_click_row
                            && let Some(fm) = self.fmgr_windows.get_mut(&wid)
                        {
                            let lo = prev_r.min(clamped_row);
                            let hi = prev_r.max(clamped_row);
                            for r in lo..=hi {
                                if let Some(e) = fm.entries.get_mut(r.saturating_sub(1))
                                    && !e.is_parent
                                {
                                    e.marked = true;
                                }
                            }
                            let sr = fm.status_right();
                            if let Some(bid) = win.buf_id
                                && let Some(buf) = self.vm.buffers.get_mut(bid)
                            {
                                fm.populate_buffer(buf);
                            }
                            if let Some(w) = self.host.wm.get_mut(wid) {
                                w.fmgr_status_right = sr;
                            }
                        } else if event == "<ldouble>" {
                            self.handle_fmgr_key("<enter>", None);
                        }
                        self.last_fmgr_click_row = Some(clamped_row);
                    }
                }
            }
        } else if event == "<ldouble>" {
            // Double-click empty desktop opens Window List (`KBD.AML`: `winlist`)
            self.open_window_list_popup(PopupAction::WindowList, "Windows");
        }
    }
}
