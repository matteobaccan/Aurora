// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

use super::*;

impl AuroraApp {
    pub(super) fn handle_fmgr_key(&mut self, key: &str, ch: Option<char>) {
        self.sync_active_cursor();
        let Some(top) = self.host.wm.top_window() else { return };
        let Some(cid) = self.host.wm.get(top).and_then(|w| w.cursor_id) else { return };
        let max_row = self.vm.buffers.current().map(|b| b.line_count()).unwrap_or(1);
        let page = self.host.wm.get(top).map(|w| w.client_rect().height().max(1) as isize).unwrap_or(15);

        // Drive-bar keyboard focus mode (`<tab>` focuses drives, Left/Right/Enter picks drive, Tab/Esc exits)
        if let Some(drv_idx) = self.fmgr_drive_focus {
            let drives = self
                .host
                .wm
                .get(top)
                .map(|w| w.fmgr_drives.clone())
                .unwrap_or_default();
            match key {
                "<tab>" | "<esc>" => {
                    self.fmgr_drive_focus = None;
                    self.set_status("Drive bar focus off");
                    return;
                }
                "<left>" => {
                    if !drives.is_empty() {
                        let next = (drv_idx + drives.len() - 1) % drives.len();
                        self.fmgr_drive_focus = Some(next);
                        self.set_status(&format!("Drive: <{}> (Enter=Switch, Tab=Exit)", drives[next]));
                    }
                    return;
                }
                "<right>" => {
                    if !drives.is_empty() {
                        let next = (drv_idx + 1) % drives.len();
                        self.fmgr_drive_focus = Some(next);
                        self.set_status(&format!("Drive: <{}> (Enter=Switch, Tab=Exit)", drives[next]));
                    }
                    return;
                }
                "<enter>" => {
                    self.fmgr_drive_focus = None;
                    if let Some(drv) = drives.get(drv_idx) {
                        let target = if cfg!(windows) {
                            PathBuf::from(format!("{drv}:\\"))
                        } else {
                            PathBuf::from(drv)
                        };
                        self.fmgr_enter_dir(top, &target);
                    }
                    return;
                }
                _ => {
                    self.fmgr_drive_focus = None;
                }
            }
        }

        match key {
            "<up>" => {
                self.fmgr_hotkey_prefix.clear();
                if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                    c.move_rel(-1, 0, max_row);
                }
            }
            "<down>" => {
                self.fmgr_hotkey_prefix.clear();
                if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                    c.move_rel(1, 0, max_row);
                }
            }
            "<left>" => {
                if let Some(w) = self.host.wm.get_mut(top) {
                    w.view_left = w.view_left.saturating_sub(4).max(1);
                }
            }
            "<right>" => {
                if let Some(w) = self.host.wm.get_mut(top) {
                    w.view_left += 4;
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
            "<home>" => {
                if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                    c.move_to(1, 1);
                }
            }
            "<end>" => {
                if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                    c.move_to(max_row, 1);
                }
            }
            "<tab>" => {
                let drives = self
                    .host
                    .wm
                    .get(top)
                    .map(|w| w.fmgr_drives.clone())
                    .unwrap_or_default();
                if !drives.is_empty() {
                    self.fmgr_drive_focus = Some(0);
                    self.set_status(&format!("Drive: <{}> (Left/Right/Enter, Tab=Exit)", drives[0]));
                } else {
                    self.cycle_window();
                }
                return;
            }
            "<enter>" | "<ctrl enter>" => {
                let close_fmgr = key == "<ctrl enter>" || self.config.fmgr_quit;
                let marked_files: Vec<PathBuf> = self
                    .fmgr_windows
                    .get(&top)
                    .map(|fm| {
                        fm.entries
                            .iter()
                            .filter(|e| e.marked && !e.is_dir)
                            .map(|e| e.path.clone())
                            .collect()
                    })
                    .unwrap_or_default();
                if !marked_files.is_empty() {
                    for p in &marked_files {
                        let _ = self.open_edit_file(p);
                    }
                    if close_fmgr {
                        self.fmgr_windows.remove(&top);
                        self.host.wm.destroy_window(top);
                    }
                    return;
                }
                let row = self.vm.buffers.cursor(cid).map(|c| c.pos.row).unwrap_or(1);
                let target = self
                    .fmgr_windows
                    .get(&top)
                    .and_then(|fm| fm.entry_at_row(row))
                    .cloned();
                if let Some(entry) = target {
                    if entry.is_dir {
                        if key == "<ctrl enter>" {
                            let _ = self.open_file_manager(&entry.path);
                            return;
                        }
                        self.fmgr_enter_dir(top, &entry.path);
                    } else {
                        let _ = self.open_edit_file(&entry.path);
                        if close_fmgr {
                            self.fmgr_windows.remove(&top);
                            self.host.wm.destroy_window(top);
                        }
                        return;
                    }
                }
            }
            "<backspace>" | "<ctrl backspace>" => {
                self.fmgr_hotkey_prefix.clear();
                let parent = self
                    .fmgr_windows
                    .get(&top)
                    .and_then(|fm| fm.dir.parent().map(|p| p.to_path_buf()));
                if let Some(p) = parent {
                    self.fmgr_enter_dir(top, &p);
                }
            }
            "<shift up>" => {
                self.fmgr_toggle_mark_at_cursor(top, cid, max_row);
                if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                    c.move_rel(-2, 0, max_row);
                }
            }
            "<shift down>" => {
                self.fmgr_toggle_mark_at_cursor(top, cid, max_row);
            }
            "<alt n>" => self.fmgr_set_sort(FmgrSort::Name),
            "<alt s>" => self.fmgr_set_sort(FmgrSort::Size),
            "<alt d>" => self.fmgr_set_sort(FmgrSort::Date),
            "<alt o>" => self.fmgr_set_sort(FmgrSort::DefaultOrder),
            "<f5>" => {
                let cur_dir = self.fmgr_windows.get(&top).map(|fm| fm.dir.clone());
                if let Some(d) = cur_dir {
                    self.fmgr_enter_dir(top, &d);
                }
            }
            "<alt a>" | "<alt m>" => {
                if let Some(fm) = self.fmgr_windows.get_mut(&top) {
                    fm.mark_all(true);
                    let mc = fm.marked_count();
                    let sr = fm.status_right();
                    if let Some(bid) = self.host.wm.get(top).and_then(|w| w.buf_id)
                        && let Some(buf) = self.vm.buffers.get_mut(bid) {
                            fm.populate_buffer(buf);
                        }
                    if let Some(w) = self.host.wm.get_mut(top) {
                        w.fmgr_status_right = sr;
                    }
                    self.status_hint = format!("{mc} marked (all)");
                }
            }
            "<alt u>" => {
                if let Some(fm) = self.fmgr_windows.get_mut(&top) {
                    fm.mark_all(false);
                    let sr = fm.status_right();
                    if let Some(bid) = self.host.wm.get(top).and_then(|w| w.buf_id)
                        && let Some(buf) = self.vm.buffers.get_mut(bid) {
                            fm.populate_buffer(buf);
                        }
                    if let Some(w) = self.host.wm.get_mut(top) {
                        w.fmgr_status_right = sr;
                    }
                    self.status_hint = "0 marked".into();
                }
            }
            "<alt i>" => {
                if let Some(fm) = self.fmgr_windows.get_mut(&top) {
                    fm.invert_marks();
                    let mc = fm.marked_count();
                    let sr = fm.status_right();
                    if let Some(bid) = self.host.wm.get(top).and_then(|w| w.buf_id)
                        && let Some(buf) = self.vm.buffers.get_mut(bid) {
                            fm.populate_buffer(buf);
                        }
                    if let Some(w) = self.host.wm.get_mut(top) {
                        w.fmgr_status_right = sr;
                    }
                    self.status_hint = format!("{mc} marked (inverted)");
                }
            }
            "<ins>" => {
                self.fmgr_toggle_mark_at_cursor(top, cid, max_row);
            }
            "<del>" => {
                self.fmgr_prompt_delete(top, cid);
            }
            _ if ch == Some(' ') => {
                self.fmgr_toggle_mark_at_cursor(top, cid, max_row);
            }
            _ if ch == Some('O') => {
                let close_fmgr = self.config.fmgr_quit;
                let marked_files: Vec<PathBuf> = self
                    .fmgr_windows
                    .get(&top)
                    .map(|fm| {
                        fm.entries
                            .iter()
                            .filter(|e| e.marked && !e.is_dir)
                            .map(|e| e.path.clone())
                            .collect()
                    })
                    .unwrap_or_default();
                if !marked_files.is_empty() {
                    for p in &marked_files {
                        let _ = self.open_edit_file(p);
                    }
                    if close_fmgr {
                        self.fmgr_windows.remove(&top);
                        self.host.wm.destroy_window(top);
                    }
                    return;
                }
                let row = self.vm.buffers.cursor(cid).map(|c| c.pos.row).unwrap_or(1);
                let target = self
                    .fmgr_windows
                    .get(&top)
                    .and_then(|fm| fm.entry_at_row(row))
                    .cloned();
                if let Some(entry) = target {
                    if entry.is_dir {
                        self.fmgr_enter_dir(top, &entry.path);
                    } else {
                        let _ = self.open_edit_file(&entry.path);
                        if close_fmgr {
                            self.fmgr_windows.remove(&top);
                            self.host.wm.destroy_window(top);
                        }
                        return;
                    }
                }
            }
            _ if ch == Some('E') => self.fmgr_set_sort(FmgrSort::Extension),
            _ if ch == Some('G') => self.fmgr_show_statistics(),
            _ if ch == Some('B') => {
                let blen = self.config.binary_length;
                let prefill = self
                    .selected_fmgr_file_path()
                    .map(|p| format!("{}/b{blen}", p.display()))
                    .unwrap_or_else(|| format!("/b{blen}"));
                self.open_prompt(PromptKind::OpenFile, "[file/ibcenz] Open:", &prefill, "open");
            }
            _ if ch == Some('C') => {
                let row = self.vm.buffers.cursor(cid).map(|c| c.pos.row).unwrap_or(1);
                if let Some(fm) = self.fmgr_windows.get(&top) {
                    let targets: Vec<PathBuf> = fm.target_entries(row).into_iter().map(|e| e.path).collect();
                    if !targets.is_empty() {
                        let def = fm.dir.to_string_lossy().to_string();
                        self.open_prompt(
                            PromptKind::FmgrCopyTo { targets },
                            "Copy to (file/dir): ",
                            &def,
                            "fmgr_copy",
                        );
                    }
                }
            }
            _ if ch == Some('M') => {
                let row = self.vm.buffers.cursor(cid).map(|c| c.pos.row).unwrap_or(1);
                if let Some(fm) = self.fmgr_windows.get(&top) {
                    let targets: Vec<PathBuf> = fm.target_entries(row).into_iter().map(|e| e.path).collect();
                    if !targets.is_empty() {
                        let def = fm.dir.to_string_lossy().to_string();
                        self.open_prompt(
                            PromptKind::FmgrMoveTo { targets },
                            "Move to (file/dir): ",
                            &def,
                            "fmgr_move",
                        );
                    }
                }
            }
            _ if ch == Some('N') => {
                let row = self.vm.buffers.cursor(cid).map(|c| c.pos.row).unwrap_or(1);
                if let Some(e) = self.fmgr_windows.get(&top).and_then(|fm| fm.entry_at_row(row)).cloned()
                    && !e.is_parent {
                        self.open_prompt(
                            PromptKind::FmgrRenameTo { source: e.path },
                            "Rename to: ",
                            &e.name,
                            "fmgr_rename",
                        );
                    }
            }
            _ if ch == Some('D') => {
                self.fmgr_prompt_delete(top, cid);
            }
            _ if ch == Some('R') => {
                let row = self.vm.buffers.cursor(cid).map(|c| c.pos.row).unwrap_or(1);
                if let Some(e) = self.fmgr_windows.get(&top).and_then(|fm| fm.entry_at_row(row)).cloned()
                    && !e.is_dir
                {
                    let cmd = format!("\"{}\"", e.path.display());
                    self.run_shell_capture(&cmd);
                }
            }
            _ if ch == Some('P') => {
                let row = self.vm.buffers.cursor(cid).map(|c| c.pos.row).unwrap_or(1);
                let targets: Vec<FmgrEntry> = self
                    .fmgr_windows
                    .get(&top)
                    .map(|fm| fm.target_entries(row))
                    .unwrap_or_default();
                let mut printed = 0usize;
                for e in targets {
                    if !e.is_dir
                        && let Ok(txt) = std::fs::read_to_string(&e.path)
                    {
                        let lines: Vec<&str> = txt.lines().collect();
                        let pages = format_print_pages(&e.name, &lines, &self.host.print_cfg);
                        if std::fs::write(&self.host.print_cfg.device, pages).is_ok() {
                            printed += 1;
                        }
                    }
                }
                self.set_status(&format!("Printed {printed} file(s) to {}", self.host.print_cfg.device));
            }
            _ if ch == Some('L') => {
                let row = self.vm.buffers.cursor(cid).map(|c| c.pos.row).unwrap_or(1);
                if let Some(fm) = self.fmgr_windows.get_mut(&top) {
                    let removed = fm.remove_entries_from_view(row);
                    let sr = fm.status_right();
                    if let Some(bid) = self.host.wm.get(top).and_then(|w| w.buf_id)
                        && let Some(buf) = self.vm.buffers.get_mut(bid)
                    {
                        fm.populate_buffer(buf);
                    }
                    if let Some(w) = self.host.wm.get_mut(top) {
                        w.fmgr_status_right = sr;
                    }
                    self.set_status(&format!("Removed {removed} line(s) from view"));
                }
            }
            _ if ch == Some('T') => {
                let row = self.vm.buffers.cursor(cid).map(|c| c.pos.row).unwrap_or(1);
                let targets: Vec<FmgrEntry> = self
                    .fmgr_windows
                    .get(&top)
                    .map(|fm| fm.target_entries(row))
                    .unwrap_or_default();
                if targets.is_empty() {
                    self.set_status("Nothing to touch");
                } else if self.config.con_tch {
                    self.confirm = Some(ConfirmState {
                        action: ConfirmAction::FmgrTouch {
                            win_id: top,
                            targets: targets.clone(),
                        },
                        title: "Confirm Touch".into(),
                        message: format!("Touch {} file(s) to current timestamp?", targets.len()),
                        buttons: vec!["Yes".into(), "No".into()],
                        selected_btn: 0,
                    });
                } else {
                    self.fmgr_execute_touch(top, &targets);
                }
            }
            _ if ch == Some('A') => {
                let row = self.vm.buffers.cursor(cid).map(|c| c.pos.row).unwrap_or(1);
                if let Some(e) = self.fmgr_windows.get(&top).and_then(|fm| fm.entry_at_row(row)).cloned()
                    && !e.is_parent
                {
                    self.form_dialog = Some(FormDialog::fmgr_attrs(
                        e.readonly,
                        e.hidden,
                        e.system,
                        e.archive,
                    ));
                }
            }
            _ if ch == Some('I') => {
                let q = self.last_search.clone();
                self.open_prompt(PromptKind::ScanFiles, "Scan files (Aurora regex): ", &q, "scan");
            }
            _ if ch == Some('K') => {
                self.open_prompt(PromptKind::FmgrMakeDir, "New directory name: ", "", "fmgr_mkdir");
            }
            _ if ch == Some('S') => {
                let next_sort = self.fmgr_windows.get(&top).map(|fm| fm.sort.next()).unwrap_or(FmgrSort::Name);
                self.fmgr_set_sort(next_sort);
            }
            _ if ch == Some('F') => {
                let cur = self
                    .fmgr_windows
                    .get(&top)
                    .and_then(|fm| fm.filter.clone())
                    .unwrap_or_else(|| "*.*".into());
                self.open_prompt(PromptKind::FmgrFilter, "Filter mask (e.g. *.rs): ", &cur, "fmgr_filter");
            }
            _ => {
                // Multi-character incremental filename jump (`KBD.AML`: `onhotkey c`)
                if let Some(c) = ch
                    && (c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '_' || c == '-')
                    && let Some(fm) = self.fmgr_windows.get(&top)
                {
                    if self.fmgr_hotkey_time.elapsed() > Duration::from_millis(1200) {
                        self.fmgr_hotkey_prefix.clear();
                    }
                    self.fmgr_hotkey_time = Instant::now();
                    self.fmgr_hotkey_prefix.push(c);
                    let pref = self.fmgr_hotkey_prefix.clone();
                    let cur_row = self.vm.buffers.cursor(cid).map(|cu| cu.pos.row).unwrap_or(1);
                    let n = fm.entries.len();
                    let mut found = None;
                    for offset in 0..n {
                        let idx = (cur_row.saturating_sub(1) + offset) % n;
                        if fm.entries[idx].name.to_ascii_lowercase().starts_with(&pref) {
                            found = Some(idx + 1);
                            break;
                        }
                    }
                    if found.is_none() && pref.len() > 1 {
                        self.fmgr_hotkey_prefix.clear();
                        self.fmgr_hotkey_prefix.push(c);
                        for offset in 1..=n {
                            let idx = (cur_row.saturating_sub(1) + offset) % n;
                            if fm.entries[idx].name.to_ascii_lowercase().starts_with(&self.fmgr_hotkey_prefix) {
                                found = Some(idx + 1);
                                break;
                            }
                        }
                    }
                    if let Some(r) = found
                        && let Some(cu) = self.vm.buffers.cursor_mut(cid)
                    {
                        cu.move_to(r, 1);
                    }
                } else if let Some(Err(e)) = self.vm.dispatch_aml_key("fmgr", key, &mut self.host) {
                    self.set_status(&format!("AML key error: {e}"));
                }
            }
        }
        self.ensure_cursor_visible();
    }

    pub(super) fn fmgr_toggle_mark_at_cursor(&mut self, top: WinId, cid: aurora_core::CursId, max_row: usize) {
        let row = self.vm.buffers.cursor(cid).map(|c| c.pos.row).unwrap_or(1);
        if let Some(fm) = self.fmgr_windows.get_mut(&top)
            && fm.toggle_mark(row) {
                let mc = fm.marked_count();
                let sr = fm.status_right();
                if let Some(bid) = self.host.wm.get(top).and_then(|w| w.buf_id)
                    && let Some(buf) = self.vm.buffers.get_mut(bid) {
                        fm.populate_buffer(buf);
                    }
                if let Some(w) = self.host.wm.get_mut(top) {
                    w.fmgr_status_right = sr;
                }
                if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                    c.move_rel(1, 0, max_row);
                }
                self.status_hint = format!("{mc} marked | Enter:Open BkSp:Up Space:Mark C:Copy M:Move N:Ren D:Del F10:Menu");
            }
    }

    pub(super) fn fmgr_prompt_delete(&mut self, top: WinId, cid: aurora_core::CursId) {
        let row = self.vm.buffers.cursor(cid).map(|c| c.pos.row).unwrap_or(1);
        if let Some(fm) = self.fmgr_windows.get(&top) {
            let targets: Vec<PathBuf> = fm.target_entries(row).into_iter().map(|e| e.path).collect();
            if !targets.is_empty() {
                if !self.config.con_del {
                    self.fmgr_execute_delete(&targets);
                    return;
                }
                let msg = if targets.len() == 1 {
                    let name = targets[0]
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("item");
                    format!("Delete '{name}'?")
                } else {
                    format!("Delete {} marked item(s)?", targets.len())
                };
                self.confirm = Some(ConfirmState::ync(
                    ConfirmAction::FmgrDelete { targets },
                    "Confirm Delete",
                    msg,
                ));
            }
        }
    }

    pub(super) fn fmgr_set_sort(&mut self, sort: FmgrSort) {
        if let Some(top) = self.host.wm.top_window()
            && let Some(fm) = self.fmgr_windows.get_mut(&top) {
                if fm.sort == sort && sort != FmgrSort::DefaultOrder {
                    fm.sort_descending = !fm.sort_descending;
                } else {
                    fm.sort = sort;
                    fm.sort_descending = false;
                }
                let _ = fm.refresh();
                let sr = fm.status_right();
                let desc = fm.sort_descending && sort != FmgrSort::DefaultOrder;
                if let Some(bid) = self.host.wm.get(top).and_then(|w| w.buf_id)
                    && let Some(buf) = self.vm.buffers.get_mut(bid) {
                        fm.populate_buffer(buf);
                    }
                if let Some(w) = self.host.wm.get_mut(top) {
                    w.fmgr_status_right = sr;
                }
                if desc {
                    self.set_status(&format!("Sorted by {} (desc)", sort.label()));
                } else {
                    self.set_status(&format!("Sorted by {}", sort.label()));
                }
            }
    }

    pub(super) fn fmgr_apply_filter(&mut self, filter: Option<String>) {
        if let Some(top) = self.host.wm.top_window()
            && let Some(fm) = self.fmgr_windows.get_mut(&top) {
                fm.filter = filter.clone();
                let _ = fm.refresh();
                let sr = fm.status_right();
                let title = fm.display_title();
                let eot = format!("-- {} items --", fm.entries.len());
                if let Some(bid) = self.host.wm.get(top).and_then(|w| w.buf_id)
                    && let Some(buf) = self.vm.buffers.get_mut(bid) {
                        fm.populate_buffer(buf);
                    }
                if let Some(w) = self.host.wm.get_mut(top) {
                    w.title = title;
                    w.fmgr_status_right = sr;
                    w.eot_string = eot;
                }
                self.set_status(&format!(
                    "Filter: {}",
                    filter.as_deref().unwrap_or("*.*")
                ));
            }
    }

    pub(super) fn fmgr_execute_copy_or_move(&mut self, targets: &[PathBuf], dest_str: &str, is_move: bool) {
        let Some(top) = self.host.wm.top_window() else { return };
        let Some(fm_dir) = self.fmgr_windows.get(&top).map(|f| f.dir.clone()) else { return };
        let dst = PathBuf::from(dest_str);
        let full_dst = if dst.is_absolute() { dst } else { fm_dir.join(dst) };
        let dest_is_dir = full_dst.is_dir() || targets.len() > 1;
        let mut pairs = Vec::new();
        for src in targets {
            let target_path = if dest_is_dir {
                let name = src.file_name().unwrap_or_default();
                full_dst.join(name)
            } else {
                full_dst.clone()
            };
            pairs.push((src.clone(), target_path));
        }
        self.fmgr_process_transfer_queue(pairs, is_move, !self.config.con_rpl);
    }

    pub(super) fn fmgr_process_transfer_queue(
        &mut self,
        mut queue: Vec<(PathBuf, PathBuf)>,
        is_move: bool,
        replace_all: bool,
    ) {
        let mut done_count = 0usize;
        while !queue.is_empty() {
            let (src, dst) = queue[0].clone();
            if !replace_all && dst.exists() && src != dst {
                let name = dst.file_name().and_then(|n| n.to_str()).unwrap_or("target");
                self.confirm = Some(ConfirmState {
                    action: ConfirmAction::FmgrConflict {
                        is_move,
                        remaining: queue,
                    },
                    title: "File Exists".into(),
                    message: format!("Overwrite existing '{name}'?"),
                    buttons: vec!["Replace".into(), "All".into(), "Skip".into(), "Cancel".into()],
                    selected_btn: 0,
                });
                return;
            }
            queue.remove(0);
            if src == dst {
                continue;
            }
            let res: std::result::Result<usize, String> = if is_move {
                if let Some(p) = dst.parent() {
                    let _ = std::fs::create_dir_all(p);
                }
                if std::fs::rename(&src, &dst).is_ok() {
                    Ok(1)
                } else if src.is_dir() {
                    crate::fmgr::copy_dir_recursive(&src, &dst)
                        .map_err(|e| e.to_string())
                        .and_then(|_| std::fs::remove_dir_all(&src).map_err(|e| e.to_string()))
                        .map(|_| 1)
                } else {
                    std::fs::copy(&src, &dst)
                        .and_then(|_| std::fs::remove_file(&src))
                        .map(|_| 1)
                        .map_err(|e| e.to_string())
                }
            } else if src.is_dir() {
                crate::fmgr::copy_dir_recursive(&src, &dst)
                    .map(|_| 1)
                    .map_err(|e| e.to_string())
            } else {
                if let Some(p) = dst.parent() {
                    let _ = std::fs::create_dir_all(p);
                }
                std::fs::copy(&src, &dst)
                    .map(|_| 1)
                    .map_err(|e| e.to_string())
            };
            if let Ok(n) = res {
                done_count += n;
            }
        }
        if let Some(top) = self.host.wm.top_window()
            && let Some(d) = self.fmgr_windows.get(&top).map(|f| f.dir.clone())
        {
            self.fmgr_enter_dir(top, &d);
        }
        self.set_status(&format!(
            "{} {done_count} item(s)",
            if is_move { "Moved" } else { "Copied" }
        ));
    }

    pub(super) fn fmgr_execute_rename(&mut self, source: &Path, new_name: &str) {
        if let Some(top) = self.host.wm.top_window() {
            let res = if let Some(fm) = self.fmgr_windows.get_mut(&top) {
                if let Some(e) = fm.entries.iter().find(|x| x.path == source).cloned() {
                    fm.rename_target(&e, new_name)
                } else {
                    Ok(PathBuf::from(new_name))
                }
            } else {
                Ok(PathBuf::from(new_name))
            };
            match res {
                Ok(p) => {
                    if let Some(fm) = self.fmgr_windows.get(&top)
                        && let Some(bid) = self.host.wm.get(top).and_then(|w| w.buf_id)
                        && let Some(buf) = self.vm.buffers.get_mut(bid) {
                            fm.populate_buffer(buf);
                        }
                    self.set_status(&format!("Renamed to {}", p.display()));
                }
                Err(e) => self.set_status(&format!("Rename error: {e}")),
            }
        }
    }

    pub(super) fn fmgr_execute_delete(&mut self, targets: &[PathBuf]) {
        if let Some(top) = self.host.wm.top_window() {
            let res = if let Some(fm) = self.fmgr_windows.get_mut(&top) {
                let entries: Vec<FmgrEntry> = fm
                    .entries
                    .iter()
                    .filter(|e| targets.contains(&e.path))
                    .cloned()
                    .collect();
                fm.delete_targets(&entries)
            } else {
                Ok(0)
            };
            match res {
                Ok(n) => {
                    if let Some(fm) = self.fmgr_windows.get(&top) {
                        let sr = fm.status_right();
                        if let Some(bid) = self.host.wm.get(top).and_then(|w| w.buf_id)
                            && let Some(buf) = self.vm.buffers.get_mut(bid) {
                                fm.populate_buffer(buf);
                            }
                        if let Some(w) = self.host.wm.get_mut(top) {
                            w.fmgr_status_right = sr;
                        }
                    }
                    self.set_status(&format!("Deleted {n} item(s)"));
                }
                Err(e) => self.set_status(&format!("Delete error: {e}")),
            }
        }
    }

    pub(super) fn fmgr_execute_mkdir(&mut self, name: &str) {
        if let Some(top) = self.host.wm.top_window() {
            let res = if let Some(fm) = self.fmgr_windows.get_mut(&top) {
                fm.create_subdir(name)
            } else {
                Ok(PathBuf::from(name))
            };
            match res {
                Ok(p) => {
                    if let Some(fm) = self.fmgr_windows.get(&top) {
                        let sr = fm.status_right();
                        if let Some(bid) = self.host.wm.get(top).and_then(|w| w.buf_id)
                            && let Some(buf) = self.vm.buffers.get_mut(bid) {
                                fm.populate_buffer(buf);
                            }
                        if let Some(w) = self.host.wm.get_mut(top) {
                            w.fmgr_status_right = sr;
                        }
                    }
                    self.set_status(&format!("Created dir {}", p.display()));
                }
                Err(e) => self.set_status(&format!("Mkdir error: {e}")),
            }
        }
    }

    pub(super) fn fmgr_enter_dir(&mut self, wid: WinId, dir: &Path) {
        if let Some(fm) = self.fmgr_windows.get_mut(&wid) {
            fm.dir = crate::fmgr::clean_display_path(
                std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf()),
            );
            if fm.refresh().is_ok() {
                let title = fm.display_title();
                let sr = fm.status_right();
                if let Some(bid) = self.host.wm.get(wid).and_then(|w| w.buf_id)
                    && let Some(buf) = self.vm.buffers.get_mut(bid) {
                        fm.populate_buffer(buf);
                    }
                if let Some(cid) = self.host.wm.get(wid).and_then(|w| w.cursor_id)
                    && let Some(c) = self.vm.buffers.cursor_mut(cid) {
                        c.move_to(1, 1);
                    }
                if let Some(w) = self.host.wm.get_mut(wid) {
                    w.title = title;
                    w.fmgr_status_right = sr;
                    w.status_msg.clear();
                    w.view_top = 1;
                }
            }
        }
    }

    pub(super) fn fmgr_open_file_list(&mut self, path: &Path, replace: bool) {
        let base_dir = self.current_working_dir();
        let Ok(mut fm) = FileManagerState::load_with_opts(
            &base_dir,
            FmgrSort::Name,
            FmgrFormatOptions::from_config(&self.config),
        ) else {
            return;
        };
        match fm.load_file_list(path) {
            Ok(_) => {
                if replace
                    && let Some(top) = self.host.wm.top_window()
                    && self.fmgr_windows.contains_key(&top)
                {
                    let title = fm.display_title();
                    let sr = fm.status_right();
                    if let Some(bid) = self.host.wm.get(top).and_then(|w| w.buf_id)
                        && let Some(buf) = self.vm.buffers.get_mut(bid)
                    {
                        fm.populate_buffer(buf);
                    }
                    if let Some(w) = self.host.wm.get_mut(top) {
                        w.title = title;
                        w.fmgr_status_right = sr;
                        w.view_top = 1;
                    }
                    self.fmgr_windows.insert(top, fm);
                    self.set_status(&format!("Loaded file list {}", path.display()));
                } else if let Ok(wid) = self.open_file_manager(&base_dir) {
                    let title = fm.display_title();
                    let sr = fm.status_right();
                    if let Some(bid) = self.host.wm.get(wid).and_then(|w| w.buf_id)
                        && let Some(buf) = self.vm.buffers.get_mut(bid)
                    {
                        fm.populate_buffer(buf);
                    }
                    if let Some(w) = self.host.wm.get_mut(wid) {
                        w.title = title;
                        w.fmgr_status_right = sr;
                    }
                    self.fmgr_windows.insert(wid, fm);
                    self.set_status(&format!("Opened file list {}", path.display()));
                }
            }
            Err(e) => self.set_status(&format!("File list error: {e}")),
        }
    }

    pub(super) fn fmgr_edit_file_list(&mut self) {
        let Some(top) = self.host.wm.top_window() else { return };
        if let Some(fm) = self.fmgr_windows.get(&top) {
            let body: String = fm
                .entries
                .iter()
                .filter(|e| !e.is_parent)
                .map(|e| e.path.to_string_lossy().to_string())
                .collect::<Vec<_>>()
                .join("\n");
            let _ = self.open_readonly_scratch_window("[File List]", &body, None);
            if let Some(b) = self.vm.buffers.current_mut() {
                b.readonly = false;
            }
        }
    }

    pub(super) fn fmgr_show_statistics(&mut self) {
        let Some(top) = self.host.wm.top_window() else { return };
        if let Some(fm) = self.fmgr_windows.get(&top) {
            let report = fm.statistics_report();
            let _ = self.open_readonly_scratch_window("[Directory Statistics]", &report, None);
        }
    }

    pub(super) fn open_directory_tree_popup(&mut self) {
        let root = self.current_working_dir();
        let tree = build_directory_tree(&root, 4, 250);
        let entries: Vec<PopupEntry> = tree
            .into_iter()
            .map(|(label, path)| PopupEntry {
                label,
                payload: path.to_string_lossy().to_string(),
            })
            .collect();
        self.popup = Some(ActivePopup {
            action: PopupAction::DirectoryTree,
            list: PopupList::new(
                format!("Directory Tree: {}", root.display()),
                entries,
                "Enter=Open Directory  Esc=Close",
            ),
        });
    }

    pub(super) fn selected_fmgr_file_path(&self) -> Option<PathBuf> {
        let top = self.host.wm.top_window()?;
        let fm = self.fmgr_windows.get(&top)?;
        let cid = self.host.wm.get(top)?.cursor_id?;
        let row = self.vm.buffers.cursor(cid)?.pos.row;
        let entry = fm.entry_at_row(row)?;
        if !entry.is_dir {
            Some(entry.path.clone())
        } else {
            None
        }
    }

    pub(super) fn fmgr_compare_marked(&mut self) {
        let Some(top) = self.host.wm.top_window() else { return };
        let files: Vec<PathBuf> = self
            .fmgr_windows
            .get(&top)
            .map(|fm| {
                fm.entries
                    .iter()
                    .filter(|e| e.marked && !e.is_dir)
                    .map(|e| e.path.clone())
                    .collect()
            })
            .unwrap_or_default();
        if files.len() >= 2 {
            if let Err(e) = self.open_diff_files(&files[0], &files[1]) {
                self.set_status(&format!("Compare error: {e}"));
            }
        } else {
            self.set_status("Mark 2 files in File Manager (Space) to compare");
        }
    }

    pub fn refresh_all_fmgr_formatting(&mut self) {
        let opts = FmgrFormatOptions::from_config(&self.config);
        let pairs: Vec<(WinId, Option<BufId>)> = self
            .fmgr_windows
            .keys()
            .map(|&wid| (wid, self.host.wm.get(wid).and_then(|w| w.buf_id)))
            .collect();
        for (wid, maybe_bid) in pairs {
            let sr = if let Some(fm) = self.fmgr_windows.get_mut(&wid) {
                fm.fmt_opts = opts.clone();
                let _ = fm.refresh();
                if let Some(bid) = maybe_bid
                    && let Some(buf) = self.vm.buffers.get_mut(bid)
                {
                    fm.populate_buffer(buf);
                }
                Some(fm.status_right())
            } else {
                None
            };
            if let Some(sr) = sr
                && let Some(w) = self.host.wm.get_mut(wid)
            {
                w.fmgr_status_right = sr;
            }
        }
    }

    /// Checks `self.alarms` against `hhmm` (`"HH:MM"`), firing and removing any due alarms.
    pub(super) fn fmgr_execute_touch(&mut self, win_id: WinId, targets: &[FmgrEntry]) {
        let res = self
            .fmgr_windows
            .get_mut(&win_id)
            .map(|fm| fm.touch_targets(targets))
            .unwrap_or(Ok(0));
        match res {
            Ok(n) => {
                if let Some(fm) = self.fmgr_windows.get(&win_id)
                    && let Some(bid) = self.host.wm.get(win_id).and_then(|w| w.buf_id)
                    && let Some(buf) = self.vm.buffers.get_mut(bid)
                {
                    fm.populate_buffer(buf);
                }
                self.set_status(&format!("Touched {n} file(s)"));
            }
            Err(e) => self.set_status(&format!("Touch error: {e}")),
        }
    }
}
