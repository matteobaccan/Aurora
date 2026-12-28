// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

use super::*;

impl AuroraApp {
    pub fn open_prompt(&mut self, kind: PromptKind, label: &str, initial: &str, history_key: &str) {
        let origin_pos = self
            .host
            .wm
            .top_window()
            .and_then(|wid| self.host.wm.get(wid))
            .and_then(|w| w.cursor_id)
            .and_then(|cid| self.vm.buffers.cursor(cid))
            .map(|c| c.pos);
        self.prompt = Some(PromptState {
            kind,
            label: label.to_string(),
            input: initial.to_string(),
            cursor: initial.chars().count(),
            insert_mode: true,
            history_key: history_key.to_string(),
            history_idx: None,
            origin_pos,
        });
    }

    pub(super) fn push_prompt_history(&mut self, key: &str, val: &str) {
        if key.is_empty() || val.is_empty() {
            return;
        }
        let hist = self.prompt_history.entry(key.to_string()).or_default();
        hist.retain(|h| h != val);
        hist.push(val.to_string());
        let max_len = self.config.hist_size.max(8);
        if hist.len() > max_len {
            let excess = hist.len() - max_len;
            hist.drain(0..excess);
        }
    }

    pub(super) fn handle_popup_key(&mut self, key: &str) {
        let Some(mut pop) = self.popup.take() else {
            return;
        };
        match key {
            "<esc>" => {
                if let PopupAction::PalettePicker { original } = pop.action {
                    self.host.wm.set_palette(original);
                    self.set_status("Palette change cancelled");
                }
            }
            "<up>" => {
                pop.list.move_up();
                if matches!(pop.action, PopupAction::PalettePicker { .. })
                    && let Some(entry) = pop.list.selected_entry()
                    && let Some(pal) = AuroraPalette::by_name(&entry.payload)
                {
                    self.host.wm.set_palette(pal);
                }
                self.popup = Some(pop);
            }
            "<down>" => {
                pop.list.move_down();
                if matches!(pop.action, PopupAction::PalettePicker { .. })
                    && let Some(entry) = pop.list.selected_entry()
                    && let Some(pal) = AuroraPalette::by_name(&entry.payload)
                {
                    self.host.wm.set_palette(pal);
                }
                self.popup = Some(pop);
            }
            "<pgup>" => {
                pop.list.page_up(10);
                self.popup = Some(pop);
            }
            "<pgdn>" => {
                pop.list.page_down(10);
                self.popup = Some(pop);
            }
            // Macro List CRUD (`macro.png` footer: `Ins=Add  Del=Remove  Ctrl-C=Change  F1=Help`)
            "<ins>" if pop.action == PopupAction::MacroList => {
                self.open_prompt(
                    PromptKind::MacroAddEntry,
                    "Add Macro (Name Description): ",
                    "",
                    "macro_crud",
                );
            }
            "<del>" if pop.action == PopupAction::MacroList => {
                let sel = pop.list.selected;
                if sel < self.macro_catalog.len() {
                    let removed = self.macro_catalog.remove(sel);
                    let _ = save_macro_catalog(&self.vm.bootpath, &self.macro_catalog);
                    self.set_status(&format!("Removed macro '{}'", removed.0));
                }
                self.open_macro_list_popup();
            }
            "<ctrl c>" if pop.action == PopupAction::MacroList => {
                let sel = pop.list.selected;
                if let Some((name, desc)) = self.macro_catalog.get(sel) {
                    let init = if desc.is_empty() {
                        name.clone()
                    } else {
                        format!("{name}  {desc}")
                    };
                    self.open_prompt(
                        PromptKind::MacroEditEntry { index: sel },
                        "Change Macro (Name  Description): ",
                        &init,
                        "macro_crud",
                    );
                }
            }
            "<f1>" if pop.action == PopupAction::MacroList => {
                self.open_help_topics_popup();
            }
            "<enter>" => {
                if let Some(entry) = pop.list.selected_entry().cloned() {
                    match pop.action {
                        PopupAction::WindowList | PopupAction::FileList => {
                            if let Ok(id_num) = entry.payload.parse::<u32>() {
                                self.bring_window_to_front_with_focus(WinId::new(id_num));
                            }
                        }
                        PopupAction::FindOccurrences => {
                            if let Some((r_str, c_str)) = entry.payload.split_once(':')
                                && let (Ok(r), Ok(c)) = (r_str.parse::<usize>(), c_str.parse::<usize>())
                                && let Some(top) = self.host.wm.top_window()
                                && let Some(cid) = self.host.wm.get(top).and_then(|w| w.cursor_id)
                            {
                                if let Some(cur) = self.vm.buffers.cursor_mut(cid) {
                                    cur.move_to(r, c);
                                }
                                self.ensure_cursor_visible();
                            }
                        }
                        PopupAction::ScanResults => {
                            if let Some((pos_part, path_part)) = entry.payload.split_once('|') {
                                let (r, c) = pos_part
                                    .split_once(':')
                                    .and_then(|(rs, cs)| Some((rs.parse::<usize>().ok()?, cs.parse::<usize>().ok()?)))
                                    .unwrap_or((1, 1));
                                let p = PathBuf::from(path_part);
                                if let Ok(wid) = self.open_edit_file(&p)
                                    && let Some(cid) = self.host.wm.get(wid).and_then(|w| w.cursor_id)
                                {
                                    if let Some(cur) = self.vm.buffers.cursor_mut(cid) {
                                        cur.move_to(r, c);
                                    }
                                    self.ensure_cursor_visible();
                                }
                            }
                        }
                        PopupAction::MacroList => {
                            self.run_named_macro_entry(&entry.payload);
                        }
                        PopupAction::BookmarkList => {
                            self.goto_named_bookmark(&entry.payload);
                        }
                        PopupAction::ClipboardViewer => {
                            if entry.payload == "^:c" {
                                self.open_clipview("^:c", true);
                            } else {
                                let name = entry.payload;
                                self.active_clip_name = name.clone();
                                self.set_status(&format!("Active clipboard: '{name}'"));
                                self.open_clipview(&name, false);
                            }
                        }
                        PopupAction::DirectoryTree => {
                            let target = PathBuf::from(&entry.payload);
                            if target.is_dir() {
                                if let Some(top) = self.host.wm.top_window()
                                    && self.fmgr_windows.contains_key(&top)
                                {
                                    self.fmgr_enter_dir(top, &target);
                                } else {
                                    let _ = self.open_file_manager(&target);
                                }
                            }
                        }
                        PopupAction::PromptHistory { .. } => {
                            if let Some(pr) = &mut self.prompt {
                                pr.set_input_end(entry.payload);
                            }
                        }
                        PopupAction::PalettePicker { .. } => {
                            if let Some(pal) = AuroraPalette::by_name(&entry.payload) {
                                self.host.wm.set_palette(pal.clone());
                                self.vm.palette = pal;
                                self.set_status(&format!("Palette applied: {}", entry.label.trim()));
                            }
                        }
                        PopupAction::StylePicker => {
                            if let Some(st) = EditorKeyStyle::from_name(&entry.payload) {
                                self.key_style = st;
                                self.set_status(&format!("Keyboard style: {}", st.name()));
                            }
                        }
                        PopupAction::ConfigHub => {
                            self.open_config_hub_category(&entry.payload);
                        }
                        PopupAction::SyntaxPicker => {
                            self.apply_syntax_picker_choice(&entry.payload, entry.label.trim());
                        }
                        PopupAction::WhereResults => {
                            let p = PathBuf::from(&entry.payload);
                            if p.is_dir() {
                                let _ = self.open_file_manager(&p);
                            } else if p.is_file() {
                                let _ = self.open_edit_file(&p);
                            }
                        }
                        PopupAction::HelpTopics => {
                            let topics = load_help_topics(&self.vm.bootpath);
                            if let Some(topic) = topics.into_iter().find(|t| t.id == entry.payload) {
                                let _ = self.open_readonly_scratch_window(
                                    &format!("[Help] {}", topic.title),
                                    &topic.body,
                                    None,
                                );
                            }
                        }
                    }
                }
            }
            _ => {
                self.popup = Some(pop);
            }
        }
    }

    pub(super) fn handle_prompt_key(&mut self, key: &str, ch: Option<char>) {
        if self.pending_literal {
            self.pending_literal = false;
            let lit = match key {
                "<shift f1>" => Some('\0'),
                "<tab>" => Some('\t'),
                "<enter>" => Some('\r'),
                "<esc>" => Some('\x1b'),
                "<backspace>" => Some('\x08'),
                s if s.starts_with("<ctrl ") && s.ends_with('>') && s.len() == 8 => {
                    let c = s.as_bytes()[6];
                    if c.is_ascii_lowercase() {
                        Some(((c - b'a') + 1) as char)
                    } else {
                        ch
                    }
                }
                _ => ch,
            };
            if let Some(c) = lit
                && let Some(pr) = &mut self.prompt
            {
                let mut chars: Vec<char> = pr.input.chars().collect();
                let pos = pr.cursor.min(chars.len());
                chars.insert(pos, c);
                pr.input = chars.into_iter().collect();
                pr.cursor = pos + 1;
                pr.history_idx = None;
                self.set_status(&format!("Inserted literal 0x{:02X}", c as u32));
            }
            return;
        }
        match key {
            "<ctrl [>" => {
                self.pending_literal = true;
                self.set_status("Enter literal key...");
            }
            "<esc>" | "<alt q>" => {
                if let Some(pr) = self.prompt.take()
                    && pr.kind == PromptKind::IncrementalSearch
                    && let Some(orig) = pr.origin_pos
                    && let Some(top) = self.host.wm.top_window()
                    && let Some(cid) = self.host.wm.get(top).and_then(|w| w.cursor_id)
                {
                    if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                        c.move_to(orig.row, orig.col);
                    }
                    self.ensure_cursor_visible();
                }
            }
            "<left>" => {
                if let Some(pr) = &mut self.prompt {
                    pr.cursor = pr.cursor.saturating_sub(1);
                }
            }
            "<right>" => {
                if let Some(pr) = &mut self.prompt {
                    let len = pr.input.chars().count();
                    pr.cursor = (pr.cursor + 1).min(len);
                }
            }
            "<home>" => {
                if let Some(pr) = &mut self.prompt {
                    pr.cursor = 0;
                }
            }
            "<end>" => {
                if let Some(pr) = &mut self.prompt {
                    pr.cursor = pr.input.chars().count();
                }
            }
            "<ins>" => {
                if let Some(pr) = &mut self.prompt {
                    pr.insert_mode = !pr.insert_mode;
                }
            }
            "<del>" => {
                let mut isearch = None;
                if let Some(pr) = &mut self.prompt {
                    let mut chars: Vec<char> = pr.input.chars().collect();
                    if pr.cursor < chars.len() {
                        chars.remove(pr.cursor);
                        pr.input = chars.into_iter().collect();
                        pr.history_idx = None;
                        if pr.kind == PromptKind::IncrementalSearch {
                            isearch = Some((pr.input.clone(), pr.origin_pos));
                        }
                    }
                }
                if let Some((q, orig)) = isearch {
                    self.run_incremental_search(&q, orig);
                }
            }
            "<f6>" => {
                // Erase from cursor to end of prompt input
                if let Some(pr) = &mut self.prompt {
                    let prefix: String = pr.input.chars().take(pr.cursor).collect();
                    pr.input = prefix;
                    pr.history_idx = None;
                }
            }
            "<ctrl left>" => {
                if let Some(pr) = &mut self.prompt {
                    let chars: Vec<char> = pr.input.chars().collect();
                    let mut i = pr.cursor.min(chars.len());
                    while i > 0 && chars[i - 1].is_whitespace() {
                        i -= 1;
                    }
                    while i > 0 && !chars[i - 1].is_whitespace() {
                        i -= 1;
                    }
                    pr.cursor = i;
                }
            }
            "<ctrl right>" => {
                if let Some(pr) = &mut self.prompt {
                    let chars: Vec<char> = pr.input.chars().collect();
                    let mut i = pr.cursor.min(chars.len());
                    while i < chars.len() && !chars[i].is_whitespace() {
                        i += 1;
                    }
                    while i < chars.len() && chars[i].is_whitespace() {
                        i += 1;
                    }
                    pr.cursor = i;
                }
            }
            "<ctrl backspace>" => {
                let mut isearch = None;
                if let Some(pr) = &mut self.prompt {
                    let mut chars: Vec<char> = pr.input.chars().collect();
                    let end = pr.cursor.min(chars.len());
                    let mut start = end;
                    while start > 0 && chars[start - 1].is_whitespace() {
                        start -= 1;
                    }
                    while start > 0 && !chars[start - 1].is_whitespace() {
                        start -= 1;
                    }
                    if start < end {
                        chars.drain(start..end);
                        pr.input = chars.into_iter().collect();
                        pr.cursor = start;
                        pr.history_idx = None;
                        if pr.kind == PromptKind::IncrementalSearch {
                            isearch = Some((pr.input.clone(), pr.origin_pos));
                        }
                    }
                }
                if let Some((q, orig)) = isearch {
                    self.run_incremental_search(&q, orig);
                }
            }
            "<ctrl del>" => {
                let mut isearch = None;
                if let Some(pr) = &mut self.prompt {
                    let mut chars: Vec<char> = pr.input.chars().collect();
                    let start = pr.cursor.min(chars.len());
                    let mut end = start;
                    while end < chars.len() && !chars[end].is_whitespace() {
                        end += 1;
                    }
                    while end < chars.len() && chars[end].is_whitespace() {
                        end += 1;
                    }
                    if start < end {
                        chars.drain(start..end);
                        pr.input = chars.into_iter().collect();
                        pr.history_idx = None;
                        if pr.kind == PromptKind::IncrementalSearch {
                            isearch = Some((pr.input.clone(), pr.origin_pos));
                        }
                    }
                }
                if let Some((q, orig)) = isearch {
                    self.run_incremental_search(&q, orig);
                }
            }
            "<ctrl i>" | "<ctrl l>"
                if self
                    .prompt
                    .as_ref()
                    .is_some_and(|p| p.kind == PromptKind::IncrementalSearch) =>
            {
                let q = self
                    .prompt
                    .as_ref()
                    .map(|p| p.input.clone())
                    .unwrap_or_default();
                let next_start = self
                    .host
                    .wm
                    .top_window()
                    .and_then(|wid| self.host.wm.get(wid))
                    .and_then(|w| w.cursor_id)
                    .and_then(|cid| self.vm.buffers.cursor(cid))
                    .map(|c| Position::new(c.pos.row, c.pos.col + 1));
                self.run_incremental_search(&q, next_start);
            }
            "<ctrl u>" | "<alt u>" => {
                let mut isearch = None;
                if let Some(pr) = &mut self.prompt {
                    pr.input.clear();
                    pr.cursor = 0;
                    pr.history_idx = None;
                    if pr.kind == PromptKind::IncrementalSearch {
                        isearch = Some((pr.input.clone(), pr.origin_pos));
                    }
                }
                if let Some((q, orig)) = isearch {
                    self.run_incremental_search(&q, orig);
                }
            }
            "<alt f6>" => {
                // Erase from start of prompt input to cursor
                if let Some(pr) = &mut self.prompt {
                    let suffix: String = pr.input.chars().skip(pr.cursor).collect();
                    pr.input = suffix;
                    pr.cursor = 0;
                    pr.history_idx = None;
                }
            }
            "<tab>" | "<ctrl tab>" => {
                // Filename tab-completion in file prompts (`KBD.AML` L183 / `USER.DOX` L581)!
                let is_file_prompt = self.prompt.as_ref().is_some_and(|p| {
                    matches!(
                        p.kind,
                        PromptKind::OpenFile
                            | PromptKind::OpenAndInsert
                            | PromptKind::SaveAs
                            | PromptKind::SaveBlockAs
                            | PromptKind::ExportNoFolds { .. }
                            | PromptKind::CompareWith
                            | PromptKind::FmgrCopyTo { .. }
                            | PromptKind::FmgrMoveTo { .. }
                            | PromptKind::FmgrOpenList { .. }
                            | PromptKind::FmgrSaveList
                            | PromptKind::RunMacroFile
                            | PromptKind::CompileMacroFile
                    )
                });
                if is_file_prompt {
                    let base = self.current_working_dir();
                    if let Some(pr) = &mut self.prompt {
                        let (completed, cands) = complete_path(&pr.input, &base);
                        pr.set_input_end(completed);
                        if cands.len() > 1 {
                            let sample = cands.iter().take(5).cloned().collect::<Vec<_>>().join("  ");
                            self.status_hint = format!("Matches ({}): {sample}", cands.len());
                        }
                    }
                }
            }
            "<pgup>" | "<pgdn>" => {
                // Open interactive History Popup for current prompt!
                if let Some(pr) = &self.prompt {
                    let hk = pr.history_key.clone();
                    self.open_prompt_history_popup(&hk);
                }
            }
            "<grey*>" | "<shift ins>" => {
                // Aurora/32 prompt paste: prefer active named clipboard, fallback to OS clipboard if not cleared
                let cname = self.active_clip_name.clone();
                let clip = if let Some((_, ls)) = self.named_clipboards.get(&cname) {
                    ls.first().cloned().unwrap_or_default()
                } else if self.cleared_clipboards.contains(&cname) || cname != self.config.clip_name {
                    String::new()
                } else {
                    self.host
                        .get_system_clipboard()
                        .or_else(|| self.vm.clipboards.get("").cloned())
                        .unwrap_or_default()
                };
                let clean: String = clip.lines().next().unwrap_or("").to_string();
                if !clean.is_empty()
                    && let Some(pr) = &mut self.prompt
                {
                    let mut chars: Vec<char> = pr.input.chars().collect();
                    let pos = pr.cursor.min(chars.len());
                    let ins: Vec<char> = clean.chars().collect();
                    let n = ins.len();
                    chars.splice(pos..pos, ins);
                    pr.input = chars.into_iter().collect();
                    pr.cursor = pos + n;
                }
            }
            "<ctrl v>" => {
                // CUA paste into prompt: prefer OS clipboard first, fallback to active named clipboard
                let cname = self.active_clip_name.clone();
                let clip = self
                    .host
                    .get_system_clipboard()
                    .filter(|s| !s.is_empty())
                    .or_else(|| {
                        self.named_clipboards
                            .get(&cname)
                            .and_then(|(_, ls)| ls.first().cloned())
                    })
                    .or_else(|| self.vm.clipboards.get("").cloned())
                    .unwrap_or_default();
                let clean: String = clip.lines().next().unwrap_or("").to_string();
                if !clean.is_empty()
                    && let Some(pr) = &mut self.prompt
                {
                    let mut chars: Vec<char> = pr.input.chars().collect();
                    let pos = pr.cursor.min(chars.len());
                    let ins: Vec<char> = clean.chars().collect();
                    let n = ins.len();
                    chars.splice(pos..pos, ins);
                    pr.input = chars.into_iter().collect();
                    pr.cursor = pos + n;
                }
            }
            "<grey+>" | "<ctrl ins>" | "<ctrl c>" => {
                // Copy current prompt text to clipboard (`KBD.AML` L164-165)
                if let Some(pr) = &self.prompt {
                    let txt = pr.input.clone();
                    let cname = self.active_clip_name.clone();
                    self.cleared_clipboards.remove(&cname);
                    self.named_clipboards
                        .insert(cname.clone(), (MarkType::Stream, vec![txt.clone()]));
                    self.vm.clipboards.insert(cname, txt.clone());
                    self.vm.clipboards.insert(String::new(), txt.clone());
                    self.host.set_system_clipboard(&txt);
                    self.set_status("Copied prompt text to clipboard");
                }
            }
            "<alt c>" => {
                // Copy active buffer's marked text into prompt at cursor (`KBD.AML` L149-152)
                let mark_txt = self
                    .vm
                    .buffers
                    .current_mark_id()
                    .and_then(|id| self.vm.buffers.mark(id).cloned())
                    .and_then(|m| {
                        self.vm
                            .buffers
                            .get(m.buf_id)
                            .map(|b| b.extract_mark_lines(&m).into_iter().next().unwrap_or_default())
                    })
                    .unwrap_or_default();
                if !mark_txt.is_empty()
                    && let Some(pr) = &mut self.prompt
                {
                    let mut chars: Vec<char> = pr.input.chars().collect();
                    let pos = pr.cursor.min(chars.len());
                    let ins: Vec<char> = mark_txt.chars().collect();
                    let n = ins.len();
                    chars.splice(pos..pos, ins);
                    pr.input = chars.into_iter().collect();
                    pr.cursor = pos + n;
                }
            }
            "<alt =>" | "<alt .>" | "<ctrl f11>" => {
                self.ascii_chart = Some(AsciiChartDialog::default());
            }
            "<up>" => {
                if let Some(pr) = &mut self.prompt
                    && let Some(hist) = self.prompt_history.get(&pr.history_key)
                    && !hist.is_empty()
                {
                    let next = match pr.history_idx {
                        None => hist.len() - 1,
                        Some(0) => hist.len() - 1,
                        Some(i) => i - 1,
                    };
                    pr.history_idx = Some(next);
                    pr.set_input_end(hist[next].clone());
                }
            }
            "<down>" => {
                if let Some(pr) = &mut self.prompt
                    && let Some(hist) = self.prompt_history.get(&pr.history_key)
                    && !hist.is_empty()
                {
                    let next = match pr.history_idx {
                        None => 0,
                        Some(i) if i + 1 < hist.len() => i + 1,
                        Some(_) => 0,
                    };
                    pr.history_idx = Some(next);
                    pr.set_input_end(hist[next].clone());
                }
            }
            "<enter>" => {
                if let Some(pr) = self.prompt.take() {
                    self.submit_prompt(pr);
                }
            }
            "<backspace>" => {
                let mut isearch_query = None;
                let mut orig_pos = None;
                if let Some(pr) = &mut self.prompt {
                    if pr.cursor > 0 {
                        let mut chars: Vec<char> = pr.input.chars().collect();
                        let idx = (pr.cursor - 1).min(chars.len().saturating_sub(1));
                        if idx < chars.len() {
                            chars.remove(idx);
                            pr.input = chars.into_iter().collect();
                            pr.cursor -= 1;
                        }
                    }
                    pr.history_idx = None;
                    if pr.kind == PromptKind::IncrementalSearch {
                        isearch_query = Some(pr.input.clone());
                        orig_pos = pr.origin_pos;
                    }
                }
                if let Some(q) = isearch_query {
                    self.run_incremental_search(&q, orig_pos);
                }
            }
            _ => {
                if let Some(c) = ch {
                    let mut isearch_query = None;
                    let mut orig_pos = None;
                    if let Some(pr) = &mut self.prompt {
                        let mut chars: Vec<char> = pr.input.chars().collect();
                        let pos = pr.cursor.min(chars.len());
                        if pr.insert_mode || pos >= chars.len() {
                            chars.insert(pos, c);
                        } else {
                            chars[pos] = c;
                        }
                        pr.input = chars.into_iter().collect();
                        pr.cursor = pos + 1;
                        pr.history_idx = None;
                        if pr.kind == PromptKind::IncrementalSearch {
                            isearch_query = Some(pr.input.clone());
                            orig_pos = pr.origin_pos;
                        }
                    }
                    if let Some(q) = isearch_query {
                        self.run_incremental_search(&q, orig_pos);
                    }
                }
            }
        }
    }

    pub(super) fn open_prompt_history_popup(&mut self, history_key: &str) {
        let items = self
            .prompt_history
            .get(history_key)
            .cloned()
            .unwrap_or_default();
        if items.is_empty() {
            self.set_status("History empty");
            return;
        }
        let entries: Vec<PopupEntry> = items
            .into_iter()
            .rev()
            .map(|s| PopupEntry { label: s.clone(), payload: s })
            .collect();
        self.popup = Some(ActivePopup {
            action: PopupAction::PromptHistory {
                history_key: history_key.to_string(),
            },
            list: PopupList::new("History", entries, "Enter=Select  Esc=Cancel"),
        });
    }

    pub(super) fn submit_prompt(&mut self, pr: PromptState) {
        let val = pr.input.trim().to_string();
        self.push_prompt_history(&pr.history_key, &val);
        let base_dir = self.current_working_dir();
        match pr.kind {
            PromptKind::OpenFile => {
                if val.is_empty() {
                    // Per `USER.DOX` L800-806: pressing Enter on empty Open Prompt opens File Manager.
                    let _ = self.open_file_manager(&base_dir);
                    return;
                }
                let spec = parse_open_spec_full(&val, self.config.binary_length);
                let raw_spec = spec.path.to_string_lossy().to_string();
                if !spec.force_edit && (raw_spec.contains('*') || raw_spec.contains('?')) {
                    let p = if spec.path.is_absolute() {
                        spec.path.clone()
                    } else {
                        base_dir.join(&spec.path)
                    };
                    let dir = p.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(&base_dir).to_path_buf();
                    let pat = p.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_else(|| "*.*".into());
                    let _ = self.open_file_manager(&dir);
                    if pat != "*" && pat != "*.*" {
                        self.fmgr_apply_filter(Some(pat));
                    }
                    return;
                }
                let full = if is_clipboard_path(&spec.path) || spec.path.is_absolute() {
                    spec.path.clone()
                } else {
                    base_dir.join(&spec.path)
                };
                if spec.project_file {
                    let _ = self.load_desktop(&full);
                    return;
                }
                if spec.insert_into_current {
                    self.insert_file_at_cursor(&full);
                    return;
                }
                if full.is_dir() && !spec.force_edit {
                    let _ = self.open_file_manager(&full);
                    return;
                }
                if spec.reuse_window {
                    self.close_active_window();
                }
                if let Ok(wid) = self.open_edit_file_with_full_options(
                    &full,
                    spec.binary_len,
                    spec.force_new,
                    spec.reload,
                ) {
                    if spec.hex_view
                        && let Some(w) = self.host.wm.get_mut(wid)
                    {
                        w.settings.hex_view = true;
                    }
                    if spec.view_only
                        && let Some(bid) = self.host.wm.get(wid).and_then(|w| w.buf_id)
                        && let Some(b) = self.vm.buffers.get_mut(bid)
                    {
                        b.readonly = true;
                    }
                    if spec.maximize {
                        let r = self.desktop_rect();
                        if let Some(w) = self.host.wm.get_mut(wid) {
                            w.maximized = true;
                            w.rect = r;
                        }
                    }
                    if let Some(l) = spec.line {
                        self.goto_line_in_window(wid, l);
                    }
                }
            }
            PromptKind::OpenAndInsert => {
                if !val.is_empty() {
                    let full = if is_clipboard_spec(&val) {
                        PathBuf::from(&val)
                    } else {
                        let p = PathBuf::from(&val);
                        if p.is_absolute() { p } else { base_dir.join(p) }
                    };
                    self.insert_file_at_cursor(&full);
                }
            }
            PromptKind::RenameBuffer => {
                if !val.is_empty() {
                    let is_clip = is_clipboard_spec(&val);
                    let full = if is_clip {
                        PathBuf::from(&val)
                    } else {
                        let p = PathBuf::from(&val);
                        if p.is_absolute() { p } else { base_dir.join(p) }
                    };
                    if let Some(b) = self.vm.buffers.current_mut() {
                        b.name = full.to_string_lossy().to_string();
                        b.changed = true;
                    }
                    let title = if is_clip {
                        val.clone()
                    } else {
                        self.config.format_title_name(&full.to_string_lossy())
                    };
                    let syn_obj = if is_clip {
                        None
                    } else {
                        self.resolve_syntax_for_path(&full)
                    };
                    if let Some(top) = self.host.wm.top_window()
                        && let Some(w) = self.host.wm.get_mut(top)
                    {
                        w.title = title;
                        w.syntax_obj = syn_obj;
                    }
                    self.set_status(&format!("Buffer renamed to {}", full.display()));
                }
            }
            PromptKind::SaveAs => {
                if !val.is_empty() {
                    let is_clip = is_clipboard_spec(&val);
                    let full = if is_clip {
                        PathBuf::from(&val)
                    } else {
                        let p = PathBuf::from(&val);
                        if p.is_absolute() { p } else { base_dir.join(p) }
                    };
                    let cur_name = self
                        .vm
                        .buffers
                        .current()
                        .map(|b| PathBuf::from(&b.name))
                        .unwrap_or_default();
                    if !is_clip && self.config.con_rpl && full.is_file() && full != cur_name {
                        self.confirm = Some(ConfirmState {
                            action: ConfirmAction::SaveFileConflict {
                                path: full.clone(),
                                block_only: false,
                            },
                            title: "File Already Exists".into(),
                            message: format!("{} exists. Replace or Append?", full.display()),
                            buttons: vec!["Replace".into(), "Append".into(), "Cancel".into()],
                            selected_btn: 0,
                        });
                    } else {
                        self.perform_save_as(&full, false);
                    }
                }
            }
            PromptKind::SaveBlockAs => {
                if !val.is_empty() {
                    let is_clip = is_clipboard_spec(&val);
                    let full = if is_clip {
                        PathBuf::from(&val)
                    } else {
                        let p = PathBuf::from(&val);
                        if p.is_absolute() { p } else { base_dir.join(p) }
                    };
                    if self.vm.buffers.current_mark_id().is_none() {
                        self.set_status("No marked block to save");
                    } else if !is_clip && self.config.con_rpl && full.is_file() {
                        self.confirm = Some(ConfirmState {
                            action: ConfirmAction::SaveFileConflict {
                                path: full.clone(),
                                block_only: true,
                            },
                            title: "File Already Exists".into(),
                            message: format!("{} exists. Replace or Append block?", full.display()),
                            buttons: vec!["Replace".into(), "Append".into(), "Cancel".into()],
                            selected_btn: 0,
                        });
                    } else {
                        self.perform_save_block(&full, false);
                    }
                }
            }
            PromptKind::ExportNoFolds { block_only } => {
                if !val.is_empty() {
                    let is_clip = is_clipboard_spec(&val);
                    let full = if is_clip {
                        PathBuf::from(&val)
                    } else {
                        let p = PathBuf::from(&val);
                        if p.is_absolute() { p } else { base_dir.join(p) }
                    };
                    let mark = if block_only {
                        self.vm
                            .buffers
                            .current_mark_id()
                            .and_then(|id| self.vm.buffers.mark(id))
                            .cloned()
                    } else {
                        None
                    };
                    let exported = self
                        .vm
                        .buffers
                        .current()
                        .map(|b| b.export_without_folds(mark.as_ref()));
                    if let Some(exp) = exported {
                        if is_clip {
                            self.host.set_system_clipboard(&exp);
                            self.set_status(&format!(
                                "Exported without folds to OS clipboard ({val})"
                            ));
                        } else {
                            match std::fs::write(&full, exp) {
                                Ok(_) => self.set_status(&format!(
                                    "Exported without folds to {}",
                                    full.display()
                                )),
                                Err(e) => self.set_status(&format!("Export error: {e}")),
                            }
                        }
                    }
                }
            }
            PromptKind::CompareWith => {
                if !val.is_empty() {
                    let is_clip = is_clipboard_spec(&val);
                    let right = if is_clip {
                        PathBuf::from(&val)
                    } else {
                        let p = PathBuf::from(&val);
                        if p.is_absolute() { p } else { base_dir.join(p) }
                    };
                    if let Some(cur) = self.vm.buffers.current().cloned() {
                        let left_lines: Vec<&str> = cur.lines.iter().map(|l| l.text.as_str()).collect();
                        if is_clip {
                            let rt = self.host.get_system_clipboard().unwrap_or_default();
                            let right_lines: Vec<&str> =
                                rt.split('\n').map(|l| l.trim_end_matches('\r')).collect();
                            let diff = diff_lines(
                                cur.name.clone(),
                                &left_lines,
                                right.to_string_lossy().to_string(),
                                &right_lines,
                            );
                            self.diff_view = Some(DiffViewState::new(diff));
                        } else {
                            match std::fs::read_to_string(&right) {
                                Ok(rt) => {
                                    let right_lines: Vec<&str> = rt.lines().collect();
                                    let diff = diff_lines(
                                        cur.name.clone(),
                                        &left_lines,
                                        right.to_string_lossy().to_string(),
                                        &right_lines,
                                    );
                                    self.diff_view = Some(DiffViewState::new(diff));
                                }
                                Err(e) => self.set_status(&format!("Compare error: {e}")),
                            }
                        }
                    }
                }
            }
            PromptKind::Search => {
                if !val.is_empty() {
                    self.last_search = val.clone();
                    self.run_search_with_opts(&val, self.search_opts);
                }
            }
            PromptKind::IncrementalSearch => {
                if !val.is_empty() {
                    self.last_search = val;
                }
            }
            PromptKind::CountOccurrences => {
                if !val.is_empty() {
                    self.last_search = val.clone();
                    self.run_count_occurrences(&val);
                }
            }
            PromptKind::GotoLine => {
                if let Some(top) = self.host.wm.top_window() {
                    let cur_row = self
                        .host
                        .wm
                        .get(top)
                        .and_then(|w| w.cursor_id)
                        .and_then(|cid| self.vm.buffers.cursor(cid))
                        .map(|c| c.pos.row)
                        .unwrap_or(1);
                    let parts: Vec<&str> = val
                        .split(|c: char| c == ':' || c == ',' || c.is_ascii_whitespace())
                        .filter(|s| !s.is_empty())
                        .collect();
                    let row_str = parts.first().copied().unwrap_or("");
                    let col_opt = parts.get(1).and_then(|s| s.parse::<usize>().ok()).map(|c| c.max(1));
                    let target = if let Some(rest) = row_str.strip_prefix('+') {
                        rest.parse::<usize>().ok().map(|d| cur_row.saturating_add(d))
                    } else if let Some(rest) = row_str.strip_prefix('-') {
                        rest.parse::<usize>().ok().map(|d| cur_row.saturating_sub(d).max(1))
                    } else {
                        row_str.parse::<usize>().ok()
                    };
                    if let Some(line_num) = target {
                        if let Some(col) = col_opt {
                            if let Some((bid, cid)) =
                                self.host.wm.get(top).and_then(|w| Some((w.buf_id?, w.cursor_id?)))
                            {
                                let max_r = self.vm.buffers.get(bid).map(|b| b.line_count()).unwrap_or(1);
                                let clamped_row = line_num.clamp(1, max_r);
                                if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                                    c.move_to(clamped_row, col);
                                }
                                self.ensure_cursor_visible();
                                self.set_status(&format!("Line {clamped_row}, Col {col}"));
                            }
                        } else {
                            self.goto_line_in_window(top, line_num);
                            self.set_status(&format!("Line {line_num}"));
                        }
                    }
                }
            }
            PromptKind::ScanFiles => {
                if !val.is_empty() {
                    self.last_search = val.clone();
                    self.open_scan_results_popup(&val);
                }
            }
            PromptKind::RunCommand | PromptKind::OsCommand => {
                if !val.is_empty() {
                    self.run_shell_capture(&val);
                }
            }
            PromptKind::BlockFill => {
                if !val.is_empty()
                    && let Some(m) = self
                        .vm
                        .buffers
                        .current_mark_id()
                        .and_then(|id| self.vm.buffers.mark(id))
                        .cloned()
                    && let Some(b) = self.vm.buffers.get_mut(m.buf_id)
                {
                    b.fill_block(&m, &val);
                    self.set_status(&format!("Filled block with '{val}'"));
                }
            }
            PromptKind::PlaceBookmark => {
                if !val.is_empty() {
                    self.place_named_bookmark(&val);
                }
            }
            PromptKind::SelectClipboard => {
                if !val.is_empty() {
                    self.active_clip_name = val;
                    self.set_status(&format!("Current clipboard: '{}'", self.active_clip_name));
                }
            }
            PromptKind::PrintHeaderFooter => {
                if let Some((h, f)) = val.split_once('|') {
                    self.host.print_cfg.header = h.trim().to_string();
                    self.host.print_cfg.footer = f.trim().to_string();
                } else {
                    self.host.print_cfg.header = val;
                }
                self.set_status("Updated print header/footer");
            }
            PromptKind::EnterLiteral => {
                if let Ok(code) = val
                    .strip_prefix("0x")
                    .or_else(|| val.strip_prefix("0X"))
                    .map(|h| u8::from_str_radix(h, 16))
                    .unwrap_or_else(|| val.parse::<u8>())
                {
                    let c = aurora_core::cp437_to_char(code);
                    self.insert_literal_char(c);
                } else if let Some(c) = val.chars().next() {
                    self.insert_literal_char(c);
                }
            }
            PromptKind::MacroExpression => {
                if !val.is_empty() {
                    match self.vm.eval_source("<expr>", &val, &mut self.host) {
                        Ok(res) => self.set_status(&format!("=> {res}")),
                        Err(e) => self.set_status(&format!("AML error: {e}")),
                    }
                    self.ensure_cursor_visible();
                }
            }
            PromptKind::RunMacroFile => {
                if !val.is_empty() {
                    self.run_named_macro_entry(&val);
                }
            }
            PromptKind::CompileMacroFile => {
                if !val.is_empty() {
                    let p = PathBuf::from(&val);
                    let full = if p.is_absolute() { p } else { base_dir.join(p) };
                    match std::fs::read(&full)
                        .map_err(|e| aurora_core::AuroraError::Io(e.to_string()))
                        .and_then(|bytes| aurora_aml::parse_bytes(&full.to_string_lossy(), &bytes))
                    {
                        Ok(prog) => self.set_status(&format!(
                            "Compiled OK: {} ({} stmts)",
                            full.display(),
                            prog.stmts.len()
                        )),
                        Err(e) => self.set_status(&format!("Compile error: {e}")),
                    }
                }
            }
            PromptKind::MacroAddEntry => {
                if !val.is_empty() {
                    let (name, desc) = match val.find("  ").or_else(|| val.find(' ')) {
                        Some(i) => (val[..i].trim().to_string(), val[i..].trim().to_string()),
                        None => (val.clone(), String::new()),
                    };
                    self.macro_catalog.push((name.clone(), desc));
                    let _ = save_macro_catalog(&self.vm.bootpath, &self.macro_catalog);
                    self.set_status(&format!("Added macro '{name}'"));
                    self.open_macro_list_popup();
                }
            }
            PromptKind::MacroEditEntry { index } => {
                if !val.is_empty() && index < self.macro_catalog.len() {
                    let (name, desc) = match val.find("  ").or_else(|| val.find(' ')) {
                        Some(i) => (val[..i].trim().to_string(), val[i..].trim().to_string()),
                        None => (val.clone(), String::new()),
                    };
                    self.macro_catalog[index] = (name.clone(), desc);
                    let _ = save_macro_catalog(&self.vm.bootpath, &self.macro_catalog);
                    self.set_status(&format!("Updated macro '{name}'"));
                    self.open_macro_list_popup();
                }
            }
            PromptKind::MacroAssignKey => {
                if !val.is_empty() {
                    let k = if val.starts_with('<') {
                        val.to_ascii_lowercase()
                    } else {
                        format!("<{}>", val.to_ascii_lowercase())
                    };
                    self.key_assigned_macros
                        .insert(k.clone(), self.recorded_macro.clone());
                    self.set_status(&format!("Assigned recorded macro to {k}"));
                }
            }
            PromptKind::MacroOpenFile => {
                if !val.is_empty() {
                    let p = PathBuf::from(&val);
                    let full = if p.is_absolute() { p } else { base_dir.join(p) };
                    if let Ok(txt) = std::fs::read_to_string(&full) {
                        self.recorded_macro.clear();
                        for line in txt.lines() {
                            let t = line.trim();
                            if !t.is_empty() {
                                let ch = if t.eq_ignore_ascii_case("<space>") {
                                    Some(' ')
                                } else if t.starts_with('<') && t.ends_with('>') && t.chars().count() == 3 {
                                    t.chars().nth(1)
                                } else {
                                    None
                                };
                                self.recorded_macro.push(InputEvent::Key {
                                    aml_name: t.to_string(),
                                    ch,
                                });
                            }
                        }
                        self.set_status(&format!("Loaded {} key(s) from {}", self.recorded_macro.len(), full.display()));
                    }
                }
            }
            PromptKind::MacroSaveFile => {
                if !val.is_empty() {
                    let p = PathBuf::from(&val);
                    let full = if p.is_absolute() { p } else { base_dir.join(p) };
                    let mut out = String::new();
                    for ev in &self.recorded_macro {
                        if let InputEvent::Key { aml_name, .. } = ev {
                            out.push_str(aml_name);
                            out.push('\n');
                        }
                    }
                    match std::fs::write(&full, out) {
                        Ok(_) => self.set_status(&format!("Saved key macro to {}", full.display())),
                        Err(e) => self.set_status(&format!("Save macro error: {e}")),
                    }
                }
            }
            PromptKind::FmgrCopyTo { targets } => {
                if !val.is_empty() {
                    self.fmgr_execute_copy_or_move(&targets, &val, false);
                }
            }
            PromptKind::FmgrMoveTo { targets } => {
                if !val.is_empty() {
                    self.fmgr_execute_copy_or_move(&targets, &val, true);
                }
            }
            PromptKind::FmgrRenameTo { source } => {
                if !val.is_empty() {
                    self.fmgr_execute_rename(&source, &val);
                }
            }
            PromptKind::FmgrMakeDir => {
                if !val.is_empty() {
                    self.fmgr_execute_mkdir(&val);
                }
            }
            PromptKind::FmgrFilter => {
                self.fmgr_apply_filter(if val.is_empty() || val == "*" || val == "*.*" {
                    None
                } else {
                    Some(val)
                });
            }
            PromptKind::FmgrOpenList { replace } => {
                if !val.is_empty() {
                    let p = PathBuf::from(&val);
                    let full = if p.is_absolute() { p } else { base_dir.join(p) };
                    self.fmgr_open_file_list(&full, replace);
                }
            }
            PromptKind::FmgrSaveList => {
                if !val.is_empty() {
                    let p = PathBuf::from(&val);
                    let full = if p.is_absolute() { p } else { base_dir.join(p) };
                    if let Some(top) = self.host.wm.top_window()
                        && let Some(fm) = self.fmgr_windows.get(&top)
                    {
                        match fm.save_file_list(&full) {
                            Ok(n) => self.set_status(&format!("Saved {n} entries to {}", full.display())),
                            Err(e) => self.set_status(&format!("Save list error: {e}")),
                        }
                    }
                }
            }
            PromptKind::MacroCompress => {
                if !val.is_empty()
                    && let Some(b) = self.vm.buffers.current_mut()
                {
                    let n = compress_buffer(b, &val, self.search_opts);
                    self.set_status(&format!("Compress: {n} matching line(s) visible"));
                }
            }
            PromptKind::MacroFillNum => {
                let parts: Vec<&str> = val.split_whitespace().collect();
                let start = parts.first().and_then(|s| s.parse::<i64>().ok()).unwrap_or(1);
                let step = parts.get(1).and_then(|s| s.parse::<i64>().ok()).unwrap_or(1);
                let pad = parts.get(2).and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
                let mark = self
                    .vm
                    .buffers
                    .current_mark_id()
                    .and_then(|id| self.vm.buffers.mark(id))
                    .cloned();
                let pos = self
                    .vm
                    .buffers
                    .current_cursor_id()
                    .and_then(|cid| self.vm.buffers.cursor(cid))
                    .map(|c| c.pos)
                    .unwrap_or(Position::new(1, 1));
                if let Some(b) = self.vm.buffers.current_mut() {
                    let n = fill_numbers(b, mark.as_ref(), pos, start, step, pad);
                    self.set_status(&format!("Filled {n} line(s) starting at {start} (step {step})"));
                }
            }
            PromptKind::MacroSortStr => {
                if !val.is_empty() {
                    let sorted = sort_string_text(&val);
                    self.insert_text_at_active_cursor(&sorted);
                    self.set_status(&format!("Sorted: {sorted}"));
                }
            }
            PromptKind::MacroGlobRepl => {
                if let Some((pat, rep)) = val.split_once("=>") {
                    let pat = pat.trim();
                    let rep = rep.trim();
                    if !pat.is_empty() {
                        let (files, hits, report) =
                            global_replace_directory(&base_dir, pat, rep, self.search_opts);
                        let _ = self.open_readonly_scratch_window("[Global Replace]", &report, None);
                        self.set_status(&format!("Globrepl: {hits} hit(s) in {files} file(s)"));
                    }
                } else {
                    self.set_status("Format: pattern => replacement");
                }
            }
            PromptKind::MacroWhereIs => {
                let mask = if val.is_empty() { "*.*" } else { &val };
                let found = where_is_files(&base_dir, mask, 250);
                let count = found.len();
                let entries: Vec<PopupEntry> = found
                    .into_iter()
                    .map(|p| {
                        let rel = p.strip_prefix(&base_dir).unwrap_or(&p);
                        PopupEntry {
                            label: rel.display().to_string(),
                            payload: p.to_string_lossy().to_string(),
                        }
                    })
                    .collect();
                self.popup = Some(ActivePopup {
                    action: PopupAction::WhereResults,
                    list: PopupList::new(
                        format!("Where '{mask}' ({count} matches)"),
                        entries,
                        "Enter:Open  Esc:Close",
                    ),
                });
            }
            PromptKind::MacroSweep => {
                if !val.is_empty() {
                    let report = sweep_subdirs(&base_dir, &val);
                    let _ = self.open_readonly_scratch_window(&format!("[Sweep] {val}"), &report, None);
                    self.set_status(&format!("Sweep `{val}` completed"));
                }
            }
            PromptKind::MacroAlarm => {
                if !val.is_empty() {
                    let mut parts = val.splitn(2, ' ');
                    let time_spec = parts.next().unwrap_or("").trim().to_string();
                    let msg = parts.next().unwrap_or("Alarm!").trim().to_string();
                    if self.alarms.len() >= 4 {
                        self.alarms.remove(0);
                    }
                    self.alarms.push((time_spec.clone(), msg.clone()));
                    self.set_status(&format!("Alarm set for {time_spec}: {msg} ({}/4)", self.alarms.len()));
                }
            }
            PromptKind::RepeatCount => {
                let count = val.trim().parse::<usize>().unwrap_or(0).min(10_000);
                let seq = self.repkey_sequence.clone();
                if count == 0 || seq.is_empty() {
                    self.set_status("Repeat keys: nothing to replay");
                } else {
                    for _ in 0..count {
                        for (k, c) in &seq {
                            self.handle_event(InputEvent::Key {
                                aml_name: k.clone(),
                                ch: *c,
                            });
                        }
                    }
                    self.set_status(&format!(
                        "Repeated {} key(s) {count} time(s)",
                        seq.len()
                    ));
                    self.ensure_cursor_visible();
                }
            }
            PromptKind::AutoSaveInterval => {
                if let Ok(mins) = val.trim().parse::<u64>() {
                    self.config.auto_save_mins = mins;
                    self.last_autosave = Instant::now();
                    if mins == 0 {
                        self.set_status("AutoSave disabled");
                    } else {
                        self.set_status(&format!("AutoSave interval set to {mins} min(s)"));
                    }
                } else {
                    self.set_status("Invalid AutoSave interval (enter minutes, 0=disable)");
                }
            }
        }
    }

}
