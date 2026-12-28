// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

use super::*;

impl AuroraApp {
    pub(super) fn handle_menu_key(&mut self, key: &str, ch: Option<char>) {
        let is_fmgr = self.active_window_kind() == Some(WindowKind::FileManager);
        let bar = if is_fmgr {
            self.host.wm.fmgr_menubar.clone()
        } else {
            self.host.wm.edit_menubar.clone()
        };
        let Some(bar) = bar else {
            self.host.wm.active_menu = None;
            return;
        };

        let mut st = self.host.wm.active_menu.clone().unwrap();
        let cur_menu = st
            .active_menu_name
            .as_deref()
            .or_else(|| bar.items.get(st.bar_index).and_then(|i| i.submenu.as_deref()))
            .and_then(|n| self.host.wm.menus.get(n))
            .cloned();

        match key {
            "<esc>" | "<f10>" => {
                self.host.wm.active_menu = None;
            }
            "<right>" => {
                st.move_bar_right(&bar);
                st.pulldown_open = true;
                self.last_menu_bar_index = st.bar_index;
                self.host.wm.active_menu = Some(st);
            }
            "<left>" => {
                st.move_bar_left(&bar);
                st.pulldown_open = true;
                self.last_menu_bar_index = st.bar_index;
                self.host.wm.active_menu = Some(st);
            }
            "<down>" => {
                if !st.pulldown_open {
                    st.pulldown_open = true;
                } else if let Some(m) = &cur_menu {
                    st.move_down(m);
                }
                self.host.wm.active_menu = Some(st);
            }
            "<up>" => {
                if let Some(m) = &cur_menu {
                    st.move_up(m);
                }
                self.host.wm.active_menu = Some(st);
            }
            "<enter>" => {
                if let Some(m) = cur_menu {
                    let idx = st.item_index;
                    if let Some(it) = m.items.get(idx)
                        && let Some(sub) = &it.submenu {
                            st.active_menu_name = Some(sub.clone());
                            st.item_index = 0;
                            self.host.wm.active_menu = Some(st);
                            return;
                        }
                    self.host.wm.active_menu = None;
                    self.execute_menu_action(&m.name, idx);
                } else {
                    self.host.wm.active_menu = None;
                }
            }
            _ => {
                if let Some(c) = ch
                    && let Some(m) = &cur_menu
                        && let Some(idx) = st.select_by_hotkey(m, c) {
                            if let Some(sub) = &m.items[idx].submenu {
                                st.active_menu_name = Some(sub.clone());
                                st.item_index = 0;
                                self.host.wm.active_menu = Some(st);
                            } else {
                                self.host.wm.active_menu = None;
                                self.execute_menu_action(&m.name, idx);
                            }
                            return;
                        }
                self.host.wm.active_menu = Some(st);
            }
        }
    }

    pub(crate) fn execute_menu_action(&mut self, menu_name: &str, item_idx: usize) {
        let obj = if self.active_window_kind() == Some(WindowKind::FileManager) {
            "fmgr"
        } else {
            "edit"
        };
        let display = self
            .host
            .wm
            .menus
            .get(menu_name)
            .and_then(|m| m.items.get(item_idx))
            .map(|i| i.parsed.display.clone())
            .unwrap_or_default();

        match resolve_menu_action(menu_name, &display) {
            // --- File ---
            MenuAction::NewFile => {
                let _ = self.open_new_edit();
            }
            MenuAction::OpenPrompt => {
                self.open_prompt(PromptKind::OpenFile, "[file/ibcenz] Open:", "", "open");
            }
            MenuAction::OpenBinaryPrompt => {
                let blen = self.config.binary_length;
                let prefill = self
                    .selected_fmgr_file_path()
                    .map(|p| format!("{}/b{blen}", p.display()))
                    .unwrap_or_else(|| format!("/b{blen}"));
                self.open_prompt(PromptKind::OpenFile, "[file/ibcenz] Open:", &prefill, "open");
            }
            MenuAction::OpenAndInsertPrompt => {
                self.open_prompt(PromptKind::OpenAndInsert, "Open and Insert file:", "", "open");
            }
            MenuAction::OpenWordAtCursor => self.open_word_at_cursor(),
            MenuAction::OpenLast => {
                self.reopen_last_closed_file();
            }
            MenuAction::RenameCurrentFile => {
                let cur = self.vm.buffers.current().map(|b| b.name.clone()).unwrap_or_default();
                self.open_prompt(PromptKind::RenameBuffer, "Rename buffer to:", &cur, "save");
            }
            MenuAction::SaveBuffer => self.save_current_buffer(),
            MenuAction::SaveBufferAs => {
                let cur = self.vm.buffers.current().map(|b| b.name.clone()).unwrap_or_default();
                self.open_prompt(PromptKind::SaveAs, "Save as:", &cur, "save");
            }
            MenuAction::CompareFiles => {
                self.open_prompt(PromptKind::CompareWith, "Compare with file:", "", "open");
            }
            MenuAction::GitDiff => self.open_git_diff(),
            MenuAction::GitBlame => self.open_git_blame(),
            MenuAction::OpenFileManager => {
                let dir = self.current_working_dir();
                let _ = self.open_file_manager(&dir);
            }
            MenuAction::OpenTree => self.open_directory_tree_popup(),
            MenuAction::NextFile => self.cycle_edit_file(true),
            MenuAction::PrevFile => self.cycle_edit_file(false),
            MenuAction::FileList => self.open_file_list_popup(),
            MenuAction::CloseWindow => self.request_close_active_window(),
            MenuAction::CloseAll => self.request_quit(),
            MenuAction::SaveAndClose => {
                self.save_current_buffer();
                self.close_active_window();
            }
            MenuAction::SaveAndCloseAll => {
                self.save_all_modified_buffers();
                self.should_quit = true;
            }
            MenuAction::About => self.show_about_window(),
            MenuAction::FmgrParentDir => self.handle_fmgr_key("<backspace>", None),
            MenuAction::FmgrRefresh => self.handle_fmgr_key("<f5>", None),
            MenuAction::FmgrEditList => self.fmgr_edit_file_list(),
            MenuAction::FmgrOpenList => {
                self.open_prompt(PromptKind::FmgrOpenList { replace: false }, "Open File List:", "", "open");
            }
            MenuAction::FmgrReplaceList => {
                self.open_prompt(PromptKind::FmgrOpenList { replace: true }, "Replace File List:", "", "open");
            }
            MenuAction::FmgrSaveListAs => {
                self.open_prompt(PromptKind::FmgrSaveList, "Save File List As:", "files.lst", "save");
            }

            // --- Window ---
            MenuAction::WinRestore => {
                if let Some(top) = self.host.wm.top_window() {
                    let desk = self.desktop_rect();
                    if self.host.wm.get(top).is_some_and(|w| w.minimized) {
                        self.host.wm.toggle_minimize(top, desk);
                    } else if self.host.wm.get(top).is_some_and(|w| w.maximized) {
                        self.host.wm.toggle_maximize(top, desk);
                    }
                }
            }
            MenuAction::WinMoveSize => self.enter_kbd_move_size_mode(),
            MenuAction::WinPan => {
                self.pan_mode = !self.pan_mode;
                self.set_status(if self.pan_mode {
                    "Pan mode ON (Arrows=Pan, Esc=Exit)"
                } else {
                    "Pan mode OFF"
                });
            }
            MenuAction::WinMinimize => {
                if let Some(top) = self.host.wm.top_window() {
                    let desk = self.desktop_rect();
                    self.host.wm.toggle_minimize(top, desk);
                }
            }
            MenuAction::WinMaximize => {
                if let Some(top) = self.host.wm.top_window() {
                    let r = self.desktop_rect();
                    self.host.wm.toggle_maximize(top, r);
                }
            }
            MenuAction::WinNext => self.cycle_window(),
            MenuAction::WinPrev => {
                self.host.wm.prev_window();
                self.sync_active_cursor();
            }
            MenuAction::WindowList => self.open_window_list_popup(PopupAction::WindowList, "Windows"),
            MenuAction::WinCopy => self.copy_active_window(),
            MenuAction::SplitHorz => self.split_active_window(true),
            MenuAction::SplitVert => self.split_active_window(false),
            MenuAction::Cascade => {
                let r = self.desktop_rect();
                self.host.wm.cascade(r);
            }
            MenuAction::TileHorz => {
                let r = self.desktop_rect();
                self.host.wm.tile(r, true);
            }
            MenuAction::TileVert => {
                let r = self.desktop_rect();
                self.host.wm.tile(r, false);
            }
            MenuAction::ToggleToolBar => self.toggle_toolbar(),
            MenuAction::ToggleRuler => {
                if let Some(top) = self.host.wm.top_window()
                    && let Some(w) = self.host.wm.get_mut(top)
                {
                    w.settings.show_ruler = !w.settings.show_ruler;
                    let on = w.settings.show_ruler;
                    self.set_status(if on { "Ruler ON" } else { "Ruler OFF" });
                }
            }
            MenuAction::ToggleSynch => {
                if let Some(top) = self.host.wm.top_window()
                    && let Some(w) = self.host.wm.get_mut(top)
                {
                    w.settings.sync_scroll = !w.settings.sync_scroll;
                    let on = w.settings.sync_scroll;
                    self.set_status(if on { "Synchronized Scrolling ON" } else { "Synchronized Scrolling OFF" });
                }
            }
            MenuAction::PromptStyleCycle => {
                self.config.prompt_style = match self.config.prompt_style {
                    'd' => 'c',
                    'c' => '1',
                    '1' => '2',
                    _ => 'd',
                };
                self.set_status(&format!("PromptStyle: '{}'", self.config.prompt_style));
            }

            // --- Mark & Block ---
            MenuAction::MarkLine => self.handle_edit_key("<alt l>", None),
            MenuAction::MarkColumn => self.handle_edit_key("<alt b>", None),
            MenuAction::MarkChar => self.handle_edit_key("<alt a>", None),
            MenuAction::MarkWord => self.handle_edit_key("<alt 1>", None),
            MenuAction::MarkToEol => self.handle_edit_key("<alt 2>", None),
            MenuAction::MarkParagraph => self.handle_edit_key("<alt 3>", None),
            MenuAction::Unmark => self.handle_edit_key("<alt u>", None),
            MenuAction::BlockCopy => self.handle_edit_key("<alt c>", None),
            MenuAction::BlockMove => self.handle_edit_key("<alt m>", None),
            MenuAction::BlockCopyOver => self.handle_edit_key("<alt o>", None),
            MenuAction::BlockMoveOver => self.handle_edit_key("<ctrl m>", None),
            MenuAction::BlockDelete => self.handle_edit_key("<alt d>", None),
            MenuAction::BlockIndent => self.handle_edit_key("<shift f8>", None),
            MenuAction::BlockUnindent => self.handle_edit_key("<shift f7>", None),
            MenuAction::BlockFillPrompt => {
                self.open_prompt(PromptKind::BlockFill, "Fill block with string:", "", "fill");
            }
            MenuAction::BlockSavePrompt => {
                self.open_prompt(PromptKind::SaveBlockAs, "Save marked block to file:", "", "save");
            }
            MenuAction::BlockSortDialog => {
                let so = self.config.sort_opt.to_ascii_lowercase();
                self.form_dialog = Some(FormDialog::sort(
                    so.contains('i'),
                    so.contains('d'),
                    so.contains('n'),
                ));
            }
            MenuAction::BlockLowercase => self.apply_block_case(CaseMode::Lower),
            MenuAction::BlockUppercase => self.apply_block_case(CaseMode::Upper),
            MenuAction::BlockCenter => self.apply_block_justify(JustifyMode::Center),
            MenuAction::BlockLeftJustify => self.apply_block_justify(JustifyMode::Left),
            MenuAction::BlockRightJustify => self.apply_block_justify(JustifyMode::Right),
            MenuAction::BlockReformat => self.reformat_block(false),
            MenuAction::BlockReformatRight => self.reformat_block(true),
            MenuAction::BlockQuote => self.quote_block_or_paragraph(),

            // --- Search & Bookmarks ---
            MenuAction::FindDialog => self.open_find_dialog(),
            MenuAction::ReplaceDialog => self.open_replace_dialog(),
            MenuAction::RepeatLastSearch => self.handle_edit_key("<ctrl l>", None),
            MenuAction::ScanFilesPrompt => {
                let q = self.last_search.clone();
                self.open_prompt(PromptKind::ScanFiles, "Scan files (Aurora regex): ", &q, "scan");
            }
            MenuAction::IncrementalSearch => {
                self.open_prompt(PromptKind::IncrementalSearch, "I-Search: ", "", "search");
            }
            MenuAction::FindOccurrences => {
                let q = self.last_search.clone();
                if q.is_empty() {
                    self.open_prompt(PromptKind::Search, "Find: ", "", "search");
                } else {
                    self.open_find_occurrences_popup(&q);
                }
            }
            MenuAction::CountOccurrences => {
                let q = self.last_search.clone();
                self.open_prompt(PromptKind::CountOccurrences, "Count occurrences of:", &q, "search");
            }
            MenuAction::QuickBookmark => self.quick_bookmark(),
            MenuAction::CycleBookmark => self.cycle_bookmark(),
            MenuAction::PlaceBookmarkPrompt => {
                self.open_prompt(PromptKind::PlaceBookmark, "Place bookmark name:", "", "book");
            }
            MenuAction::GotoBookmarkPrompt => {
                self.open_bookmark_list_popup();
            }
            MenuAction::GotoLinePrompt => {
                self.open_prompt(PromptKind::GotoLine, "Go to line (+/-N or N):", "", "goto");
            }
            MenuAction::GotoBlockStart => self.goto_block_boundary(true),
            MenuAction::GotoBlockEnd => self.goto_block_boundary(false),
            MenuAction::GotoNextFold => self.goto_next_fold(),
            MenuAction::GotoMatch => self.run_goto_match(),
            MenuAction::GotoError => self.run_goto_error(),

            // --- Fold (ALL 16 commands!) ---
            MenuAction::FoldNextLine => self.fold_next_line(true),
            MenuAction::UnfoldNextLine => self.fold_next_line(false),
            MenuAction::FoldCreate => self.fold_create_at_cursor(),
            MenuAction::FoldOpen => self.fold_open_at_cursor(),
            MenuAction::FoldClose => self.fold_close_at_cursor(),
            MenuAction::FoldRemove => self.fold_remove_at_cursor(),
            MenuAction::FoldBlock => self.fold_marked_block(false),
            MenuAction::FoldBlockFlat => self.fold_marked_block(true),
            MenuAction::FoldOpenBlock => self.fold_block_action("o"),
            MenuAction::FoldCloseBlock => self.fold_block_action("c"),
            MenuAction::FoldRemoveBlock => self.fold_block_action("d"),
            MenuAction::FoldOpenAll => self.fold_all_action("o"),
            MenuAction::FoldCloseAll => self.fold_all_action("c"),
            MenuAction::FoldRemoveAll => self.fold_all_action("d"),
            MenuAction::ExportWithoutFolds => {
                self.open_prompt(PromptKind::ExportNoFolds { block_only: false }, "Export without folds to:", "", "save");
            }
            MenuAction::ExportBlockWithoutFolds => {
                self.open_prompt(PromptKind::ExportNoFolds { block_only: true }, "Export block without folds to:", "", "save");
            }

            // --- Edit ---
            MenuAction::Undo => self.handle_edit_key("<ctrl u>", None),
            MenuAction::Redo => self.handle_edit_key("<ctrl y>", None),
            MenuAction::InsertLine => self.handle_edit_key("<ctrl enter>", None),
            MenuAction::DeleteLine => self.handle_edit_key("<ctrl backspace>", None),
            MenuAction::JoinLine => self.handle_edit_key("<alt j>", None),
            MenuAction::JoinFixed => self.join_line_fixed_cmd(),
            MenuAction::SplitLine => self.handle_edit_key("<alt s>", None),
            MenuAction::CenterLine => self.handle_edit_key("<alt 6>", None),
            MenuAction::CommentLine => self.handle_edit_key("<alt f1>", None),
            MenuAction::DeleteRightWord => self.handle_edit_key("<ctrl t>", None),
            MenuAction::DuplicateLine => self.handle_edit_key("<alt 4>", None),
            MenuAction::EraseToEnd => self.handle_edit_key("<f6>", None),
            MenuAction::SwapLines => self.handle_edit_key("<alt 5>", None),
            MenuAction::CaseWord => self.case_word_at_cursor(),
            MenuAction::CompleteWord => self.complete_word_at_cursor(),
            MenuAction::RepeatKeys => self.start_repkey_capture(),
            MenuAction::AsciiChart => {
                self.ascii_chart = Some(AsciiChartDialog::default());
            }
            MenuAction::DateTimeStamp => self.insert_datetime_stamp(),
            MenuAction::EnterLiteral => {
                self.open_prompt(PromptKind::EnterLiteral, "Enter literal char or code (0..255/0x..):", "", "lit");
            }
            MenuAction::ExpandTabs => self.expand_tabs_in_buffer(),
            MenuAction::HighlightWord => self.highlight_word_at_cursor(),

            // --- Clipboard ---
            MenuAction::ClipCut => self.clip_copy_or_cut(true, false, false),
            MenuAction::ClipCutAppend => self.clip_copy_or_cut(true, true, false),
            MenuAction::ClipCopy => self.clip_copy_or_cut(false, false, false),
            MenuAction::ClipCopyAppend => self.clip_copy_or_cut(false, true, false),
            MenuAction::ClipCopyWindows => self.clip_copy_or_cut(false, false, true),
            MenuAction::ClipPaste => self.clip_paste(false, false),
            MenuAction::ClipPasteOver => self.clip_paste(true, false),
            MenuAction::ClipPasteWindows => self.clip_paste(false, true),
            MenuAction::ClipClear => self.clip_clear(),
            MenuAction::ClipSelectCurrent => {
                let cur = self.active_clip_name.clone();
                self.open_prompt(PromptKind::SelectClipboard, "Current clipboard name:", &cur, "clip");
            }
            MenuAction::ClipView => self.open_clipboard_viewer_popup(),

            // --- Print ---
            MenuAction::PrintBuffer => self.print_active_buffer(false),
            MenuAction::PrintBlock => self.print_active_buffer(true),
            MenuAction::PrintFormfeed => self.print_formfeed(),
            MenuAction::PrintHeaderFooter => {
                let init = format!("{} | {}", self.host.print_cfg.header, self.host.print_cfg.footer);
                self.open_prompt(PromptKind::PrintHeaderFooter, "Header | Footer:", &init, "print");
            }
            MenuAction::PrintSettingsDialog => self.open_print_settings_dialog(),

            // --- Set ---
            MenuAction::ToggleSetting(flag) => self.toggle_window_setting(flag),
            MenuAction::LineStyle(code) => {
                self.line_draw = match code {
                    'h' => LineDrawStyle::DoubleHorz,
                    'v' => LineDrawStyle::DoubleVert,
                    'd' => LineDrawStyle::Double,
                    'e' => LineDrawStyle::Eraser,
                    _ => LineDrawStyle::Single,
                };
                if let Some(top) = self.host.wm.top_window()
                    && let Some(w) = self.host.wm.get_mut(top)
                {
                    w.settings.draw_mode = self.line_draw != LineDrawStyle::Off;
                }
                self.set_status(&format!("Line Draw: {}", self.line_draw.display_name()));
            }
            MenuAction::MarginsAndTabsDialog => self.open_margins_tabs_dialog(),
            MenuAction::SyntaxLanguagePicker => self.open_syntax_language_picker(),
            MenuAction::AutoSaveIntervalPrompt => {
                let cur = self.config.auto_save_mins.to_string();
                self.open_prompt(
                    PromptKind::AutoSaveInterval,
                    "Autosave interval in minutes (0=disable):",
                    &cur,
                    "asave",
                );
            }
            MenuAction::EditTranslations => self.open_edit_translations(),
            MenuAction::LineDelimiterCycle => {
                if let Some(b) = self.vm.buffers.current_mut() {
                    b.line_ending = match b.line_ending {
                        LineEnding::CrLf => LineEnding::Lf,
                        LineEnding::Lf => LineEnding::Cr,
                        _ => LineEnding::CrLf,
                    };
                    let lbl = match b.line_ending {
                        LineEnding::CrLf => "CRLF",
                        LineEnding::Lf => "LF",
                        LineEnding::Cr => "CR",
                        _ => "Custom",
                    };
                    self.set_status(&format!("Line delimiter: {lbl}"));
                }
            }
            MenuAction::ColorPalettePicker => self.open_palette_picker(),
            MenuAction::VideoOptionsInfo => {
                self.set_status(&format!(
                    "Video: {}x{} TrueColor VGA",
                    self.host.screen.width, self.host.screen.height
                ));
            }
            MenuAction::ConfigSetupDialog => self.open_config_hub_popup(),
            MenuAction::SaveConfiguration => {
                let cfg_p = self.start_dir.join("aurora.cfg");
                let prj_p = self.start_dir.join("default.prj");
                let _ = self.config.save_config_file(&cfg_p);
                if self.config.save_history {
                    let _ = save_prompt_history_file(&self.prompt_history, &self.start_dir.join("aurora.hst"));
                }
                if self.config.save_mac {
                    let _ = save_key_macros_file(
                        &self.recorded_macro,
                        &self.key_assigned_macros,
                        &self.start_dir.join("aurora.mac"),
                    );
                }
                match self.save_desktop(&prj_p) {
                    Ok(n) => self.set_status(&format!("Saved aurora.cfg & session ({n} win)")),
                    Err(e) => self.set_status(&format!("Saved aurora.cfg (session error: {e})")),
                }
            }
            MenuAction::RecompileEditor => self.reload_editor_configuration(),
            MenuAction::FmgrOptionsDialog => {
                let f = FormDialog {
                    kind: FormKind::FmgrOptions,
                    title: "File Manager Options".into(),
                    fields: vec![aurora_tui::FormField {
                        label: "Filter:".into(),
                        value: self
                            .host
                            .wm
                            .top_window()
                            .and_then(|id| self.fmgr_windows.get(&id))
                            .and_then(|f| f.filter.clone())
                            .unwrap_or_else(|| "*.*".into()),
                    }],
                    checks: vec![
                        aurora_tui::FormCheck {
                            label: "Confirm Delete".into(),
                            checked: self.config.con_del,
                            hotkey: 'd',
                        },
                        aurora_tui::FormCheck {
                            label: "Confirm Replace".into(),
                            checked: self.config.con_rpl,
                            hotkey: 'r',
                        },
                        aurora_tui::FormCheck {
                            label: "Quit on Open".into(),
                            checked: self.config.fmgr_quit,
                            hotkey: 'q',
                        },
                    ],
                    listbox: None,
                    custom_buttons: Vec::new(),
                    focus: FormFocus::Field(0),
                };
                self.form_dialog = Some(f);
            }

            // --- FMGR Mark / Command / Sort ---
            MenuAction::FmgrMarkToggle => {
                if let Some(top) = self.host.wm.top_window()
                    && let Some(cid) = self.host.wm.get(top).and_then(|w| w.cursor_id)
                {
                    let max_r = self.vm.buffers.current().map(|b| b.line_count()).unwrap_or(1);
                    self.fmgr_toggle_mark_at_cursor(top, cid, max_r);
                }
            }
            MenuAction::FmgrMarkAll => self.handle_fmgr_key("<alt m>", None),
            MenuAction::FmgrUnmarkAll => self.handle_fmgr_key("<alt u>", None),
            MenuAction::FmgrOpenSelected => self.handle_fmgr_key("<enter>", None),
            MenuAction::FmgrOpenBinarySelected => self.handle_fmgr_key("<B>", Some('B')),
            MenuAction::FmgrOpenFileListSelected => {
                if let Some(p) = self.selected_fmgr_file_path() {
                    self.fmgr_open_file_list(&p, false);
                } else {
                    self.open_prompt(PromptKind::FmgrOpenList { replace: false }, "Open File List:", "", "open");
                }
            }
            MenuAction::FmgrOpenKeyMacroSelected => {
                if let Some(p) = self.selected_fmgr_file_path() {
                    self.submit_prompt(PromptState {
                        kind: PromptKind::MacroOpenFile,
                        label: String::new(),
                        input: p.to_string_lossy().to_string(),
                        cursor: 0,
                        insert_mode: true,
                        history_key: String::new(),
                        history_idx: None,
                        origin_pos: None,
                    });
                }
            }
            MenuAction::FmgrMovePrompt => self.handle_fmgr_key("<M>", Some('M')),
            MenuAction::FmgrCopyPrompt => self.handle_fmgr_key("<C>", Some('C')),
            MenuAction::FmgrDeletePrompt => self.handle_fmgr_key("<D>", Some('D')),
            MenuAction::FmgrRenamePrompt => self.handle_fmgr_key("<N>", Some('N')),
            MenuAction::FmgrRunSelected => self.handle_fmgr_key("<R>", Some('R')),
            MenuAction::FmgrPrintSelected => self.handle_fmgr_key("<P>", Some('P')),
            MenuAction::FmgrRemoveLine => self.handle_fmgr_key("<L>", Some('L')),
            MenuAction::FmgrStatistics => self.fmgr_show_statistics(),
            MenuAction::FmgrTouch => self.handle_fmgr_key("<T>", Some('T')),
            MenuAction::FmgrAttributesDialog => self.handle_fmgr_key("<A>", Some('A')),
            MenuAction::FmgrCompareMarked => self.fmgr_compare_marked(),
            MenuAction::FmgrMakeDirPrompt => {
                self.open_prompt(PromptKind::FmgrMakeDir, "New directory name: ", "", "fmgr_mkdir");
            }
            MenuAction::FmgrSortName => self.fmgr_set_sort(FmgrSort::Name),
            MenuAction::FmgrSortExt => self.fmgr_set_sort(FmgrSort::Extension),
            MenuAction::FmgrSortSize => self.fmgr_set_sort(FmgrSort::Size),
            MenuAction::FmgrSortDate => self.fmgr_set_sort(FmgrSort::Date),
            MenuAction::FmgrSortDefault => self.fmgr_set_sort(FmgrSort::DefaultOrder),

            // --- Macro ---
            MenuAction::MacroRecordToggle => self.handle_event(InputEvent::Key {
                aml_name: "<ctrl r>".into(),
                ch: None,
            }),
            MenuAction::MacroPlay => self.handle_event(InputEvent::Key {
                aml_name: "<ctrl e>".into(),
                ch: None,
            }),
            MenuAction::MacroErase => {
                self.recorded_macro.clear();
                self.set_status("Erased current key macro");
            }
            MenuAction::MacroEraseAll => {
                self.recorded_macro.clear();
                self.key_assigned_macros.clear();
                self.set_status("Erased all key macros");
            }
            MenuAction::MacroOpenPrompt => {
                self.open_prompt(PromptKind::MacroOpenFile, "Open key macro file:", "", "open");
            }
            MenuAction::MacroSavePrompt => {
                self.open_prompt(PromptKind::MacroSaveFile, "Save key macro to file:", "macro.key", "save");
            }
            MenuAction::MacroAssignKeyPrompt => {
                self.open_prompt(PromptKind::MacroAssignKey, "Assign current macro to key (e.g. <alt f5>):", "", "key");
            }
            MenuAction::MacroList => self.open_macro_list_popup(),
            MenuAction::MacroKeyAssignments => {
                let mut text = String::from("=== Assigned Key Macros ===\n\n");
                if self.key_assigned_macros.is_empty() {
                    text.push_str("(No custom key macros assigned yet)\n");
                } else {
                    for (k, v) in &self.key_assigned_macros {
                        text.push_str(&format!("  {k:<16} -> {} key(s)\n", v.len()));
                    }
                }
                let _ = self.open_readonly_scratch_window("[Key Assignments]", &text, None);
            }
            MenuAction::MacroAvailableKeys => {
                let txt = "Assignable function/Alt/Ctrl keys:\n  <alt f5>, <alt f10>, <ctrl f1>..<ctrl f10>, <shift f6>..<shift f12>\n";
                let _ = self.open_readonly_scratch_window("[Available Keys]", txt, None);
            }
            MenuAction::MacroExpressionPrompt => {
                self.open_prompt(PromptKind::MacroExpression, "Evaluate AML expression:", "", "expr");
            }
            MenuAction::MacroRunPrompt => {
                self.open_prompt(PromptKind::RunMacroFile, "Run AML macro (name [args]):", "", "macro");
            }
            MenuAction::MacroCompilePrompt => {
                self.open_prompt(PromptKind::CompileMacroFile, "Compile/syntax-check AML file:", "", "open");
            }
            MenuAction::ClearPromptHistory => self.clear_prompt_history(),
            MenuAction::OsCommandPrompt => {
                self.open_prompt(PromptKind::OsCommand, "OS Command:", "", "cmd");
            }
            MenuAction::OsCapturePrompt => {
                self.open_prompt(PromptKind::RunCommand, "OS Capture command:", "", "cmd");
            }
            MenuAction::OsShellPrompt => {
                self.open_prompt(PromptKind::RunCommand, "OS Shell command:", "", "cmd");
            }
            MenuAction::SaveDesktop => {
                let p = self.start_dir.join("default.prj");
                match self.save_desktop(&p) {
                    Ok(n) => self.set_status(&format!("Saved desktop ({n} windows) to {}", p.display())),
                    Err(e) => self.set_status(&format!("Desktop save error: {e}")),
                }
            }
            MenuAction::OpenDesktop => {
                let p = self.start_dir.join("default.prj");
                match self.load_desktop(&p) {
                    Ok(n) => self.set_status(&format!("Restored {n} windows from {}", p.display())),
                    Err(e) => self.set_status(&format!("Desktop load error: {e}")),
                }
            }

            // --- Help ---
            MenuAction::InfoDialog => {
                self.confirm = Some(ConfirmState {
                    action: ConfirmAction::InfoDismiss,
                    title: "Info".into(),
                    message: format!(
                        "Aurora-RS v{} (a64)\nRifacimento in Rust di The Aurora Editor/32 v3.3\nby Matteo Baccan\nhttps://github.com/matteobaccan/Aurora",
                        env!("CARGO_PKG_VERSION")
                    ),
                    buttons: vec!["Ok".into()],
                    selected_btn: 0,
                });
            }
            MenuAction::HelpTopic(topic_id) => {
                let topics = load_help_topics(&self.vm.bootpath);
                if topic_id == "index" {
                    self.open_help_topics_popup();
                } else if let Some(topic) = topics.into_iter().find(|t| t.id == topic_id) {
                    let _ = self.open_readonly_scratch_window(
                        &format!("[Help] {}", topic.title),
                        &topic.body,
                        None,
                    );
                } else {
                    self.open_help_topics_popup();
                }
            }

            // --- Fallback AML ---
            MenuAction::FallbackAml => {
                let _ = self.vm.exec_menu_item(obj, menu_name, item_idx, &mut self.host);
                self.ensure_cursor_visible();
            }
        }
    }

    pub(super) fn handle_prefix_chord(&mut self, prefix: &str, key: &str, ch: Option<char>) {
        let low_ch = ch.map(|c| c.to_ascii_lowercase());
        let aml_obj = if self.active_window_kind() == Some(WindowKind::FileManager) {
            "fmgr"
        } else {
            "edit"
        };
        let prefix_low = prefix.to_ascii_lowercase();
        let mut cands = vec![format!("{prefix_low}{}", key.to_ascii_lowercase())];
        if let Some(c) = low_ch {
            let alt_cand = format!("{prefix_low}<{c}>");
            if !cands.contains(&alt_cand) {
                cands.push(alt_cand);
            }
        }
        for cand in &cands {
            if self.vm.has_runtime_key_override(aml_obj, cand)
                && let Some(res) = self.vm.dispatch_aml_key(aml_obj, cand, &mut self.host)
            {
                if let Err(e) = res {
                    self.set_status(&format!("AML chord error: {e}"));
                }
                self.ensure_cursor_visible();
                return;
            }
        }
        if self.key_style == EditorKeyStyle::WordStar {
            match prefix {
                "<ctrl k>" => {
                    match (key, low_ch) {
                        (_, Some('b')) | (_, Some('k')) => self.handle_edit_key("<alt l>", None),
                        (_, Some('c')) => self.handle_edit_key("<alt c>", None),
                        (_, Some('v')) => self.handle_edit_key("<alt m>", None),
                        (_, Some('y')) => self.handle_edit_key("<alt d>", None),
                        (_, Some('h')) => self.handle_edit_key("<alt u>", None),
                        (_, Some('d')) => self.handle_edit_key("<ctrl x>", None),
                        (_, Some('s')) => self.handle_edit_key("<f3>", None),
                        (_, Some('x')) => self.request_quit(),
                        (_, Some('r')) => self.handle_edit_key("<alt i>", None),
                        (_, Some('w')) => self.open_prompt(PromptKind::SaveBlockAs, "Save marked block to file:", "", "save"),
                        (_, Some('e')) => self.open_prompt(PromptKind::OpenFile, "[file/ibcenz] Open:", "", "open"),
                        (_, Some('q')) => self.request_close_active_window(),
                        _ => {
                            for cand in &cands {
                                if let Some(res) = self.vm.dispatch_aml_key(aml_obj, cand, &mut self.host) {
                                    if let Err(e) = res {
                                        self.set_status(&format!("AML chord error: {e}"));
                                    }
                                    self.ensure_cursor_visible();
                                    return;
                                }
                            }
                            self.set_status(&format!("Unknown WordStar chord <ctrl k>{key}"));
                        }
                    }
                    return;
                }
                "<ctrl q>" => {
                    match (key, low_ch) {
                        (_, Some('f')) => self.open_find_dialog(),
                        (_, Some('a')) => self.open_replace_dialog(),
                        (_, Some('e')) => self.handle_edit_key("<ctrl home>", None),
                        (_, Some('x')) => self.handle_edit_key("<ctrl end>", None),
                        (_, Some('r')) => self.handle_edit_key("<ctrl pgup>", None),
                        (_, Some('c')) => self.handle_edit_key("<ctrl pgdn>", None),
                        (_, Some('s')) => self.handle_edit_key("<home>", None),
                        (_, Some('d')) => self.handle_edit_key("<end>", None),
                        (_, Some('y')) => self.handle_edit_key("<f6>", None),
                        (_, Some('p')) => self.handle_normal_key("<ctrl ->", None),
                        (_, Some('b')) => self.goto_block_boundary(true),
                        (_, Some('k')) => self.goto_block_boundary(false),
                        (_, Some('w')) => self.copy_active_window(),
                        _ => {
                            for cand in &cands {
                                if let Some(res) = self.vm.dispatch_aml_key(aml_obj, cand, &mut self.host) {
                                    if let Err(e) = res {
                                        self.set_status(&format!("AML chord error: {e}"));
                                    }
                                    self.ensure_cursor_visible();
                                    return;
                                }
                            }
                            self.set_status(&format!("Unknown WordStar chord <ctrl q>{key}"));
                        }
                    }
                    return;
                }
                _ => {}
            }
        }
        match prefix {
            "<ctrl k>" => match (key, low_ch) {
                (_, Some('f')) | ("<ctrl f>", _) => {
                    self.open_prompt(PromptKind::BlockFill, "Fill block with string:", "", "fill");
                }
                (_, Some('s')) | ("<ctrl s>", _) => {
                    self.open_prompt(PromptKind::SaveBlockAs, "Save marked block to file:", "", "save");
                }
                (_, Some('o')) | ("<ctrl o>", _) => {
                    let so = self.config.sort_opt.to_ascii_lowercase();
                    self.form_dialog = Some(FormDialog::sort(
                        so.contains('i'),
                        so.contains('d'),
                        so.contains('n'),
                    ));
                }
                (_, Some('l')) | ("<ctrl l>", _) => self.apply_block_case(CaseMode::Lower),
                (_, Some('u')) | ("<ctrl u>", _) => self.apply_block_case(CaseMode::Upper),
                (_, Some('c')) | ("<ctrl c>", _) => self.apply_block_justify(JustifyMode::Center),
                (_, Some('t')) | ("<ctrl t>", _) => self.insert_datetime_stamp(),
                (_, Some('x')) | ("<ctrl x>", _) => self.expand_tabs_in_buffer(),
                (_, Some('q')) | ("<ctrl q>", _) => self.quote_block_or_paragraph(),
                (_, Some('w')) | ("<ctrl w>", _) => self.case_word_at_cursor(),
                (_, Some('r')) | ("<ctrl r>", _) => self.start_repkey_capture(),
                ("<grey+>", _) | ("<ctrl grey+>", _) => self.clip_copy_or_cut(false, false, true),
                ("<grey*>", _) | ("<ctrl grey*>", _) => self.clip_paste(false, true),
                _ => {
                    for cand in &cands {
                        if let Some(res) = self.vm.dispatch_aml_key(aml_obj, cand, &mut self.host) {
                            if let Err(e) = res {
                                self.set_status(&format!("AML chord error: {e}"));
                            }
                            self.ensure_cursor_visible();
                            return;
                        }
                    }
                    self.set_status(&format!("Unknown chord <ctrl k>{key}"));
                }
            },
            "<ctrl o>" => match (key, low_ch) {
                (_, Some('a')) => self.toggle_window_setting('A'),
                (_, Some('b')) => self.toggle_window_setting('B'),
                (_, Some('d')) => self.toggle_window_setting('D'),
                (_, Some('h')) => self.toggle_window_setting('H'),
                (_, Some('l')) => self.toggle_window_setting('L'),
                (_, Some('m')) => self.toggle_window_setting('M'),
                (_, Some('s')) => self.toggle_window_setting('S'),
                (_, Some('t')) => self.toggle_window_setting('T'),
                (_, Some('u')) => self.toggle_window_setting('U'),
                (_, Some('v')) => self.toggle_window_setting('V'),
                (_, Some('w')) if self.key_style == EditorKeyStyle::Brief => self.copy_active_window(),
                (_, Some('w')) => self.toggle_window_setting('W'),
                (_, Some('x')) => self.toggle_window_setting('X'),
                _ => {
                    for cand in &cands {
                        if let Some(res) = self.vm.dispatch_aml_key(aml_obj, cand, &mut self.host) {
                            if let Err(e) = res {
                                self.set_status(&format!("AML chord error: {e}"));
                            }
                            self.ensure_cursor_visible();
                            return;
                        }
                    }
                    self.set_status(&format!("Unknown chord <ctrl o>{key}"));
                }
            },
            "<ctrl q>" => match (key, low_ch) {
                (_, Some('b')) => self.goto_block_boundary(true),
                (_, Some('k')) => self.goto_block_boundary(false),
                (_, Some('r')) => self.handle_edit_key("<ctrl pgup>", None),
                (_, Some('c')) if self.key_style == EditorKeyStyle::MultiEdit => self.copy_active_window(),
                (_, Some('c')) => self.handle_edit_key("<ctrl pgdn>", None),
                (_, Some('s')) => self.handle_edit_key("<home>", None),
                (_, Some('d')) => self.handle_edit_key("<end>", None),
                (_, Some('y')) => self.handle_edit_key("<f6>", None),
                (_, Some('p')) => self.handle_normal_key("<ctrl ->", None),
                (_, Some('q')) | ("<ctrl q>", _) => self.start_repkey_capture(),
                _ => {
                    for cand in &cands {
                        if let Some(res) = self.vm.dispatch_aml_key(aml_obj, cand, &mut self.host) {
                            if let Err(e) = res {
                                self.set_status(&format!("AML chord error: {e}"));
                            }
                            self.ensure_cursor_visible();
                            return;
                        }
                    }
                    self.set_status(&format!("Unknown chord <ctrl q>{key}"));
                }
            },
            _ => {
                for cand in &cands {
                    if let Some(res) = self.vm.dispatch_aml_key(aml_obj, cand, &mut self.host) {
                        if let Err(e) = res {
                            self.set_status(&format!("AML chord error: {e}"));
                        }
                        self.ensure_cursor_visible();
                        return;
                    }
                }
                self.set_status(&format!("Unknown chord {prefix}{key}"));
            }
        }
    }

    pub(super) fn enter_kbd_move_size_mode(&mut self) {
        if let Some(top) = self.host.wm.top_window() {
            let desk = self.desktop_rect();
            if self.host.wm.get(top).is_some_and(|w| w.maximized) {
                self.host.wm.toggle_maximize(top, desk);
            }
            self.kbd_move_size_mode = true;
            self.set_status("Move/Size: Arrows=Move  Shift+Arrows=Resize  Enter/Esc=Done");
        }
    }

    pub(super) fn handle_kbd_move_size_key(&mut self, key: &str) {
        let Some(top) = self.host.wm.top_window() else {
            self.kbd_move_size_mode = false;
            return;
        };
        let desk = self.desktop_rect();
        match key {
            "<enter>" | "<esc>" => {
                self.kbd_move_size_mode = false;
                self.set_status("Move/Size finished");
            }
            "<left>" => {
                if let Some(w) = self.host.wm.get_mut(top)
                    && w.rect.x1 > desk.x1
                {
                    w.rect.x1 -= 1;
                    w.rect.x2 -= 1;
                }
            }
            "<right>" => {
                if let Some(w) = self.host.wm.get_mut(top)
                    && w.rect.x2 < desk.x2
                {
                    w.rect.x1 += 1;
                    w.rect.x2 += 1;
                }
            }
            "<up>" => {
                if let Some(w) = self.host.wm.get_mut(top)
                    && w.rect.y1 > desk.y1
                {
                    w.rect.y1 -= 1;
                    w.rect.y2 -= 1;
                }
            }
            "<down>" => {
                if let Some(w) = self.host.wm.get_mut(top)
                    && w.rect.y2 < desk.y2
                {
                    w.rect.y1 += 1;
                    w.rect.y2 += 1;
                }
            }
            "<shift right>" => {
                if let Some(w) = self.host.wm.get_mut(top) {
                    w.rect.x2 = (w.rect.x2 + 1).min(desk.x2);
                    w.resize_video_surface();
                }
            }
            "<shift left>" => {
                if let Some(w) = self.host.wm.get_mut(top) {
                    w.rect.x2 = (w.rect.x2 - 1).max(w.rect.x1 + 18);
                    w.resize_video_surface();
                }
            }
            "<shift down>" => {
                if let Some(w) = self.host.wm.get_mut(top) {
                    w.rect.y2 = (w.rect.y2 + 1).min(desk.y2);
                    w.resize_video_surface();
                }
            }
            "<shift up>" => {
                if let Some(w) = self.host.wm.get_mut(top) {
                    w.rect.y2 = (w.rect.y2 - 1).max(w.rect.y1 + 6);
                    w.resize_video_surface();
                }
            }
            _ => {}
        }
    }

    pub(super) fn handle_pan_key(&mut self, key: &str) {
        match key {
            "<enter>" | "<esc>" | "<ctrl f6>" => {
                self.pan_mode = false;
                self.set_status("Pan mode OFF");
            }
            "<left>" => self.host.pan_x = self.host.pan_x.saturating_sub(2),
            "<right>" => self.host.pan_x += 2,
            "<up>" => self.host.pan_y = self.host.pan_y.saturating_sub(1),
            "<down>" => self.host.pan_y += 1,
            "<home>" => {
                self.host.pan_x = 0;
                self.host.pan_y = 0;
            }
            _ => {}
        }
    }

    pub(super) fn open_menubar(&mut self, bar_index: usize) {
        let bar = if self.active_window_kind() == Some(WindowKind::FileManager) {
            self.host.wm.fmgr_menubar.as_ref()
        } else {
            self.host.wm.edit_menubar.as_ref()
        };
        let clamped = bar
            .map(|b| bar_index.min(b.items.len().saturating_sub(1)))
            .unwrap_or(0);
        self.last_menu_bar_index = clamped;
        let sub = bar.and_then(|b| b.items.get(clamped)).and_then(|i| i.submenu.clone());
        self.host.wm.active_menu = Some(ActiveMenuState {
            bar_index: clamped,
            pulldown_open: true,
            item_index: 0,
            active_menu_name: sub,
        });
    }

}
