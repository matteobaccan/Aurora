// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

use super::*;

impl AuroraApp {
    pub(super) fn handle_confirm_key(&mut self, key: &str, ch: Option<char>) {
        let Some(mut cf) = self.confirm.take() else {
            return;
        };
        let n_btns = cf.buttons.len().max(1);
        let action = cf.action.clone();
        let choice = if key == "<esc>" {
            Some(n_btns - 1)
        } else if key == "<enter>" {
            Some(cf.selected_btn)
        } else if key == "<left>" || key == "<shift tab>" {
            cf.selected_btn = (cf.selected_btn + n_btns - 1) % n_btns;
            self.confirm = Some(cf);
            None
        } else if key == "<right>" || key == "<tab>" {
            cf.selected_btn = (cf.selected_btn + 1) % n_btns;
            self.confirm = Some(cf);
            None
        } else if let Some(c) = ch {
            let low = c.to_ascii_lowercase();
            if let Some(idx) = cf
                .buttons
                .iter()
                .position(|b| b.chars().next().is_some_and(|fc| fc.to_ascii_lowercase() == low))
            {
                Some(idx)
            } else {
                self.confirm = Some(cf);
                None
            }
        } else {
            self.confirm = Some(cf);
            None
        };

        if let Some(btn) = choice {
            match action {
                ConfirmAction::CloseActiveWindow => match btn {
                    0 => {
                        self.save_current_buffer();
                        self.close_active_window();
                    }
                    1 => self.close_active_window(),
                    _ => {}
                },
                ConfirmAction::QuitAll => match btn {
                    0 => {
                        self.save_all_modified_buffers();
                        self.fire_event_hook("onexit", vec![]);
                        self.should_quit = true;
                    }
                    1 => {
                        self.fire_event_hook("onexit", vec![]);
                        self.should_quit = true;
                    }
                    _ => {}
                },
                ConfirmAction::ReloadBuffer { buf_id, path } => match btn {
                    0 => {
                        if let Some(b) = self.vm.buffers.get_mut(buf_id) {
                            match b.reload_from_disk(&path, TextEncoding::Cp437) {
                                Ok(_) => {
                                    if let Some(st) = file_stamp(&path) {
                                        self.file_stamps.insert(buf_id, st);
                                    }
                                    self.set_status(&format!("Reloaded {}", path.display()));
                                }
                                Err(e) => self.set_status(&format!("Reload failed: {e}")),
                            }
                        }
                    }
                    _ => {
                        if let Some(st) = file_stamp(&path) {
                            self.file_stamps.insert(buf_id, st);
                        }
                        if btn == 1 {
                            self.set_status("Kept in-memory buffer");
                        }
                    }
                },
                ConfirmAction::FmgrDelete { targets } => {
                    if btn == 0 {
                        self.fmgr_execute_delete(&targets);
                    } else {
                        self.set_status("Delete cancelled");
                    }
                }
                ConfirmAction::FmgrTouch { win_id, targets } => {
                    if btn == 0 {
                        self.fmgr_execute_touch(win_id, &targets);
                    } else {
                        self.set_status("Touch cancelled");
                    }
                }
                ConfirmAction::SaveFileConflict { path, block_only } => match btn {
                    0 => {
                        if block_only {
                            self.perform_save_block(&path, false);
                        } else {
                            self.perform_save_as(&path, false);
                        }
                    }
                    1 => {
                        if block_only {
                            self.perform_save_block(&path, true);
                        } else {
                            self.perform_save_as(&path, true);
                        }
                    }
                    _ => self.set_status("Save cancelled"),
                },
                ConfirmAction::FmgrConflict { is_move, mut remaining } => {
                    match btn {
                        0 => {
                            // Replace this one
                            if !remaining.is_empty() {
                                let pair = remaining.remove(0);
                                self.fmgr_process_transfer_queue(vec![pair], is_move, true);
                                if !remaining.is_empty() {
                                    self.fmgr_process_transfer_queue(remaining, is_move, false);
                                }
                            }
                        }
                        1 => {
                            // Replace All
                            self.fmgr_process_transfer_queue(remaining, is_move, true);
                        }
                        2 => {
                            // Skip this one
                            if !remaining.is_empty() {
                                remaining.remove(0);
                            }
                            if !remaining.is_empty() {
                                self.fmgr_process_transfer_queue(remaining, is_move, false);
                            }
                        }
                        _ => self.set_status("Transfer cancelled"),
                    }
                }
                ConfirmAction::InfoDismiss => {}
                ConfirmAction::ReplaceConfirm {
                    pattern,
                    replacement,
                    row,
                    col,
                    match_len,
                } => match btn {
                    0 => {
                        // Replace this match and search next
                        if let Some(b) = self.vm.buffers.current_mut() {
                            b.undo.begin_group();
                            b.delete_chars(row, col, match_len);
                            b.insert_text(row, col, &replacement);
                            b.undo.end_group();
                        }
                        let next_pos = Position::new(row, col + replacement.chars().count());
                        self.continue_interactive_replace(&pattern, &replacement, next_pos);
                    }
                    1 => {
                        // Skip this match and search next
                        let next_pos = Position::new(row, col + match_len.max(1));
                        self.continue_interactive_replace(&pattern, &replacement, next_pos);
                    }
                    2 => {
                        // Replace All remaining
                        self.run_replace_with_opts(&pattern, &replacement, self.search_opts, true);
                    }
                    _ => self.set_status("Replace stopped"),
                },
            }
        }
    }

    pub fn open_macro_list_popup(&mut self) {
        let entries: Vec<PopupEntry> = self
            .macro_catalog
            .iter()
            .map(|(name, desc)| PopupEntry {
                label: format!("{name:<10} {desc}"),
                payload: name.clone(),
            })
            .collect();
        self.popup = Some(ActivePopup {
            action: PopupAction::MacroList,
            list: PopupList::new(
                "Macro      Description",
                entries,
                "Enter=Run  Ins=Add  Del=Remove  Ctrl-C=Change  F1=Help  Esc=Exit",
            ),
        });
    }

    pub fn open_palette_picker(&mut self) {
        let original = self.host.wm.palette.clone();
        let entries: Vec<PopupEntry> = AuroraPalette::builtin_themes()
            .iter()
            .map(|&(id, label, desc)| PopupEntry {
                label: format!("{label:<22} {desc}"),
                payload: id.to_string(),
            })
            .collect();
        self.popup = Some(ActivePopup {
            action: PopupAction::PalettePicker { original },
            list: PopupList::new(
                "Color Palette (Live Preview)",
                entries,
                "Up/Down=Preview  Enter=Apply  Esc=Cancel",
            ),
        });
    }

    pub fn open_help_topics_popup(&mut self) {
        let topics = load_help_topics(&self.vm.bootpath);
        let entries: Vec<PopupEntry> = topics
            .into_iter()
            .map(|t| PopupEntry {
                label: t.title,
                payload: t.id,
            })
            .collect();
        self.popup = Some(ActivePopup {
            action: PopupAction::HelpTopics,
            list: PopupList::new(
                "Aurora-RS Help (F1)",
                entries,
                "Enter=Read Topic  Esc=Close",
            ),
        });
    }

    pub fn open_readonly_scratch_window(
        &mut self,
        title: &str,
        content: &str,
        syntax_ext: Option<&str>,
    ) -> Result<WinId> {
        let bid = self.vm.buffers.create_buf(title.to_string());
        if let Some(b) = self.vm.buffers.get_mut(bid) {
            b.lines.clear();
            for line in content.lines() {
                b.lines.push(aurora_buffer::Line::new(line));
            }
            if b.lines.is_empty() {
                b.lines.push(aurora_buffer::Line::new(""));
            }
            b.readonly = true;
            b.changed = false;
        }
        let cid = self.vm.buffers.create_cursor(bid)?;
        self.vm.buffers.set_current_cursor(cid);
        let syn_obj = syntax_ext.and_then(|ext| {
            let key = format!("builtin:{ext}");
            if !self.builtin_syntaxes.contains_key(&key)
                && let Some(def) = aurora_syntax::builtins::for_extension(ext)
            {
                self.builtin_syntaxes.insert(key.clone(), def);
            }
            self.builtin_syntaxes.contains_key(&key).then_some(key)
        });
        let wid = self
            .host
            .wm
            .create_window_of_kind(self.desktop_rect(), WindowKind::Edit);
        if let Some(win) = self.host.wm.get_mut(wid) {
            win.maximized = true;
            win.title = title.to_string();
            win.has_menubar = false;
            win.has_shadow = false;
            win.buf_id = Some(bid);
            win.cursor_id = Some(cid);
            win.syntax_obj = syn_obj;
            win.view_top = 1;
            win.view_left = 1;
        }
        self.vm.event_obj = "edit".into();
        Ok(wid)
    }

    pub fn open_find_dialog(&mut self) {
        let (init, opts, block_only) = if self.config.save_dialog {
            (self.last_search.as_str(), self.search_opts, self.search_block_only)
        } else {
            let so = if self.config.search_opt.is_empty() {
                SearchOptions::from_aml_flags("ix")
            } else {
                SearchOptions::from_aml_flags(&self.config.search_opt)
            };
            ("", so, self.config.search_opt.to_ascii_lowercase().contains('b'))
        };
        self.form_dialog = Some(FormDialog::find(
            init,
            opts.ignore_case,
            opts.regexp,
            opts.whole_word,
            opts.reverse,
            block_only,
        ));
    }

    pub fn open_replace_dialog(&mut self) {
        let (init_find, init_repl) = if self.config.save_dialog {
            (self.last_search.as_str(), self.last_replace.as_str())
        } else {
            ("", "")
        };
        let (opts, block_only, replace_all) = if self.config.replace_opt.trim().is_empty() {
            let opts = if self.config.save_dialog {
                self.search_opts
            } else if self.config.search_opt.is_empty() {
                SearchOptions::from_aml_flags("ix")
            } else {
                SearchOptions::from_aml_flags(&self.config.search_opt)
            };
            let block_only = if self.config.save_dialog {
                self.search_block_only
            } else {
                self.config.search_opt.to_ascii_lowercase().contains('b')
            };
            (opts, block_only, true)
        } else {
            let ro = self.config.replace_opt.to_ascii_lowercase();
            let ro_opts = SearchOptions::from_aml_flags(&ro);
            let block_only = ro.contains('b') || (self.config.save_dialog && self.search_block_only);
            let replace_all = ro.contains('a');
            (ro_opts, block_only, replace_all)
        };
        self.form_dialog = Some(FormDialog::replace(
            init_find,
            init_repl,
            opts.ignore_case,
            opts.regexp,
            opts.whole_word,
            block_only,
            replace_all,
        ));
    }

    pub(super) fn handle_form_key(&mut self, key: &str, ch: Option<char>) {
        let Some(mut form) = self.form_dialog.take() else {
            return;
        };
        match key {
            "<esc>" => {
                // Cancel
            }
            "<tab>" => {
                form.focus_next();
                self.form_dialog = Some(form);
            }
            "<shift tab>" => {
                form.focus_prev();
                self.form_dialog = Some(form);
            }
            "<down>" => {
                if form.focus == FormFocus::Listbox
                    && let Some(lb) = &mut form.listbox
                    && !lb.items.is_empty()
                {
                    lb.selected = (lb.selected + 1) % lb.items.len();
                    let vis = lb.height.clamp(2, 8);
                    if lb.selected < lb.scroll_top {
                        lb.scroll_top = lb.selected;
                    } else if lb.selected >= lb.scroll_top + vis {
                        lb.scroll_top = lb.selected + 1 - vis;
                    }
                } else {
                    form.focus_next();
                }
                self.form_dialog = Some(form);
            }
            "<up>" => {
                if form.focus == FormFocus::Listbox
                    && let Some(lb) = &mut form.listbox
                    && !lb.items.is_empty()
                {
                    lb.selected = if lb.selected > 0 {
                        lb.selected - 1
                    } else {
                        lb.items.len() - 1
                    };
                    let vis = lb.height.clamp(2, 8);
                    if lb.selected < lb.scroll_top {
                        lb.scroll_top = lb.selected;
                    } else if lb.selected >= lb.scroll_top + vis {
                        lb.scroll_top = lb.selected + 1 - vis;
                    }
                } else {
                    form.focus_prev();
                }
                self.form_dialog = Some(form);
            }
            "<enter>" => match form.focus {
                FormFocus::CancelButton => {}
                FormFocus::Button(i) => {
                    let is_cancel = form
                        .custom_buttons
                        .get(i)
                        .is_some_and(|b| b.eq_ignore_ascii_case("cancel") || b.eq_ignore_ascii_case("abort"));
                    if !is_cancel {
                        self.submit_form_dialog(form);
                    }
                }
                FormFocus::Field(0) if form.fields.len() > 1 => {
                    form.focus = FormFocus::Field(1);
                    self.form_dialog = Some(form);
                }
                _ => {
                    self.submit_form_dialog(form);
                }
            },
            "<backspace>" => {
                if let FormFocus::Field(i) = form.focus
                    && let Some(f) = form.fields.get_mut(i)
                {
                    f.value.pop();
                }
                self.form_dialog = Some(form);
            }
            _ => {
                if let Some(c) = ch {
                    match form.focus {
                        FormFocus::Field(i) => {
                            if let Some(f) = form.fields.get_mut(i) {
                                f.value.push(c);
                            }
                        }
                        FormFocus::Check(_) if c == ' ' => {
                            form.toggle_focused_check();
                        }
                        _ => {
                            let low = c.to_ascii_lowercase();
                            for chk in &mut form.checks {
                                if chk.hotkey == low {
                                    chk.checked = !chk.checked;
                                    break;
                                }
                            }
                        }
                    }
                }
                self.form_dialog = Some(form);
            }
        }
    }

    pub(super) fn submit_form_dialog(&mut self, form: FormDialog) {
        match form.kind {
            FormKind::Find => {
                let needle = form.fields.first().map(|f| f.value.clone()).unwrap_or_default();
                if needle.is_empty() {
                    return;
                }
                self.search_opts.ignore_case = form.checks.first().is_some_and(|c| c.checked);
                self.search_opts.regexp = form.checks.get(1).is_some_and(|c| c.checked);
                self.search_opts.whole_word = form.checks.get(2).is_some_and(|c| c.checked);
                self.search_opts.reverse = form.checks.get(3).is_some_and(|c| c.checked);
                self.search_block_only = form.checks.get(4).is_some_and(|c| c.checked);
                self.search_skip_folds = form.checks.get(5).is_some_and(|c| c.checked);
                self.last_search = needle.clone();
                self.run_search_with_opts(&needle, self.search_opts);
            }
            FormKind::Replace => {
                let needle = form.fields.first().map(|f| f.value.clone()).unwrap_or_default();
                let repl = form.fields.get(1).map(|f| f.value.clone()).unwrap_or_default();
                if needle.is_empty() {
                    return;
                }
                self.search_opts.ignore_case = form.checks.first().is_some_and(|c| c.checked);
                self.search_opts.regexp = form.checks.get(1).is_some_and(|c| c.checked);
                self.search_opts.whole_word = form.checks.get(2).is_some_and(|c| c.checked);
                self.search_block_only = form.checks.get(3).is_some_and(|c| c.checked);
                let replace_all = form.checks.get(4).is_none_or(|c| c.checked);
                self.search_skip_folds = form.checks.get(5).is_some_and(|c| c.checked);
                self.last_search = needle.clone();
                self.last_replace = repl.clone();
                if replace_all {
                    self.run_replace_with_opts(&needle, &repl, self.search_opts, true);
                } else {
                    let start = self
                        .host
                        .wm
                        .top_window()
                        .and_then(|id| self.host.wm.get(id))
                        .and_then(|w| w.cursor_id)
                        .and_then(|cid| self.vm.buffers.cursor(cid))
                        .map(|c| c.pos)
                        .unwrap_or(Position::new(1, 1));
                    self.continue_interactive_replace(&needle, &repl, start);
                }
            }
            FormKind::Sort => {
                let sort_opts = SortOptions {
                    ignore_case: form.checks.first().is_some_and(|c| c.checked),
                    descending: form.checks.get(1).is_some_and(|c| c.checked),
                    numeric: form.checks.get(2).is_some_and(|c| c.checked),
                };
                self.sync_active_cursor();
                if let Some(m) = self
                    .vm
                    .buffers
                    .current_mark_id()
                    .and_then(|id| self.vm.buffers.mark(id))
                    .cloned()
                {
                    if let Some(b) = self.vm.buffers.get_mut(m.buf_id) {
                        b.sort_block(&m, sort_opts);
                    }
                    self.set_status("Sorted marked block");
                } else if let Some(b) = self.vm.buffers.current_mut() {
                    let full_mark = aurora_buffer::Mark::new(
                        aurora_core::MarkId::new(0),
                        b.id,
                        MarkType::Line,
                        Position::new(1, 1),
                    );
                    let mut m = full_mark;
                    m.end = Position::new(b.line_count().max(1), 1);
                    b.sort_block(&m, sort_opts);
                    self.set_status("Sorted entire buffer");
                }
            }
            FormKind::Print => {
                if let Some(dev) = form.fields.first()
                    && !dev.value.trim().is_empty()
                {
                    self.host.print_cfg.device = dev.value.trim().to_string();
                }
                if let Some(pl) = form.fields.get(1)
                    && let Ok(n) = pl.value.trim().parse::<usize>()
                    && n >= 6
                {
                    self.host.print_cfg.page_lines = n;
                }
                if let Some(h) = form.fields.get(2) {
                    self.host.print_cfg.header = h.value.clone();
                }
                if let Some(f) = form.fields.get(3) {
                    self.host.print_cfg.footer = f.value.clone();
                }
                let mut opts = String::new();
                if form.checks.first().is_some_and(|c| c.checked) {
                    opts.push('h');
                }
                if form.checks.get(1).is_some_and(|c| c.checked) {
                    opts.push('f');
                }
                if form.checks.get(2).is_some_and(|c| c.checked) {
                    opts.push('p');
                }
                if form.checks.get(3).is_some_and(|c| c.checked) {
                    opts.push('l');
                }
                if form.checks.get(4).is_some_and(|c| c.checked) {
                    opts.push('e');
                }
                self.host.print_cfg.options = opts;
                self.set_status(&format!(
                    "Printer settings updated (device: {})",
                    self.host.print_cfg.device
                ));
            }
            FormKind::FmgrAttrs => {
                let ro = form.checks.first().is_some_and(|c| c.checked);
                let hi = form.checks.get(1).is_some_and(|c| c.checked);
                let sy = form.checks.get(2).is_some_and(|c| c.checked);
                let ar = form.checks.get(3).is_some_and(|c| c.checked);
                if let Some(top) = self.host.wm.top_window()
                    && let Some(cid) = self.host.wm.get(top).and_then(|w| w.cursor_id)
                {
                    let row = self.vm.buffers.cursor(cid).map(|c| c.pos.row).unwrap_or(1);
                    let targets: Vec<FmgrEntry> = self
                        .fmgr_windows
                        .get(&top)
                        .map(|fm| fm.target_entries(row))
                        .unwrap_or_default();
                    let mut ok_n = 0usize;
                    for e in &targets {
                        if write_os_attrs(&e.path, ro, hi, sy, ar).is_ok() {
                            ok_n += 1;
                        }
                    }
                    if let Some(d) = self.fmgr_windows.get(&top).map(|f| f.dir.clone()) {
                        self.fmgr_enter_dir(top, &d);
                    }
                    self.set_status(&format!("Updated attributes on {ok_n} item(s)"));
                }
            }
            FormKind::FmgrOptions => {
                if let Some(flt) = form.fields.first() {
                    let v = flt.value.trim();
                    self.fmgr_apply_filter(if v.is_empty() || v == "*" || v == "*.*" {
                        None
                    } else {
                        Some(v.to_string())
                    });
                }
                self.config.con_del = form.checks.first().is_some_and(|c| c.checked);
                self.config.con_rpl = form.checks.get(1).is_some_and(|c| c.checked);
                self.config.fmgr_quit = form.checks.get(2).is_some_and(|c| c.checked);
                self.set_status("Updated File Manager options");
            }
            FormKind::MarginsTabs => {
                if let Some(f) = form.fields.first()
                    && let Ok(v) = f.value.trim().parse::<usize>()
                {
                    self.config.lmargin = v.max(1);
                }
                if let Some(f) = form.fields.get(1)
                    && let Ok(v) = f.value.trim().parse::<usize>()
                {
                    self.config.rmargin = v.max(self.config.lmargin + 4);
                }
                if let Some(f) = form.fields.get(2)
                    && let Ok(v) = f.value.trim().parse::<usize>()
                {
                    self.config.tab_width = v.clamp(1, 32);
                    let tw = self.config.tab_width;
                    let bids = self.vm.buffers.buf_ids().to_vec();
                    for bid in bids {
                        if let Some(b) = self.vm.buffers.get_mut(bid) {
                            b.tab_width = tw;
                        }
                    }
                }
                if let Some(f) = form.fields.get(3) {
                    let parsed = EditorConfig::parse_var_tabs(&f.value);
                    if !parsed.is_empty() {
                        self.config.var_tabs = parsed;
                    }
                }
                if let Some(f) = form.fields.get(4) {
                    self.config.tab_opt = f.value.trim().to_ascii_lowercase();
                    let show_tab = self.config.tab_opt.contains('a');
                    for &wid in &self.host.wm.z_order_ids().to_vec() {
                        if let Some(w) = self.host.wm.get_mut(wid) {
                            w.show_tab_glyph = show_tab;
                        }
                    }
                }
                if let Some(f) = form.fields.get(5) {
                    self.config.format_opt = f.value.trim().to_ascii_lowercase();
                }
                self.set_status(&format!(
                    "Margins {}..{}  TabWidth={}  TabOpt={}  Fmt={}",
                    self.config.lmargin,
                    self.config.rmargin,
                    self.config.tab_width,
                    self.config.tab_opt,
                    self.config.format_opt
                ));
            }
            FormKind::ConfigSection(sec) => {
                let msg = apply_config_section_dialog(sec, &form, &mut self.config);
                // Apply live visual flags immediately to open windows
                let has_b = self.config.win_border != 'n';
                let bstyle = if self.config.win_border == '2' {
                    aurora_tui::BorderStyle::DOUBLE
                } else {
                    aurora_tui::BorderStyle::SINGLE
                };
                let eot_str = if self.config.eot_line.is_empty() {
                    String::from("------ End of Text ------")
                } else {
                    self.config.eot_line.clone()
                };
                let show_tab = self.config.tab_opt.to_ascii_lowercase().contains('a');
                for &wid in &self.host.wm.z_order_ids().to_vec() {
                    if let Some(w) = self.host.wm.get_mut(wid) {
                        w.has_border = has_b;
                        w.border = bstyle;
                        w.highlight_modified = self.config.mod_line_high;
                        w.highlight_cursor_line = self.config.cur_high;
                        w.eot_string = eot_str.clone();
                        w.show_tab_glyph = show_tab;
                    }
                }
                if sec == CFG_SEC_DELIM {
                    self.host.wm.bg_char = self.config.vid_str.chars().next().unwrap_or('░');
                    if form.checks.first().is_some_and(|c| c.checked) {
                        let le = self.config.default_line_ending();
                        if let Some(b) = self.vm.buffers.current_mut() {
                            b.line_ending = le;
                        }
                    }
                }
                if sec == CFG_SEC_SEARCH_STYLE {
                    self.search_opts = if self.config.search_opt.is_empty() {
                        SearchOptions::from_aml_flags("ix")
                    } else {
                        SearchOptions::from_aml_flags(&self.config.search_opt)
                    };
                    self.search_block_only = self.config.search_opt.to_ascii_lowercase().contains('b');
                    self.search_skip_folds = self.config.search_opt.to_ascii_lowercase().contains('f');
                    self.line_draw = match self.config.line_style {
                        1 => LineDrawStyle::Single,
                        2 => LineDrawStyle::Double,
                        3 => LineDrawStyle::DoubleHorz,
                        4 => LineDrawStyle::DoubleVert,
                        _ => LineDrawStyle::Off,
                    };
                    let edit_bar_ok = self.host.wm.edit_menubar.is_some();
                    let fmgr_bar_ok = self.host.wm.fmgr_menubar.is_some();
                    for &wid in &self.host.wm.z_order_ids().to_vec() {
                        if let Some(w) = self.host.wm.get_mut(wid) {
                            match w.kind {
                                WindowKind::Edit => w.apply_style_flags(&self.config.edit_style, edit_bar_ok),
                                WindowKind::FileManager => w.apply_style_flags(&self.config.fmgr_style, fmgr_bar_ok),
                                _ => {}
                            }
                        }
                    }
                }
                if sec == CFG_SEC_FMGR || sec == CFG_SEC_INTNL {
                    self.refresh_all_fmgr_formatting();
                }
                self.set_status(&msg);
            }
            FormKind::AmlCustom => {
                let vals: Vec<String> = form.fields.iter().map(|f| f.value.clone()).collect();
                let checked: Vec<String> = form
                    .checks
                    .iter()
                    .filter(|c| c.checked)
                    .map(|c| c.label.clone())
                    .collect();
                self.host.last_dialog_values = vals.clone();
                self.set_status(&format!(
                    "Dialog '{}' submitted ({} fields, {} checked)",
                    form.title,
                    vals.len(),
                    checked.len()
                ));
            }
        }
    }

    pub(super) fn continue_interactive_replace(&mut self, pattern: &str, replacement: &str, start: Position) {
        self.sync_active_cursor();
        let Some(top) = self.host.wm.top_window() else { return };
        let Some(cid) = self.host.wm.get(top).and_then(|w| w.cursor_id) else { return };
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
            .map(|b| b.find(pattern, start, self.search_opts, mark_bound.as_ref(), self.search_skip_folds))
            .transpose()
            .map(|o| o.flatten())
        {
            if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                c.move_to(m.row, m.col);
            }
            self.ensure_cursor_visible();
            self.confirm = Some(ConfirmState {
                action: ConfirmAction::ReplaceConfirm {
                    pattern: pattern.to_string(),
                    replacement: replacement.to_string(),
                    row: m.row,
                    col: m.col,
                    match_len: m.len_chars,
                },
                title: "Replace".into(),
                message: format!("Replace occurrence at {}:{}?", m.row, m.col),
                buttons: vec!["Replace".into(), "Skip".into(), "All".into(), "Quit".into()],
                selected_btn: 0,
            });
        } else {
            self.set_status(&format!("No more occurrences of '{pattern}'"));
        }
    }

    pub(super) fn run_search_with_opts(&mut self, query: &str, opt: SearchOptions) {
        self.sync_active_cursor();
        let Some(top) = self.host.wm.top_window() else { return };
        let Some(cid) = self.host.wm.get(top).and_then(|w| w.cursor_id) else { return };
        let pos = self.vm.buffers.cursor(cid).map(|c| c.pos).unwrap_or(Position::new(1, 1));
        let start = if opt.reverse {
            if pos.col > 1 {
                Position::new(pos.row, pos.col - 1)
            } else if pos.row > 1 {
                let prev_len = self
                    .vm
                    .buffers
                    .current()
                    .and_then(|b| b.line(pos.row - 1))
                    .map(|l| l.char_len())
                    .unwrap_or(0);
                Position::new(pos.row - 1, prev_len + 1)
            } else {
                self.set_status(&format!("Not found: {query}"));
                return;
            }
        } else {
            Position::new(pos.row, pos.col + 1)
        };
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
            self.set_status(&format!("Found at {}:{}", m.row, m.col));
            self.ensure_cursor_visible();
            self.fire_event_hook("onfound", vec![AmlValue::Int(m.len_chars as i32)]);
        } else {
            self.set_status(&format!("Not found: {query}"));
        }
    }

    pub fn run_replace_with_opts(
        &mut self,
        pattern: &str,
        replacement: &str,
        opt: SearchOptions,
        replace_all: bool,
    ) {
        self.sync_active_cursor();
        let Some(top) = self.host.wm.top_window() else { return };
        let Some(cid) = self.host.wm.get(top).and_then(|w| w.cursor_id) else { return };
        let start = if replace_all {
            Position::new(1, 1)
        } else {
            self.vm.buffers.cursor(cid).map(|c| c.pos).unwrap_or(Position::new(1, 1))
        };
        let mark_bound = if self.search_block_only {
            self.vm
                .buffers
                .current_mark_id()
                .and_then(|id| self.vm.buffers.mark(id))
                .cloned()
        } else {
            None
        };
        match self
            .vm
            .buffers
            .current_mut()
            .map(|b| {
                b.replace_with_folds(
                    pattern,
                    replacement,
                    start,
                    opt,
                    mark_bound.as_ref(),
                    replace_all,
                    self.search_skip_folds,
                )
            })
            .transpose()
        {
            Ok(Some((count, last_pos))) => {
                if let Some(p) = last_pos
                    && let Some(c) = self.vm.buffers.cursor_mut(cid)
                {
                    c.move_to(p.row, p.col);
                }
                self.set_status(&format!("Replaced {count} occurrence(s)"));
                self.ensure_cursor_visible();
            }
            Ok(None) => self.set_status("No active buffer"),
            Err(e) => self.set_status(&format!("Replace error: {e}")),
        }
    }

    pub(super) fn handle_ascii_chart_key(&mut self, key: &str) {
        let Some(mut chart) = self.ascii_chart.take() else {
            return;
        };
        match key {
            "<esc>" => {}
            "<up>" => {
                chart.move_delta(-1, 0);
                self.ascii_chart = Some(chart);
            }
            "<down>" => {
                chart.move_delta(1, 0);
                self.ascii_chart = Some(chart);
            }
            "<left>" => {
                chart.move_delta(0, -1);
                self.ascii_chart = Some(chart);
            }
            "<right>" => {
                chart.move_delta(0, 1);
                self.ascii_chart = Some(chart);
            }
            "<enter>" => {
                let ch = chart.selected_char();
                // If a Prompt is open underneath, insert directly into the Prompt input!
                if let Some(pr) = &mut self.prompt {
                    let mut chars: Vec<char> = pr.input.chars().collect();
                    let pos = pr.cursor.min(chars.len());
                    chars.insert(pos, ch);
                    pr.input = chars.into_iter().collect();
                    pr.cursor = pos + 1;
                    return;
                }
                self.sync_active_cursor();
                if let Some(top) = self.host.wm.top_window()
                    && let Some(win) = self.host.wm.get(top)
                    && win.kind == WindowKind::Edit
                    && let (Some(bid), Some(cid)) = (win.buf_id, win.cursor_id)
                {
                    let (pos, insert_mode) = self
                        .vm
                        .buffers
                        .cursor(cid)
                        .map(|c| (c.pos, c.insert_mode))
                        .unwrap_or((Position::new(1, 1), true));
                    let s = ch.to_string();
                    if let Some(b) = self.vm.buffers.get_mut(bid) {
                        if insert_mode {
                            b.insert_text(pos.row, pos.col, &s);
                        } else {
                            b.overlay_text(pos.row, pos.col, &s);
                        }
                        b.attach_cursor_to_last_undo(pos, Position::new(pos.row, pos.col + 1));
                    }
                    if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                        c.move_to(pos.row, pos.col + 1);
                    }
                    self.set_status(&format!("Inserted CP437 0x{:02X} ('{}')", chart.selected, ch));
                }
            }
            _ => {
                self.ascii_chart = Some(chart);
            }
        }
    }

    pub fn open_diff_files(&mut self, left_path: &Path, right_path: &Path) -> Result<()> {
        let lt = std::fs::read_to_string(left_path)
            .map_err(|e| aurora_core::AuroraError::Io(e.to_string()))?;
        let rt = std::fs::read_to_string(right_path)
            .map_err(|e| aurora_core::AuroraError::Io(e.to_string()))?;
        let ll: Vec<&str> = lt.lines().collect();
        let rl: Vec<&str> = rt.lines().collect();
        let diff = diff_lines(
            left_path.to_string_lossy().to_string(),
            &ll,
            right_path.to_string_lossy().to_string(),
            &rl,
        );
        self.diff_view = Some(DiffViewState::new(diff));
        Ok(())
    }

    pub(super) fn handle_diff_key(&mut self, key: &str, ch: Option<char>) {
        let Some(mut dv) = self.diff_view.take() else {
            return;
        };
        let max_idx = dv.diff.rows.len().saturating_sub(1);
        let page = (self.host.screen.height as usize).saturating_sub(3).max(1);
        match (key, ch.map(|c| c.to_ascii_lowercase())) {
            ("<esc>", _) | (_, Some('q')) => {
                // Close diff view
                return;
            }
            ("<up>", _) => dv.cursor_row = dv.cursor_row.saturating_sub(1),
            ("<down>", _) => dv.cursor_row = (dv.cursor_row + 1).min(max_idx),
            ("<pgup>", _) => dv.cursor_row = dv.cursor_row.saturating_sub(page),
            ("<pgdn>", _) => dv.cursor_row = (dv.cursor_row + page).min(max_idx),
            ("<home>", _) => dv.cursor_row = 0,
            ("<end>", _) => dv.cursor_row = max_idx,
            ("<left>", _) => dv.scroll_left = dv.scroll_left.saturating_sub(4),
            ("<right>", _) => dv.scroll_left += 4,
            ("<f8>", _) | (_, Some('n')) => {
                if let Some(next) = dv.diff.next_hunk(dv.cursor_row) {
                    dv.cursor_row = next;
                }
            }
            ("<f7>", _) | (_, Some('p')) => {
                if let Some(prev) = dv.diff.prev_hunk(dv.cursor_row) {
                    dv.cursor_row = prev;
                }
            }
            _ => {}
        }
        self.diff_view = Some(dv);
    }

    pub fn open_git_diff(&mut self) {
        self.sync_active_cursor();
        let Some(cur_path) = self.vm.buffers.current().map(|b| PathBuf::from(&b.name)) else {
            return;
        };
        match crate::git::git_diff_file(&cur_path) {
            Ok(out) => {
                let fname = cur_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("file");
                let _ = self.open_readonly_scratch_window(
                    &format!("[Git Diff] {fname}"),
                    &out,
                    Some("diff"),
                );
            }
            Err(e) => self.set_status(&format!("Git diff error: {e}")),
        }
    }

    pub fn open_git_blame(&mut self) {
        self.sync_active_cursor();
        let Some(cur_path) = self.vm.buffers.current().map(|b| PathBuf::from(&b.name)) else {
            return;
        };
        match crate::git::git_blame_file(&cur_path) {
            Ok(out) => {
                let fname = cur_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("file");
                let _ = self.open_readonly_scratch_window(
                    &format!("[Git Blame] {fname}"),
                    &out,
                    None,
                );
            }
            Err(e) => self.set_status(&format!("Git blame error: {e}")),
        }
    }

    /// Checks open on-disk Edit buffers for external changes and opens a reload confirmation dialog.
    pub fn check_external_file_changes(&mut self) -> bool {
        if self.confirm.is_some() || self.prompt.is_some() || self.form_dialog.is_some() {
            return false;
        }
        let ids: Vec<BufId> = self.file_stamps.keys().copied().collect();
        for bid in ids {
            let Some(old_stamp) = self.file_stamps.get(&bid).copied() else {
                continue;
            };
            let Some(buf) = self.vm.buffers.get(bid) else {
                self.file_stamps.remove(&bid);
                continue;
            };
            if buf.readonly {
                continue;
            }
            let path = PathBuf::from(&buf.name);
            if let Some(new_stamp) = file_stamp(&path)
                && new_stamp != old_stamp
            {
                let fname = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(&buf.name)
                    .to_string();
                let warn = if buf.changed {
                    format!("{fname} changed on disk (unsaved edits!). Reload?")
                } else {
                    format!("{fname} changed on disk. Reload?")
                };
                self.confirm = Some(ConfirmState::ync(
                    ConfirmAction::ReloadBuffer { buf_id: bid, path },
                    "File Changed",
                    warn,
                ));
                return true;
            }
        }
        false
    }

    // =======================================================================
    // M10 / M11 / M12 Complete Feature Helpers
    // =======================================================================

    pub fn open_style_picker(&mut self) {
        let entries: Vec<PopupEntry> = EditorKeyStyle::all()
            .iter()
            .map(|&(st, name, desc)| {
                let active = if st == self.key_style { "*" } else { " " };
                PopupEntry {
                    label: format!("{active} {name:<10} {desc}"),
                    payload: name.to_string(),
                }
            })
            .collect();
        self.popup = Some(ActivePopup {
            action: PopupAction::StylePicker,
            list: PopupList::new("Keyboard Style (STYLE/*.AML)", entries, "Enter=Apply  Esc=Cancel"),
        });
    }

    pub fn run_named_macro_entry(&mut self, entry: &str) {
        let mut parts = entry.split_whitespace();
        let Some(macro_name) = parts.next() else { return };
        let trailing_str: Vec<&str> = parts.collect();
        let trailing_args: Vec<AmlValue> = trailing_str
            .iter()
            .map(|&s| AmlValue::Str(s.to_string()))
            .collect();
        let low = macro_name.to_ascii_lowercase();
        let cur_mark = self
            .vm
            .buffers
            .current_mark_id()
            .and_then(|id| self.vm.buffers.mark(id))
            .cloned();

        match low.as_str() {
            // --- Interactive Visual VGA Tools & Pickers ---
            "palette" => self.open_palette_picker(),
            "ascii" | "ascii2" => self.ascii_chart = Some(AsciiChartDialog::default()),
            "calcpad" => self.active_tool = Some(InteractiveTool::CalcPad(CalcPadState::default())),
            "calendar" => self.active_tool = Some(InteractiveTool::Calendar(CalendarState::today(false))),
            "calen4" => self.active_tool = Some(InteractiveTool::Calendar(CalendarState::today(true))),
            "clock" => self.active_tool = Some(InteractiveTool::BigClock),
            "clrchart" => self.active_tool = Some(InteractiveTool::ColorChart(ColorChartState::default())),
            "stopwtch" => self.active_tool = Some(InteractiveTool::Stopwatch(StopwatchState::new())),
            "keycodes" => self.active_tool = Some(InteractiveTool::KeyCodes(KeyCodesState::default())),
            "scrsaver" => self.active_tool = Some(InteractiveTool::ScreenSaver { tick: 0 }),
            "zapem" => self.active_tool = Some(InteractiveTool::ZapEm(ZapEmState::new())),
            "style" => self.open_style_picker(),
            "alarm" => {
                self.open_prompt(
                    PromptKind::MacroAlarm,
                    "Set alarm (HH:MM Message):",
                    &format!("{} Reminder", current_hhmm()),
                    "alarm",
                );
            }
            "dlgdemo" => {
                let demo = r#"
                    dialog "AML Dialog Box Demo (Dlgdemo)" 54 14
                    field "User Name:" 2 2 30 "Aurora User"
                    field "Project:" 2 4 30 "Aurora-RS v0.5.0"
                    groupbox "Enable AutoIndent" 2 6 24
                    groupbox "Enable Syntax" 2 7 24
                    button "Ok" 40 2 8
                    button "Cancel" 40 4 8
                    showdialog
                "#;
                let _ = self.vm.eval_source("dlgdemo", demo, &mut self.host);
                if let Some(dlg) = self.host.pending_aml_dialog.take() {
                    self.form_dialog = Some(dlg);
                }
            }

            // --- Text & Block Processing Macros (Group A) ---
            "capital" => {
                if let Some(b) = self.vm.buffers.current_mut() {
                    let n = capital_buffer(b, cur_mark.as_ref());
                    self.set_status(&format!("Capitalized {n} line(s)"));
                }
            }
            "compress" => {
                let q = self.last_search.clone();
                self.open_prompt(PromptKind::MacroCompress, "Compress (keep lines matching):", &q, "search");
            }
            "countchr" => {
                if let Some(b) = self.vm.buffers.current() {
                    let (ch_n, nb_n, l_n, bytes_n) = count_chars(b, cur_mark.as_ref());
                    self.set_status(&format!(
                        "Chars: {ch_n} (non-blank: {nb_n}) | Lines: {l_n} | Bytes: {bytes_n}"
                    ));
                }
            }
            "countwrd" => {
                if let Some(b) = self.vm.buffers.current() {
                    let (w_n, l_n) = count_words(b, cur_mark.as_ref());
                    self.set_status(&format!("Words: {w_n} across {l_n} line(s)"));
                }
            }
            "countlin" => {
                let dir = self.current_working_dir();
                let (files, lines, report) = count_lines_recursive(&dir, 500);
                let _ = self.open_readonly_scratch_window("[Count Lines]", &report, None);
                self.set_status(&format!("Counted {lines} line(s) in {files} file(s)"));
            }
            "delblank" => {
                if let Some(b) = self.vm.buffers.current_mut() {
                    let n = delete_blank_lines(b, cur_mark.as_ref());
                    self.set_status(&format!("Deleted {n} blank line(s)"));
                }
            }
            "deldup" => {
                if let Some(b) = self.vm.buffers.current_mut() {
                    let n = delete_duplicate_lines(b, cur_mark.as_ref());
                    self.set_status(&format!("Deleted {n} duplicate line(s)"));
                }
            }
            "drawbox" => {
                let style = self.line_draw;
                if let Some(m) = cur_mark
                    && let Some(b) = self.vm.buffers.get_mut(m.buf_id)
                {
                    draw_box_around_mark(b, &m, style);
                    self.set_status("Drew box around marked block");
                } else {
                    self.set_status("Mark a column or line block first (Alt+B / Alt+L)");
                }
            }
            "fillnum" => {
                self.open_prompt(
                    PromptKind::MacroFillNum,
                    "Fill numbers (start [step [width]]):",
                    "1 1 0",
                    "fillnum",
                );
            }
            "hilitewd" => self.highlight_word_at_cursor(),
            "longdate" => {
                let stamp = format_long_date_i18n(self.config.language, &self.config.ldate_opt);
                self.insert_text_at_active_cursor(&stamp);
                self.set_status(&stamp);
            }
            "longline" => {
                if let Some(top) = self.host.wm.top_window()
                    && let Some(bid) = self.host.wm.get(top).and_then(|w| w.buf_id)
                    && let Some(b) = self.vm.buffers.get(bid)
                {
                    let (row, len) = find_longest_line(b);
                    self.goto_line_in_window(top, row);
                    self.set_status(&format!("Longest line: L{row} ({len} chars)"));
                }
            }
            "paragrph" => {
                if let Some(top) = self.host.wm.top_window()
                    && let Some((bid, cid)) = self.host.wm.get(top).and_then(|w| Some((w.buf_id?, w.cursor_id?)))
                {
                    let cur_r = self.vm.buffers.cursor(cid).map(|c| c.pos.row).unwrap_or(1);
                    let target = self
                        .vm
                        .buffers
                        .get(bid)
                        .map(|b| find_next_paragraph(b, cur_r))
                        .unwrap_or(1);
                    self.goto_line_in_window(top, target);
                    self.set_status(&format!("Paragraph at L{target}"));
                }
            }
            "ruler" => {
                if let Some(top) = self.host.wm.top_window()
                    && let Some((bid, cid)) = self.host.wm.get(top).and_then(|w| Some((w.buf_id?, w.cursor_id?)))
                {
                    let row = self.vm.buffers.cursor(cid).map(|c| c.pos.row).unwrap_or(1);
                    if let Some(b) = self.vm.buffers.get_mut(bid) {
                        insert_ruler_line(b, row, 80);
                    }
                    self.set_status("Inserted 80-col ruler line");
                }
            }
            "sieve" => {
                let (primes, us) = run_sieve_benchmark();
                self.set_status(&format!("Sieve of Eratosthenes: {primes} primes in {us} us"));
            }
            "sortstr" => {
                let init = self
                    .vm
                    .buffers
                    .current()
                    .and_then(|b| {
                        cur_mark
                            .as_ref()
                            .filter(|m| m.buf_id == b.id)
                            .and_then(|m| b.extract_mark_lines(m).into_iter().next())
                    })
                    .unwrap_or_default();
                self.open_prompt(PromptKind::MacroSortStr, "Sort string/words:", &init, "sortstr");
            }
            "sumblock" => {
                if let Some(b) = self.vm.buffers.current() {
                    let (n, sum, avg, min, max) = sum_block_numbers(b, cur_mark.as_ref());
                    if n == 0 {
                        self.set_status("No numbers found in block/buffer");
                    } else {
                        self.set_status(&format!(
                            "Sum({n}): {sum:.4} | Avg: {avg:.4} | Min: {min} | Max: {max}"
                        ));
                    }
                }
            }
            "tabs" => {
                let entab = trailing_str
                    .first()
                    .is_some_and(|s| s.eq_ignore_ascii_case("e"));
                let tw = self.config.tab_width;
                if let Some(b) = self.vm.buffers.current_mut() {
                    let n = tabs_transform(b, cur_mark.as_ref(), tw, entab);
                    self.set_status(&format!(
                        "{} {n} line(s) (tab width {tw})",
                        if entab { "Entabbed" } else { "Detabbed" }
                    ));
                }
            }
            "trimline" => {
                if let Some(b) = self.vm.buffers.current_mut() {
                    let n = trim_trailing_lines(b, cur_mark.as_ref());
                    self.set_status(&format!("Trimmed trailing whitespace on {n} line(s)"));
                }
            }
            "beautycode" => {
                if let Some(b) = self.vm.buffers.current_mut() {
                    let n = beauty_code_clipper(b, cur_mark.as_ref());
                    self.set_status(&format!(
                        "BeautyCode: uppercased {n} Clipper/xBase keyword(s)"
                    ));
                }
            }
            "slang" => {
                if let Some(b) = self.vm.buffers.current_mut() {
                    let n = slang_transform(b, cur_mark.as_ref());
                    self.set_status(&format!("TWT-Slang: transformed {n} character(s)"));
                }
            }
            "repkey" => self.start_repkey_capture(),
            "openword" => self.open_word_at_cursor(),
            "caseword" => self.case_word_at_cursor(),
            "quote" => self.quote_block_or_paragraph(),
            "joinfixed" => self.join_line_fixed_cmd(),
            "autosave" => {
                let cur = self.config.auto_save_mins.to_string();
                self.open_prompt(
                    PromptKind::AutoSaveInterval,
                    "Autosave interval in minutes (0=disable):",
                    &cur,
                    "asave",
                );
            }
            "killhist" => self.clear_prompt_history(),
            "syntaxlang" => self.open_syntax_language_picker(),
            "tranedit" => self.open_edit_translations(),

            // --- File, Multi-File Search & Project Macros (Group B) ---
            "compare" => self.open_prompt(PromptKind::CompareWith, "Compare with file:", "", "open"),
            "booklist" => self.open_bookmark_list_popup(),
            "bookauto" => {
                self.bookauto_enabled = !self.bookauto_enabled;
                let bk_path = self.start_dir.join("bookmarks.dat");
                if self.bookauto_enabled {
                    let items: Vec<(String, String, usize, usize)> = self
                        .vm
                        .buffers
                        .all_bookmarks()
                        .filter_map(|bk| {
                            let bname = self.vm.buffers.get(bk.buf_id)?.name.clone();
                            Some((bk.name.clone(), bname, bk.pos.row, bk.pos.col))
                        })
                        .collect();
                    if items.is_empty() && bk_path.is_file() {
                        let loaded = load_bookmarks_file(&bk_path);
                        for (name, fname, r, c) in &loaded {
                            if let Some(bid) = self.vm.buffers.find_by_name(fname) {
                                self.vm.buffers.set_bookmark(name.clone(), bid, Position::new(*r, *c));
                            }
                        }
                        self.set_status(&format!("Bookauto ON (loaded {} bookmark(s))", loaded.len()));
                    } else {
                        let _ = save_bookmarks_file(&bk_path, &items);
                        self.set_status(&format!("Bookauto ON (saved {} bookmark(s))", items.len()));
                    }
                } else {
                    self.set_status("Bookauto OFF");
                }
            }
            "clipview" => self.open_clipboard_viewer_popup(),
            "tree" => self.open_directory_tree_popup(),
            "findo" => {
                let q = self.last_search.clone();
                if q.is_empty() {
                    self.open_prompt(PromptKind::Search, "Find Occurrences:", "", "search");
                } else {
                    self.open_find_occurrences_popup(&q);
                }
            }
            "scan" | "scan2" => {
                let q = self.last_search.clone();
                self.open_prompt(PromptKind::ScanFiles, "Scan files (Aurora regex):", &q, "scan");
            }
            "globrepl" => {
                self.open_prompt(
                    PromptKind::MacroGlobRepl,
                    "Global Replace (pattern => replacement):",
                    "",
                    "globrepl",
                );
            }
            "where" => {
                self.open_prompt(PromptKind::MacroWhereIs, "Where-is file mask (e.g. *.rs):", "*.*", "where");
            }
            "sweep" => {
                self.open_prompt(PromptKind::MacroSweep, "Sweep OS command across subdirs:", "", "cmd");
            }
            "saveall" => {
                self.save_all_modified_buffers();
                self.set_status("Saved all modified buffers");
            }
            "fattr" => self.handle_fmgr_key("<A>", Some('A')),
            "fcopy" => self.handle_fmgr_key("<C>", Some('C')),
            "filestat" => {
                if self.active_window_kind() == Some(WindowKind::FileManager) {
                    self.fmgr_show_statistics();
                } else if let Some(b) = self.vm.buffers.current() {
                    let (ch_n, nb_n, l_n, bytes_n) = count_chars(b, None);
                    let (w_n, _) = count_words(b, None);
                    let report = format!(
                        "=== File Statistics ===\nFile      : {}\nLines     : {l_n}\nWords     : {w_n}\nChars     : {ch_n} (non-blank: {nb_n})\nBytes     : {bytes_n}\nModified  : {}\n",
                        b.name, b.changed
                    );
                    let _ = self.open_readonly_scratch_window("[File Statistics]", &report, None);
                }
            }
            "desksave" | "projsave" => {
                let p = self.start_dir.join("default.prj");
                let _ = self.save_desktop(&p);
                self.set_status(&format!("Saved project to {}", p.display()));
            }
            "deskopen" | "projopen" => {
                let p = self.start_dir.join("default.prj");
                let _ = self.load_desktop(&p);
                self.set_status(&format!("Restored project from {}", p.display()));
            }

            // --- Toggles, Inspectors & Standalone System Macros ---
            "synch" => {
                if let Some(top) = self.host.wm.top_window()
                    && let Some(w) = self.host.wm.get_mut(top)
                {
                    w.settings.sync_scroll = !w.settings.sync_scroll;
                    let on = w.settings.sync_scroll;
                    self.set_status(if on { "Synch ON" } else { "Synch OFF" });
                }
            }
            "tabauto" => {
                self.tabauto_enabled = !self.tabauto_enabled;
                self.set_status(if self.tabauto_enabled { "Tabauto ON" } else { "Tabauto OFF" });
            }
            "template" => {
                self.template_enabled = !self.template_enabled;
                self.set_status(if self.template_enabled {
                    "Template Editing ON (type if/for/while/fn/match/struct + Tab)"
                } else {
                    "Template Editing OFF"
                });
            }
            "vcursor" => {
                if let Some(top) = self.host.wm.top_window()
                    && let Some(w) = self.host.wm.get_mut(top)
                {
                    w.vcursor_highlight = !w.vcursor_highlight;
                    let on = w.vcursor_highlight;
                    self.set_status(if on { "Vertical Cursor ON" } else { "Vertical Cursor OFF" });
                }
            }
            "winclock" => {
                self.win_clock_enabled = !self.win_clock_enabled;
                self.set_status(if self.win_clock_enabled {
                    "Window Clock ON"
                } else {
                    "Window Clock OFF"
                });
            }
            "status" => {
                self.custom_status_enabled = !self.custom_status_enabled;
                self.set_status(if self.custom_status_enabled {
                    "Custom Status Line ON"
                } else {
                    "Custom Status Line OFF"
                });
            }
            "keydef" => {
                let custom: Vec<(String, usize)> = self
                    .key_assigned_macros
                    .iter()
                    .map(|(k, v)| (k.clone(), v.len()))
                    .collect();
                let report = self.key_style.keydef_report(&custom);
                let _ = self.open_readonly_scratch_window("[Key Assignments]", &report, None);
            }
            "logevent" => {
                if !self.logging_events {
                    self.logging_events = true;
                    self.set_status("Event logging STARTED (run Logevent again to view)");
                } else {
                    self.logging_events = false;
                    let body = if self.event_log.is_empty() {
                        "(No events recorded yet)\n".into()
                    } else {
                        self.event_log.join("\n")
                    };
                    let _ = self.open_readonly_scratch_window("[Event Log]", &body, None);
                }
            }
            "install" | "installs" => {
                let info = format!(
                    "Aurora-RS v{} — Portable Zero-Dependency Installation\n\n\
                     No DOS/Win32 legacy setup is required.\n\
                     Bootpath : {}\n\
                     Start dir: {}\n\
                     Key style: {}\n",
                    env!("CARGO_PKG_VERSION"),
                    self.vm.bootpath.display(),
                    self.start_dir.display(),
                    self.key_style.name()
                );
                let _ = self.open_readonly_scratch_window("[Aurora-RS Setup]", &info, None);
            }

            // --- Custom external `.AML` macro file ---
            _ => {
                let direct = PathBuf::from(macro_name);
                let path = if direct.is_file() {
                    direct
                } else {
                    self.vm.resolve_bootpath(&format!("MACRO\\{macro_name}.AML"))
                };
                if path.is_file() {
                    match self.vm.eval_file_with_args(&path, trailing_args, &mut self.host) {
                        Ok(v) => {
                            if let Some(dlg) = self.host.pending_aml_dialog.take() {
                                self.form_dialog = Some(dlg);
                            }
                            self.set_status(&format!("Ran macro {macro_name}: {v}"));
                        }
                        Err(e) => self.set_status(&format!("Macro {macro_name} error: {e}")),
                    }
                } else {
                    self.set_status(&format!("Macro '{macro_name}' not found"));
                }
            }
        }
    }

    pub(super) fn show_about_window(&mut self) {
        let info = format!(
            "Aurora-RS v{}\n\
             Zero-Dependency Rust 2024 Rewrite of The Aurora Editor/32 v3.3\n\
             ==============================================================\n\
             Author : Matteo Baccan (https://github.com/matteobaccan/Aurora)\n\
             License: MIT\n\n\
             Loaded AML objects : {}\n\
             Open buffers       : {}\n\
             Open windows       : {}\n\
             Screen resolution  : {}x{} TrueColor VGA\n",
            env!("CARGO_PKG_VERSION"),
            self.vm.objects.len(),
            self.vm.buffers.buf_ids().len(),
            self.host.wm.window_count(),
            self.host.screen.width,
            self.host.screen.height,
        );
        let _ = self.open_readonly_scratch_window("[About Aurora-RS]", &info, None);
    }

    pub(super) fn open_context_help(&mut self, topic_id: &str) {
        // Context-sensitive word lookup under cursor (`Shift+F1` / `Shift+F2`)
        if let Some(word) = self.word_under_cursor()
            && let Some(doc) = lookup_aml_word_help(&word)
        {
            let _ = self.open_readonly_scratch_window(&format!("[Help: {word}]"), &doc, None);
            return;
        }
        let topics = load_help_topics(&self.vm.bootpath);
        if let Some(t) = topics.into_iter().find(|t| t.id == topic_id) {
            let _ = self.open_readonly_scratch_window(&format!("[Help] {}", t.title), &t.body, None);
        } else {
            self.open_help_topics_popup();
        }
    }

    pub(super) fn word_under_cursor(&self) -> Option<String> {
        let top = self.host.wm.top_window()?;
        let win = self.host.wm.get(top)?;
        if win.kind != WindowKind::Edit {
            return None;
        }
        let (bid, cid) = (win.buf_id?, win.cursor_id?);
        let pos = self.vm.buffers.cursor(cid)?.pos;
        let line = self.vm.buffers.get(bid)?.line(pos.row)?;
        let chars: Vec<char> = line.text.chars().collect();
        if chars.is_empty() {
            return None;
        }
        let idx = pos.col.saturating_sub(1).min(chars.len() - 1);
        let is_id = |c: char| c.is_alphanumeric() || c == '_' || c == '?';
        if !is_id(chars[idx]) {
            return None;
        }
        let mut s = idx;
        while s > 0 && is_id(chars[s - 1]) {
            s -= 1;
        }
        let mut e = idx;
        while e + 1 < chars.len() && is_id(chars[e + 1]) {
            e += 1;
        }
        Some(chars[s..=e].iter().collect())
    }

    pub fn open_config_hub_popup(&mut self) {
        self.popup = Some(ActivePopup {
            action: PopupAction::ConfigHub,
            list: PopupList::new(
                "Configuration and Setup (CFGMAIN)",
                config_hub_entries(),
                "Enter=Configure  Esc=Close",
            ),
        });
    }

    pub(super) fn open_config_hub_category(&mut self, cat: &str) {
        match cat {
            "defaults" => self.form_dialog = Some(build_config_section_dialog(CFG_SEC_DEFAULTS, &self.config)),
            "margins" => self.open_margins_tabs_dialog(),
            "editing" => self.form_dialog = Some(build_config_section_dialog(CFG_SEC_EDITING, &self.config)),
            "editing2" => self.form_dialog = Some(build_config_section_dialog(CFG_SEC_EDITING2, &self.config)),
            "saving" => self.form_dialog = Some(build_config_section_dialog(CFG_SEC_SAVING, &self.config)),
            "delim" => self.form_dialog = Some(build_config_section_dialog(CFG_SEC_DELIM, &self.config)),
            "fmgr" => self.form_dialog = Some(build_config_section_dialog(CFG_SEC_FMGR, &self.config)),
            "mouse" => self.form_dialog = Some(build_config_section_dialog(CFG_SEC_MOUSE_PROMPT, &self.config)),
            "intnl" => self.form_dialog = Some(build_config_section_dialog(CFG_SEC_INTNL, &self.config)),
            "search_style" => self.form_dialog = Some(build_config_section_dialog(CFG_SEC_SEARCH_STYLE, &self.config)),
            "print" => self.open_print_settings_dialog(),
            "palette" => self.open_palette_picker(),
            "style" => self.open_style_picker(),
            "save" => {
                let cfg_p = self.start_dir.join("aurora.cfg");
                let _ = self.config.save_config_file(&cfg_p);
                let _ = self.save_desktop(&self.start_dir.join("default.prj"));
                self.set_status(&format!("Saved configuration to {}", cfg_p.display()));
            }
            _ => {}
        }
    }

    pub fn open_syntax_language_picker(&mut self) {
        let mut entries = vec![PopupEntry {
            label: "None (Plain Text)".to_string(),
            payload: "__none__".to_string(),
        }];
        for &lang in aurora_syntax::builtins::supported_languages() {
            entries.push(PopupEntry {
                label: lang.to_string(),
                payload: format!("builtin:{lang}"),
            });
        }
        let mut aml_objs: Vec<String> = self
            .vm
            .objects
            .iter()
            .filter_map(|(k, o)| o.syntax.as_ref().map(|_| k.clone()))
            .collect();
        aml_objs.sort();
        for obj in aml_objs {
            entries.push(PopupEntry {
                label: format!("AML Syntax ({obj})"),
                payload: format!("aml:{obj}"),
            });
        }
        self.popup = Some(ActivePopup {
            action: PopupAction::SyntaxPicker,
            list: PopupList::new(
                "Syntax Highlighting Language",
                entries,
                "Enter=Apply  Esc=Cancel",
            ),
        });
    }

    pub(super) fn apply_syntax_picker_choice(&mut self, payload: &str, label: &str) {
        let Some(top) = self.host.wm.top_window() else { return };
        if payload == "__none__" {
            if let Some(w) = self.host.wm.get_mut(top) {
                w.syntax_obj = None;
                w.settings.syntax_highlight = false;
            }
            self.set_status("Syntax highlighting: None (Plain Text)");
            return;
        }
        if let Some(lang) = payload.strip_prefix("builtin:") {
            if let Some(def) = aurora_syntax::builtins::for_name(lang) {
                let key = format!("builtin_lang:{}", lang.to_ascii_lowercase());
                self.builtin_syntaxes.insert(key.clone(), def);
                if let Some(w) = self.host.wm.get_mut(top) {
                    w.syntax_obj = Some(key);
                    w.settings.syntax_highlight = true;
                }
                self.set_status(&format!("Syntax highlighting: {label}"));
            }
        } else if let Some(obj) = payload.strip_prefix("aml:") {
            if let Some(w) = self.host.wm.get_mut(top) {
                w.syntax_obj = Some(obj.to_string());
                w.settings.syntax_highlight = true;
            }
            self.set_status(&format!("Syntax highlighting: {label}"));
        }
    }

    pub fn clear_prompt_history(&mut self) {
        let count: usize = self.prompt_history.values().map(Vec::len).sum();
        self.prompt_history.clear();
        self.set_status(&format!("Cleared {count} prompt history entries"));
    }

}
