// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Applicazione interattiva completa di Aurora-RS:
//! - Avvia `MAIN.AML` (caricando `COLOR.AML` 74 slot, `MENU.AML` 23 menu, `KBD.AML`, `SYNTAX.AML`, `TRAN.AML`)
//! - Se lanciato senza file, apre subito il **File Manager** (`WindowKind::FileManager`, verde `FMGR_*`)
//!   con navigazione, ordinamento, filtro, marcatura e operazioni batch (copia/rinomina/elimina/mkdir)
//! - Apre finestre **Edit** (`WindowKind::Edit`, blu `EDIT_*`) con syntax highlighting, ricerca/sostituzione
//!   Aurora RegExp, ricerca incrementale, `findo`, `SCAN` multi-file, `gotomatch`, `gotoerror`,
//!   clipboard di sistema + multi-clipboard, key macro recorder, desktop/project persistence e shell `runcap`
//! - Menu bar e menu a tendina reali da `MENU.AML` (`F10`, `Alt+<lettera>`, click mouse) e Popup modal (`PopupList`).

use crate::config_hub::{
    CFG_SEC_DEFAULTS, CFG_SEC_DELIM, CFG_SEC_EDITING, CFG_SEC_EDITING2, CFG_SEC_FMGR,
    CFG_SEC_INTNL, CFG_SEC_MOUSE_PROMPT, CFG_SEC_SAVING, CFG_SEC_SEARCH_STYLE,
    apply_config_section_dialog, build_config_section_dialog, config_hub_entries,
    lookup_aml_word_help,
};
use crate::extras::{
    FileStamp, SessionState, SessionWindow, TranslationTable, complete_path,
    extract_error_location, file_stamp, format_datetime_stamp, is_clipboard_path,
    is_clipboard_spec, load_key_macros_file,
    load_macro_catalog, load_prompt_history_file, load_session_file, load_translation_table,
    parse_open_spec_full, save_key_macros_file, save_macro_catalog, save_prompt_history_file,
    save_session_file, scan_directory,
};
use crate::fmgr::{
    FileManagerState, FmgrEntry, FmgrFormatOptions, FmgrSort, build_directory_tree, detect_drives,
    write_os_attrs,
};
use crate::help::load_help_topics;
use crate::linedraw::{DrawDir, LineDrawStyle, merge_with_neighbors, opposite};
use crate::macros::{
    CalcPadState, CalendarState, ClipViewState, ColorChartState, EditorKeyStyle, InteractiveTool,
    KeyCodesState, StopwatchState, ToolOutcome, ZapEmState, beauty_code_clipper, capital_buffer,
    collect_word_completions, compress_buffer, count_chars, count_lines_recursive, count_words,
    current_hhmm, cycle_word_case, delete_blank_lines, delete_duplicate_lines,
    draw_box_around_mark, expand_code_template, extract_word_path_at_cursor, fill_numbers,
    find_longest_line, find_next_paragraph, find_prev_paragraph, format_long_date_i18n,
    global_replace_directory, insert_ruler_line, join_line_fixed, load_bookmarks_file,
    quote_lines_or_paragraph, run_sieve_benchmark, save_bookmarks_file, slang_transform,
    sort_string_text, sum_block_numbers, sweep_subdirs, tabs_transform, trim_trailing_lines,
    where_is_files,
};
use crate::menu_router::{MenuAction, resolve_menu_action};
use aurora_aml::{AmlValue, AmlVm, HostUi, RuntimeMenuItem};
use aurora_buffer::{
    CaseMode, JustifyMode, MarkType, PrintConfig, SortOptions, diff_lines, format_print_pages,
};
use aurora_core::{
    AuroraPalette, BufId, EditorConfig, LineEnding, Position, Result, TextEncoding, WinId,
    WindowSettings,
};
use aurora_lib::EMBEDDED_LIB_AML;
use aurora_regex::SearchOptions;
use aurora_syntax::SyntaxDef;
use aurora_tui::{
    ActiveMenuState, AnsiTerminalBackend, AsciiChartDialog, DiffViewState, FormDialog, FormFocus,
    FormKind, FormListbox, HeadlessBackend, InputEvent, PopupEntry, PopupList, PromptHit,
    RawTerminal, Rect,
    TerminalBackend, UiMenu, UiMenuItem, VirtualScreen, WindowKind, WindowManager, WindowRegion,
    default_menus, get_system_clipboard, hit_test_confirm_dialog, hit_test_form_dialog,
    hit_test_popup_list, hit_test_prompt_dialog, is_on_form_titlebar, is_on_popup_titlebar,
    is_on_prompt_titlebar, render_ascii_chart, render_confirm_dialog_buttons, render_diff_view,
    render_form_dialog, render_form_dialog_at, render_popup_list, render_popup_list_at,
    render_prompt_dialog_styled, render_prompt_dialog_styled_at, set_system_clipboard,
};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

mod dialogs;
mod edit;
mod fmgr_ui;
mod host;
mod menus;
mod mouse;
mod prompts;

pub use host::TuiHost;


#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PromptKind {
    OpenFile,
    OpenAndInsert,
    SaveAs,
    RenameBuffer,
    SaveBlockAs,
    ExportNoFolds { block_only: bool },
    CompareWith,
    Search,
    IncrementalSearch,
    CountOccurrences,
    GotoLine,
    ScanFiles,
    RunCommand,
    OsCommand,
    BlockFill,
    PlaceBookmark,
    SelectClipboard,
    PrintHeaderFooter,
    EnterLiteral,
    MacroExpression,
    RunMacroFile,
    CompileMacroFile,
    MacroAddEntry,
    MacroEditEntry { index: usize },
    MacroAssignKey,
    MacroOpenFile,
    MacroSaveFile,
    FmgrCopyTo { targets: Vec<PathBuf> },
    FmgrMoveTo { targets: Vec<PathBuf> },
    FmgrRenameTo { source: PathBuf },
    FmgrMakeDir,
    FmgrFilter,
    FmgrOpenList { replace: bool },
    FmgrSaveList,
    MacroCompress,
    MacroFillNum,
    MacroSortStr,
    MacroGlobRepl,
    MacroWhereIs,
    MacroSweep,
    MacroAlarm,
    RepeatCount,
    AutoSaveInterval,
}

#[derive(Debug, Clone)]
pub struct PromptState {
    pub kind: PromptKind,
    pub label: String,
    pub input: String,
    pub cursor: usize,
    pub insert_mode: bool,
    pub history_key: String,
    pub history_idx: Option<usize>,
    pub origin_pos: Option<Position>,
}

impl PromptState {
    pub fn set_input_end(&mut self, s: String) {
        self.cursor = s.chars().count();
        self.input = s;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PopupAction {
    WindowList,
    FileList,
    FindOccurrences,
    ScanResults,
    MacroList,
    BookmarkList,
    ClipboardViewer,
    DirectoryTree,
    PromptHistory { history_key: String },
    PalettePicker { original: AuroraPalette },
    StylePicker,
    ConfigHub,
    SyntaxPicker,
    WhereResults,
    HelpTopics,
}

#[derive(Debug, Clone)]
pub struct ActivePopup {
    pub action: PopupAction,
    pub list: PopupList,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfirmAction {
    CloseActiveWindow,
    QuitAll,
    ReloadBuffer { buf_id: BufId, path: PathBuf },
    FmgrDelete { targets: Vec<PathBuf> },
    FmgrTouch { win_id: WinId, targets: Vec<FmgrEntry> },
    FmgrConflict {
        is_move: bool,
        remaining: Vec<(PathBuf, PathBuf)>,
    },
    SaveFileConflict {
        path: PathBuf,
        block_only: bool,
    },
    InfoDismiss,
    ReplaceConfirm {
        pattern: String,
        replacement: String,
        row: usize,
        col: usize,
        match_len: usize,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizeEdge {
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MouseDrag {
    Move { win_id: WinId, grab_dx: i32, grab_dy: i32 },
    Resize { win_id: WinId, edge: ResizeEdge },
    Mark {
        win_id: WinId,
        bid: BufId,
        anchor: Position,
        started: bool,
        before_mark: Option<aurora_buffer::Mark>,
    },
}

#[derive(Debug, Clone)]
pub struct ConfirmState {
    pub action: ConfirmAction,
    pub title: String,
    pub message: String,
    pub buttons: Vec<String>,
    pub selected_btn: usize,
}

impl ConfirmState {
    pub fn ync(action: ConfirmAction, title: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            action,
            title: title.into(),
            message: message.into(),
            buttons: vec!["Yes".into(), "No".into(), "Cancel".into()],
            selected_btn: 0,
        }
    }
}

/// Applicazione completa Aurora-RS (utilizzabile sia in raw-mode terminale che in test headless!).
pub struct AuroraApp {
    pub vm: AmlVm,
    pub host: TuiHost,
    pub config: EditorConfig,
    pub fmgr_windows: HashMap<WinId, FileManagerState>,
    pub prompt: Option<PromptState>,
    pub popup: Option<ActivePopup>,
    pub confirm: Option<ConfirmState>,
    pub form_dialog: Option<FormDialog>,
    pub ascii_chart: Option<AsciiChartDialog>,
    pub diff_view: Option<DiffViewState>,
    pub prompt_history: HashMap<String, Vec<String>>,
    pub builtin_syntaxes: HashMap<String, SyntaxDef>,
    pub file_stamps: HashMap<BufId, FileStamp>,
    pub last_watch_check: Instant,
    pub last_autosave: Instant,
    pub line_draw: LineDrawStyle,
    pub search_opts: SearchOptions,
    pub search_block_only: bool,
    pub search_skip_folds: bool,
    pub drag_state: Option<MouseDrag>,
    pub status_hint: String,
    pub should_quit: bool,
    pub start_dir: PathBuf,
    pub last_search: String,
    pub last_replace: String,
    /// Pending two-key prefix chord (`"<ctrl k>"`, `"<ctrl o>"`, `"<ctrl q>"`).
    pub pending_prefix: Option<String>,
    /// Next key inserts literal character (`<ctrl [>`).
    pub pending_literal: bool,
    /// Named multi-clipboards preserving `MarkType` (`ClipName` + `Current Clipboard..`).
    pub named_clipboards: HashMap<String, (MarkType, Vec<String>)>,
    pub active_clip_name: String,
    /// Named clipboards explicitly cleared by the user (prevents leaking OS clipboard on paste).
    pub cleared_clipboards: HashSet<String>,
    /// Stack of recently closed files for `<alt z>` Open Last.
    pub closed_files_stack: Vec<PathBuf>,
    /// Per-file last cursor positions (`SavePosition`).
    pub saved_positions: HashMap<PathBuf, Position>,
    /// Keyboard Move/Size mode (`<ctrl f5>`).
    pub kbd_move_size_mode: bool,
    /// Virtual desktop Pan mode (`<ctrl f6>`).
    pub pan_mode: bool,
    /// Multi-character incremental FMGR hotkey prefix & timestamp.
    pub fmgr_hotkey_prefix: String,
    pub fmgr_hotkey_time: Instant,
    /// Drive-bar keyboard focus in FMGR (`<tab>`).
    pub fmgr_drive_focus: Option<usize>,
    /// Last clicked row in FMGR for `Shift+Click` range marking.
    pub last_fmgr_click_row: Option<usize>,
    /// Editable Macro List catalog (`MACLIST.DAT` CRUD).
    pub macro_catalog: Vec<(String, String)>,
    /// Key-assigned macros (`Macro -> Assign to Key..`).
    pub key_assigned_macros: HashMap<String, Vec<InputEvent>>,
    /// Bookmark cycle counter for `<ctrl 6>`.
    pub bookmark_cycle_idx: usize,
    /// Key Macro recorder (`<ctrl r>` record/stop, `<ctrl e>` play).
    pub recording_macro: bool,
    pub recorded_macro: Vec<InputEvent>,
    /// As-you-type translations loaded from `TRAN.AML` (`Alt+F4` toggle).
    pub translations: TranslationTable,
    pub translations_enabled: bool,
    /// Active interactive VGA macro widget (`Calcpad`, `Calendar`, `Clock`, `Clrchart`, `Stopwtch`, `Keycodes`, `Scrsaver`, `ZapEm`).
    pub active_tool: Option<InteractiveTool>,
    /// Active keyboard emulation style (`STYLE/*.AML`: Aurora, CUA, Brief, WordStar, QEdit).
    pub key_style: EditorKeyStyle,
    /// User alarms (`MACRO/ALARM.AML`, up to 4: `(HH:MM, message)`).
    pub alarms: Vec<(String, String)>,
    /// Live event log (`MACRO/LOGEVENT.AML`).
    pub logging_events: bool,
    pub event_log: Vec<String>,
    /// Persistent bookmark auto-save/load (`MACRO/BOOKAUTO.AML`).
    pub bookauto_enabled: bool,
    /// Auto-detab on file open (`MACRO/TABAUTO.AML`).
    pub tabauto_enabled: bool,
    /// Code template expansion (`MACRO/TEMPLATE.AML`).
    pub template_enabled: bool,
    /// Edit titlebar live clock (`MACRO/WINCLOCK.AML`).
    pub win_clock_enabled: bool,
    /// Custom extended status line (`MACRO/STATUS.AML`).
    pub custom_status_enabled: bool,
    /// `askrepkey` (`<alt f5>`) key sequence capture mode & captured key list (M16).
    pub repkey_recording: bool,
    pub repkey_sequence: Vec<(String, Option<char>)>,
    /// Active `<ctrl space>` buffer word completion cycle state: `(buf_id, start_pos, cur_inserted_len, candidates, idx)`.
    pub word_complete_state: Option<(BufId, Position, usize, Vec<String>, usize)>,
    /// Last menubar column index reopened by `<alt f10>` (`KBD.AML` L25 `gotomenu`).
    pub last_menu_bar_index: usize,
    /// Active drag offset `(dx, dy)` for mouse-draggable modal dialogs (`Prompt`, `PopupList`, `FormDialog`).
    pub modal_offset: (i32, i32),
    /// Titlebar grab anchor `(x - dx, y - dy)` while dragging a modal dialog.
    pub modal_drag_grab: Option<(i32, i32)>,
    /// Recursion guard while replaying an AML `playkey` macro sequence.
    pub in_aml_key_replay: bool,
}

impl AuroraApp {
    pub fn boot(
        bootpath: &Path,
        start_dir: &Path,
        initial_files: &[PathBuf],
        cols: u16,
        rows: u16,
    ) -> Result<Self> {
        let mut vm = AmlVm::new(bootpath);
        vm.embedded_lib_aml = Some(EMBEDDED_LIB_AML.to_string());
        let mut host = TuiHost::new(cols, rows);

        // 1. Carica la libreria open-source `lib.aml`
        vm.eval_source("lib.aml", EMBEDDED_LIB_AML, &mut host)?;

        // 2. Se esiste `MAIN.AML` nel bootpath, avvialo completamente (COLOR, MENU, KBD, EXT, SYNTAX)!
        let main_aml = bootpath.join("MAIN.AML");
        if main_aml.exists() {
            let _ = vm.eval_file(&main_aml, &mut host);
            let _ = vm.invoke_on_object("edit", "EditMen", vec![], &mut host);
            let _ = vm.invoke_on_object("fmgr", "FmgrMen", vec![], &mut host);
        }
        // Enable tracking of dynamic `key <...>` overrides registered after boot!
        vm.track_runtime_key_overrides = true;
        sync_vm_to_tui(&vm, &mut host.wm);

        let mut config = load_editor_config_from_vm(&vm);
        // Auto-load persisted `aurora.cfg` from bootpath / start_dir (M15)
        config.apply_config_file(&bootpath.join("aurora.cfg"));
        config.apply_config_file(&start_dir.join("aurora.cfg"));
        let init_search_opts = if config.search_opt.is_empty() {
            SearchOptions::from_aml_flags("ix")
        } else {
            SearchOptions::from_aml_flags(&config.search_opt)
        };
        let init_line_draw = match config.line_style {
            1 => LineDrawStyle::Single,
            2 => LineDrawStyle::Double,
            3 => LineDrawStyle::DoubleHorz,
            4 => LineDrawStyle::DoubleVert,
            _ => LineDrawStyle::Off,
        };
        // Hydrate printer defaults (`CONFIG.AML` `Prt*`) onto `host.print_cfg`
        host.print_cfg.device = config.prt_dev.clone();
        if config.prt_pag > 0 {
            host.print_cfg.page_lines = config.prt_pag;
        }
        host.print_cfg.line_spacing = config.prt_space.max(1);
        host.print_cfg.copies = config.prt_cop.max(1);
        host.print_cfg.init_seq = config.prt_ini.clone();
        host.print_cfg.top_margin = config.prt_top;
        host.print_cfg.bottom_margin = config.prt_bot;
        host.print_cfg.left_margin = config.prt_left;
        host.print_cfg.right_margin = config.prt_right;
        if !config.prt_opt.is_empty() {
            host.print_cfg.options = config.prt_opt.clone();
        }
        if let Some(bg) = config.vid_str.chars().next() {
            host.wm.bg_char = bg;
        }
        let translations = load_translation_table(bootpath, start_dir);
        let translations_enabled = config.default_set.to_ascii_lowercase().contains('t');
        let active_clip_name = config.clip_name.clone();
        let macro_catalog = load_macro_catalog(bootpath);
        let (recorded_macro, key_assigned_macros) = if config.save_mac {
            let mac_start = start_dir.join("aurora.mac");
            if mac_start.is_file() {
                load_key_macros_file(&mac_start)
            } else {
                load_key_macros_file(&bootpath.join("aurora.mac"))
            }
        } else {
            (Vec::new(), HashMap::new())
        };
        let prompt_history = if config.save_history {
            let hst_start = start_dir.join("aurora.hst");
            if hst_start.is_file() {
                load_prompt_history_file(&hst_start, config.hist_size)
            } else {
                load_prompt_history_file(&bootpath.join("aurora.hst"), config.hist_size)
            }
        } else {
            HashMap::new()
        };

        let init_search_block_only = config.search_opt.to_ascii_lowercase().contains('b');
        let init_search_skip_folds = config.search_opt.to_ascii_lowercase().contains('f');
        let mut app = Self {
            vm,
            host,
            config,
            fmgr_windows: HashMap::new(),
            prompt: None,
            popup: None,
            confirm: None,
            form_dialog: None,
            ascii_chart: None,
            diff_view: None,
            prompt_history,
            builtin_syntaxes: HashMap::new(),
            file_stamps: HashMap::new(),
            last_watch_check: Instant::now(),
            last_autosave: Instant::now(),
            line_draw: init_line_draw,
            search_opts: init_search_opts,
            search_block_only: init_search_block_only,
            search_skip_folds: init_search_skip_folds,
            drag_state: None,
            status_hint: String::new(),
            should_quit: false,
            start_dir: start_dir.to_path_buf(),
            last_search: String::new(),
            last_replace: String::new(),
            pending_prefix: None,
            pending_literal: false,
            named_clipboards: HashMap::new(),
            active_clip_name,
            cleared_clipboards: HashSet::new(),
            closed_files_stack: Vec::new(),
            saved_positions: HashMap::new(),
            kbd_move_size_mode: false,
            pan_mode: false,
            fmgr_hotkey_prefix: String::new(),
            fmgr_hotkey_time: Instant::now(),
            fmgr_drive_focus: None,
            last_fmgr_click_row: None,
            macro_catalog,
            key_assigned_macros,
            bookmark_cycle_idx: 0,
            recording_macro: false,
            recorded_macro,
            translations,
            translations_enabled,
            active_tool: None,
            key_style: EditorKeyStyle::Aurora,
            alarms: Vec::new(),
            logging_events: false,
            event_log: Vec::new(),
            bookauto_enabled: false,
            tabauto_enabled: false,
            template_enabled: false,
            win_clock_enabled: false,
            custom_status_enabled: false,
            repkey_recording: false,
            repkey_sequence: Vec::new(),
            word_complete_state: None,
            last_menu_bar_index: 0,
            modal_offset: (0, 0),
            modal_drag_grab: None,
            in_aml_key_replay: false,
        };

        // 3. Comportamento classico Aurora (`CONFIG.AML` `BootOpt`: f=fmgr, n=new, d=desk, o=open, t=tree)!
        if initial_files.is_empty() {
            match app.config.boot_opt {
                'n' => {
                    app.open_new_edit()?;
                }
                'd' => {
                    let prj = start_dir.join("default.prj");
                    if !prj.is_file() || app.load_desktop(&prj).unwrap_or(0) == 0 {
                        app.open_file_manager(start_dir)?;
                    }
                }
                'o' => {
                    app.open_file_manager(start_dir)?;
                    app.open_prompt(PromptKind::OpenFile, "[file/ibcenz] Open:", "", "open");
                }
                't' => {
                    app.open_file_manager(start_dir)?;
                    app.open_directory_tree_popup();
                }
                _ => {
                    app.open_file_manager(start_dir)?;
                }
            }
        } else {
            for f in initial_files {
                let raw = f.to_string_lossy();
                let spec = parse_open_spec_full(&raw, app.config.binary_length);
                let raw_spec = spec.path.to_string_lossy().to_string();
                if spec.project_file && spec.path.is_file() {
                    let _ = app.load_desktop(&spec.path);
                } else if !spec.force_edit
                    && !is_clipboard_path(&spec.path)
                    && (raw_spec.contains('*') || raw_spec.contains('?'))
                {
                    let p = if spec.path.is_absolute() {
                        spec.path.clone()
                    } else {
                        start_dir.join(&spec.path)
                    };
                    let dir = p
                        .parent()
                        .filter(|d| !d.as_os_str().is_empty())
                        .unwrap_or(start_dir)
                        .to_path_buf();
                    let pat = p
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| "*.*".into());
                    app.open_file_manager(&dir)?;
                    if pat != "*" && pat != "*.*" {
                        app.fmgr_apply_filter(Some(pat));
                    }
                } else if spec.path.is_dir() && !spec.force_edit {
                    app.open_file_manager(&spec.path)?;
                } else {
                    let wid = app.open_edit_file_with_full_options(
                        &spec.path,
                        spec.binary_len,
                        spec.force_new,
                        spec.reload,
                    )?;
                    if spec.hex_view
                        && let Some(w) = app.host.wm.get_mut(wid)
                    {
                        w.settings.hex_view = true;
                    }
                    if spec.view_only
                        && let Some(bid) = app.host.wm.get(wid).and_then(|w| w.buf_id)
                        && let Some(b) = app.vm.buffers.get_mut(bid)
                    {
                        b.readonly = true;
                    }
                    if let Some(lnum) = spec.line {
                        app.goto_line_in_window(wid, lnum);
                    }
                }
            }
        }

        // Fire M13 `onentry` lifecycle hook
        app.fire_event_hook("onentry", vec![]);

        Ok(app)
    }

    pub(super) fn fire_event_hook(&mut self, event: &str, args: Vec<AmlValue>) {
        let obj = self.vm.event_obj.clone();
        let _ = self.vm.invoke_on_object(&obj, event, args, &mut self.host);
    }

    /// Area desktop full-screen (exact match with Aurora/32 maximized screenshots: Row 0 is Title+Status Bar!).
    pub(super) fn desktop_rect(&self) -> Rect {
        Rect {
            x1: 0,
            y1: 0,
            x2: (self.host.screen.width as i32 - 1).max(10),
            y2: (self.host.screen.height as i32 - 1).max(5),
        }
    }

    pub fn open_file_manager(&mut self, dir: &Path) -> Result<WinId> {
        let default_sort = match self.config.fmgr_sort {
            'e' => FmgrSort::Extension,
            's' => FmgrSort::Size,
            'd' => FmgrSort::Date,
            'o' => FmgrSort::DefaultOrder,
            _ => FmgrSort::Name,
        };
        let fmgr = FileManagerState::load_with_opts(
            dir,
            default_sort,
            FmgrFormatOptions::from_config(&self.config),
        )?;
        let bid = self.vm.buffers.create_buf(fmgr.dir.to_string_lossy().to_string());
        if let Some(buf) = self.vm.buffers.get_mut(bid) {
            fmgr.populate_buffer(buf);
        }
        let cid = self.vm.buffers.create_cursor(bid)?;
        self.vm.buffers.set_current_cursor(cid);

        let wid = self
            .host
            .wm
            .create_window_of_kind(self.desktop_rect(), WindowKind::FileManager);
        let has_bar = self.host.wm.fmgr_menubar.is_some();
        let drives = detect_drives();
        let fmgr_title = fmgr.display_title();
        let status_right = fmgr.status_right();
        if let Some(win) = self.host.wm.get_mut(wid) {
            win.maximized = true;
            win.title = fmgr_title;
            win.apply_style_flags(&self.config.fmgr_style, has_bar);
            win.has_shadow = false;
            win.fmgr_drives = drives;
            win.fmgr_status_right = status_right;
            win.eot_string = String::new();
            win.buf_id = Some(bid);
            win.cursor_id = Some(cid);
            win.view_top = 1;
            win.view_left = 1;
        }
        let fmgr_mask = format!("{}\\*.*", fmgr.dir.display());
        self.fmgr_windows.insert(wid, fmgr);
        self.vm.event_obj = "fmgr".into();
        self.push_prompt_history("open", &fmgr_mask);
        self.status_hint = "Enter:Open BkSp:Up Space:Mark C:Copy M:Move N:Ren D:Del K:Mkdir F10:Menu Alt+X:Exit".into();
        self.fire_event_hook("onopen", vec![AmlValue::Str(dir.to_string_lossy().to_string())]);
        Ok(wid)
    }

    pub fn open_edit_file(&mut self, path: &Path) -> Result<WinId> {
        self.open_edit_file_with_options(path, None)
    }

    pub fn open_edit_file_with_options(&mut self, path: &Path, binary_len: Option<usize>) -> Result<WinId> {
        self.open_edit_file_with_full_options(path, binary_len, false, false)
    }

    pub fn open_edit_file_with_full_options(
        &mut self,
        path: &Path,
        binary_len: Option<usize>,
        force_new: bool,
        reload: bool,
    ) -> Result<WinId> {
        // Aurora/32 virtual OS clipboard device (`^:` or `^:c`)
        if is_clipboard_path(path) {
            let name = path.to_string_lossy().to_string();
            let existing = self.host.wm.z_order_ids().iter().copied().find_map(|wid| {
                let w = self.host.wm.get(wid)?;
                if w.kind != WindowKind::Edit {
                    return None;
                }
                let bid = w.buf_id?;
                if self.vm.buffers.get(bid)?.name == name {
                    Some((wid, bid))
                } else {
                    None
                }
            });
            if let Some((wid, bid)) = existing {
                if reload && !force_new {
                    let clip_text = self.host.get_system_clipboard().unwrap_or_default();
                    if let Some(b) = self.vm.buffers.get_mut(bid) {
                        b.reload_from_bytes(clip_text.as_bytes(), TextEncoding::Utf8);
                    }
                    self.bring_window_to_front_with_focus(wid);
                    self.set_status(&format!("Reloaded OS clipboard ({name})"));
                    return Ok(wid);
                }
                if !force_new && !self.config.mult_copy {
                    let is_changed = self.vm.buffers.get(bid).is_some_and(|b| b.changed);
                    if !is_changed {
                        let clip_text = self.host.get_system_clipboard().unwrap_or_default();
                        if let Some(b) = self.vm.buffers.get_mut(bid) {
                            b.reload_from_bytes(clip_text.as_bytes(), TextEncoding::Utf8);
                        }
                    }
                    self.bring_window_to_front_with_focus(wid);
                    self.set_status(&format!("Switched to OS clipboard ({name})"));
                    return Ok(wid);
                }
            }
            let clip_text = self.host.get_system_clipboard().unwrap_or_default();
            let bid = if let Some(blen) = binary_len
                && clip_text.is_empty()
            {
                self.vm.buffers.create_binary_buf(name.clone(), blen)
            } else {
                self.vm.buffers.load_bytes(
                    name.clone(),
                    clip_text.as_bytes(),
                    binary_len,
                    TextEncoding::Utf8,
                )
            };
            let cid = self.vm.buffers.create_cursor(bid)?;
            self.vm.buffers.set_current_cursor(cid);
            let win_settings = WindowSettings::from_default_set(&self.config.default_set);
            if let Some(b) = self.vm.buffers.get_mut(bid) {
                b.tab_width = self.config.tab_width.max(1);
                b.undo.set_size(if win_settings.undo_enabled {
                    self.config.undo_size.max(16)
                } else {
                    0
                });
            }
            if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                c.insert_mode = win_settings.insert_mode;
            }
            let has_edit_bar = self.host.wm.edit_menubar.is_some();
            let wid = self
                .host
                .wm
                .create_window_of_kind(self.desktop_rect(), WindowKind::Edit);
            if let Some(win) = self.host.wm.get_mut(wid) {
                win.maximized = true;
                win.has_border = self.config.win_border != 'n';
                win.border = if self.config.win_border == '2' {
                    aurora_tui::BorderStyle::DOUBLE
                } else {
                    aurora_tui::BorderStyle::SINGLE
                };
                win.title = name.clone();
                win.has_shadow = false;
                win.highlight_modified = self.config.mod_line_high;
                win.highlight_cursor_line = self.config.cur_high;
                win.show_tab_glyph = self.config.tab_opt.to_ascii_lowercase().contains('a');
                win.eot_string = if self.config.eot_line.is_empty() {
                    String::from("------ End of Text ------")
                } else {
                    self.config.eot_line.clone()
                };
                win.settings = win_settings;
                win.apply_style_flags(&self.config.edit_style, has_edit_bar);
                win.mode_flags = win.settings.format_mode_flags("");
                win.buf_id = Some(bid);
                win.cursor_id = Some(cid);
                win.syntax_obj = None;
                win.view_top = 1;
                win.view_left = 1;
            }
            self.vm.event_obj = "edit".into();
            self.push_prompt_history("open", &name);
            self.set_status(&format!("Opened OS clipboard ({name}) — F3 saves back to clipboard"));
            self.ensure_cursor_visible();
            self.fire_event_hook("onopen", vec![AmlValue::Str(name)]);
            return Ok(wid);
        }

        // Classic `CONFIG.AML` `DefExt` probing for extensionless filenames
        let resolved_owned = self.config.resolve_with_def_ext(path);
        let path = resolved_owned.as_path();

        // `/r` Reload flag: reload existing open window in place if present
        if reload && !force_new && path.is_file() {
            let canon = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
            let existing = self.host.wm.z_order_ids().iter().copied().find_map(|wid| {
                let w = self.host.wm.get(wid)?;
                if w.kind != WindowKind::Edit {
                    return None;
                }
                let bid = w.buf_id?;
                let bp = PathBuf::from(&self.vm.buffers.get(bid)?.name);
                if std::fs::canonicalize(&bp).unwrap_or(bp) == canon {
                    Some((wid, bid))
                } else {
                    None
                }
            });
            if let Some((wid, bid)) = existing {
                if let Some(b) = self.vm.buffers.get_mut(bid) {
                    b.reload_from_disk(path, TextEncoding::Cp437)?;
                }
                if let Some(st) = file_stamp(path) {
                    self.file_stamps.insert(bid, st);
                }
                self.bring_window_to_front_with_focus(wid);
                self.set_status(&format!("Reloaded {}", path.display()));
                return Ok(wid);
            }
        }

        // Classic `CONFIG.AML` `MultCopy`: when false, focus existing open window for same file!
        if !force_new && !self.config.mult_copy && path.is_file() {
            let canon = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
            let existing = self.host.wm.z_order_ids().iter().copied().find(|&wid| {
                self.host
                    .wm
                    .get(wid)
                    .filter(|w| w.kind == WindowKind::Edit)
                    .and_then(|w| w.buf_id)
                    .and_then(|bid| self.vm.buffers.get(bid))
                    .map(|b| {
                        let bp = PathBuf::from(&b.name);
                        std::fs::canonicalize(&bp).unwrap_or(bp) == canon
                    })
                    .unwrap_or(false)
            });
            if let Some(wid) = existing {
                self.bring_window_to_front_with_focus(wid);
                self.set_status(&format!("Switched to open file: {}", path.display()));
                return Ok(wid);
            }
        }

        let bid = if !force_new && path.is_file() {
            self.vm
                .buffers
                .load_file(path, binary_len, TextEncoding::Cp437)?
        } else if let Some(blen) = binary_len {
            self.vm
                .buffers
                .create_binary_buf(path.to_string_lossy().to_string(), blen)
        } else {
            let id = self
                .vm
                .buffers
                .create_buf(path.to_string_lossy().to_string());
            if let Some(b) = self.vm.buffers.get_mut(id) {
                b.line_ending = self.config.default_line_ending();
            }
            id
        };
        let cid = self.vm.buffers.create_cursor(bid)?;
        self.vm.buffers.set_current_cursor(cid);

        let win_settings = WindowSettings::from_default_set(&self.config.default_set);
        if let Some(b) = self.vm.buffers.get_mut(bid) {
            b.tab_width = self.config.tab_width.max(1);
            b.undo.set_size(if win_settings.undo_enabled {
                self.config.undo_size.max(16)
            } else {
                0
            });
            if self.tabauto_enabled && binary_len.is_none() {
                tabs_transform(b, None, self.config.tab_width, false);
                b.changed = false;
            }
            if self.config.auto_load_folds && binary_len.is_none() {
                b.load_folds_from_markers(&self.config.fold_sign);
            }
            if self.config.trunc_length > 0 && binary_len.is_none() {
                let max_len = self.config.trunc_length;
                let mut wrapped = Vec::with_capacity(b.lines.len());
                let mut did_split = false;
                for line in &b.lines {
                    if line.text.chars().count() <= max_len {
                        wrapped.push(line.clone());
                    } else {
                        did_split = true;
                        let chars: Vec<char> = line.text.chars().collect();
                        for chunk in chars.chunks(max_len) {
                            let s: String = chunk.iter().collect();
                            wrapped.push(aurora_buffer::Line::new(s));
                        }
                    }
                }
                if did_split {
                    b.lines = wrapped;
                    b.changed = false;
                }
            }
        }
        let max_r = self.vm.buffers.get(bid).map(|b| b.line_count()).unwrap_or(1);
        if let Some(c) = self.vm.buffers.cursor_mut(cid) {
            c.insert_mode = win_settings.insert_mode;
            if self.config.save_position
                && let Some(&saved) = self.saved_positions.get(path)
            {
                c.move_to(saved.row.clamp(1, max_r), saved.col.max(1));
            }
        }

        if let Some(st) = file_stamp(path) {
            self.file_stamps.insert(bid, st);
        }
        let is_large = self
            .vm
            .buffers
            .get(bid)
            .is_some_and(|b| b.large_file_mode);
        let syn_obj = if binary_len.is_some() || is_large {
            None
        } else {
            self.resolve_syntax_for_path(path)
        };
        let has_edit_bar = self.host.wm.edit_menubar.is_some();
        let wid = self
            .host
            .wm
            .create_window_of_kind(self.desktop_rect(), WindowKind::Edit);
        if let Some(win) = self.host.wm.get_mut(wid) {
            win.maximized = true;
            win.has_border = self.config.win_border != 'n';
            win.border = if self.config.win_border == '2' {
                aurora_tui::BorderStyle::DOUBLE
            } else {
                aurora_tui::BorderStyle::SINGLE
            };
            win.title = self.config.format_title_name(&path.to_string_lossy());
            win.has_shadow = false;
            win.highlight_modified = self.config.mod_line_high;
            win.highlight_cursor_line = self.config.cur_high;
            win.show_tab_glyph = self.config.tab_opt.to_ascii_lowercase().contains('a');
            win.eot_string = if self.config.eot_line.is_empty() {
                String::from("------ End of Text ------")
            } else {
                self.config.eot_line.clone()
            };
            win.settings = win_settings;
            win.apply_style_flags(&self.config.edit_style, has_edit_bar);
            win.mode_flags = win.settings.format_mode_flags("");
            win.buf_id = Some(bid);
            win.cursor_id = Some(cid);
            win.syntax_obj = syn_obj;
            win.view_top = 1;
            win.view_left = 1;
        }
        self.vm.event_obj = "edit".into();
        // Classic `CONFIG.AML` `OpenOpt` window placement when multiple Edit windows are open
        let edit_count = self
            .host
            .wm
            .z_order_ids()
            .iter()
            .filter(|&&id| self.host.wm.get(id).is_some_and(|w| w.kind == WindowKind::Edit))
            .count();
        if edit_count > 1 {
            let desk = self.desktop_rect();
            match self.config.open_opt {
                'h' => self.host.wm.tile(desk, true),
                'v' => self.host.wm.tile(desk, false),
                'c' => self.host.wm.cascade(desk),
                _ => {}
            }
        }
        self.push_prompt_history("open", &path.to_string_lossy());
        if is_large {
            let lc = self.vm.buffers.get(bid).map(|b| b.line_count()).unwrap_or(0);
            self.set_status(&format!("Large file mode ({lc} lines, syntax paused)"));
        } else {
            self.status_hint = "F1:Help F3:Save F4:Files F10:Menu Ctrl+F:Find Ctrl+G:Repl Alt+Q:Close".into();
        }
        self.ensure_cursor_visible();
        self.fire_event_hook("onopen", vec![AmlValue::Str(path.to_string_lossy().to_string())]);
        Ok(wid)
    }

    pub fn goto_line_in_window(&mut self, wid: WinId, row_1: usize) {
        if let Some((bid, cid)) = self.host.wm.get(wid).and_then(|w| Some((w.buf_id?, w.cursor_id?))) {
            let max_r = self.vm.buffers.get(bid).map(|b| b.line_count()).unwrap_or(1);
            if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                c.move_to(row_1.clamp(1, max_r), 1);
            }
            self.ensure_cursor_visible();
        }
    }

    pub fn open_new_edit(&mut self) -> Result<WinId> {
        self.open_edit_file(Path::new("new.txt"))
    }

    /// Determina e carica on-demand l'oggetto `SYN/*.AML` per l'estensione del file
    /// (invocando prima `onsyntax` nella VM per sbloccare tutti i 26 `SYN/*.AML` di `SYNTAX.AML`!),
    /// con fallback automatico ai profili integrati out-of-the-box (`aurora_syntax::builtins`).
    pub(super) fn resolve_syntax_for_path(&mut self, path: &Path) -> Option<String> {
        let ext = match path.extension().and_then(|e| e.to_str()) {
            Some(e) => e.to_ascii_lowercase(),
            None => {
                // Support extensionless `Makefile` / `GNUmakefile`
                let base = path.file_name()?.to_str()?.to_ascii_lowercase();
                if base == "makefile" || base == "gnumakefile" {
                    "makefile".to_string()
                } else {
                    return None;
                }
            }
        };
        let fname = path.to_string_lossy().to_string();

        // 1. Try VM `onsyntax(filename)` hook from `SYNTAX.AML` (unlocks all 26 SYN/*.AML files!)
        if let Ok(Some(AmlValue::Str(vm_syn))) =
            self.vm.invoke_on_object("a", "onsyntax", vec![AmlValue::Str(fname)], &mut self.host)
        {
            let obj = vm_syn.trim().to_ascii_lowercase();
            if !obj.is_empty() && self.ensure_aml_syntax_loaded(&obj) {
                return Some(obj);
            }
        }

        // 2. Classic extension -> SYN/*.AML fallback mapping
        let aml_obj = match ext.as_str() {
            "c" | "h" | "cpp" | "hpp" | "cxx" | "hxx" | "php" | "src" | "yac" | "lex" => Some("xc"),
            "aml" => Some("xaml"),
            "dox" => Some("xdox"),
            "java" | "jsp" => Some("xjav"),
            "htm" | "html" | "tpl" => Some("xhtm"),
            "cs" => Some("xcs"),
            "asm" | "inc" => Some("xasm"),
            "sql" => Some("xsql"),
            "pas" => Some("xpas"),
            "bat" | "cmd" => Some("xbat"),
            "properties" => Some("xproperties"),
            "prg" | "ch" => Some("xprg"),
            "ada" | "adb" | "ads" => Some("xada"),
            "bas" | "vb" => Some("xbas"),
            "cob" | "cbl" => Some("xcob"),
            "for" | "f90" => Some("xfor"),
            "mod" | "def" => Some("xmod"),
            "pl" | "pm" => Some("xprl"),
            "rex" => Some("xrex"),
            "tcl" => Some("xtcl"),
            _ => None,
        };
        if let Some(obj) = aml_obj
            && self.ensure_aml_syntax_loaded(obj)
        {
            return Some(obj.to_string());
        }

        // 3. Built-in standalone syntax highlighting (Rust, C/C++, Python, JS/TS, JSON, YAML, TOML, SQL, MD, Shell, AML, Diff...)
        let key = format!("builtin:{ext}");
        if self.builtin_syntaxes.contains_key(&key) {
            return Some(key);
        }
        if let Some(def) = aurora_syntax::builtins::for_extension(&ext) {
            self.builtin_syntaxes.insert(key.clone(), def);
            return Some(key);
        }
        None
    }

    pub(super) fn ensure_aml_syntax_loaded(&mut self, obj: &str) -> bool {
        if self
            .vm
            .objects
            .get(obj)
            .and_then(|o| o.syntax.as_ref())
            .is_some()
        {
            return true;
        }
        let syn_path = self.vm.resolve_bootpath(&format!("SYN\\{obj}.AML"));
        if syn_path.is_file() {
            let prev = self.vm.current_obj.clone();
            let _ = self.vm.eval_source("syn_obj", &format!("object {obj}"), &mut self.host);
            let _ = self.vm.eval_file(&syn_path, &mut self.host);
            self.vm.current_obj = prev;
            return self
                .vm
                .objects
                .get(obj)
                .and_then(|o| o.syntax.as_ref())
                .is_some();
        }
        false
    }

    pub fn active_window_kind(&self) -> Option<WindowKind> {
        let top = self.host.wm.top_window()?;
        self.host.wm.get(top).map(|w| w.kind)
    }

    pub fn sync_active_cursor(&mut self) {
        if let Some(top) = self.host.wm.top_window()
            && let Some(win) = self.host.wm.get(top) {
                if let Some(cid) = win.cursor_id {
                    self.vm.buffers.set_current_cursor(cid);
                }
                self.host.target_win = Some(top);
                self.vm.event_obj = match win.kind {
                    WindowKind::FileManager => "fmgr".into(),
                    _ => "edit".into(),
                };
            }
    }

    /// Salva lo stato completo delle finestre, posizioni e history in un file desktop/progetto (`default.dsk` / `default.prj`).
    pub fn save_desktop(&self, path: &Path) -> Result<usize> {
        let mut state = SessionState {
            windows: Vec::new(),
            histories: if self.config.save_history {
                self.prompt_history.clone()
            } else {
                HashMap::new()
            },
            saved_positions: self.saved_positions.clone(),
        };
        for &wid in self.host.wm.z_order_ids() {
            if let Some(win) = self.host.wm.get(wid) {
                if win.kind == WindowKind::Edit
                    && let Some(bid) = win.buf_id
                    && let Some(buf) = self.vm.buffers.get(bid)
                {
                    let pos = win
                        .cursor_id
                        .and_then(|cid| self.vm.buffers.cursor(cid))
                        .map(|c| c.pos)
                        .unwrap_or(Position::new(1, 1));
                    state.windows.push(SessionWindow {
                        is_fmgr: false,
                        path: PathBuf::from(&buf.name),
                        row: pos.row,
                        col: pos.col,
                        view_top: win.view_top,
                        view_left: win.view_left,
                        rect: (win.rect.x1, win.rect.y1, win.rect.x2, win.rect.y2),
                        maximized: win.maximized,
                        minimized: win.minimized,
                        settings: win.settings.clone(),
                    });
                } else if win.kind == WindowKind::FileManager
                    && let Some(fm) = self.fmgr_windows.get(&wid)
                {
                    state.windows.push(SessionWindow {
                        is_fmgr: true,
                        path: fm.dir.clone(),
                        row: 1,
                        col: 1,
                        view_top: win.view_top,
                        view_left: win.view_left,
                        rect: (win.rect.x1, win.rect.y1, win.rect.x2, win.rect.y2),
                        maximized: win.maximized,
                        minimized: win.minimized,
                        settings: win.settings.clone(),
                    });
                }
            }
        }
        let count = state.windows.len();
        save_session_file(path, &state)
            .map_err(|e| aurora_core::AuroraError::Io(e.to_string()))?;
        Ok(count)
    }

    /// Ripristina le finestre, geometria, settings, posizioni e history da un file desktop/progetto (`default.dsk` / `default.prj`).
    pub fn load_desktop(&mut self, path: &Path) -> Result<usize> {
        let state = load_session_file(path);
        for (k, v) in state.histories {
            let entry = self.prompt_history.entry(k).or_default();
            for item in v {
                if !entry.contains(&item) {
                    entry.push(item);
                }
            }
        }
        for (p, pos) in state.saved_positions {
            self.saved_positions.insert(p, pos);
        }
        let mut opened = 0;
        for w in state.windows {
            if w.is_fmgr && w.path.is_dir() {
                if let Ok(wid) = self.open_file_manager(&w.path) {
                    if let Some(win) = self.host.wm.get_mut(wid) {
                        win.maximized = w.maximized;
                        win.minimized = w.minimized;
                        if !w.maximized {
                            win.rect = Rect {
                                x1: w.rect.0,
                                y1: w.rect.1,
                                x2: w.rect.2,
                                y2: w.rect.3,
                            };
                        }
                        win.view_top = w.view_top;
                        win.view_left = w.view_left;
                    }
                    opened += 1;
                }
            } else if w.path.is_file()
                && let Ok(wid) = self.open_edit_file(&w.path)
            {
                if let Some(cid) = self.host.wm.get(wid).and_then(|win| win.cursor_id) {
                    let max_r = self
                        .host
                        .wm
                        .get(wid)
                        .and_then(|win| win.buf_id)
                        .and_then(|b| self.vm.buffers.get(b))
                        .map(|b| b.line_count())
                        .unwrap_or(1);
                    if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                        c.move_to(w.row.clamp(1, max_r), w.col.max(1));
                        c.insert_mode = w.settings.insert_mode;
                    }
                }
                if let Some(win) = self.host.wm.get_mut(wid) {
                    win.settings = w.settings;
                    win.maximized = w.maximized;
                    win.minimized = w.minimized;
                    if !w.maximized {
                        win.rect = Rect {
                            x1: w.rect.0,
                            y1: w.rect.1,
                            x2: w.rect.2,
                            y2: w.rect.3,
                        };
                    }
                    win.view_top = w.view_top;
                    win.view_left = w.view_left;
                }
                opened += 1;
            }
        }
        self.ensure_cursor_visible();
        Ok(opened)
    }

    /// Gestisce un singolo evento tastiera/mouse/resize (usato sia dal loop live che dai test!).
    pub fn handle_event(&mut self, ev: InputEvent) {
        // Registrazione macro da tastiera (`KBD.AML`: `<ctrl r>` record toggle, `<ctrl e>` play!)
        if let InputEvent::Key { ref aml_name, .. } = ev {
            let ws_edit = self.key_style == EditorKeyStyle::WordStar
                && self.active_window_kind() == Some(WindowKind::Edit);
            if self.active_tool.is_none() && !ws_edit && aml_name == "<ctrl r>" {
                self.recording_macro = !self.recording_macro;
                if self.recording_macro {
                    self.recorded_macro.clear();
                    self.set_status("Recording key macro... (<ctrl r> to stop)");
                } else {
                    self.set_status(&format!(
                        "Macro recorded ({} keys) — press <ctrl e> to play",
                        self.recorded_macro.len()
                    ));
                }
                return;
            }
            if self.active_tool.is_none() && !ws_edit && aml_name == "<ctrl e>" && !self.recording_macro {
                let seq = self.recorded_macro.clone();
                if seq.is_empty() {
                    self.set_status("No key macro recorded (press <ctrl r> to record)");
                } else {
                    self.vm.key_macro_playing = true;
                    for step in seq {
                        self.handle_event(step);
                    }
                    self.vm.key_macro_playing = false;
                    self.set_status("Played key macro");
                }
                return;
            }
            // Key-assigned macro playback (only outside modal dialogs/recording)
            if self.active_tool.is_none()
                && !self.recording_macro
                && !self.vm.key_macro_playing
                && self.prompt.is_none()
                && self.popup.is_none()
                && self.confirm.is_none()
                && self.form_dialog.is_none()
                && let Some(seq) = self.key_assigned_macros.get(aml_name).cloned()
            {
                self.vm.key_macro_playing = true;
                for step in seq {
                    self.handle_event(step);
                }
                self.vm.key_macro_playing = false;
                return;
            }
            if self.recording_macro {
                self.recorded_macro.push(ev.clone());
            }
        }

        match ev {
            InputEvent::Resize { cols, rows } => {
                self.host.screen.resize(cols, rows);
                self.resize_all_maximized_windows();
            }
            InputEvent::Key { aml_name, ch } => {
                if self.logging_events {
                    self.event_log.push(format!("KEY {aml_name} ch={ch:?}"));
                    if self.event_log.len() > 200 {
                        self.event_log.remove(0);
                    }
                }
                // Clear transient titlebar status message on next keypress (just like Aurora/32!)
                if let Some(top) = self.host.wm.top_window()
                    && let Some(w) = self.host.wm.get_mut(top) {
                        w.status_msg.clear();
                    }
                if let Some(mut tool) = self.active_tool.take() {
                    match tool.handle_key(&aml_name, ch) {
                        ToolOutcome::KeepOpen => self.active_tool = Some(tool),
                        ToolOutcome::Close => {}
                        ToolOutcome::InsertText(text) => {
                            self.insert_text_at_active_cursor(&text);
                        }
                        ToolOutcome::ClipViewClear { name, is_os } => {
                            if is_os {
                                self.host.set_system_clipboard("");
                                self.set_status(&format!("Cleared OS clipboard ({name})"));
                            } else {
                                self.named_clipboards.remove(&name);
                                self.vm.clipboards.remove(&name);
                                if name == self.active_clip_name {
                                    self.vm.clipboards.remove("");
                                }
                                self.cleared_clipboards.insert(name.clone());
                                self.set_status(&format!("Cleared clipboard '{name}'"));
                            }
                            self.open_clipview(&name, is_os);
                        }
                        ToolOutcome::ClipViewPaste { name, is_os, overlay } => {
                            if !is_os && self.active_clip_name != name {
                                self.active_clip_name = name;
                            }
                            self.clip_paste(overlay, is_os);
                        }
                        ToolOutcome::ClipViewSwitch => {
                            self.open_clipboard_switcher_popup();
                        }
                        ToolOutcome::ClipViewEdit { name, is_os } => {
                            if is_os {
                                let _ = self.open_edit_file(Path::new("^:c"));
                            } else {
                                let content = self
                                    .named_clipboards
                                    .get(&name)
                                    .map(|(_, lines)| lines.join("\n"))
                                    .unwrap_or_default();
                                let title = format!("[Clipboard:{name}]");
                                let bid = self.vm.buffers.create_buf(title.clone());
                                if let Some(b) = self.vm.buffers.get_mut(bid) {
                                    b.reload_from_bytes(content.as_bytes(), TextEncoding::Utf8);
                                    b.changed = false;
                                }
                                if let Ok(cid) = self.vm.buffers.create_cursor(bid) {
                                    self.vm.buffers.set_current_cursor(cid);
                                    let has_edit_bar = self.host.wm.edit_menubar.is_some();
                                    let wid = self
                                        .host
                                        .wm
                                        .create_window_of_kind(self.desktop_rect(), WindowKind::Edit);
                                    if let Some(win) = self.host.wm.get_mut(wid) {
                                        win.maximized = true;
                                        win.title = title;
                                        win.settings = WindowSettings::from_default_set(&self.config.default_set);
                                        win.apply_style_flags(&self.config.edit_style, has_edit_bar);
                                        win.mode_flags = win.settings.format_mode_flags("");
                                        win.buf_id = Some(bid);
                                        win.cursor_id = Some(cid);
                                    }
                                    self.vm.event_obj = "edit".into();
                                    self.ensure_cursor_visible();
                                }
                            }
                        }
                    }
                    return;
                }
                if self.diff_view.is_some() {
                    self.handle_diff_key(&aml_name, ch);
                    return;
                }
                if self.ascii_chart.is_some() {
                    self.handle_ascii_chart_key(&aml_name);
                    return;
                }
                if self.form_dialog.is_some() {
                    self.handle_form_key(&aml_name, ch);
                    return;
                }
                if self.confirm.is_some() {
                    self.handle_confirm_key(&aml_name, ch);
                    return;
                }
                if self.popup.is_some() {
                    self.handle_popup_key(&aml_name);
                    return;
                }
                if self.prompt.is_some() {
                    self.handle_prompt_key(&aml_name, ch);
                    return;
                }
                if self.host.wm.active_menu.is_some() {
                    self.handle_menu_key(&aml_name, ch);
                    return;
                }
                if self.kbd_move_size_mode {
                    self.handle_kbd_move_size_key(&aml_name);
                    return;
                }
                if self.pan_mode {
                    self.handle_pan_key(&aml_name);
                    return;
                }
                if self.repkey_recording {
                    if aml_name == "<esc>" {
                        self.repkey_recording = false;
                        if self.repkey_sequence.is_empty() {
                            self.set_status("Repeat keys cancelled");
                        } else {
                            let n = self.repkey_sequence.len();
                            self.open_prompt(
                                PromptKind::RepeatCount,
                                &format!("Number of repetitions ({n} key(s)):"),
                                "2",
                                "repkey",
                            );
                        }
                    } else {
                        self.repkey_sequence.push((aml_name, ch));
                        let n = self.repkey_sequence.len();
                        self.set_status(&format!(
                            "Recording keys to repeat ({n}) — press <esc> when done"
                        ));
                    }
                    return;
                }
                if aml_name != "<ctrl space>" {
                    self.word_complete_state = None;
                }
                if self.pending_literal {
                    self.pending_literal = false;
                    let lit = match aml_name.as_str() {
                        "<shift f1>" => Some('\0'), // USER.DOX L1482: binary zero (NUL)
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
                    if let Some(c) = lit {
                        self.insert_literal_char(c);
                    }
                    return;
                }
                if let Some(prefix) = self.pending_prefix.take() {
                    self.handle_prefix_chord(&prefix, &aml_name, ch);
                    return;
                }
                self.handle_normal_key(&aml_name, ch);
            }
            InputEvent::Mouse { aml_name, x, y } => {
                self.vm.last_mouse_x = x as i32;
                self.vm.last_mouse_y = y as i32;
                match aml_name.as_str() {
                    "<lbutton>" | "<ldouble>" => self.vm.mouse_buttons |= 1,
                    "<rbutton>" => self.vm.mouse_buttons |= 2,
                    "<lrelease>" | "<lbuttonup>" => self.vm.mouse_buttons &= !1,
                    "<rrelease>" | "<rbuttonup>" => self.vm.mouse_buttons &= !2,
                    _ => {}
                }
                self.handle_mouse(&aml_name, x as i32, y as i32);
            }
        }
    }

    /// Synchronizes the read-only `fmgr_mirror` snapshot exposed to AML `f*` queries.
    pub fn sync_fmgr_mirror(&mut self) {
        let target_wid = self
            .host
            .wm
            .top_window()
            .filter(|wid| self.fmgr_windows.contains_key(wid))
            .or_else(|| self.fmgr_windows.keys().next().copied());
        let Some(wid) = target_wid else {
            self.host.fmgr_mirror.current_file.clear();
            self.host.fmgr_mirror.marked_count = 0;
            self.host.fmgr_mirror.opt_flags = self.config.fmgr_opt.clone();
            return;
        };
        let row = self
            .host
            .wm
            .get(wid)
            .and_then(|w| w.cursor_id)
            .and_then(|cid| self.vm.buffers.cursor(cid))
            .map(|c| c.pos.row)
            .unwrap_or(1);
        if let Some(fm) = self.fmgr_windows.get(&wid) {
            let current_file = fm
                .entry_at_row(row)
                .map(|e| e.path.to_string_lossy().to_string())
                .unwrap_or_default();
            let sort_code = match fm.sort {
                FmgrSort::Name => "n",
                FmgrSort::Extension => "e",
                FmgrSort::Size => "s",
                FmgrSort::Date => "d",
                FmgrSort::DefaultOrder => "o",
            };
            self.host.fmgr_mirror = host::FmgrMirror {
                current_file,
                marked_count: fm.marked_count(),
                sort_code: sort_code.into(),
                opt_flags: self.config.fmgr_opt.clone(),
            };
        }
    }

    /// Drains queued `LIB.X` actions emitted by AML scripts and executes them on `AuroraApp`.
    pub fn drain_aml_app_actions(&mut self) {
        if self.host.pending_app_actions.is_empty() {
            return;
        }
        let actions = std::mem::take(&mut self.host.pending_app_actions);
        for action in actions {
            match action {
                host::AmlAppAction::FmgrUp => {
                    let target = self
                        .host
                        .wm
                        .top_window()
                        .filter(|wid| self.fmgr_windows.contains_key(wid))
                        .or_else(|| self.fmgr_windows.keys().next().copied());
                    if let Some(wid) = target {
                        let parent = self
                            .fmgr_windows
                            .get(&wid)
                            .and_then(|fm| fm.dir.parent().map(|p| p.to_path_buf()));
                        if let Some(p) = parent {
                            self.fmgr_enter_dir(wid, &p);
                        }
                    }
                    self.sync_fmgr_mirror();
                }
                host::AmlAppAction::FmgrUpdate => {
                    let target = self
                        .host
                        .wm
                        .top_window()
                        .filter(|wid| self.fmgr_windows.contains_key(wid))
                        .or_else(|| self.fmgr_windows.keys().next().copied());
                    if let Some(wid) = target
                        && let Some(fm) = self.fmgr_windows.get_mut(&wid)
                    {
                        let _ = fm.refresh();
                        let sr = fm.status_right();
                        if let Some(bid) = self.host.wm.get(wid).and_then(|w| w.buf_id)
                            && let Some(buf) = self.vm.buffers.get_mut(bid)
                        {
                            fm.populate_buffer(buf);
                        }
                        if let Some(w) = self.host.wm.get_mut(wid) {
                            w.fmgr_status_right = sr;
                        }
                    }
                    self.sync_fmgr_mirror();
                }
                host::AmlAppAction::FmgrMark(opt) => {
                    let target = self
                        .host
                        .wm
                        .top_window()
                        .filter(|wid| self.fmgr_windows.contains_key(wid))
                        .or_else(|| self.fmgr_windows.keys().next().copied());
                    if let Some(wid) = target {
                        let mode = opt.to_ascii_lowercase();
                        let row = self
                            .host
                            .wm
                            .get(wid)
                            .and_then(|w| w.cursor_id)
                            .and_then(|cid| self.vm.buffers.cursor(cid))
                            .map(|c| c.pos.row)
                            .unwrap_or(1);
                        if let Some(fm) = self.fmgr_windows.get_mut(&wid) {
                            match mode.as_str() {
                                "a" => fm.mark_all(true),
                                "u" => fm.mark_all(false),
                                "i" => fm.invert_marks(),
                                _ => {
                                    let _ = fm.toggle_mark(row);
                                }
                            }
                            let sr = fm.status_right();
                            if let Some(bid) = self.host.wm.get(wid).and_then(|w| w.buf_id)
                                && let Some(buf) = self.vm.buffers.get_mut(bid)
                            {
                                fm.populate_buffer(buf);
                            }
                            if let Some(w) = self.host.wm.get_mut(wid) {
                                w.fmgr_status_right = sr;
                            }
                        }
                    }
                    self.sync_fmgr_mirror();
                }
                host::AmlAppAction::FmgrSort(opt) => {
                    let sort = match opt.to_ascii_lowercase().chars().next().unwrap_or('n') {
                        'e' => FmgrSort::Extension,
                        's' => FmgrSort::Size,
                        'd' => FmgrSort::Date,
                        'o' => FmgrSort::DefaultOrder,
                        _ => FmgrSort::Name,
                    };
                    let target = self
                        .host
                        .wm
                        .top_window()
                        .filter(|wid| self.fmgr_windows.contains_key(wid))
                        .or_else(|| self.fmgr_windows.keys().next().copied());
                    if let Some(wid) = target
                        && let Some(fm) = self.fmgr_windows.get_mut(&wid)
                    {
                        fm.sort = sort;
                        fm.sort_descending = false;
                        let _ = fm.refresh();
                        let sr = fm.status_right();
                        if let Some(bid) = self.host.wm.get(wid).and_then(|w| w.buf_id)
                            && let Some(buf) = self.vm.buffers.get_mut(bid)
                        {
                            fm.populate_buffer(buf);
                        }
                        if let Some(w) = self.host.wm.get_mut(wid) {
                            w.fmgr_status_right = sr;
                        }
                    }
                    self.sync_fmgr_mirror();
                }
                host::AmlAppAction::PlayKey(keyname) => {
                    if self.in_aml_key_replay {
                        continue;
                    }
                    let seq_opt = self.host.aml_key_macros.get(&keyname).cloned();
                    if let Some(seq) = seq_opt {
                        self.in_aml_key_replay = true;
                        let mut chars = seq.chars().peekable();
                        while let Some(c) = chars.next() {
                            if c == '<' {
                                let mut tok = String::from("<");
                                for nc in chars.by_ref() {
                                    tok.push(nc);
                                    if nc == '>' {
                                        break;
                                    }
                                }
                                let ch = if tok.eq_ignore_ascii_case("<space>") {
                                    Some(' ')
                                } else {
                                    None
                                };
                                self.handle_event(InputEvent::Key {
                                    aml_name: tok.to_ascii_lowercase(),
                                    ch,
                                });
                            } else {
                                self.handle_event(InputEvent::Key {
                                    aml_name: c.to_string(),
                                    ch: Some(c),
                                });
                            }
                        }
                        self.in_aml_key_replay = false;
                    }
                }
                host::AmlAppAction::EnterSizeKeyMode => {
                    self.kbd_move_size_mode = true;
                    self.set_status(
                        "Move/Size mode (Arrows=Move, Shift+Arrows=Resize, Enter/Esc=Done)",
                    );
                }
                host::AmlAppAction::EnterPanMode => {
                    self.pan_mode = true;
                    self.set_status("Pan mode (Arrows=Pan, Esc=Done)");
                }
                host::AmlAppAction::SetLineDraw(n) => {
                    self.line_draw = match n {
                        0 => LineDrawStyle::Off,
                        1 => LineDrawStyle::Single,
                        2 => LineDrawStyle::Double,
                        3 => LineDrawStyle::DoubleHorz,
                        4 => LineDrawStyle::DoubleVert,
                        _ => {
                            if self.line_draw == LineDrawStyle::Off {
                                LineDrawStyle::Single
                            } else {
                                LineDrawStyle::Off
                            }
                        }
                    };
                    self.set_status(&format!("Line Draw: {}", self.line_draw.display_name()));
                }
                host::AmlAppAction::SaveDesk(p) => {
                    let _ = self.save_desktop(&p);
                }
                host::AmlAppAction::OpenDesk(p) => {
                    let _ = self.load_desktop(&p);
                }
            }
        }
    }

    pub(super) fn handle_normal_key(&mut self, key: &str, ch: Option<char>) {
        // Live AML runtime `key <...>` overrides take precedence over hardcoded Rust bindings!
        self.sync_fmgr_mirror();
        let aml_obj = if self.active_window_kind() == Some(WindowKind::FileManager) {
            "fmgr"
        } else {
            "edit"
        };
        if self.vm.has_runtime_key_override(aml_obj, key)
            && let Some(res) = self.vm.dispatch_aml_key(aml_obj, key, &mut self.host)
        {
            if let Err(e) = res {
                self.set_status(&format!("AML key error: {e}"));
            }
            self.drain_aml_app_actions();
            self.ensure_cursor_visible();
            return;
        }
        if self.vm.has_runtime_prefix_chord(aml_obj, key) {
            self.pending_prefix = Some(key.to_ascii_lowercase());
            self.set_status(&format!("Prefix {key} ..."));
            return;
        }
        // Style-specific Edit overrides take precedence over global Aurora keys when in Edit mode!
        if self.active_window_kind() == Some(WindowKind::Edit)
            && let Some(mapped) = self.key_style.translate_edit_key(key)
        {
            match mapped {
                "__select_all__" => {
                    if let Some(top) = self.host.wm.top_window()
                        && let Some(bid) = self.host.wm.get(top).and_then(|w| w.buf_id)
                    {
                        let before = self.vm.buffers.current_mark_for_buf(bid);
                        let last_r = self.vm.buffers.get(bid).map(|b| b.line_count()).unwrap_or(1);
                        if let Some(old) = self.vm.buffers.current_mark_id() {
                            self.vm.buffers.destroy_mark(old);
                        }
                        let mid = self.vm.buffers.start_mark(bid, MarkType::Line, Position::new(1, 1));
                        if let Some(m) = self.vm.buffers.mark_mut(mid) {
                            m.end = Position::new(last_r, 1);
                            m.extending = false;
                        }
                        self.record_mark_undo(bid, before);
                        self.set_status("Selected all lines");
                    }
                    return;
                }
                "<alt e>" => {
                    self.open_prompt(PromptKind::OpenFile, "[file/ibcenz] Open:", "", "open");
                    return;
                }
                "<alt q>" => {
                    self.request_close_active_window();
                    return;
                }
                "<alt x>" => {
                    self.request_quit();
                    return;
                }
                "<alt w>" => {
                    self.open_window_list_popup(PopupAction::WindowList, "Windows");
                    return;
                }
                "<alt ->" => {
                    self.open_file_list_popup();
                    return;
                }
                "<ctrl a>" => {
                    self.cycle_window();
                    return;
                }
                "<ctrl z>" => {
                    if let Some(top) = self.host.wm.top_window() {
                        let r = self.desktop_rect();
                        self.host.wm.toggle_maximize(top, r);
                    }
                    return;
                }
                other => {
                    self.handle_edit_key(other, None);
                    return;
                }
            }
        }

        // Scorciatoie globali 100% fedeli a `KBD.AML` (`object edit_fmgr` + `object mon`)
        match key {
            "<alt x>" => {
                self.request_quit();
                return;
            }
            "<alt q>" => {
                self.request_close_active_window();
                return;
            }
            "<f10>" | "<esc>" => {
                self.open_menubar(0);
                return;
            }
            "<alt f10>" => {
                self.open_menubar(self.last_menu_bar_index);
                return;
            }
            "<alt t>" => {
                if self.active_window_kind() == Some(WindowKind::FileManager) {
                    self.fmgr_drive_focus = if self.fmgr_drive_focus.is_some() {
                        None
                    } else {
                        Some(0)
                    };
                    self.set_status(if self.fmgr_drive_focus.is_some() {
                        "Drive bar active (Left/Right/Enter, Tab/Esc=Exit)"
                    } else {
                        "Drive bar focus off"
                    });
                } else if let Some(top) = self.host.wm.top_window()
                    && let Some(w) = self.host.wm.get_mut(top)
                {
                    w.has_toolbar = true;
                    w.resize_video_surface();
                    self.set_status("Toolbar active (click icons or <ctrl f8> to hide)");
                }
                return;
            }
            "<f1>" => {
                self.open_help_topics_popup();
                return;
            }
            "<shift f1>" => {
                self.open_context_help("quickref");
                return;
            }
            "<shift f2>" => {
                self.open_context_help("func");
                return;
            }
            "<ctrl f5>" => {
                self.enter_kbd_move_size_mode();
                return;
            }
            "<ctrl f6>" => {
                self.pan_mode = !self.pan_mode;
                self.set_status(if self.pan_mode {
                    "Pan mode ON (Arrows=Pan, Home=Reset, Esc=Exit)"
                } else {
                    "Pan mode OFF"
                });
                return;
            }
            "<ctrl f8>" => {
                self.toggle_toolbar();
                return;
            }
            "<alt ins>" | "<alt del>" | "<alt home>" | "<alt end>" => {
                // Classic KBD.AML window snap/resize shortcuts
                if let Some(top) = self.host.wm.top_window() {
                    let desk = self.desktop_rect();
                    if self.host.wm.get(top).is_some_and(|w| w.maximized) {
                        self.host.wm.toggle_maximize(top, desk);
                    }
                    if let Some(w) = self.host.wm.get_mut(top) {
                        match key {
                            "<alt ins>" => w.rect.x2 = (w.rect.x2 + 2).min(desk.x2),
                            "<alt del>" => w.rect.x2 = (w.rect.x2 - 2).max(w.rect.x1 + 18),
                            "<alt home>" => w.rect.y2 = (w.rect.y2 - 1).max(w.rect.y1 + 6),
                            "<alt end>" => w.rect.y2 = (w.rect.y2 + 1).min(desk.y2),
                            _ => {}
                        }
                        w.resize_video_surface();
                    }
                }
                return;
            }
            "<alt v>" => {
                self.split_active_window(false);
                return;
            }
            "<alt =>" | "<ctrl f11>" => {
                self.ascii_chart = Some(AsciiChartDialog::default());
                return;
            }
            "<ctrl d>" => {
                self.toggle_line_draw();
                return;
            }
            "<f4>" => {
                let dir = self.current_working_dir();
                let _ = self.open_file_manager(&dir);
                return;
            }
            "<ctrl n>" => {
                let _ = self.open_new_edit();
                return;
            }
            "<alt e>" => {
                self.open_prompt(PromptKind::OpenFile, "[file/ibcenz] Open:", "", "open");
                return;
            }
            "<alt z>" => {
                self.reopen_last_closed_file();
                return;
            }
            "<ctrl f12>" | "<shift f12>" => {
                self.open_macro_list_popup();
                return;
            }
            "<ctrl f1>" => {
                // Classic `KBD.AML` `togglemode`: toggle Toolbar + Ruler extended UI mode
                self.toggle_toolbar();
                if let Some(top) = self.host.wm.top_window()
                    && let Some(w) = self.host.wm.get_mut(top)
                    && w.kind == WindowKind::Edit
                {
                    w.settings.show_ruler = w.has_toolbar;
                }
                return;
            }
            "<ctrl a>" => {
                self.cycle_window();
                return;
            }
            "<f12>" => {
                self.host.wm.prev_window();
                self.sync_active_cursor();
                return;
            }
            "<alt w>" => {
                self.open_window_list_popup(PopupAction::WindowList, "Windows");
                return;
            }
            "<alt ->" => {
                self.open_file_list_popup();
                return;
            }
            "<shift f3>" => {
                let r = self.desktop_rect();
                self.host.wm.tile(r, false);
                return;
            }
            "<shift f4>" => {
                let r = self.desktop_rect();
                self.host.wm.tile(r, true);
                return;
            }
            "<shift f5>" => {
                let r = self.desktop_rect();
                self.host.wm.cascade(r);
                return;
            }
            "<ctrl z>" => {
                if let Some(top) = self.host.wm.top_window() {
                    let r = self.desktop_rect();
                    self.host.wm.toggle_maximize(top, r);
                }
                return;
            }
            "<ctrl s>" => {
                let q = self.last_search.clone();
                self.open_prompt(PromptKind::ScanFiles, "Scan files (Aurora regex): ", &q, "scan");
                return;
            }
            "<alt f8>" => {
                self.open_prompt(PromptKind::RunCommand, "OS Capture command: ", "", "cmd");
                return;
            }
            "<alt f9>" => {
                self.open_prompt(PromptKind::OsCommand, "OS Command: ", "", "cmd");
                return;
            }
            "<f9>" => {
                self.open_prompt(PromptKind::RunCommand, "OS Shell command: ", "", "cmd");
                return;
            }
            "<alt f2>" => {
                self.reload_editor_configuration();
                return;
            }
            "<alt f4>" => {
                self.toggle_window_setting('T');
                return;
            }
            "<ctrl ->" => {
                if let Some(cid) = self.vm.buffers.current_cursor_id()
                    && let Some(c) = self.vm.buffers.cursor_mut(cid) {
                        c.goto_last_pos();
                    }
                self.ensure_cursor_visible();
                return;
            }
            _ => {}
        }

        if self.active_window_kind() == Some(WindowKind::FileManager) {
            self.handle_fmgr_key(key, ch);
        } else {
            self.handle_edit_key(key, ch);
        }
    }

    pub(super) fn close_active_window(&mut self) {
        if let Some(top) = self.host.wm.top_window() {
            let win_info = self.host.wm.get(top).map(|w| (w.kind, w.buf_id, w.cursor_id));
            if let Some((WindowKind::Edit, Some(bid), cid_opt)) = win_info
                && let Some(b) = self.vm.buffers.get(bid)
            {
                let p = PathBuf::from(&b.name);
                if p.is_file() {
                    self.closed_files_stack.retain(|x| x != &p);
                    self.closed_files_stack.push(p.clone());
                    if self.config.save_position
                        && let Some(cid) = cid_opt
                        && let Some(c) = self.vm.buffers.cursor(cid)
                    {
                        self.saved_positions.insert(p.clone(), c.pos);
                    }
                }
            }
            self.fire_event_hook("onclose", vec![]);
            self.fire_event_hook("<destroy>", vec![]);
            let buf_id = self.host.wm.get(top).and_then(|w| w.buf_id);
            self.host.wm.destroy_window(top);
            self.fmgr_windows.remove(&top);
            if let Some(bid) = buf_id {
                let still_used = self
                    .host
                    .wm
                    .z_order_ids()
                    .iter()
                    .any(|&wid| self.host.wm.get(wid).and_then(|w| w.buf_id) == Some(bid));
                if !still_used {
                    self.vm.buffers.destroy_buf(bid);
                }
            }
        }
        if self.host.wm.top_window().is_none() {
            if self.config.exit_open {
                // `CONFIG.AML` `ExitOpen`: closing last window opens Open Prompt instead of quitting!
                let dir = self.start_dir.clone();
                let _ = self.open_file_manager(&dir);
                self.open_prompt(PromptKind::OpenFile, "[file/ibcenz] Open:", "", "open");
            } else {
                self.fire_event_hook("onexit", vec![]);
                self.should_quit = true;
            }
        } else {
            self.sync_active_cursor();
        }
    }

    pub(super) fn bring_window_to_front_with_focus(&mut self, wid: WinId) {
        let prev = self.host.wm.top_window();
        if prev != Some(wid) {
            self.fire_event_hook("onkillfocus", vec![]);
            self.host.wm.bring_to_front(wid);
            self.sync_active_cursor();
            self.fire_event_hook("onfocus", vec![]);
        } else {
            self.sync_active_cursor();
        }
    }

    pub(super) fn cycle_window(&mut self) {
        self.fire_event_hook("onkillfocus", vec![]);
        self.host.wm.next_window();
        self.sync_active_cursor();
        self.fire_event_hook("onfocus", vec![]);
    }

    pub(super) fn set_status(&mut self, msg: &str) {
        self.status_hint = msg.to_string();
        if let Some(top) = self.host.wm.top_window()
            && let Some(w) = self.host.wm.get_mut(top) {
                w.status_msg = msg.to_string();
            }
    }

    pub(super) fn ensure_cursor_visible(&mut self) {
        let Some(top) = self.host.wm.top_window() else { return };
        let Some((cid, cr, mut vt, mut vl)) = self.host.wm.get(top).and_then(|w| {
            Some((w.cursor_id?, w.client_rect(), w.view_top, w.view_left))
        }) else {
            return;
        };
        let pos = self.vm.buffers.cursor(cid).map(|c| c.pos).unwrap_or(Position::new(1, 1));
        let vis_h = cr.height().max(1) as usize;
        let vis_w = cr.width().max(1) as usize;
        if pos.row < vt {
            vt = pos.row;
        } else if pos.row >= vt + vis_h {
            vt = pos.row - vis_h + 1;
        }
        if pos.col < vl {
            vl = pos.col;
        } else if pos.col >= vl + vis_w {
            vl = pos.col - vis_w + 1;
        }
        if let Some(w) = self.host.wm.get_mut(top) {
            w.view_top = vt.max(1);
            w.view_left = vl.max(1);
        }
    }

    /// Full `<alt f2>` ("Recompile the Editor") live hot-reload of `MAIN.AML`,
    /// `aurora.cfg`, `TRAN.AML`, palette, menus, key/mouse overrides, and open windows.
    pub fn reload_editor_configuration(&mut self) {
        let main_aml = self.vm.bootpath.join("MAIN.AML");
        let reloaded_main = if main_aml.is_file() {
            self.vm.runtime_key_overrides.clear();
            let prev_track = self.vm.track_runtime_key_overrides;
            self.vm.track_runtime_key_overrides = true;
            match self.vm.eval_file(&main_aml, &mut self.host) {
                Ok(_) => {
                    let _ = self
                        .vm
                        .invoke_on_object("edit", "EditMen", vec![], &mut self.host);
                    let _ = self
                        .vm
                        .invoke_on_object("fmgr", "FmgrMen", vec![], &mut self.host);
                    sync_vm_to_tui(&self.vm, &mut self.host.wm);
                    self.vm.track_runtime_key_overrides = prev_track;
                    true
                }
                Err(e) => {
                    self.vm.track_runtime_key_overrides = prev_track;
                    self.set_status(&format!("Reload error: {e}"));
                    return;
                }
            }
        } else {
            false
        };

        let mut cfg = load_editor_config_from_vm(&self.vm);
        cfg.apply_config_file(&self.vm.bootpath.join("aurora.cfg"));
        cfg.apply_config_file(&self.start_dir.join("aurora.cfg"));
        self.config = cfg;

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
        self.host.print_cfg.device = self.config.prt_dev.clone();
        if self.config.prt_pag > 0 {
            self.host.print_cfg.page_lines = self.config.prt_pag;
        }
        self.host.print_cfg.line_spacing = self.config.prt_space.max(1);
        self.host.print_cfg.copies = self.config.prt_cop.max(1);
        self.host.print_cfg.init_seq = self.config.prt_ini.clone();
        self.host.print_cfg.top_margin = self.config.prt_top;
        self.host.print_cfg.bottom_margin = self.config.prt_bot;
        self.host.print_cfg.left_margin = self.config.prt_left;
        self.host.print_cfg.right_margin = self.config.prt_right;
        if !self.config.prt_opt.is_empty() {
            self.host.print_cfg.options = self.config.prt_opt.clone();
        }
        if let Some(bg) = self.config.vid_str.chars().next() {
            self.host.wm.bg_char = bg;
        }
        self.translations = load_translation_table(&self.vm.bootpath, &self.start_dir);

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
        let edit_bar_ok = self.host.wm.edit_menubar.is_some();
        let fmgr_bar_ok = self.host.wm.fmgr_menubar.is_some();
        for &wid in &self.host.wm.z_order_ids().to_vec() {
            if let Some(w) = self.host.wm.get_mut(wid) {
                w.has_border = has_b;
                w.border = bstyle;
                w.highlight_modified = self.config.mod_line_high;
                w.highlight_cursor_line = self.config.cur_high;
                w.eot_string = eot_str.clone();
                w.show_tab_glyph = show_tab;
                match w.kind {
                    WindowKind::Edit => w.apply_style_flags(&self.config.edit_style, edit_bar_ok),
                    WindowKind::FileManager => {
                        w.apply_style_flags(&self.config.fmgr_style, fmgr_bar_ok)
                    }
                    _ => {}
                }
            }
        }
        let tw = self.config.tab_width.max(1);
        let bids = self.vm.buffers.buf_ids().to_vec();
        for bid in bids {
            if let Some(b) = self.vm.buffers.get_mut(bid) {
                b.tab_width = tw;
            }
        }
        self.refresh_all_fmgr_formatting();

        if reloaded_main {
            self.set_status("Reloaded MAIN.AML & configuration");
        } else {
            self.set_status("Reloaded aurora.cfg & TRAN.AML");
        }
    }

    /// Disegna l'intero schermo 1-a-1 con le schermate Aurora/32:
    /// - Finestre MDI full-screen (Row 0 = Title & Live Status Bar, nessun bordo laterale quando massimizzate)
    /// - Menu bar + pulldown menu con ombra nera (`file.png`, `windows.png`, `mark.png`)
    /// - Popup modal (`macro.png`)
    /// - Floating centered Prompt Dialog Box (`alt+e.png`, `open binary.png`).
    pub fn render(&mut self) {
        if let Some(dv) = &mut self.diff_view {
            render_diff_view(&mut self.host.screen, dv, &self.host.wm.palette);
            return;
        }

        // Dispatch live AML `<paint>` / `<status>` callbacks for windows opted in via `windowflag "+p/+s"`
        let event_wins: Vec<(WinId, String, bool, bool)> = self
            .host
            .wm
            .z_order_ids()
            .iter()
            .filter_map(|&wid| {
                let w = self.host.wm.get(wid)?;
                if w.visible && (w.flag_paint_event || w.flag_status_event) {
                    Some((wid, w.event_obj.clone(), w.flag_paint_event, w.flag_status_event))
                } else {
                    None
                }
            })
            .collect();
        if !event_wins.is_empty() {
            let prev_target = self.host.target_win;
            for (wid, obj, do_paint, do_status) in event_wins {
                self.host.target_win = Some(wid);
                if do_paint {
                    let _ = self.vm.invoke_on_object(&obj, "<paint>", vec![], &mut self.host);
                }
                if do_status {
                    let _ = self.vm.invoke_on_object(&obj, "<status>", vec![], &mut self.host);
                }
            }
            self.host.target_win = prev_target;
        }

        // Sincronizza flag modalità `T A U` / `REC` / `L1` / `LG` / `H` / `W` / `L` / `B` / `M` / `S` / `V` sulla finestra Edit attiva
        if let Some(top) = self.host.wm.top_window() {
            let is_large = self
                .host
                .wm
                .get(top)
                .and_then(|w| w.buf_id)
                .and_then(|bid| self.vm.buffers.get(bid))
                .is_some_and(|b| b.large_file_mode);
            if let Some(w) = self.host.wm.get_mut(top)
                && w.kind == WindowKind::Edit
            {
                let mut prefix = String::new();
                if is_large {
                    prefix.push_str("LG ");
                }
                if let Some(ld) = self.line_draw.flag_label() {
                    prefix.push_str(ld);
                    prefix.push(' ');
                }
                if self.recording_macro {
                    prefix.push_str("R ");
                }
                if self.custom_status_enabled {
                    prefix.push_str(&format!("[{}] ", self.key_style.name()));
                }
                w.mode_flags = w.settings.format_mode_flags(&prefix);
                w.win_clock = if self.win_clock_enabled {
                    Some(current_hhmm())
                } else {
                    None
                };
            }
        }

        if let Some(bg) = self.config.vid_str.chars().next() {
            self.host.wm.bg_char = bg;
        }
        let vm = &self.vm;
        let builtins = &self.builtin_syntaxes;
        self.host.wm.render(&mut self.host.screen, &vm.buffers, &|name| {
            vm.objects
                .get(name)
                .and_then(|o| o.syntax.as_ref())
                .or_else(|| builtins.get(name))
        });

        if self.prompt.is_none() && self.popup.is_none() && self.form_dialog.is_none() {
            self.modal_offset = (0, 0);
            self.modal_drag_grab = None;
        }

        if let Some(pr) = &self.prompt {
            let title = match pr.kind {
                PromptKind::IncrementalSearch => "Incremental Search",
                _ => "Prompt",
            };
            render_prompt_dialog_styled_at(
                &mut self.host.screen,
                title,
                &pr.label,
                &pr.input,
                pr.cursor,
                self.config.prompt_style,
                &self.host.wm.palette,
                self.modal_offset,
            );
        }

        if let Some(pop) = &mut self.popup {
            render_popup_list_at(
                &mut self.host.screen,
                &mut pop.list,
                &self.host.wm.palette,
                self.modal_offset,
            );
        }

        if let Some(form) = &self.form_dialog {
            render_form_dialog_at(
                &mut self.host.screen,
                form,
                &self.host.wm.palette,
                self.modal_offset,
            );
        }

        if let Some(chart) = &self.ascii_chart {
            render_ascii_chart(&mut self.host.screen, chart, &self.host.wm.palette);
        }

        if let Some(cf) = &self.confirm {
            let lbls: Vec<&str> = cf.buttons.iter().map(|s| s.as_str()).collect();
            render_confirm_dialog_buttons(
                &mut self.host.screen,
                &cf.title,
                &cf.message,
                &lbls,
                cf.selected_btn,
                &self.host.wm.palette,
            );
        }

        if let Some(tool) = &self.active_tool {
            tool.render(&mut self.host.screen, &self.host.wm.palette);
        }
    }

    pub(super) fn resize_all_maximized_windows(&mut self) {
        let rect = self.desktop_rect();
        let ids: Vec<WinId> = self.host.wm.z_order_ids().to_vec();
        for id in ids {
            if let Some(w) = self.host.wm.get_mut(id)
                && w.maximized {
                    w.rect = rect;
                    w.resize_video_surface();
                }
        }
    }

    /// Avvia il loop interattivo reale sul terminale (Windows / Linux / macOS).
    pub fn run_interactive(&mut self) -> Result<()> {
        let raw = std::rc::Rc::new(std::cell::RefCell::new(RawTerminal::enter()?));
        let (cols, rows) = raw.borrow().size();
        self.host.screen.resize(cols, rows);
        self.resize_all_maximized_windows();

        let backend = std::rc::Rc::new(std::cell::RefCell::new(AnsiTerminalBackend::new(cols, rows)));
        backend.borrow_mut().enter()?;
        let _ = backend.borrow_mut().set_title("Aurora-RS (Aurora/32 v3.3)");

        let raw_cb = std::rc::Rc::clone(&raw);
        let backend_cb = std::rc::Rc::clone(&backend);
        self.host.modal_driver = Some(Box::new(move |screen| {
            let diffs = screen.compute_diff();
            let _ = backend_cb.borrow_mut().present(&diffs, screen.cursor_pos);
            raw_cb.borrow_mut().read_event().ok()
        }));

        let loop_res = loop {
            self.render();
            let diffs = self.host.screen.compute_diff();
            if let Err(e) = backend.borrow_mut().present(&diffs, self.host.screen.cursor_pos) {
                break Err(e);
            }
            if self.should_quit {
                break Ok(());
            }
            match raw.borrow_mut().read_event() {
                Ok(ev) => {
                    self.handle_event(ev);
                    self.vm.poll_timers_and_queue(&mut self.host);
                    if self.last_watch_check.elapsed() >= Duration::from_secs(1) {
                        self.last_watch_check = Instant::now();
                        self.check_external_file_changes();
                        if !self.check_alarms_at(&current_hhmm()).is_empty() {
                            let _ = std::io::Write::write_all(&mut std::io::stdout(), b"\x07");
                        }
                    }
                    let autosave_secs = if self.config.auto_save_secs > 0 {
                        self.config.auto_save_secs
                    } else {
                        self.config.auto_save_mins * 60
                    };
                    if autosave_secs > 0
                        && self.last_autosave.elapsed() >= Duration::from_secs(autosave_secs)
                    {
                        self.last_autosave = Instant::now();
                        self.save_all_modified_buffers();
                    }
                }
                Err(e) => break Err(e),
            }
        };

        self.host.modal_driver = None;
        let _ = backend.borrow_mut().leave();
        if self.config.save_history && !self.prompt_history.is_empty() {
            let _ = save_prompt_history_file(&self.prompt_history, &self.start_dir.join("aurora.hst"));
        }
        if self.config.save_mac && (!self.recorded_macro.is_empty() || !self.key_assigned_macros.is_empty()) {
            let _ = save_key_macros_file(
                &self.recorded_macro,
                &self.key_assigned_macros,
                &self.start_dir.join("aurora.mac"),
            );
        }
        loop_res
    }
}

fn leading_whitespace(s: &str) -> String {
    s.chars().take_while(|c| *c == ' ' || *c == '\t').collect()
}

fn load_editor_config_from_vm(vm: &AmlVm) -> EditorConfig {
    let mut cfg = EditorConfig::default();
    let get_s = |name: &str| vm.lookup_obj_var("a", name).map(|v| v.to_aml_string());
    let get_i = |name: &str| vm.lookup_obj_var("a", name).map(|v| v.to_int());
    let get_b = |name: &str| vm.lookup_obj_var("a", name).map(|v| v.is_truthy());

    if let Some(s) = get_s("DefaultSet")
        && !s.is_empty()
    {
        cfg.default_set = s.to_ascii_lowercase();
    }
    if let Some(n) = get_i("LMargin")
        && n >= 1
    {
        cfg.lmargin = n as usize;
    }
    if let Some(n) = get_i("RMargin")
        && n >= 10
    {
        cfg.rmargin = n as usize;
    }
    if let Some(n) = get_i("TabWidth")
        && n >= 1
    {
        cfg.tab_width = n as usize;
    }
    if let Some(s) = get_s("VarTabs") {
        let v = EditorConfig::parse_var_tabs(&s);
        if !v.is_empty() {
            cfg.var_tabs = v;
        }
    }
    if let Some(s) = get_s("TabOpt") {
        cfg.tab_opt = s.to_ascii_lowercase();
    }
    if let Some(s) = get_s("FormatOpt") {
        cfg.format_opt = s.to_ascii_lowercase();
    }
    if let Some(s) = get_s("SaveOpt") {
        cfg.save_opt = s.to_ascii_lowercase();
    }
    if let Some(s) = get_s("BackupDir") {
        cfg.backup_dir = s;
    }
    if let Some(s) = get_s("BackupExt")
        && !s.is_empty()
    {
        cfg.backup_ext = s;
    }
    if let Some(n) = get_i("AutoSave")
        && n >= 0
    {
        cfg.auto_save_mins = n as u64;
    }
    if let Some(n) = get_i("BinaryLength")
        && n >= 1
    {
        cfg.binary_length = n as usize;
    }
    if let Some(b) = get_b("DelJoin") {
        cfg.del_join = b;
    }
    if let Some(b) = get_b("BakJoin") {
        cfg.bak_join = b;
    }
    if let Some(n) = get_i("UndoSize")
        && n >= 16
    {
        cfg.undo_size = n as usize;
    }
    if let Some(s) = get_s("ClipName")
        && !s.is_empty()
    {
        cfg.clip_name = s;
    }
    if let Some(s) = get_s("FoldSign")
        && !s.is_empty()
    {
        cfg.fold_sign = s;
    }
    if let Some(s) = get_s("PromptStyle")
        && let Some(c) = s.chars().next()
    {
        cfg.prompt_style = c.to_ascii_lowercase();
    }
    if let Some(n) = get_i("HistSize")
        && n >= 4
    {
        cfg.hist_size = n as usize;
    }
    if let Some(b) = get_b("SaveHistory") {
        cfg.save_history = b;
    }
    if let Some(b) = get_b("SavePosition") {
        cfg.save_position = b;
    }
    if let Some(s) = get_s("FmgrSort")
        && let Some(c) = s.chars().next()
    {
        cfg.fmgr_sort = c.to_ascii_lowercase();
    }
    if let Some(b) = get_b("ConDel") {
        cfg.con_del = b;
    }
    if let Some(b) = get_b("ConRpl") {
        cfg.con_rpl = b;
    }
    if let Some(s) = get_s("DateOpt")
        && !s.is_empty()
    {
        cfg.date_opt = s.to_ascii_lowercase();
    }
    if let Some(s) = get_s("DateSep")
        && let Some(c) = s.chars().next()
    {
        cfg.date_sep = c;
    }
    if let Some(s) = get_s("TimeOpt")
        && !s.is_empty()
    {
        cfg.time_opt = s.to_ascii_lowercase();
    }
    if let Some(s) = get_s("TimeSep")
        && let Some(c) = s.chars().next()
    {
        cfg.time_sep = c;
    }
    if let Some(s) = get_s("DefExt")
        && !s.trim().is_empty()
    {
        cfg.def_ext = s;
    }
    if let Some(n) = get_i("Language")
        && (1..=11).contains(&n)
    {
        cfg.language = n as u8;
    }
    if let Some(s) = get_s("LDateOpt")
        && !s.trim().is_empty()
    {
        cfg.ldate_opt = s;
    }
    if let Some(s) = get_s("BootOpt")
        && let Some(c) = s.chars().next()
    {
        cfg.boot_opt = c.to_ascii_lowercase();
    }
    if let Some(s) = get_s("MouMarkD")
        && let Some(c) = s.chars().next()
    {
        cfg.mou_mark_d = c.to_ascii_lowercase();
    }
    if let Some(b) = get_b("SaveMac") {
        cfg.save_mac = b;
    }
    if let Some(n) = get_i("TruncLength")
        && n >= 0
    {
        cfg.trunc_length = n as usize;
    }
    if let Some(s) = get_s("EOTLine")
        && !s.is_empty()
    {
        cfg.eot_line = s;
    }
    if let Some(s) = get_s("LineDlm")
        && !s.trim().is_empty()
    {
        cfg.line_dlm = s.trim().to_ascii_uppercase();
    }
    if let Some(s) = get_s("NameStyle")
        && let Some(c) = s.chars().next()
    {
        cfg.name_style = c.to_ascii_lowercase();
    }
    if let Some(s) = get_s("OpenOpt")
        && let Some(c) = s.chars().next()
    {
        cfg.open_opt = c.to_ascii_lowercase();
    }
    if let Some(s) = get_s("EnterIns")
        && let Some(c) = s.chars().next()
    {
        cfg.enter_ins = c.to_ascii_lowercase();
    }
    if let Some(s) = get_s("EnterOvl")
        && let Some(c) = s.chars().next()
    {
        cfg.enter_ovl = c.to_ascii_lowercase();
    }
    if let Some(b) = get_b("InsAbove") {
        cfg.ins_above = b;
    }
    if let Some(b) = get_b("BakOvl") {
        cfg.bak_ovl = b;
    }
    if let Some(b) = get_b("CopyLine") {
        cfg.copy_line = b;
    }
    if let Some(b) = get_b("DelLine") {
        cfg.del_line = b;
    }
    if let Some(b) = get_b("ClipLine") {
        cfg.clip_line = b;
    }
    if let Some(b) = get_b("CurHigh") {
        cfg.cur_high = b;
    }
    if let Some(b) = get_b("MultCopy") {
        cfg.mult_copy = b;
    }
    if let Some(b) = get_b("ExitOpen") {
        cfg.exit_open = b;
    }
    if let Some(b) = get_b("ConTch") {
        cfg.con_tch = b;
    }
    if let Some(s) = get_s("FmgrOpt")
        && !s.trim().is_empty()
    {
        cfg.fmgr_opt = s.trim().to_ascii_lowercase();
    }
    if let Some(b) = get_b("FmgrQuit") {
        cfg.fmgr_quit = b;
    }
    if let Some(s) = get_s("ThousandSep")
        && let Some(c) = s.chars().next()
    {
        cfg.thousand_sep = c;
    }
    if let Some(s) = get_s("MouMark")
        && let Some(c) = s.chars().next()
    {
        cfg.mou_mark = c.to_ascii_lowercase();
    }
    if let Some(s) = get_s("WinBorder")
        && let Some(c) = s.chars().next()
    {
        cfg.win_border = c.to_ascii_lowercase();
    }
    if let Some(s) = get_s("SearchOpt") {
        cfg.search_opt = s.to_ascii_lowercase();
    }
    if let Some(s) = get_s("ReplaceOpt") {
        cfg.replace_opt = s.to_ascii_lowercase();
    }
    if let Some(s) = get_s("SortOpt") {
        cfg.sort_opt = s.to_ascii_lowercase();
    }
    if let Some(n) = get_i("LineStyle")
        && (0..=4).contains(&n)
    {
        cfg.line_style = n as u8;
    }
    if let Some(s) = get_s("VidStr") {
        cfg.vid_str = s;
    }
    if let Some(b) = get_b("SaveDialog") {
        cfg.save_dialog = b;
    }
    if let Some(s) = get_s("EditStyle")
        && !s.is_empty()
    {
        cfg.edit_style = s.to_ascii_lowercase();
    }
    if let Some(s) = get_s("FmgrStyle")
        && !s.is_empty()
    {
        cfg.fmgr_style = s.to_ascii_lowercase();
    }
    if let Some(n) = get_i("AutoSave")
        && n >= 0
    {
        cfg.auto_save_secs = n as u64;
    }
    if let Some(s) = get_s("PrtDev")
        && !s.is_empty()
    {
        cfg.prt_dev = s;
    }
    if let Some(n) = get_i("PrtPag")
        && n >= 0
    {
        cfg.prt_pag = n as usize;
    }
    if let Some(n) = get_i("PrtSpace")
        && n >= 1
    {
        cfg.prt_space = n as usize;
    }
    if let Some(n) = get_i("PrtCop")
        && n >= 1
    {
        cfg.prt_cop = n as usize;
    }
    if let Some(s) = get_s("PrtIni") {
        cfg.prt_ini = s;
    }
    if let Some(n) = get_i("PrtTop")
        && n >= 0
    {
        cfg.prt_top = n as usize;
    }
    if let Some(n) = get_i("PrtBot")
        && n >= 0
    {
        cfg.prt_bot = n as usize;
    }
    if let Some(n) = get_i("PrtLeft")
        && n >= 0
    {
        cfg.prt_left = n as usize;
    }
    if let Some(n) = get_i("PrtRight")
        && n >= 0
    {
        cfg.prt_right = n as usize;
    }
    if let Some(s) = get_s("PrtOpt") {
        cfg.prt_opt = s.to_ascii_lowercase();
    }
    cfg
}

pub fn runtime_to_ui_menu(name: &str, items: &[RuntimeMenuItem]) -> UiMenu {
    let ui_items = items
        .iter()
        .enumerate()
        .map(|(idx, it)| UiMenuItem::new(it.label.clone(), it.submenu.clone(), idx))
        .collect();
    UiMenu::new(name, ui_items)
}

pub fn sync_vm_to_tui(vm: &AmlVm, wm: &mut WindowManager) {
    wm.set_palette(vm.palette.clone());
    if let Some(bar1) = vm
        .objects
        .get("edit")
        .and_then(|o| o.menubars.get("__bar_1"))
        .or_else(|| vm.objects.get("a").and_then(|o| o.menubars.get("__bar_1")))
    {
        wm.edit_menubar = Some(runtime_to_ui_menu("__bar_1", bar1));
    }
    if let Some(fbar1) = vm.objects.get("fmgr").and_then(|o| o.menubars.get("__bar_1")) {
        wm.fmgr_menubar = Some(runtime_to_ui_menu("__bar_1", fbar1));
    }
    // Start with the complete reconstructed default menus, then merge/override any loaded from MENU.AML
    wm.menus = default_menus();
    for obj in vm.objects.values() {
        for (mname, mitems) in &obj.menus {
            let mut ui = runtime_to_ui_menu(mname, mitems);
            // Preserve Aurora-RS extended items when external MENU.AML overrides built-in menus (M10 P0 fix!)
            let append_if_missing = |menu: &mut UiMenu, needle: &str, label: &str| {
                let exists = menu
                    .items
                    .iter()
                    .any(|it| it.parsed.display.to_ascii_lowercase().contains(needle));
                if !exists {
                    let idx = menu.items.len();
                    menu.items.push(UiMenuItem::new(label, None, idx));
                }
            };
            match mname.as_str() {
                "editFile" => {
                    append_if_missing(&mut ui, "open word at cursor", " Open &Word at Cursor           ");
                    append_if_missing(&mut ui, "compare files", " Com&pare Files..               ");
                    append_if_missing(&mut ui, "git diff", " Git &Diff                      ");
                    append_if_missing(&mut ui, "git blame", " Git &Blame                     ");
                }
                "editBlock" => {
                    append_if_missing(&mut ui, "quote", " &Quote           <ctrl k><q>  ");
                }
                "editEdit" => {
                    append_if_missing(&mut ui, "join fixed", " Join Fi&xed                     ");
                    append_if_missing(&mut ui, "toggle word case", " Toggle Word &Case   <ctrl k><w> ");
                    append_if_missing(&mut ui, "complete word", " Complete W&ord     <ctrl space> ");
                    append_if_missing(&mut ui, "repeat keys", " &Repeat Keys..         <alt f5> ");
                }
                "editWindow" => {
                    append_if_missing(&mut ui, "ruler", " &Ruler                        ");
                }
                "editSet" => {
                    append_if_missing(&mut ui, "syntax language", " Syntax &Language..              ");
                    append_if_missing(&mut ui, "autosave interval", " Auto&Save Interval..            ");
                    append_if_missing(&mut ui, "edit translations", " Edit &Translations..            ");
                    append_if_missing(&mut ui, "color palette", " Color &Palette..                ");
                }
                "fmgrSet" => {
                    append_if_missing(&mut ui, "color palette", " Color &Palette..                ");
                }
                "editMacro" => {
                    append_if_missing(&mut ui, "clear history", " Clear &History                 ");
                }
                "editClip" => {
                    append_if_missing(&mut ui, "clipboard viewer", " Clipboard &Viewer..                   ");
                }
                "editHelp" => {
                    for (idx, it) in ui.items.iter_mut().enumerate() {
                        if it.parsed.display.to_ascii_lowercase().contains("ordering information") {
                            *it = UiMenuItem::new(" &Info                                    ", None, idx);
                        }
                    }
                }
                "fmgrCommand" => {
                    append_if_missing(&mut ui, "compare marked", " Com&pare Marked Files          ");
                }
                _ => {}
            }
            wm.menus.insert(mname.clone(), ui);
        }
    }
}

#[cfg(test)]
pub fn key(aml_name: &str) -> InputEvent {
    InputEvent::Key {
        aml_name: aml_name.to_string(),
        ch: None,
    }
}

#[cfg(test)]
pub fn ch_key(c: char) -> InputEvent {
    InputEvent::Key {
        aml_name: format!("<{c}>"),
        ch: Some(c),
    }
}
