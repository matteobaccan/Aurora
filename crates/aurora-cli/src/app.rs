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
    CFG_SEC_INTNL, CFG_SEC_MOUSE_PROMPT, CFG_SEC_SAVING, apply_config_section_dialog,
    build_config_section_dialog, config_hub_entries, lookup_aml_word_help,
};
use crate::extras::{
    FileStamp, SessionState, SessionWindow, TranslationTable, complete_path,
    extract_error_location, file_stamp, format_datetime_stamp, load_key_macros_file,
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
    CalcPadState, CalendarState, ColorChartState, EditorKeyStyle, InteractiveTool, KeyCodesState,
    StopwatchState, ToolOutcome, ZapEmState, beauty_code_clipper, capital_buffer,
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
    FormKind, HeadlessBackend, InputEvent, PopupEntry, PopupList, PromptHit, RawTerminal, Rect,
    TerminalBackend, UiMenu, UiMenuItem, VirtualScreen, WindowKind, WindowManager, WindowRegion,
    default_menus, get_system_clipboard, hit_test_confirm_dialog, hit_test_form_dialog,
    hit_test_popup_list, hit_test_prompt_dialog, render_ascii_chart, render_confirm_dialog_buttons,
    render_diff_view, render_form_dialog, render_popup_list, render_prompt_dialog_styled,
    set_system_clipboard,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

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

pub struct TuiHost {
    pub screen: VirtualScreen,
    pub wm: WindowManager,
    pub messages: Vec<String>,
    pub headless: HeadlessBackend,
    pub fallback_clipboard: String,
    pub use_os_clipboard: bool,
    pub print_cfg: PrintConfig,
    pub target_win: Option<WinId>,
    pub pan_x: i32,
    pub pan_y: i32,
    /// Draft AML Dialog Builder (`dialog`/`field`/`groupbox`/`showdialog`).
    pub aml_dlg_draft: Option<FormDialog>,
    pub pending_aml_dialog: Option<FormDialog>,
    pub last_dialog_values: Vec<String>,
}

impl TuiHost {
    pub fn new(cols: u16, rows: u16) -> Self {
        Self {
            screen: VirtualScreen::new(cols, rows),
            wm: WindowManager::new(),
            messages: Vec::new(),
            headless: HeadlessBackend::new(cols, rows),
            fallback_clipboard: String::new(),
            use_os_clipboard: true,
            print_cfg: PrintConfig::default(),
            target_win: None,
            pan_x: 0,
            pan_y: 0,
            aml_dlg_draft: None,
            pending_aml_dialog: None,
            last_dialog_values: Vec::new(),
        }
    }

    fn effective_win(&self) -> Option<WinId> {
        self.target_win
            .filter(|&w| self.wm.get(w).is_some())
            .or_else(|| self.wm.top_window())
    }
}

impl HostUi for TuiHost {
    fn on_say(&mut self, msg: &str) {
        self.messages.push(msg.to_string());
        if let Some(top) = self.wm.top_window()
            && let Some(w) = self.wm.get_mut(top) {
                w.status_msg = msg.to_string();
            }
    }

    fn on_set_title(&mut self, title: &str) {
        let _ = self.headless.set_title(title);
    }

    fn on_beep(&mut self, _freq: i32, _ms: i32) {
        let _ = self.headless.beep();
    }

    fn vid_cols(&self) -> i32 {
        self.screen.width as i32
    }

    fn vid_rows(&self) -> i32 {
        self.screen.height as i32
    }

    fn get_system_clipboard(&mut self) -> Option<String> {
        if self.use_os_clipboard
            && let Some(s) = get_system_clipboard() {
                return Some(s);
            }
        if !self.fallback_clipboard.is_empty() {
            Some(self.fallback_clipboard.clone())
        } else {
            None
        }
    }

    fn set_system_clipboard(&mut self, text: &str) -> bool {
        self.fallback_clipboard = text.to_string();
        if self.use_os_clipboard {
            set_system_clipboard(text)
        } else {
            true
        }
    }

    fn call_ui_builtin(&mut self, name: &str, args: &[AmlValue]) -> Option<AmlValue> {
        let a_str = |i: usize| args.get(i).map(|v| v.to_aml_string()).unwrap_or_default();
        let a_int = |i: usize| args.get(i).map(|v| v.to_int()).unwrap_or(0);
        let desktop = Rect {
            x1: 0,
            y1: 0,
            x2: (self.screen.width as i32 - 1).max(10),
            y2: (self.screen.height as i32 - 1).max(5),
        };

        let win_arg = |i: usize, this: &TuiHost| -> Option<WinId> {
            args.get(i)
                .map(|v| v.to_int())
                .filter(|&n| n > 0)
                .map(|n| WinId::new(n as u32))
                .or_else(|| this.effective_win())
        };

        match name {
            "createwindow" => {
                let id = self.wm.create_window(desktop);
                self.target_win = Some(id);
                Some(AmlValue::Int(id.as_u32() as i32))
            }
            "destroywindow" => {
                let target = win_arg(0, self);
                let ok = target.is_some_and(|w| self.wm.destroy_window(w));
                if self.target_win == target {
                    self.target_win = self.wm.top_window();
                }
                Some(AmlValue::from_bool(ok))
            }
            "getcurrwin" => Some(AmlValue::Int(
                self.effective_win().map(|w| w.as_u32() as i32).unwrap_or(0),
            )),
            "getbotwin" => Some(AmlValue::Int(
                self.wm.bottom_window().map(|w| w.as_u32() as i32).unwrap_or(0),
            )),
            "getwincount" => Some(AmlValue::Int(self.wm.window_count() as i32)),
            "getnextwin" => Some(AmlValue::Int(
                self.wm.next_window().map(|w| w.as_u32() as i32).unwrap_or(0),
            )),
            "getprevwin" => Some(AmlValue::Int(
                self.wm.prev_window().map(|w| w.as_u32() as i32).unwrap_or(0),
            )),
            "setnextwin" => {
                let cur = self.effective_win();
                let next = WinId::new(a_int(0) as u32);
                let ok = cur.is_some_and(|c| self.wm.set_next_win(c, next));
                Some(AmlValue::from_bool(ok))
            }
            "setprevwin" => {
                let cur = self.effective_win();
                let prev = WinId::new(a_int(0) as u32);
                let ok = cur.is_some_and(|c| self.wm.set_prev_win(c, prev));
                Some(AmlValue::from_bool(ok))
            }
            "gotowindow" => {
                let id = WinId::new(a_int(0) as u32);
                let bring = args.get(1).is_some_and(|v| v.is_truthy());
                if self.wm.get(id).is_some() {
                    self.target_win = Some(id);
                    if bring {
                        self.wm.bring_to_front(id);
                    }
                    Some(AmlValue::Int(1))
                } else {
                    Some(AmlValue::Int(0))
                }
            }
            "window?" => {
                let id = WinId::new(a_int(0) as u32);
                Some(AmlValue::from_bool(self.wm.get(id).is_some()))
            }
            "frame?" => {
                let id = win_arg(0, self);
                let has_frame = id
                    .and_then(|w| self.wm.get(w))
                    .is_some_and(|w| !w.maximized && w.has_border);
                Some(AmlValue::from_bool(has_frame))
            }
            "getborder" => {
                let has = win_arg(0, self)
                    .and_then(|w| self.wm.get(w))
                    .is_some_and(|w| w.has_border);
                Some(AmlValue::Str(if has { "1".into() } else { String::new() }))
            }
            "getparent" => {
                let p = win_arg(0, self)
                    .and_then(|w| self.wm.get(w))
                    .and_then(|w| w.parent)
                    .map(|id| id.as_u32() as i32)
                    .unwrap_or(0);
                Some(AmlValue::Int(p))
            }
            "setparent" => {
                let parent_id = a_int(0);
                if let Some(cur) = self.effective_win()
                    && let Some(w) = self.wm.get_mut(cur)
                {
                    w.parent = if parent_id > 0 {
                        Some(WinId::new(parent_id as u32))
                    } else {
                        None
                    };
                }
                Some(AmlValue::Int(1))
            }
            "getchild" => {
                let ch = win_arg(0, self)
                    .and_then(|w| self.wm.children_of(w).into_iter().next())
                    .map(|id| id.as_u32() as i32)
                    .unwrap_or(0);
                Some(AmlValue::Int(ch))
            }
            "getcolor" => {
                let slot = a_int(0).max(1) as usize;
                Some(AmlValue::Int(self.wm.palette.get(slot).0 as i32))
            }
            "getcoord" => {
                let which = a_str(0).to_ascii_lowercase();
                let r = win_arg(1, self)
                    .and_then(|w| self.wm.get(w))
                    .map(|w| w.rect)
                    .unwrap_or(desktop);
                let val = match which.as_str() {
                    "x" | "x1" => r.x1,
                    "y" | "y1" => r.y1,
                    "x2" | "r" => r.x2,
                    "y2" | "b" => r.y2,
                    "w" => r.width(),
                    "h" => r.height(),
                    _ => r.x1,
                };
                Some(AmlValue::Int(val))
            }
            "getwinbuf" => Some(AmlValue::Int(
                win_arg(0, self)
                    .and_then(|w| self.wm.get(w))
                    .and_then(|w| w.buf_id)
                    .map(|b| b.as_u32() as i32)
                    .unwrap_or(0),
            )),
            "getwincurs" => Some(AmlValue::Int(
                win_arg(0, self)
                    .and_then(|w| self.wm.get(w))
                    .and_then(|w| w.cursor_id)
                    .map(|c| c.as_u32() as i32)
                    .unwrap_or(0),
            )),
            "getwinobj" => Some(AmlValue::Str(
                win_arg(0, self)
                    .and_then(|w| self.wm.get(w))
                    .map(|w| w.event_obj.clone())
                    .unwrap_or_default(),
            )),
            "getwinctrl" => Some(AmlValue::Str(
                win_arg(0, self)
                    .and_then(|w| self.wm.get(w))
                    .map(|w| w.title_controls.clone())
                    .unwrap_or_default(),
            )),
            "getwinscr" => Some(AmlValue::Int(
                win_arg(0, self)
                    .and_then(|w| self.wm.get(w))
                    .map(|w| i32::from(w.visible))
                    .unwrap_or(0),
            )),
            "windowflag" => {
                let spec = a_str(0);
                let wid = win_arg(1, self);
                if let Some(id) = wid
                    && let Some(w) = self.wm.get_mut(id)
                {
                    let low = spec.to_ascii_lowercase();
                    if low.contains('?') {
                        let mut out = String::new();
                        if w.settings.hex_view {
                            out.push('h');
                        }
                        if w.flag_paint_event {
                            out.push('p');
                        }
                        if w.flag_status_event {
                            out.push('s');
                        }
                        if w.resizable {
                            out.push('z');
                        }
                        return Some(AmlValue::Str(out));
                    }
                    let mut sign = true;
                    for ch in low.chars() {
                        match ch {
                            '+' => sign = true,
                            '-' => sign = false,
                            'h' => w.settings.hex_view = sign,
                            'p' => w.flag_paint_event = sign,
                            's' => w.flag_status_event = sign,
                            'z' => w.resizable = sign,
                            'm' => w.maximized = sign,
                            _ => {}
                        }
                    }
                    return Some(AmlValue::Int(1));
                }
                Some(AmlValue::Int(0))
            }
            "getregion" => {
                let x = a_int(0);
                let y = a_int(1);
                let code = self
                    .wm
                    .window_at(x, y)
                    .map(|(wid, _)| self.wm.aurora_region_code(wid, x, y))
                    .unwrap_or(0);
                Some(AmlValue::Int(code))
            }
            "virtocol" => {
                let vx = a_int(0);
                let col = self
                    .effective_win()
                    .and_then(|id| self.wm.get(id))
                    .map(|w| w.view_left as i32 + (vx - w.client_rect().x1))
                    .unwrap_or(1)
                    .max(1);
                Some(AmlValue::Int(col))
            }
            "virtorow" => {
                let vy = a_int(0);
                let row = self
                    .effective_win()
                    .and_then(|id| self.wm.get(id))
                    .map(|w| w.view_top as i32 + (vy - w.client_rect().y1))
                    .unwrap_or(1)
                    .max(1);
                Some(AmlValue::Int(row))
            }
            "fillrect" => {
                let x1 = a_int(0);
                let y1 = a_int(1);
                let x2 = a_int(2);
                let y2 = a_int(3);
                let ch = a_str(4).chars().next().unwrap_or(' ');
                let attr = aurora_core::ColorAttr(a_int(5) as u8);
                for yy in y1..=y2 {
                    for xx in x1..=x2 {
                        self.screen.set_cell(xx, yy, ch, attr);
                    }
                }
                Some(AmlValue::Int(1))
            }
            "getattr" => {
                let x = a_int(0).max(0) as u16;
                let y = a_int(1).max(0) as u16;
                let attr = self.screen.get_cell(x, y).map(|c| c.attr.0 as i32).unwrap_or(0);
                Some(AmlValue::Int(attr))
            }
            "getstr" => {
                let len = a_int(0).max(0) as usize;
                let (cx, cy) = self
                    .effective_win()
                    .and_then(|id| self.wm.get(id))
                    .map(|w| (w.rect.x1 + w.video_cursor.0 as i32, w.rect.y1 + w.video_cursor.1 as i32))
                    .unwrap_or((0, 0));
                let mut s = String::new();
                for dx in 0..len {
                    if let Some(cell) = self.screen.get_cell((cx + dx as i32) as u16, cy as u16) {
                        s.push(cell.ch);
                    }
                }
                Some(AmlValue::Str(s))
            }
            "pan" => {
                self.pan_x += a_int(0);
                self.pan_y += a_int(1);
                Some(AmlValue::Int(1))
            }
            "panto" => {
                self.pan_x = a_int(0);
                self.pan_y = a_int(1);
                Some(AmlValue::Int(1))
            }
            "settitle" => {
                if let Some(top) = self.effective_win()
                    && let Some(w) = self.wm.get_mut(top) {
                        w.title = a_str(0);
                    }
                Some(AmlValue::Int(1))
            }
            "gettitle" => Some(AmlValue::Str(
                self.effective_win()
                    .and_then(|id| self.wm.get(id))
                    .map(|w| w.title.clone())
                    .unwrap_or_default(),
            )),
            "tilewindow" => {
                let opt = a_str(0).to_ascii_lowercase();
                if opt.contains('c') {
                    self.wm.cascade(desktop);
                } else {
                    self.wm.tile(desktop, !opt.contains('v'));
                }
                Some(AmlValue::Int(1))
            }
            "sizewindow" => {
                if let Some(top) = self.effective_win()
                    && let Some(w) = self.wm.get_mut(top)
                        && args.len() >= 4 {
                            w.rect = Rect {
                                x1: a_int(0),
                                y1: a_int(1),
                                x2: a_int(2),
                                y2: a_int(3),
                            };
                            w.resize_video_surface();
                        }
                Some(AmlValue::Int(1))
            }
            "movewindow" => {
                if let Some(top) = self.effective_win()
                    && let Some(w) = self.wm.get_mut(top) {
                        let dx = a_int(0) - w.rect.x1;
                        let dy = a_int(1) - w.rect.y1;
                        w.rect.x1 += dx;
                        w.rect.x2 += dx;
                        w.rect.y1 += dy;
                        w.rect.y2 += dy;
                    }
                Some(AmlValue::Int(1))
            }
            "hidewindow" => {
                if let Some(top) = self.effective_win()
                    && let Some(w) = self.wm.get_mut(top) {
                        w.visible = false;
                    }
                Some(AmlValue::Int(1))
            }
            "showwindow" => {
                if let Some(top) = self.effective_win()
                    && let Some(w) = self.wm.get_mut(top) {
                        w.visible = true;
                    }
                Some(AmlValue::Int(1))
            }
            "eotstring" => {
                if let Some(top) = self.effective_win()
                    && let Some(w) = self.wm.get_mut(top) {
                        w.eot_string = a_str(0);
                    }
                Some(AmlValue::Int(1))
            }
            "getviewtop" => Some(AmlValue::Int(
                self.effective_win().and_then(|id| self.wm.get(id)).map(|w| w.view_top as i32).unwrap_or(1),
            )),
            "getviewleft" => Some(AmlValue::Int(
                self.effective_win().and_then(|id| self.wm.get(id)).map(|w| w.view_left as i32).unwrap_or(1),
            )),
            "getviewrows" => Some(AmlValue::Int(
                self.effective_win().and_then(|id| self.wm.get(id)).map(|w| w.client_rect().height()).unwrap_or(20),
            )),
            "getviewcols" => Some(AmlValue::Int(
                self.effective_win().and_then(|id| self.wm.get(id)).map(|w| w.client_rect().width()).unwrap_or(78),
            )),
            "getviewbot" => Some(AmlValue::Int(
                self.effective_win()
                    .and_then(|id| self.wm.get(id))
                    .map(|w| w.view_top as i32 + w.client_rect().height() - 1)
                    .unwrap_or(20),
            )),
            "getviewright" => Some(AmlValue::Int(
                self.effective_win()
                    .and_then(|id| self.wm.get(id))
                    .map(|w| w.view_left as i32 + w.client_rect().width() - 1)
                    .unwrap_or(78),
            )),
            "scrollrow" | "rollrow" | "adjustrow" => {
                let d = a_int(0) as isize;
                if let Some(top) = self.effective_win()
                    && let Some(w) = self.wm.get_mut(top)
                {
                    if name == "scrollrow" && args.len() >= 2 && a_int(1) != 0 {
                        w.view_top = a_int(0).max(1) as usize;
                    } else {
                        w.view_top = (w.view_top as isize + d).max(1) as usize;
                    }
                }
                Some(AmlValue::Int(1))
            }
            "scrollcol" | "rollcol" | "adjustcol" => {
                let d = a_int(0) as isize;
                if let Some(top) = self.effective_win()
                    && let Some(w) = self.wm.get_mut(top)
                {
                    if name == "scrollcol" && args.len() >= 2 && a_int(1) != 0 {
                        w.view_left = a_int(0).max(1) as usize;
                    } else {
                        w.view_left = (w.view_left as isize + d).max(1) as usize;
                    }
                }
                Some(AmlValue::Int(1))
            }
            "pagedown" => {
                if let Some(top) = self.effective_win()
                    && let Some(w) = self.wm.get_mut(top)
                {
                    let h = w.client_rect().height().max(1) as usize;
                    w.view_top += h;
                }
                Some(AmlValue::Int(1))
            }
            "pageup" => {
                if let Some(top) = self.effective_win()
                    && let Some(w) = self.wm.get_mut(top)
                {
                    let h = w.client_rect().height().max(1) as usize;
                    w.view_top = w.view_top.saturating_sub(h).max(1);
                }
                Some(AmlValue::Int(1))
            }
            "getvidtop" => Some(AmlValue::Int(self.pan_y)),
            "getvidleft" => Some(AmlValue::Int(self.pan_x)),
            "getvidbot" => Some(AmlValue::Int(self.screen.height as i32 - 1)),
            "getvidright" => Some(AmlValue::Int(self.screen.width as i32 - 1)),
            "mono?" => Some(AmlValue::Int(0)),
            "setborder" => {
                if let Some(top) = self.effective_win()
                    && let Some(w) = self.wm.get_mut(top)
                {
                    w.has_border = !a_str(0).is_empty();
                }
                Some(AmlValue::Int(1))
            }
            "setshadow" | "setshadow2" => {
                if let Some(top) = self.effective_win()
                    && let Some(w) = self.wm.get_mut(top)
                {
                    w.has_shadow = args.first().map(|v| v.to_int() != 0).unwrap_or(true);
                }
                Some(AmlValue::Int(1))
            }
            "setwinctrl" => {
                if let Some(top) = self.effective_win()
                    && let Some(w) = self.wm.get_mut(top)
                {
                    w.title_controls = a_str(0);
                }
                Some(AmlValue::Int(1))
            }
            "setwinobj" => {
                if let Some(top) = self.effective_win()
                    && let Some(w) = self.wm.get_mut(top)
                {
                    w.event_obj = a_str(0);
                }
                Some(AmlValue::Int(1))
            }
            "setwincurs" => {
                if let Some(top) = self.effective_win()
                    && let Some(w) = self.wm.get_mut(top)
                {
                    let cid = a_int(0);
                    w.cursor_id = if cid > 0 {
                        Some(aurora_core::CursId::new(cid as u32))
                    } else {
                        None
                    };
                }
                Some(AmlValue::Int(1))
            }
            "printformat" => {
                let s = a_str(0);
                if !s.is_empty() {
                    self.print_cfg.options = s;
                }
                Some(AmlValue::Int(1))
            }
            "showcursor" | "hidecursor" | "hilite" | "setframe" | "setcolor"
            | "videoborder" | "setvideo" | "setdisplay" | "showentry" => {
                Some(AmlValue::Int(1))
            }
            "gotoxy" => {
                if let Some(top) = self.effective_win()
                    && let Some(w) = self.wm.get_mut(top) {
                        w.video_cursor = (a_int(0).max(0) as u16, a_int(1).max(0) as u16);
                    }
                Some(AmlValue::Int(1))
            }
            "getx" => Some(AmlValue::Int(
                self.effective_win().and_then(|id| self.wm.get(id)).map(|w| w.video_cursor.0 as i32).unwrap_or(0),
            )),
            "gety" => Some(AmlValue::Int(
                self.effective_win().and_then(|id| self.wm.get(id)).map(|w| w.video_cursor.1 as i32).unwrap_or(0),
            )),
            "__dlg_new" => {
                self.aml_dlg_draft = Some(FormDialog {
                    kind: FormKind::AmlCustom,
                    title: a_str(0),
                    fields: Vec::new(),
                    checks: Vec::new(),
                    focus: FormFocus::OkButton,
                });
                Some(AmlValue::Int(1))
            }
            "__dlg_field" => {
                if let Some(d) = &mut self.aml_dlg_draft {
                    d.fields.push(aurora_tui::FormField {
                        label: a_str(0),
                        value: a_str(1),
                    });
                    if d.fields.len() == 1 {
                        d.focus = FormFocus::Field(0);
                    }
                }
                Some(AmlValue::Int(1))
            }
            "__dlg_check" => {
                if let Some(d) = &mut self.aml_dlg_draft {
                    let lbl = a_str(0);
                    let hk = lbl.chars().next().unwrap_or('o').to_ascii_lowercase();
                    d.checks.push(aurora_tui::FormCheck {
                        label: lbl,
                        checked: a_int(1) != 0,
                        hotkey: hk,
                    });
                    if d.fields.is_empty() && d.checks.len() == 1 {
                        d.focus = FormFocus::Check(0);
                    }
                }
                Some(AmlValue::Int(1))
            }
            "__dlg_show" => {
                if let Some(d) = self.aml_dlg_draft.take() {
                    self.last_dialog_values = d.fields.iter().map(|f| f.value.clone()).collect();
                    self.pending_aml_dialog = Some(d);
                }
                Some(AmlValue::Int(1))
            }
            "__dlg_get" => {
                let idx = a_int(0).max(0) as usize;
                let v = self
                    .last_dialog_values
                    .get(idx)
                    .cloned()
                    .unwrap_or_else(|| "Ok".into());
                Some(AmlValue::Str(v))
            }
            "writestr" | "writeline" => {
                let mut s = a_str(0);
                if name == "writeline" {
                    s.push('\n');
                }
                if let Some(top) = self.effective_win()
                    && let Some(w) = self.wm.get_mut(top) {
                        w.video_write_str(&s, None);
                    }
                Some(AmlValue::Int(1))
            }
            _ => None,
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
        sync_vm_to_tui(&vm, &mut host.wm);

        let mut config = load_editor_config_from_vm(&vm);
        // Auto-load persisted `aurora.cfg` from bootpath / start_dir (M15)
        config.apply_config_file(&bootpath.join("aurora.cfg"));
        config.apply_config_file(&start_dir.join("aurora.cfg"));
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
            line_draw: LineDrawStyle::Off,
            search_opts: SearchOptions::from_aml_flags("ix"),
            search_block_only: false,
            search_skip_folds: false,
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
                if spec.project_file && spec.path.is_file() {
                    let _ = app.load_desktop(&spec.path);
                } else if spec.path.is_dir() && !spec.force_edit {
                    app.open_file_manager(&spec.path)?;
                } else {
                    let wid = app.open_edit_file_with_options(&spec.path, spec.binary_len)?;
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

    fn fire_event_hook(&mut self, event: &str, args: Vec<AmlValue>) {
        let obj = self.vm.event_obj.clone();
        let _ = self.vm.invoke_on_object(&obj, event, args, &mut self.host);
    }

    /// Area desktop full-screen (exact match with Aurora/32 maximized screenshots: Row 0 is Title+Status Bar!).
    fn desktop_rect(&self) -> Rect {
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
            win.has_menubar = has_bar;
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
        // Classic `CONFIG.AML` `DefExt` probing for extensionless filenames
        let resolved_owned = self.config.resolve_with_def_ext(path);
        let path = resolved_owned.as_path();

        // Classic `CONFIG.AML` `MultCopy`: when false, focus existing open window for same file!
        if !self.config.mult_copy && path.is_file() {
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

        let bid = if path.is_file() {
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
            win.has_menubar = false; // Exact match with edit.png: menubar hidden until F10 / Alt+<key>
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
    fn resolve_syntax_for_path(&mut self, path: &Path) -> Option<String> {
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

    fn ensure_aml_syntax_loaded(&mut self, obj: &str) -> bool {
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
            if !ws_edit && aml_name == "<ctrl r>" {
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
            if !ws_edit && aml_name == "<ctrl e>" && !self.recording_macro {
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
            if !self.recording_macro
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

    fn push_prompt_history(&mut self, key: &str, val: &str) {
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

    fn handle_popup_key(&mut self, key: &str) {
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
                            self.active_clip_name = entry.payload;
                            self.set_status(&format!("Active clipboard: '{}'", self.active_clip_name));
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

    fn handle_prompt_key(&mut self, key: &str, ch: Option<char>) {
        match key {
            "<esc>" => {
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
            "<grey*>" | "<shift ins>" | "<ctrl v>" => {
                // Paste clipboard into prompt at cursor
                let clip = self
                    .host
                    .get_system_clipboard()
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

    fn open_prompt_history_popup(&mut self, history_key: &str) {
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

    fn submit_prompt(&mut self, pr: PromptState) {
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
                let full = if spec.path.is_absolute() {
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
                if let Ok(wid) = self.open_edit_file_with_options(&full, spec.binary_len) {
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
                    let p = PathBuf::from(&val);
                    let full = if p.is_absolute() { p } else { base_dir.join(p) };
                    self.insert_file_at_cursor(&full);
                }
            }
            PromptKind::RenameBuffer => {
                if !val.is_empty() {
                    let p = PathBuf::from(&val);
                    let full = if p.is_absolute() { p } else { base_dir.join(p) };
                    if let Some(b) = self.vm.buffers.current_mut() {
                        b.name = full.to_string_lossy().to_string();
                        b.changed = true;
                    }
                    if let Some(top) = self.host.wm.top_window()
                        && let Some(w) = self.host.wm.get_mut(top)
                    {
                        w.title = full.to_string_lossy().to_string();
                    }
                    self.set_status(&format!("Buffer renamed to {}", full.display()));
                }
            }
            PromptKind::SaveAs => {
                if !val.is_empty() {
                    let p = PathBuf::from(&val);
                    let full = if p.is_absolute() { p } else { base_dir.join(p) };
                    let cur_name = self
                        .vm
                        .buffers
                        .current()
                        .map(|b| PathBuf::from(&b.name))
                        .unwrap_or_default();
                    if self.config.con_rpl && full.is_file() && full != cur_name {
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
                    let p = PathBuf::from(&val);
                    let full = if p.is_absolute() { p } else { base_dir.join(p) };
                    if self.vm.buffers.current_mark_id().is_none() {
                        self.set_status("No marked block to save");
                    } else if self.config.con_rpl && full.is_file() {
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
                    let p = PathBuf::from(&val);
                    let full = if p.is_absolute() { p } else { base_dir.join(p) };
                    let mark = if block_only {
                        self.vm
                            .buffers
                            .current_mark_id()
                            .and_then(|id| self.vm.buffers.mark(id))
                            .cloned()
                    } else {
                        None
                    };
                    if let Some(b) = self.vm.buffers.current() {
                        let exported = b.export_without_folds(mark.as_ref());
                        match std::fs::write(&full, exported) {
                            Ok(_) => self.set_status(&format!("Exported without folds to {}", full.display())),
                            Err(e) => self.set_status(&format!("Export error: {e}")),
                        }
                    }
                }
            }
            PromptKind::CompareWith => {
                if !val.is_empty() {
                    let right = {
                        let p = PathBuf::from(&val);
                        if p.is_absolute() { p } else { base_dir.join(p) }
                    };
                    if let Some(cur) = self.vm.buffers.current().cloned() {
                        let left_lines: Vec<&str> = cur.lines.iter().map(|l| l.text.as_str()).collect();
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
                    let target = if let Some(rest) = val.strip_prefix('+') {
                        rest.parse::<usize>().ok().map(|d| cur_row.saturating_add(d))
                    } else if let Some(rest) = val.strip_prefix('-') {
                        rest.parse::<usize>().ok().map(|d| cur_row.saturating_sub(d).max(1))
                    } else {
                        val.parse::<usize>().ok()
                    };
                    if let Some(line_num) = target {
                        self.goto_line_in_window(top, line_num);
                        self.set_status(&format!("Line {line_num}"));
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
                                let ch = if t.starts_with('<') && t.ends_with('>') && t.chars().count() == 3 {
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

    fn handle_menu_key(&mut self, key: &str, ch: Option<char>) {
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

    fn execute_menu_action(&mut self, menu_name: &str, item_idx: usize) {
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
                self.form_dialog = Some(FormDialog::sort(false, false, false));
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
            MenuAction::RecompileEditor => {
                let main_aml = self.vm.bootpath.join("MAIN.AML");
                if main_aml.is_file() {
                    match self.vm.eval_file(&main_aml, &mut self.host) {
                        Ok(_) => {
                            sync_vm_to_tui(&self.vm, &mut self.host.wm);
                            self.set_status("Reloaded MAIN.AML configuration");
                        }
                        Err(e) => self.set_status(&format!("Reload error: {e}")),
                    }
                } else {
                    self.set_status("Standalone mode (no external MAIN.AML to recompile)");
                }
            }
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

    fn handle_prefix_chord(&mut self, prefix: &str, key: &str, ch: Option<char>) {
        let low_ch = ch.map(|c| c.to_ascii_lowercase());
        match prefix {
            "<ctrl k>" => match (key, low_ch) {
                (_, Some('f')) | ("<ctrl f>", _) => {
                    self.open_prompt(PromptKind::BlockFill, "Fill block with string:", "", "fill");
                }
                (_, Some('s')) | ("<ctrl s>", _) => {
                    self.open_prompt(PromptKind::SaveBlockAs, "Save marked block to file:", "", "save");
                }
                (_, Some('o')) | ("<ctrl o>", _) => {
                    self.form_dialog = Some(FormDialog::sort(false, false, false));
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
                _ => self.set_status(&format!("Unknown chord <ctrl k>{key}")),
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
                (_, Some('w')) => self.toggle_window_setting('W'),
                (_, Some('x')) => self.toggle_window_setting('X'),
                _ => self.set_status(&format!("Unknown chord <ctrl o>{key}")),
            },
            "<ctrl q>" => match (key, low_ch) {
                (_, Some('b')) => self.goto_block_boundary(true),
                (_, Some('k')) => self.goto_block_boundary(false),
                (_, Some('r')) => self.handle_edit_key("<ctrl pgup>", None),
                (_, Some('c')) => self.handle_edit_key("<ctrl pgdn>", None),
                (_, Some('s')) => self.handle_edit_key("<home>", None),
                (_, Some('d')) => self.handle_edit_key("<end>", None),
                (_, Some('y')) => self.handle_edit_key("<f6>", None),
                (_, Some('p')) => self.handle_normal_key("<ctrl ->", None),
                (_, Some('q')) | ("<ctrl q>", _) => self.start_repkey_capture(),
                _ => self.set_status(&format!("Unknown chord <ctrl q>{key}")),
            },
            _ => {}
        }
    }

    fn enter_kbd_move_size_mode(&mut self) {
        if let Some(top) = self.host.wm.top_window() {
            let desk = self.desktop_rect();
            if self.host.wm.get(top).is_some_and(|w| w.maximized) {
                self.host.wm.toggle_maximize(top, desk);
            }
            self.kbd_move_size_mode = true;
            self.set_status("Move/Size: Arrows=Move  Shift+Arrows=Resize  Enter/Esc=Done");
        }
    }

    fn handle_kbd_move_size_key(&mut self, key: &str) {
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

    fn handle_pan_key(&mut self, key: &str) {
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

    fn handle_normal_key(&mut self, key: &str, ch: Option<char>) {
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

    fn open_menubar(&mut self, bar_index: usize) {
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

    fn handle_fmgr_key(&mut self, key: &str, ch: Option<char>) {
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
                }
            }
        }
        self.ensure_cursor_visible();
    }

    fn fmgr_toggle_mark_at_cursor(&mut self, top: WinId, cid: aurora_core::CursId, max_row: usize) {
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

    fn fmgr_prompt_delete(&mut self, top: WinId, cid: aurora_core::CursId) {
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

    fn fmgr_set_sort(&mut self, sort: FmgrSort) {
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

    fn fmgr_apply_filter(&mut self, filter: Option<String>) {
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

    fn fmgr_execute_copy_or_move(&mut self, targets: &[PathBuf], dest_str: &str, is_move: bool) {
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

    fn fmgr_process_transfer_queue(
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

    fn fmgr_execute_rename(&mut self, source: &Path, new_name: &str) {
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

    fn fmgr_execute_delete(&mut self, targets: &[PathBuf]) {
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

    fn fmgr_execute_mkdir(&mut self, name: &str) {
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

    fn fmgr_enter_dir(&mut self, wid: WinId, dir: &Path) {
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

    fn fmgr_open_file_list(&mut self, path: &Path, replace: bool) {
        let base_dir = self.current_working_dir();
        let Ok(mut fm) = FileManagerState::load(&base_dir, FmgrSort::Name) else {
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

    fn fmgr_edit_file_list(&mut self) {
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

    fn fmgr_show_statistics(&mut self) {
        let Some(top) = self.host.wm.top_window() else { return };
        if let Some(fm) = self.fmgr_windows.get(&top) {
            let report = fm.statistics_report();
            let _ = self.open_readonly_scratch_window("[Directory Statistics]", &report, None);
        }
    }

    fn open_directory_tree_popup(&mut self) {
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

    fn handle_edit_key(&mut self, key: &str, ch: Option<char>) {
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
            | "<shift end>" => {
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
                    let _ = self.vm.buffers.copy_block(mid, bid, pos, false);
                    self.set_status("Block copied");
                } else if self.config.copy_line {
                    // `CONFIG.AML` `CopyLine`: copyblock without mark duplicates current line!
                    if let Some(b) = self.vm.buffers.get_mut(bid) {
                        let line = b.get_text(pos.row, 1, None);
                        b.insert_line_after(pos.row, line);
                    }
                    self.set_status("Line duplicated (CopyLine)");
                }
            }
            "<alt m>" => {
                if let Some(mid) = self.vm.buffers.current_mark_id() {
                    let _ = self.vm.buffers.move_block(mid, bid, pos);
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

    fn try_expand_translation(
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
    fn record_mark_undo(&mut self, bid: aurora_core::BufId, before: Option<aurora_buffer::Mark>) {
        let after = self.vm.buffers.current_mark_for_buf(bid);
        if before != after
            && let Some(b) = self.vm.buffers.get_mut(bid)
        {
            b.undo.record(aurora_buffer::UndoOp::MarkSnapshot { before, after });
        }
    }

    fn handle_mark_toggle(&mut self, bid: aurora_core::BufId, kind: MarkType, pos: Position) {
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

    fn open_window_list_popup(&mut self, action: PopupAction, title: &str) {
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

    fn open_find_occurrences_popup(&mut self, query: &str) {
        let opts = SearchOptions::from_aml_flags("ix");
        let hits = self
            .vm
            .buffers
            .current()
            .and_then(|b| b.find_all(query, opts, None).ok())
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

    fn open_scan_results_popup(&mut self, pattern: &str) {
        let root = self
            .host
            .wm
            .top_window()
            .and_then(|wid| self.fmgr_windows.get(&wid))
            .map(|fm| fm.dir.clone())
            .unwrap_or_else(|| self.start_dir.clone());
        let hits = scan_directory(&root, pattern, "ix", 200);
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

    fn run_shell_capture(&mut self, cmd: &str) {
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

    fn run_goto_match(&mut self) {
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

    fn run_goto_error(&mut self) {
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

    fn handle_mouse(&mut self, event: &str, x: i32, y: i32) {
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
            if event == "<lbutton>"
                && let Some(hit) = hit_test_form_dialog(sw, sh, &form, x, y)
            {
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
            } else if (event == "<lbutton>" || event == "<ldouble>")
                && let Some(idx) = hit_test_popup_list(sw, sh, &pop.list, x, y)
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
                match hit_test_prompt_dialog(sw, sh, x, y) {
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
                // Click sulla riga menubar (y == rect.y1 + 1): apre esattamente la voce cliccata!
                if win.has_menubar && y == win.rect.y1 + 1 {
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
                if win.kind == WindowKind::FileManager
                    && !win.fmgr_drives.is_empty()
                    && y == win.rect.y1
                        + 1
                        + if win.has_menubar { 1 } else { 0 }
                        + if win.has_toolbar { 1 } else { 0 }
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

    fn save_current_buffer(&mut self) {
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
        if let Some(b) = self.vm.buffers.current_mut() {
            if b.readonly {
                return;
            }
            let p = PathBuf::from(&b.name);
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

    fn run_incremental_search(&mut self, query: &str, origin: Option<Position>) {
        if query.is_empty() {
            return;
        }
        self.sync_active_cursor();
        let Some(top) = self.host.wm.top_window() else { return };
        let Some(cid) = self.host.wm.get(top).and_then(|w| w.cursor_id) else { return };
        let start = origin.unwrap_or(Position::new(1, 1));
        let opt = SearchOptions::from_aml_flags("i");
        if let Ok(Some(m)) = self
            .vm
            .buffers
            .current()
            .map(|b| b.find(query, start, opt, None, self.search_skip_folds))
            .transpose()
            .map(|o| o.flatten())
        {
            if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                c.move_to(m.row, m.col);
            }
            self.ensure_cursor_visible();
        }
    }

    fn save_all_modified_buffers(&mut self) {
        let save_opt = self.config.save_opt.clone();
        let backup_dir = self.config.backup_dir.clone();
        let backup_ext = self.config.backup_ext.clone();
        let fold_sign = self.config.fold_sign.clone();
        let ids: Vec<aurora_core::BufId> = self.vm.buffers.buf_ids().to_vec();
        for bid in ids {
            let mut saved_path = None;
            if let Some(b) = self.vm.buffers.get_mut(bid)
                && b.changed && !b.readonly {
                    let p = PathBuf::from(&b.name);
                    if b.save_file_with_opts(&p, false, &backup_dir, &backup_ext, &save_opt, &fold_sign).is_ok() {
                        saved_path = Some(p);
                    }
                }
            if let Some(p) = saved_path
                && let Some(st) = file_stamp(&p)
            {
                self.file_stamps.insert(bid, st);
            }
        }
    }

    fn request_close_active_window(&mut self) {
        if let Some(top) = self.host.wm.top_window()
            && let Some(win) = self.host.wm.get(top)
                && win.kind == WindowKind::Edit
                    && let Some(buf) = win.buf_id.and_then(|bid| self.vm.buffers.get(bid))
                        && buf.changed && !buf.readonly {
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
        self.close_active_window();
    }

    fn request_quit(&mut self) {
        let mut modified_names = Vec::new();
        for &wid in self.host.wm.z_order_ids() {
            if let Some(win) = self.host.wm.get(wid)
                && win.kind == WindowKind::Edit
                    && let Some(buf) = win.buf_id.and_then(|bid| self.vm.buffers.get(bid))
                        && buf.changed && !buf.readonly {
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

    fn handle_confirm_key(&mut self, key: &str, ch: Option<char>) {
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

    fn close_active_window(&mut self) {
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

    fn bring_window_to_front_with_focus(&mut self, wid: WinId) {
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

    fn cycle_window(&mut self) {
        self.fire_event_hook("onkillfocus", vec![]);
        self.host.wm.next_window();
        self.sync_active_cursor();
        self.fire_event_hook("onfocus", vec![]);
    }

    fn set_status(&mut self, msg: &str) {
        self.status_hint = msg.to_string();
        if let Some(top) = self.host.wm.top_window()
            && let Some(w) = self.host.wm.get_mut(top) {
                w.status_msg = msg.to_string();
            }
    }

    fn ensure_cursor_visible(&mut self) {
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

        let vm = &self.vm;
        let builtins = &self.builtin_syntaxes;
        self.host.wm.render(&mut self.host.screen, &vm.buffers, &|name| {
            vm.objects
                .get(name)
                .and_then(|o| o.syntax.as_ref())
                .or_else(|| builtins.get(name))
        });

        if let Some(pr) = &self.prompt {
            let title = match pr.kind {
                PromptKind::IncrementalSearch => "Incremental Search",
                _ => "Prompt",
            };
            render_prompt_dialog_styled(
                &mut self.host.screen,
                title,
                &pr.label,
                &pr.input,
                pr.cursor,
                self.config.prompt_style,
                &self.host.wm.palette,
            );
        }

        if let Some(pop) = &mut self.popup {
            render_popup_list(&mut self.host.screen, &mut pop.list, &self.host.wm.palette);
        }

        if let Some(form) = &self.form_dialog {
            render_form_dialog(&mut self.host.screen, form, &self.host.wm.palette);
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

    fn selected_fmgr_file_path(&self) -> Option<PathBuf> {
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

    fn resize_all_maximized_windows(&mut self) {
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
        let mut raw = RawTerminal::enter()?;
        let (cols, rows) = raw.size();
        self.host.screen.resize(cols, rows);
        self.resize_all_maximized_windows();

        let mut backend = AnsiTerminalBackend::new(cols, rows);
        backend.enter()?;
        let _ = backend.set_title("Aurora-RS (Aurora/32 v3.3)");

        let loop_res = loop {
            self.render();
            let diffs = self.host.screen.compute_diff();
            if let Err(e) = backend.present(&diffs, self.host.screen.cursor_pos) {
                break Err(e);
            }
            if self.should_quit {
                break Ok(());
            }
            match raw.read_event() {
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
                    if self.config.auto_save_mins > 0
                        && self.last_autosave.elapsed() >= Duration::from_secs(self.config.auto_save_mins * 60)
                    {
                        self.last_autosave = Instant::now();
                        self.save_all_modified_buffers();
                    }
                }
                Err(e) => break Err(e),
            }
        };

        let _ = backend.leave();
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

    // -----------------------------------------------------------------------
    // v0.3.0 Interactive Features: Palettes, Form Dialogs, Line Draw, ASCII
    // Chart, Split Windows, Toolbar, F1 Help, Side-by-Side Diff, Watcher, Git
    // -----------------------------------------------------------------------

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

    fn run_toolbar_action(&mut self, action: &str) {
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

    pub fn open_find_dialog(&mut self) {
        self.form_dialog = Some(FormDialog::find(
            &self.last_search,
            self.search_opts.ignore_case,
            self.search_opts.regexp,
            self.search_opts.whole_word,
            self.search_opts.reverse,
            self.search_block_only,
        ));
    }

    pub fn open_replace_dialog(&mut self) {
        self.form_dialog = Some(FormDialog::replace(
            &self.last_search,
            &self.last_replace,
            self.search_opts.ignore_case,
            self.search_opts.regexp,
            self.search_opts.whole_word,
            self.search_block_only,
            true,
        ));
    }

    fn handle_form_key(&mut self, key: &str, ch: Option<char>) {
        let Some(mut form) = self.form_dialog.take() else {
            return;
        };
        match key {
            "<esc>" => {
                // Cancel
            }
            "<tab>" | "<down>" => {
                form.focus_next();
                self.form_dialog = Some(form);
            }
            "<shift tab>" | "<up>" => {
                form.focus_prev();
                self.form_dialog = Some(form);
            }
            "<enter>" => match form.focus {
                FormFocus::CancelButton => {}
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

    fn submit_form_dialog(&mut self, form: FormDialog) {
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
                if sec == CFG_SEC_DELIM && form.checks.first().is_some_and(|c| c.checked) {
                    let le = self.config.default_line_ending();
                    if let Some(b) = self.vm.buffers.current_mut() {
                        b.line_ending = le;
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

    fn continue_interactive_replace(&mut self, pattern: &str, replacement: &str, start: Position) {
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

    fn run_search_with_opts(&mut self, query: &str, opt: SearchOptions) {
        self.sync_active_cursor();
        let Some(top) = self.host.wm.top_window() else { return };
        let Some(cid) = self.host.wm.get(top).and_then(|w| w.cursor_id) else { return };
        let pos = self.vm.buffers.cursor(cid).map(|c| c.pos).unwrap_or(Position::new(1, 1));
        let start = if opt.reverse {
            Position::new(pos.row, pos.col.saturating_sub(1).max(1))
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

    fn run_replace_with_opts(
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
            .map(|b| b.replace(pattern, replacement, start, opt, mark_bound.as_ref(), replace_all))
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

    fn handle_ascii_chart_key(&mut self, key: &str) {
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

    fn draw_line_step(&mut self, bid: BufId, cid: aurora_core::CursId, dir: DrawDir) {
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

    fn fmgr_compare_marked(&mut self) {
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

    fn handle_diff_key(&mut self, key: &str, ch: Option<char>) {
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

    fn current_working_dir(&self) -> PathBuf {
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

    fn toggle_window_setting(&mut self, flag: char) {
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

    fn compute_next_tab_col(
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

    fn apply_word_wrap_if_needed(&mut self, bid: BufId, cid: aurora_core::CursId, live: bool) {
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

    fn insert_file_at_cursor(&mut self, path: &Path) {
        self.sync_active_cursor();
        let Some(top) = self.host.wm.top_window() else { return };
        let Some(bid) = self.host.wm.get(top).and_then(|w| w.buf_id) else { return };
        let Some(cid) = self.host.wm.get(top).and_then(|w| w.cursor_id) else { return };
        let pos = self.vm.buffers.cursor(cid).map(|c| c.pos).unwrap_or(Position::new(1, 1));
        match std::fs::read(path) {
            Ok(bytes) => {
                let text = String::from_utf8(bytes)
                    .unwrap_or_else(|e| aurora_core::decode_cp437(e.as_bytes()));
                let lines: Vec<&str> = text.lines().collect();
                if let Some(b) = self.vm.buffers.get_mut(bid) {
                    b.undo.begin_group();
                    for (i, line) in lines.iter().enumerate() {
                        b.insert_line_after(pos.row + i, *line);
                    }
                    b.undo.end_group();
                }
                self.set_status(&format!("Inserted {} line(s) from {}", lines.len(), path.display()));
            }
            Err(e) => self.set_status(&format!("Open & Insert error: {e}")),
        }
    }

    fn reopen_last_closed_file(&mut self) {
        if let Some(p) = self.closed_files_stack.pop() {
            let _ = self.open_edit_file(&p);
        } else {
            self.set_status("No recently closed file");
        }
    }

    fn cycle_edit_file(&mut self, next: bool) {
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

    fn open_file_list_popup(&mut self) {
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

    fn copy_active_window(&mut self) {
        let Some(top) = self.host.wm.top_window() else { return };
        let Some(orig) = self.host.wm.get(top).cloned() else { return };
        if orig.kind != WindowKind::Edit {
            return;
        }
        if let Some(bid) = orig.buf_id
            && let Ok(new_cid) = self.vm.buffers.create_cursor(bid)
        {
            let new_wid = self
                .host
                .wm
                .create_window_of_kind(self.desktop_rect(), WindowKind::Edit);
            if let Some(nw) = self.host.wm.get_mut(new_wid) {
                nw.maximized = orig.maximized;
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

    fn mark_word_at_cursor(&mut self, bid: BufId, pos: Position) {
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

    fn mark_to_eol(&mut self, bid: BufId, pos: Position) {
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

    fn mark_paragraph_at_cursor(&mut self, bid: BufId, pos: Position) {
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

    fn apply_block_case(&mut self, mode: CaseMode) {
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

    fn apply_block_justify(&mut self, mode: JustifyMode) {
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

    fn reformat_block(&mut self, right_justify: bool) {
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

    fn goto_block_boundary(&mut self, start: bool) {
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
    fn toggle_comment_line(&mut self, top: WinId, bid: BufId, row: usize) {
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

    fn insert_literal_char(&mut self, c: char) {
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

    fn insert_datetime_stamp(&mut self) {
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

    fn expand_tabs_in_buffer(&mut self) {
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

    fn highlight_word_at_cursor(&mut self) {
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

    fn fold_next_line(&mut self, fold: bool) {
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

    fn fold_create_at_cursor(&mut self) {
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

    fn fold_open_at_cursor(&mut self) {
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

    fn fold_close_at_cursor(&mut self) {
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

    fn fold_toggle_at_cursor(&mut self) {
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

    fn fold_remove_at_cursor(&mut self) {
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

    fn fold_marked_block(&mut self, flat: bool) {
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

    fn fold_block_action(&mut self, opt: &str) {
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

    fn fold_all_action(&mut self, opt: &str) {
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

    fn goto_next_fold(&mut self) {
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

    fn quick_bookmark(&mut self) {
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

    fn place_named_bookmark(&mut self, name: &str) {
        self.sync_active_cursor();
        let Some(top) = self.host.wm.top_window() else { return };
        let Some((bid, cid)) = self.host.wm.get(top).and_then(|w| Some((w.buf_id?, w.cursor_id?))) else {
            return;
        };
        let pos = self.vm.buffers.cursor(cid).map(|c| c.pos).unwrap_or(Position::new(1, 1));
        self.vm.buffers.set_bookmark(name.to_string(), bid, pos);
        self.set_status(&format!("Bookmark '{name}' set at {}:{}", pos.row, pos.col));
    }

    fn goto_named_bookmark(&mut self, name: &str) {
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

    fn cycle_bookmark(&mut self) {
        let names = self.vm.buffers.bookmark_names();
        if names.is_empty() {
            self.set_status("No bookmarks set (<ctrl 2> to place)");
            return;
        }
        let idx = self.bookmark_cycle_idx % names.len();
        self.bookmark_cycle_idx = (idx + 1) % names.len();
        self.goto_named_bookmark(&names[idx]);
    }

    fn open_bookmark_list_popup(&mut self) {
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

    fn clip_copy_or_cut(&mut self, cut: bool, append: bool, to_windows: bool) {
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
                if let Some(b) = self.vm.buffers.get_mut(bid) {
                    b.delete_block(&m);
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
        if append {
            let entry = self
                .named_clipboards
                .entry(cname.clone())
                .or_insert_with(|| (kind, Vec::new()));
            entry.1.extend(lines.clone());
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
        if to_windows || !append {
            self.host.set_system_clipboard(&joined);
        }
        self.set_status(&format!(
            "{}{} to clipboard '{cname}'",
            if cut { "Cut" } else { "Copied" },
            if append { " (appended)" } else { "" }
        ));
    }

    fn clip_paste(&mut self, overlay: bool, from_windows: bool) {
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
        } else if let Some(text) = self.host.get_system_clipboard().or_else(|| self.vm.clipboards.get("").cloned()) {
            (
                MarkType::Stream,
                text.split('\n').map(|l| l.trim_end_matches('\r').to_string()).collect(),
            )
        } else {
            self.set_status("Clipboard empty");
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
                    for (i, line) in lines.iter().enumerate() {
                        if overlay && pos.row + i <= b.line_count() {
                            b.overlay_text(pos.row + i, 1, line);
                        } else {
                            b.insert_line_after(pos.row + i, line.clone());
                        }
                    }
                    new_pos = Position::new(pos.row + lines.len(), 1);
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

    fn clip_clear(&mut self) {
        let cname = self.active_clip_name.clone();
        self.named_clipboards.remove(&cname);
        self.vm.clipboards.remove(&cname);
        self.set_status(&format!("Cleared clipboard '{cname}'"));
    }

    fn open_clipboard_viewer_popup(&mut self) {
        let mut entries: Vec<PopupEntry> = self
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
        entries.sort_by(|a, b| a.label.cmp(&b.label));
        if entries.is_empty() {
            self.set_status("No named clipboards populated yet");
            return;
        }
        self.popup = Some(ActivePopup {
            action: PopupAction::ClipboardViewer,
            list: PopupList::new("Clipboard Viewer", entries, "Enter=Set Active  Esc=Close"),
        });
    }

    // --- M11: Print Engine ---

    fn print_active_buffer(&mut self, block_only: bool) {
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

    fn print_formfeed(&mut self) {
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

    fn open_print_settings_dialog(&mut self) {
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

    fn insert_text_at_active_cursor(&mut self, text: &str) {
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

    fn try_expand_template(&mut self, bid: BufId, cid: aurora_core::CursId, pos: Position) -> bool {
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

    fn show_about_window(&mut self) {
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

    fn open_context_help(&mut self, topic_id: &str) {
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

    fn word_under_cursor(&self) -> Option<String> {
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

    fn open_config_hub_category(&mut self, cat: &str) {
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
            .and_then(|b| b.find_all(query, self.search_opts, mark_bound.as_ref()).ok())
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

    fn apply_syntax_picker_choice(&mut self, payload: &str, label: &str) {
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

    fn perform_save_as(&mut self, full: &Path, append: bool) {
        if append {
            if let Some(b) = self.vm.buffers.current() {
                let text: String = b
                    .lines
                    .iter()
                    .map(|l| format!("{}\n", l.text))
                    .collect();
                match std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(full)
                    .and_then(|mut f| std::io::Write::write_all(&mut f, text.as_bytes()))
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
        if let Some(top) = self.host.wm.top_window()
            && let Some(w) = self.host.wm.get_mut(top)
        {
            w.title = full.to_string_lossy().to_string();
        }
        self.save_current_buffer();
    }

    fn perform_save_block(&mut self, full: &Path, append: bool) {
        if let Some(m) = self
            .vm
            .buffers
            .current_mark_id()
            .and_then(|id| self.vm.buffers.mark(id))
            .cloned()
            && let Some(b) = self.vm.buffers.get(m.buf_id)
        {
            let mut body = b.extract_mark_lines(&m).join("\n");
            body.push('\n');
            let res = if append {
                std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(full)
                    .and_then(|mut f| std::io::Write::write_all(&mut f, body.as_bytes()))
            } else {
                std::fs::write(full, body)
            };
            match res {
                Ok(_) => self.set_status(&format!(
                    "{} block to {}",
                    if append { "Appended" } else { "Saved" },
                    full.display()
                )),
                Err(e) => self.set_status(&format!("Save block error: {e}")),
            }
        } else {
            self.set_status("No marked block to save");
        }
    }

    fn fmgr_execute_touch(&mut self, win_id: WinId, targets: &[FmgrEntry]) {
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
