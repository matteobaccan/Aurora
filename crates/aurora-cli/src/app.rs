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

use crate::extras::{
    DesktopWindowEntry, extract_error_location, load_desktop_file, load_macro_catalog,
    load_translations, parse_open_spec, save_desktop_file, scan_directory,
};
use crate::fmgr::{FileManagerState, FmgrEntry, FmgrSort, detect_drives};
use aurora_aml::{AmlValue, AmlVm, HostUi, RuntimeMenuItem};
use aurora_buffer::MarkType;
use aurora_core::{Position, Result, TextEncoding, WinId};
use aurora_lib::EMBEDDED_LIB_AML;
use aurora_regex::SearchOptions;
use aurora_tui::{
    ActiveMenuState, AnsiTerminalBackend, HeadlessBackend, InputEvent, PopupEntry, PopupList,
    RawTerminal, Rect, TerminalBackend, UiMenu, UiMenuItem, VirtualScreen, WindowKind,
    WindowManager, WindowRegion, default_menus, get_system_clipboard, render_confirm_dialog,
    render_popup_list, render_prompt_dialog, set_system_clipboard,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PromptKind {
    OpenFile,
    SaveAs,
    Search,
    IncrementalSearch,
    ReplacePattern,
    ReplaceWith { pattern: String },
    GotoLine,
    ScanFiles,
    RunCommand,
    FmgrCopyTo { targets: Vec<PathBuf> },
    FmgrRenameTo { source: PathBuf },
    FmgrMakeDir,
    FmgrDeleteConfirm { targets: Vec<PathBuf> },
    FmgrFilter,
}

#[derive(Debug, Clone)]
pub struct PromptState {
    pub kind: PromptKind,
    pub label: String,
    pub input: String,
    pub history_key: String,
    pub history_idx: Option<usize>,
    pub origin_pos: Option<Position>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PopupAction {
    WindowList,
    FileList,
    FindOccurrences,
    ScanResults,
    MacroList,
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
}

#[derive(Debug, Clone)]
pub struct ConfirmState {
    pub action: ConfirmAction,
    pub title: String,
    pub message: String,
    /// 0 = Yes (save & proceed), 1 = No (discard & proceed), 2 = Cancel
    pub selected_btn: usize,
}

pub struct TuiHost {
    pub screen: VirtualScreen,
    pub wm: WindowManager,
    pub messages: Vec<String>,
    pub headless: HeadlessBackend,
    pub fallback_clipboard: String,
    pub use_os_clipboard: bool,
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
        }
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

        match name {
            "createwindow" => {
                let id = self.wm.create_window(desktop);
                Some(AmlValue::Int(id.as_u32() as i32))
            }
            "destroywindow" => {
                let target = if args.is_empty() {
                    self.wm.top_window()
                } else {
                    Some(WinId::new(a_int(0) as u32))
                };
                let ok = target.is_some_and(|w| self.wm.destroy_window(w));
                Some(AmlValue::from_bool(ok))
            }
            "getcurrwin" => Some(AmlValue::Int(
                self.wm.top_window().map(|w| w.as_u32() as i32).unwrap_or(0),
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
            "gotowindow" => {
                let id = WinId::new(a_int(0) as u32);
                Some(AmlValue::from_bool(self.wm.bring_to_front(id)))
            }
            "window?" => {
                let id = WinId::new(a_int(0) as u32);
                Some(AmlValue::from_bool(self.wm.get(id).is_some()))
            }
            "settitle" => {
                if let Some(top) = self.wm.top_window()
                    && let Some(w) = self.wm.get_mut(top) {
                        w.title = a_str(0);
                    }
                Some(AmlValue::Int(1))
            }
            "gettitle" => Some(AmlValue::Str(
                self.wm
                    .top_window()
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
                if let Some(top) = self.wm.top_window()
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
                if let Some(top) = self.wm.top_window()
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
                if let Some(top) = self.wm.top_window()
                    && let Some(w) = self.wm.get_mut(top) {
                        w.visible = false;
                    }
                Some(AmlValue::Int(1))
            }
            "showwindow" => {
                if let Some(top) = self.wm.top_window()
                    && let Some(w) = self.wm.get_mut(top) {
                        w.visible = true;
                    }
                Some(AmlValue::Int(1))
            }
            "eotstring" => {
                if let Some(top) = self.wm.top_window()
                    && let Some(w) = self.wm.get_mut(top) {
                        w.eot_string = a_str(0);
                    }
                Some(AmlValue::Int(1))
            }
            "getviewtop" => Some(AmlValue::Int(
                self.wm.top_window().and_then(|id| self.wm.get(id)).map(|w| w.view_top as i32).unwrap_or(1),
            )),
            "getviewleft" => Some(AmlValue::Int(
                self.wm.top_window().and_then(|id| self.wm.get(id)).map(|w| w.view_left as i32).unwrap_or(1),
            )),
            "getviewrows" => Some(AmlValue::Int(
                self.wm.top_window().and_then(|id| self.wm.get(id)).map(|w| w.client_rect().height()).unwrap_or(20),
            )),
            "getviewcols" => Some(AmlValue::Int(
                self.wm.top_window().and_then(|id| self.wm.get(id)).map(|w| w.client_rect().width()).unwrap_or(78),
            )),
            "getviewbot" => Some(AmlValue::Int(
                self.wm
                    .top_window()
                    .and_then(|id| self.wm.get(id))
                    .map(|w| w.view_top as i32 + w.client_rect().height() - 1)
                    .unwrap_or(20),
            )),
            "getviewright" => Some(AmlValue::Int(
                self.wm
                    .top_window()
                    .and_then(|id| self.wm.get(id))
                    .map(|w| w.view_left as i32 + w.client_rect().width() - 1)
                    .unwrap_or(78),
            )),
            "scrollrow" => {
                let d = a_int(0) as isize;
                if let Some(top) = self.wm.top_window()
                    && let Some(w) = self.wm.get_mut(top) {
                        w.view_top = (w.view_top as isize + d).max(1) as usize;
                    }
                Some(AmlValue::Int(1))
            }
            "scrollcol" => {
                let d = a_int(0) as isize;
                if let Some(top) = self.wm.top_window()
                    && let Some(w) = self.wm.get_mut(top) {
                        w.view_left = (w.view_left as isize + d).max(1) as usize;
                    }
                Some(AmlValue::Int(1))
            }
            "getvidtop" | "getvidleft" => Some(AmlValue::Int(0)),
            "getvidbot" => Some(AmlValue::Int(self.screen.height as i32 - 1)),
            "getvidright" => Some(AmlValue::Int(self.screen.width as i32 - 1)),
            "mono?" => Some(AmlValue::Int(0)),
            "showcursor" | "hidecursor" | "hilite" | "setborder" | "setshadow" | "setshadow2"
            | "setframe" | "setcolor" | "setwinctrl" | "setwinobj" | "setwincurs"
            | "videoborder" | "setvideo" | "setdisplay" | "pan" | "panto" | "showentry" => {
                Some(AmlValue::Int(1))
            }
            "gotoxy" => {
                if let Some(top) = self.wm.top_window()
                    && let Some(w) = self.wm.get_mut(top) {
                        w.video_cursor = (a_int(0).max(0) as u16, a_int(1).max(0) as u16);
                    }
                Some(AmlValue::Int(1))
            }
            "getx" => Some(AmlValue::Int(
                self.wm.top_window().and_then(|id| self.wm.get(id)).map(|w| w.video_cursor.0 as i32).unwrap_or(0),
            )),
            "gety" => Some(AmlValue::Int(
                self.wm.top_window().and_then(|id| self.wm.get(id)).map(|w| w.video_cursor.1 as i32).unwrap_or(0),
            )),
            "writestr" | "writeline" => {
                let mut s = a_str(0);
                if name == "writeline" {
                    s.push('\n');
                }
                if let Some(top) = self.wm.top_window()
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
    pub fmgr_windows: HashMap<WinId, FileManagerState>,
    pub prompt: Option<PromptState>,
    pub popup: Option<ActivePopup>,
    pub confirm: Option<ConfirmState>,
    pub prompt_history: HashMap<String, Vec<String>>,
    pub status_hint: String,
    pub should_quit: bool,
    pub start_dir: PathBuf,
    pub last_search: String,
    pub last_replace: String,
    /// Key Macro recorder (`F7` record/stop, `F8` play).
    pub recording_macro: bool,
    pub recorded_macro: Vec<InputEvent>,
    /// As-you-type translations loaded from `TRAN.AML` (`Alt+T` toggle).
    pub translations: HashMap<String, String>,
    pub translations_enabled: bool,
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

        let translations = load_translations(bootpath);
        // Respect CONFIG.AML `DefaultSet = "aitux"` (`t` enables Translate flag `T A U   I`)
        let default_set = vm
            .lookup_obj_var("a", "DefaultSet")
            .map(|v| v.to_aml_string().to_ascii_lowercase())
            .unwrap_or_else(|| "aitux".into());
        let translations_enabled = default_set.contains('t');

        let mut app = Self {
            vm,
            host,
            fmgr_windows: HashMap::new(),
            prompt: None,
            popup: None,
            confirm: None,
            prompt_history: HashMap::new(),
            status_hint: String::new(),
            should_quit: false,
            start_dir: start_dir.to_path_buf(),
            last_search: String::new(),
            last_replace: String::new(),
            recording_macro: false,
            recorded_macro: Vec::new(),
            translations,
            translations_enabled,
        };

        // 3. Comportamento classico Aurora: senza argomenti parte nel File Manager della cartella corrente!
        if initial_files.is_empty() {
            app.open_file_manager(start_dir)?;
        } else {
            for f in initial_files {
                let raw = f.to_string_lossy();
                let (path, line_opt, binary_len) = parse_open_spec(&raw);
                if path.is_dir() {
                    app.open_file_manager(&path)?;
                } else {
                    let wid = app.open_edit_file_with_options(&path, binary_len)?;
                    if let Some(lnum) = line_opt {
                        app.goto_line_in_window(wid, lnum);
                    }
                }
            }
        }

        Ok(app)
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
        let fmgr = FileManagerState::load(dir, FmgrSort::Name)?;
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
        if let Some(win) = self.host.wm.get_mut(wid) {
            win.maximized = true;
            win.title = format!("{}\\*.*", fmgr.dir.display());
            win.has_menubar = has_bar;
            win.has_shadow = false;
            win.fmgr_drives = drives;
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
        self.status_hint = "Enter:Open BkSp:Up Space:Mark c:Copy r:Ren d:Del m:Mkdir s:Sort F10:Menu Alt+X:Exit".into();
        Ok(wid)
    }

    pub fn open_edit_file(&mut self, path: &Path) -> Result<WinId> {
        self.open_edit_file_with_options(path, None)
    }

    pub fn open_edit_file_with_options(&mut self, path: &Path, binary_len: Option<usize>) -> Result<WinId> {
        let bid = if path.is_file() {
            self.vm
                .buffers
                .load_file(path, binary_len, TextEncoding::Cp437)?
        } else if let Some(blen) = binary_len {
            self.vm
                .buffers
                .create_binary_buf(path.to_string_lossy().to_string(), blen)
        } else {
            self.vm
                .buffers
                .create_buf(path.to_string_lossy().to_string())
        };
        let cid = self.vm.buffers.create_cursor(bid)?;
        self.vm.buffers.set_current_cursor(cid);

        let syn_obj = if binary_len.is_some() {
            None
        } else {
            self.resolve_syntax_for_path(path)
        };
        let wid = self
            .host
            .wm
            .create_window_of_kind(self.desktop_rect(), WindowKind::Edit);
        let t_flag = if self.translations_enabled { "T " } else { "  " };
        if let Some(win) = self.host.wm.get_mut(wid) {
            win.maximized = true;
            win.title = path.to_string_lossy().to_string();
            win.has_menubar = false; // Exact match with edit.png: menubar hidden until F10 / Alt+<key>
            win.has_shadow = false;
            win.eot_string = String::from("------ End of Text ------");
            win.mode_flags = format!("{t_flag}A U");
            win.buf_id = Some(bid);
            win.cursor_id = Some(cid);
            win.syntax_obj = syn_obj;
            win.view_top = 1;
            win.view_left = 1;
        }
        self.vm.event_obj = "edit".into();
        self.push_prompt_history("open", &path.to_string_lossy());
        self.status_hint = "F3:Save F4:Files F10:Menu Ctrl+F:Find Ctrl+G:Repl Alt+Q:Close".into();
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

    /// Determina e carica on-demand l'oggetto `SYN/*.AML` per l'estensione del file (coerente con `SYNTAX.AML`).
    fn resolve_syntax_for_path(&mut self, path: &Path) -> Option<String> {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        let obj = match ext.as_str() {
            "c" | "h" | "cpp" | "hpp" | "cxx" | "hxx" | "php" | "src" | "yac" | "lex" | "rs" => "xc",
            "aml" => "xaml",
            "dox" => "xdox",
            "java" | "jsp" => "xjav",
            "htm" | "html" | "tpl" => "xhtm",
            "cs" => "xcs",
            "asm" | "inc" => "xasm",
            "sql" => "xsql",
            "pas" => "xpas",
            "bat" | "cmd" => "xbat",
            "properties" => "xproperties",
            "prg" | "ch" => "xprg",
            _ => return None,
        };
        if self
            .vm
            .objects
            .get(obj)
            .and_then(|o| o.syntax.as_ref())
            .is_some()
        {
            return Some(obj.to_string());
        }
        let syn_path = self.vm.resolve_bootpath(&format!("SYN\\{obj}.AML"));
        if syn_path.is_file() {
            let prev = self.vm.current_obj.clone();
            let _ = self.vm.eval_source("syn_obj", &format!("object {obj}"), &mut self.host);
            let _ = self.vm.eval_file(&syn_path, &mut self.host);
            self.vm.current_obj = prev;
            if self
                .vm
                .objects
                .get(obj)
                .and_then(|o| o.syntax.as_ref())
                .is_some()
            {
                return Some(obj.to_string());
            }
        }
        None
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
                self.vm.event_obj = match win.kind {
                    WindowKind::FileManager => "fmgr".into(),
                    _ => "edit".into(),
                };
            }
    }

    /// Salva lo stato delle finestre aperte in un file desktop/progetto (`default.dsk` / `default.prj`).
    pub fn save_desktop(&self, path: &Path) -> Result<usize> {
        let mut entries = Vec::new();
        for &wid in self.host.wm.z_order_ids() {
            if let Some(win) = self.host.wm.get(wid)
                && win.kind == WindowKind::Edit
                    && let Some(bid) = win.buf_id
                        && let Some(buf) = self.vm.buffers.get(bid) {
                            let pos = win
                                .cursor_id
                                .and_then(|cid| self.vm.buffers.cursor(cid))
                                .map(|c| c.pos)
                                .unwrap_or(Position::new(1, 1));
                            entries.push(DesktopWindowEntry {
                                path: PathBuf::from(&buf.name),
                                row: pos.row,
                                col: pos.col,
                            });
                        }
        }
        save_desktop_file(path, &entries)
            .map_err(|e| aurora_core::AuroraError::Io(e.to_string()))?;
        Ok(entries.len())
    }

    /// Ripristina le finestre salvate da un file desktop/progetto (`default.dsk` / `default.prj`).
    pub fn load_desktop(&mut self, path: &Path) -> Result<usize> {
        let entries = load_desktop_file(path);
        let mut opened = 0;
        for e in entries {
            if e.path.is_file()
                && let Ok(wid) = self.open_edit_file(&e.path) {
                    if let Some(cid) = self.host.wm.get(wid).and_then(|w| w.cursor_id) {
                        let max_r = self
                            .host
                            .wm
                            .get(wid)
                            .and_then(|w| w.buf_id)
                            .and_then(|b| self.vm.buffers.get(b))
                            .map(|b| b.line_count())
                            .unwrap_or(1);
                        if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                            c.move_to(e.row.clamp(1, max_r), e.col.max(1));
                        }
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
            if aml_name == "<ctrl r>" {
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
            if aml_name == "<ctrl e>" && !self.recording_macro {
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
                // Clear transient titlebar status message on next keypress (just like Aurora/32!)
                if let Some(top) = self.host.wm.top_window()
                    && let Some(w) = self.host.wm.get_mut(top) {
                        w.status_msg.clear();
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
                self.handle_normal_key(&aml_name, ch);
            }
            InputEvent::Mouse { aml_name, x, y } => {
                self.handle_mouse(&aml_name, x as i32, y as i32);
            }
        }
    }

    fn open_prompt(&mut self, kind: PromptKind, label: &str, initial: &str, history_key: &str) {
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
    }

    fn handle_popup_key(&mut self, key: &str) {
        let Some(mut pop) = self.popup.take() else {
            return;
        };
        match key {
            "<esc>" => {
                // close popup
            }
            "<up>" => {
                pop.list.move_up();
                self.popup = Some(pop);
            }
            "<down>" => {
                pop.list.move_down();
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
            "<enter>" => {
                if let Some(entry) = pop.list.selected_entry().cloned() {
                    match pop.action {
                        PopupAction::WindowList => {
                            if let Ok(id_num) = entry.payload.parse::<u32>() {
                                self.host.wm.bring_to_front(WinId::new(id_num));
                                self.sync_active_cursor();
                            }
                        }
                        PopupAction::FileList => {
                            if let Ok(id_num) = entry.payload.parse::<u32>() {
                                self.host.wm.bring_to_front(WinId::new(id_num));
                                self.sync_active_cursor();
                            }
                        }
                        PopupAction::FindOccurrences => {
                            if let Some((r_str, c_str)) = entry.payload.split_once(':')
                                && let (Ok(r), Ok(c)) = (r_str.parse::<usize>(), c_str.parse::<usize>())
                                    && let Some(top) = self.host.wm.top_window()
                                        && let Some(cid) = self.host.wm.get(top).and_then(|w| w.cursor_id) {
                                            if let Some(cur) = self.vm.buffers.cursor_mut(cid) {
                                                cur.move_to(r, c);
                                            }
                                            self.ensure_cursor_visible();
                                        }
                        }
                        PopupAction::ScanResults => {
                            // payload format: "line:col|path"
                            if let Some((pos_part, path_part)) = entry.payload.split_once('|') {
                                let (r, c) = pos_part
                                    .split_once(':')
                                    .and_then(|(rs, cs)| Some((rs.parse::<usize>().ok()?, cs.parse::<usize>().ok()?)))
                                    .unwrap_or((1, 1));
                                let p = PathBuf::from(path_part);
                                if let Ok(wid) = self.open_edit_file(&p)
                                    && let Some(cid) = self.host.wm.get(wid).and_then(|w| w.cursor_id) {
                                        if let Some(cur) = self.vm.buffers.cursor_mut(cid) {
                                            cur.move_to(r, c);
                                        }
                                        self.ensure_cursor_visible();
                                    }
                            }
                        }
                        PopupAction::MacroList => {
                            let macro_name = entry.payload.split_whitespace().next().unwrap_or(&entry.payload);
                            let path = self.vm.resolve_bootpath(&format!("MACRO\\{macro_name}.AML"));
                            if path.is_file() {
                                match self.vm.eval_file(&path, &mut self.host) {
                                    Ok(v) => self.set_status(&format!("Ran macro {macro_name}: {v}")),
                                    Err(e) => self.set_status(&format!("Macro {macro_name} error: {e}")),
                                }
                            } else {
                                self.set_status(&format!("Macro {macro_name}.AML not found in bootpath"));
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
                if let Some(pr) = self.prompt.take() {
                    // For incremental search, restore cursor on Esc
                    if pr.kind == PromptKind::IncrementalSearch
                        && let Some(orig) = pr.origin_pos
                            && let Some(top) = self.host.wm.top_window()
                                && let Some(cid) = self.host.wm.get(top).and_then(|w| w.cursor_id) {
                                    if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                                        c.move_to(orig.row, orig.col);
                                    }
                                    self.ensure_cursor_visible();
                                }
                }
            }
            "<up>" => {
                if let Some(pr) = &mut self.prompt
                    && let Some(hist) = self.prompt_history.get(&pr.history_key)
                        && !hist.is_empty() {
                            let next = match pr.history_idx {
                                None => hist.len() - 1,
                                Some(0) => hist.len() - 1,
                                Some(i) => i - 1,
                            };
                            pr.history_idx = Some(next);
                            pr.input = hist[next].clone();
                        }
            }
            "<down>" => {
                if let Some(pr) = &mut self.prompt
                    && let Some(hist) = self.prompt_history.get(&pr.history_key)
                        && !hist.is_empty() {
                            let next = match pr.history_idx {
                                None => 0,
                                Some(i) if i + 1 < hist.len() => i + 1,
                                Some(_) => 0,
                            };
                            pr.history_idx = Some(next);
                            pr.input = hist[next].clone();
                        }
            }
            "<enter>" => {
                if let Some(pr) = self.prompt.take() {
                    let val = pr.input.trim().to_string();
                    self.push_prompt_history(&pr.history_key, &val);
                    match pr.kind {
                        PromptKind::OpenFile => {
                            if !val.is_empty() {
                                let (p, line_opt, binary_len) = parse_open_spec(&val);
                                let full = if p.is_absolute() { p } else { self.start_dir.join(p) };
                                if full.is_dir() {
                                    let _ = self.open_file_manager(&full);
                                } else if let Ok(wid) = self.open_edit_file_with_options(&full, binary_len)
                                    && let Some(l) = line_opt {
                                        self.goto_line_in_window(wid, l);
                                    }
                            }
                        }
                        PromptKind::SaveAs => {
                            if !val.is_empty() {
                                let p = PathBuf::from(&val);
                                if let Some(b) = self.vm.buffers.current_mut() {
                                    b.name = p.to_string_lossy().to_string();
                                    match b.save_file(&p) {
                                        Ok(_) => self.set_status(&format!("Saved {}", p.display())),
                                        Err(e) => self.set_status(&format!("Save error: {e}")),
                                    }
                                    if let Some(top) = self.host.wm.top_window()
                                        && let Some(w) = self.host.wm.get_mut(top) {
                                            w.title = p.to_string_lossy().to_string();
                                        }
                                }
                            }
                        }
                        PromptKind::Search => {
                            if !val.is_empty() {
                                self.last_search = val.clone();
                                self.run_search(&val);
                            }
                        }
                        PromptKind::IncrementalSearch => {
                            if !val.is_empty() {
                                self.last_search = val;
                            }
                        }
                        PromptKind::ReplacePattern => {
                            if !val.is_empty() {
                                self.last_search = val.clone();
                                let def = self.last_replace.clone();
                                self.open_prompt(
                                    PromptKind::ReplaceWith { pattern: val },
                                    "Replace with (all): ",
                                    &def,
                                    "replace",
                                );
                            }
                        }
                        PromptKind::ReplaceWith { pattern } => {
                            self.last_replace = val.clone();
                            self.run_replace_all(&pattern, &val);
                        }
                        PromptKind::GotoLine => {
                            if let Ok(line_num) = val.parse::<usize>()
                                && let Some(top) = self.host.wm.top_window() {
                                    self.goto_line_in_window(top, line_num);
                                    self.set_status(&format!("Line {line_num}"));
                                }
                        }
                        PromptKind::ScanFiles => {
                            if !val.is_empty() {
                                self.last_search = val.clone();
                                self.open_scan_results_popup(&val);
                            }
                        }
                        PromptKind::RunCommand => {
                            if !val.is_empty() {
                                self.run_shell_capture(&val);
                            }
                        }
                        PromptKind::FmgrCopyTo { targets } => {
                            if !val.is_empty() {
                                self.fmgr_execute_copy(&targets, &val);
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
                        PromptKind::FmgrDeleteConfirm { targets } => {
                            if val.eq_ignore_ascii_case("y") || val.eq_ignore_ascii_case("yes") {
                                self.fmgr_execute_delete(&targets);
                            } else {
                                self.set_status("Delete cancelled");
                            }
                        }
                        PromptKind::FmgrFilter => {
                            self.fmgr_apply_filter(if val.is_empty() || val == "*" || val == "*.*" {
                                None
                            } else {
                                Some(val)
                            });
                        }
                    }
                }
            }
            "<backspace>" => {
                let mut isearch_query = None;
                let mut orig_pos = None;
                if let Some(pr) = &mut self.prompt {
                    pr.input.pop();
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
                        pr.input.push(c);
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
                self.host.wm.active_menu = Some(st);
            }
            "<left>" => {
                st.move_bar_left(&bar);
                st.pulldown_open = true;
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
        let label = self
            .host
            .wm
            .menus
            .get(menu_name)
            .and_then(|m| m.items.get(item_idx))
            .map(|i| i.parsed.display.to_lowercase())
            .unwrap_or_default();

        // Comandi con interazione UI diretta sull'App (finestre/prompt/fmgr), coerenti al 100% con MENU.AML!
        if label.contains("new") && menu_name.ends_with("File") {
            let _ = self.open_new_edit();
            return;
        }
        if label.contains("open binary") {
            let prefill = self
                .selected_fmgr_file_path()
                .map(|p| format!("{}/b16", p.display()))
                .unwrap_or_else(|| "/b16".into());
            self.open_prompt(PromptKind::OpenFile, "[file/ibcenz] Open:", &prefill, "open");
            return;
        }
        if label.contains("open..") {
            self.open_prompt(PromptKind::OpenFile, "[file/ibcenz] Open:", "", "open");
            return;
        }
        if label.contains("macro list") {
            self.open_macro_list_popup();
            return;
        }
        if menu_name == "fmgrMark" {
            if let Some(top) = self.host.wm.top_window() {
                if label.contains("unmark") {
                    if let Some(fm) = self.fmgr_windows.get_mut(&top) {
                        fm.mark_all(false);
                        if let Some(bid) = self.host.wm.get(top).and_then(|w| w.buf_id)
                            && let Some(buf) = self.vm.buffers.get_mut(bid) {
                                fm.populate_buffer(buf);
                            }
                    }
                    self.set_status("0 marked");
                } else if label.contains("mark all") {
                    if let Some(fm) = self.fmgr_windows.get_mut(&top) {
                        fm.mark_all(true);
                        let mc = fm.marked_count();
                        if let Some(bid) = self.host.wm.get(top).and_then(|w| w.buf_id)
                            && let Some(buf) = self.vm.buffers.get_mut(bid) {
                                fm.populate_buffer(buf);
                            }
                        self.set_status(&format!("{mc} marked"));
                    }
                } else if let Some(cid) = self.host.wm.get(top).and_then(|w| w.cursor_id) {
                    let max_r = self.vm.buffers.current().map(|b| b.line_count()).unwrap_or(1);
                    self.fmgr_toggle_mark_at_cursor(top, cid, max_r);
                }
            }
            return;
        }
        if label.contains("save as") {
            let cur = self.vm.buffers.current().map(|b| b.name.clone()).unwrap_or_default();
            self.open_prompt(PromptKind::SaveAs, "Save as: ", &cur, "save");
            return;
        }
        if label.contains("save and close all") {
            self.save_current_buffer();
            self.should_quit = true;
            return;
        }
        if label.contains("save and close") {
            self.save_current_buffer();
            self.close_active_window();
            return;
        }
        if label.trim_start().starts_with("save") && !label.contains("desk") {
            self.save_current_buffer();
            return;
        }
        if label.contains("file list") {
            self.open_window_list_popup(PopupAction::FileList, "Open Files");
            return;
        }
        if label.contains("window list") {
            self.open_window_list_popup(PopupAction::WindowList, "Windows");
            return;
        }
        if label.contains("file manager") {
            let dir = self.start_dir.clone();
            let _ = self.open_file_manager(&dir);
            return;
        }
        if label.contains("close all") {
            self.request_quit();
            return;
        }
        if label.trim_start().starts_with("close") {
            self.request_close_active_window();
            return;
        }
        if label.contains("incremental") {
            self.open_prompt(PromptKind::IncrementalSearch, "I-Search: ", "", "search");
            return;
        }
        if label.contains("find occurrences") {
            let q = self.last_search.clone();
            if q.is_empty() {
                self.open_prompt(PromptKind::Search, "Find: ", "", "search");
            } else {
                self.open_find_occurrences_popup(&q);
            }
            return;
        }
        if label.contains("scan") {
            let q = self.last_search.clone();
            self.open_prompt(PromptKind::ScanFiles, "Scan files (Aurora regex): ", &q, "scan");
            return;
        }
        if label.contains("replace") {
            let q = self.last_search.clone();
            self.open_prompt(PromptKind::ReplacePattern, "Replace pattern: ", &q, "search");
            return;
        }
        if label.contains("find..") {
            let q = self.last_search.clone();
            self.open_prompt(PromptKind::Search, "Find (Aurora regex/text): ", &q, "search");
            return;
        }
        if label.contains("go to line") || label.contains("goto line") {
            self.open_prompt(PromptKind::GotoLine, "Go to line: ", "", "goto");
            return;
        }
        if label.contains("matching") {
            self.run_goto_match();
            return;
        }
        if label.contains("error") && label.contains("go") {
            self.run_goto_error();
            return;
        }
        if label.contains("tile horz") {
            let r = self.desktop_rect();
            self.host.wm.tile(r, true);
            return;
        }
        if label.contains("tile vert") {
            let r = self.desktop_rect();
            self.host.wm.tile(r, false);
            return;
        }
        if label.contains("cascade") {
            let r = self.desktop_rect();
            self.host.wm.cascade(r);
            return;
        }
        if label.contains("maximize") || label.contains("restore") {
            if let Some(top) = self.host.wm.top_window() {
                let r = self.desktop_rect();
                self.host.wm.toggle_maximize(top, r);
            }
            return;
        }
        if label.contains("next") && menu_name.to_lowercase().contains("win") {
            self.cycle_window();
            return;
        }
        if label.contains("os shell") || label.contains("dos command") || label.contains("run") {
            self.open_prompt(PromptKind::RunCommand, "Run OS command (capture): ", "", "cmd");
            return;
        }
        if label.contains("save desk") {
            let p = self.start_dir.join("default.dsk");
            match self.save_desktop(&p) {
                Ok(n) => self.set_status(&format!("Saved desktop ({n} windows) to {}", p.display())),
                Err(e) => self.set_status(&format!("Desktop save error: {e}")),
            }
            return;
        }
        if label.contains("open desk") || label.contains("restore desk") {
            let p = self.start_dir.join("default.dsk");
            match self.load_desktop(&p) {
                Ok(n) => self.set_status(&format!("Restored {n} windows from {}", p.display())),
                Err(e) => self.set_status(&format!("Desktop load error: {e}")),
            }
            return;
        }
        if menu_name == "fmgrSort" {
            let sort = if label.contains("ext") {
                FmgrSort::Extension
            } else if label.contains("size") {
                FmgrSort::Size
            } else if label.contains("date") {
                FmgrSort::Date
            } else {
                FmgrSort::Name
            };
            self.fmgr_set_sort(sort);
            return;
        }

        // Per tutte le altre voci (Mark, Block, Undo, Redo, Fold, About, macro, ecc.) esegue l'AML reale da `MENU.AML`!
        let _ = self.vm.exec_menu_item(obj, menu_name, item_idx, &mut self.host);
        self.ensure_cursor_visible();
    }

    fn handle_normal_key(&mut self, key: &str, ch: Option<char>) {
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
            "<f4>" => {
                let dir = self.start_dir.clone();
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
            "<ctrl f12>" => {
                self.open_macro_list_popup();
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
                self.open_window_list_popup(PopupAction::FileList, "Open Files");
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
            "<alt f4>" => {
                self.translations_enabled = !self.translations_enabled;
                self.set_status(&format!(
                    "Translate {} ({} entries)",
                    if self.translations_enabled { "ON" } else { "OFF" },
                    self.translations.len()
                ));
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
        let sub = bar.and_then(|b| b.items.get(bar_index)).and_then(|i| i.submenu.clone());
        self.host.wm.active_menu = Some(ActiveMenuState {
            bar_index,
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

        match key {
            "<up>" => {
                if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                    c.move_rel(-1, 0, max_row);
                }
            }
            "<down>" => {
                if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                    c.move_rel(1, 0, max_row);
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
                self.cycle_window();
                return;
            }
            "<enter>" => {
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
                        return;
                    }
                }
            }
            "<backspace>" | "<ctrl backspace>" => {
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
            "<alt o>" => self.fmgr_set_sort(FmgrSort::Extension),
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
                    if let Some(bid) = self.host.wm.get(top).and_then(|w| w.buf_id)
                        && let Some(buf) = self.vm.buffers.get_mut(bid) {
                            fm.populate_buffer(buf);
                        }
                    self.status_hint = format!("{mc} marked (all)");
                }
            }
            "<alt u>" => {
                if let Some(fm) = self.fmgr_windows.get_mut(&top) {
                    fm.mark_all(false);
                    if let Some(bid) = self.host.wm.get(top).and_then(|w| w.buf_id)
                        && let Some(buf) = self.vm.buffers.get_mut(bid) {
                            fm.populate_buffer(buf);
                        }
                    self.status_hint = "0 marked".into();
                }
            }
            "<alt i>" => {
                if let Some(fm) = self.fmgr_windows.get_mut(&top) {
                    fm.invert_marks();
                    let mc = fm.marked_count();
                    if let Some(bid) = self.host.wm.get(top).and_then(|w| w.buf_id)
                        && let Some(buf) = self.vm.buffers.get_mut(bid) {
                            fm.populate_buffer(buf);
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
                let prefill = self
                    .selected_fmgr_file_path()
                    .map(|p| format!("{}/b16", p.display()))
                    .unwrap_or_else(|| "/b16".into());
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
            _ if ch == Some('N') || ch == Some('M') => {
                let row = self.vm.buffers.cursor(cid).map(|c| c.pos.row).unwrap_or(1);
                if let Some(e) = self.fmgr_windows.get(&top).and_then(|fm| fm.entry_at_row(row)).cloned()
                    && !e.is_parent {
                        self.open_prompt(
                            PromptKind::FmgrRenameTo { source: e.path },
                            "Rename/Move to: ",
                            &e.name,
                            "fmgr_rename",
                        );
                    }
            }
            _ if ch == Some('D') => {
                self.fmgr_prompt_delete(top, cid);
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
                // Lowercase letter quick-jump (`KBD.AML`: `onhotkey c`)
                if let Some(c) = ch
                    && (c.is_ascii_lowercase() || c.is_ascii_digit())
                        && let Some(fm) = self.fmgr_windows.get(&top) {
                            let cur_row = self.vm.buffers.cursor(cid).map(|cu| cu.pos.row).unwrap_or(1);
                            let n = fm.entries.len();
                            for offset in 1..=n {
                                let idx = (cur_row - 1 + offset) % n;
                                if fm.entries[idx]
                                    .name
                                    .chars()
                                    .next()
                                    .is_some_and(|fc| fc.to_ascii_lowercase() == c)
                                {
                                    if let Some(cu) = self.vm.buffers.cursor_mut(cid) {
                                        cu.move_to(idx + 1, 1);
                                    }
                                    break;
                                }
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
                if let Some(bid) = self.host.wm.get(top).and_then(|w| w.buf_id)
                    && let Some(buf) = self.vm.buffers.get_mut(bid) {
                        fm.populate_buffer(buf);
                    }
                if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                    c.move_rel(1, 0, max_row);
                }
                self.status_hint = format!("{mc} marked | Enter:Open BkSp:Up Space:Mark c:Copy r:Ren d:Del F10:Menu");
            }
    }

    fn fmgr_prompt_delete(&mut self, top: WinId, cid: aurora_core::CursId) {
        let row = self.vm.buffers.cursor(cid).map(|c| c.pos.row).unwrap_or(1);
        if let Some(fm) = self.fmgr_windows.get(&top) {
            let targets: Vec<PathBuf> = fm.target_entries(row).into_iter().map(|e| e.path).collect();
            if !targets.is_empty() {
                let label = format!("Delete {} item(s)? (y/n): ", targets.len());
                self.open_prompt(PromptKind::FmgrDeleteConfirm { targets }, &label, "", "confirm");
            }
        }
    }

    fn fmgr_set_sort(&mut self, sort: FmgrSort) {
        if let Some(top) = self.host.wm.top_window()
            && let Some(fm) = self.fmgr_windows.get_mut(&top) {
                fm.sort = sort;
                let _ = fm.refresh();
                if let Some(bid) = self.host.wm.get(top).and_then(|w| w.buf_id)
                    && let Some(buf) = self.vm.buffers.get_mut(bid) {
                        fm.populate_buffer(buf);
                    }
                self.set_status(&format!("Sorted by {}", sort.label()));
            }
    }

    fn fmgr_apply_filter(&mut self, filter: Option<String>) {
        if let Some(top) = self.host.wm.top_window()
            && let Some(fm) = self.fmgr_windows.get_mut(&top) {
                fm.filter = filter.clone();
                let _ = fm.refresh();
                let eot = format!("-- {} items --", fm.entries.len());
                if let Some(bid) = self.host.wm.get(top).and_then(|w| w.buf_id)
                    && let Some(buf) = self.vm.buffers.get_mut(bid) {
                        fm.populate_buffer(buf);
                    }
                if let Some(w) = self.host.wm.get_mut(top) {
                    w.eot_string = eot;
                }
                self.set_status(&format!(
                    "Filter: {}",
                    filter.as_deref().unwrap_or("*.*")
                ));
            }
    }

    fn fmgr_execute_copy(&mut self, targets: &[PathBuf], dest_str: &str) {
        if let Some(top) = self.host.wm.top_window() {
            let res = if let Some(fm) = self.fmgr_windows.get(&top) {
                let entries: Vec<FmgrEntry> = fm
                    .entries
                    .iter()
                    .filter(|e| targets.contains(&e.path))
                    .cloned()
                    .collect();
                let dst = PathBuf::from(dest_str);
                let full_dst = if dst.is_absolute() { dst } else { fm.dir.join(dst) };
                fm.copy_targets(&entries, &full_dst)
            } else {
                Ok(0)
            };
            match res {
                Ok(n) => {
                    let dir = self.fmgr_windows.get(&top).map(|f| f.dir.clone());
                    if let Some(d) = dir {
                        self.fmgr_enter_dir(top, &d);
                    }
                    self.set_status(&format!("Copied {n} file(s)"));
                }
                Err(e) => self.set_status(&format!("Copy error: {e}")),
            }
        }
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
                    if let Some(fm) = self.fmgr_windows.get(&top)
                        && let Some(bid) = self.host.wm.get(top).and_then(|w| w.buf_id)
                            && let Some(buf) = self.vm.buffers.get_mut(bid) {
                                fm.populate_buffer(buf);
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
                    if let Some(fm) = self.fmgr_windows.get(&top)
                        && let Some(bid) = self.host.wm.get(top).and_then(|w| w.buf_id)
                            && let Some(buf) = self.vm.buffers.get_mut(bid) {
                                fm.populate_buffer(buf);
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
                let title = format!("{}\\*.*", fm.dir.display());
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
                    w.status_msg.clear();
                    w.view_top = 1;
                }
            }
        }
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

        match key {
            "<up>" => {
                if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                    c.move_rel(-1, 0, max_row);
                }
            }
            "<down>" => {
                if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                    c.move_rel(1, 0, max_row);
                }
            }
            "<left>" => {
                if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                    c.move_rel(0, -1, max_row);
                }
            }
            "<right>" => {
                if let Some(c) = self.vm.buffers.cursor_mut(cid) {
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
            "<shift left>" | "<shift right>" | "<shift up>" | "<shift down>" | "<shift home>"
            | "<shift end>" => {
                // CUA stream marking (`KBD.AML`: `smark`)
                if self.vm.buffers.current_mark_id().is_none() {
                    self.vm.buffers.start_mark(bid, MarkType::Stream, pos);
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
                }
            }
            "<enter>" => {
                if let Some(b) = self.vm.buffers.get_mut(bid) {
                    b.split_line(pos.row, pos.col);
                }
                if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                    c.move_to(pos.row + 1, 1);
                }
            }
            "<backspace>" => {
                if pos.col > 1 {
                    if let Some(b) = self.vm.buffers.get_mut(bid) {
                        b.delete_chars(pos.row, pos.col - 1, 1);
                    }
                    if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                        c.move_to(pos.row, pos.col - 1);
                    }
                } else if pos.row > 1 {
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
                } else if let Some(b) = self.vm.buffers.get_mut(bid) {
                    b.join_line(pos.row);
                }
            }
            "<tab>" => {
                let spaces = "    ";
                if let Some(b) = self.vm.buffers.get_mut(bid) {
                    b.insert_text(pos.row, pos.col, spaces);
                }
                if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                    c.move_to(pos.row, pos.col + spaces.len());
                }
            }
            "<f2>" => {
                if let Some(b) = self.vm.buffers.get_mut(bid) {
                    b.insert_line_above(pos.row, "");
                }
            }
            "<ctrl enter>" => {
                if let Some(b) = self.vm.buffers.get_mut(bid) {
                    b.insert_line_after(pos.row, "");
                }
                if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                    c.move_to(pos.row + 1, 1);
                }
            }
            "<f6>" => {
                if let Some(b) = self.vm.buffers.get_mut(bid) {
                    b.delete_chars(pos.row, pos.col, 32_000);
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
                if let Some(b) = self.vm.buffers.get_mut(bid)
                    && let Some(p) = b.undo()
                        && let Some(c) = self.vm.buffers.cursor_mut(cid) {
                            c.move_to(p.row, p.col);
                        }
            }
            "<ctrl y>" => {
                if let Some(b) = self.vm.buffers.get_mut(bid)
                    && let Some(p) = b.redo()
                        && let Some(c) = self.vm.buffers.cursor_mut(cid) {
                            c.move_to(p.row, p.col);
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
            "<alt s>" => {
                if let Some(b) = self.vm.buffers.get_mut(bid) {
                    b.split_line(pos.row, pos.col);
                }
            }
            "<alt j>" => {
                if let Some(b) = self.vm.buffers.get_mut(bid) {
                    b.join_line(pos.row);
                }
            }
            "<alt 4>" => {
                if let Some(b) = self.vm.buffers.get_mut(bid) {
                    let txt = b.get_text(pos.row, 1, None);
                    b.insert_line_after(pos.row, txt);
                }
            }
            "<alt 5>" => {
                if let Some(b) = self.vm.buffers.get_mut(bid)
                    && pos.row < b.line_count() {
                        let a = b.get_text(pos.row, 1, None);
                        let c_line = b.get_text(pos.row + 1, 1, None);
                        b.undo.begin_group();
                        b.lines[pos.row - 1].text = c_line;
                        b.lines[pos.row].text = a;
                        b.undo.end_group();
                        b.changed = true;
                    }
            }
            "<grey+>" | "<ctrl ins>" | "<ctrl c>" => {
                self.copy_to_clipboard(bid, pos, false);
            }
            "<grey->" | "<shift del>" => {
                self.copy_to_clipboard(bid, pos, true);
            }
            "<grey*>" | "<shift ins>" | "<ctrl v>" => {
                self.paste_from_clipboard(bid, cid, pos);
            }
            "<f5>" | "<ctrl f>" => {
                let q = self.last_search.clone();
                self.open_prompt(PromptKind::Search, "Find: ", &q, "search");
            }
            "<ctrl l>" => {
                let q = self.last_search.clone();
                if q.is_empty() {
                    self.open_prompt(PromptKind::Search, "Find: ", "", "search");
                } else {
                    self.run_search(&q);
                }
            }
            "<ctrl g>" => {
                let q = self.last_search.clone();
                self.open_prompt(PromptKind::ReplacePattern, "Replace pattern: ", &q, "search");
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
            "<ctrl j>" => {
                self.open_prompt(PromptKind::GotoLine, "Go to line: ", "", "goto");
            }
            "<alt f3>" | "<ctrl ]>" => {
                self.run_goto_match();
            }
            "<alt f7>" => {
                self.run_goto_error();
            }
            "<alt l>" => {
                self.handle_mark_toggle(bid, MarkType::Line, pos);
            }
            "<alt b>" => {
                self.handle_mark_toggle(bid, MarkType::Column, pos);
            }
            "<alt a>" => {
                self.handle_mark_toggle(bid, MarkType::Char, pos);
            }
            "<alt u>" => {
                if let Some(mid) = self.vm.buffers.current_mark_id() {
                    self.vm.buffers.destroy_mark(mid);
                    self.set_status("Unmarked");
                }
            }
            "<alt c>" => {
                if let Some(mid) = self.vm.buffers.current_mark_id() {
                    let _ = self.vm.buffers.copy_block(mid, bid, pos, false);
                    self.set_status("Block copied");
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
            "<alt d>" => {
                if let Some(m) = self
                    .vm
                    .buffers
                    .current_mark_id()
                    .and_then(|id| self.vm.buffers.mark(id))
                    .cloned()
                {
                    if let Some(b) = self.vm.buffers.get_mut(bid) {
                        b.delete_block(&m);
                    }
                    self.vm.buffers.destroy_mark(m.id);
                    self.set_status("Block deleted");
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
            "<alt r>" => {
                if let Some(m) = self.vm.buffers.current_mark_id().and_then(|id| self.vm.buffers.mark(id)).cloned()
                    && let Some(b) = self.vm.buffers.get_mut(bid) {
                        b.format_block(&m, 1, 72);
                    }
            }
            "<alt h>" => {
                let hex_now = self.vm.buffers.get_mut(bid).map(|b| {
                    b.hex_mode = !b.hex_mode;
                    b.hex_mode
                });
                if let Some(on) = hex_now {
                    self.set_status(if on { "Hex mode ON" } else { "Hex mode OFF" });
                }
            }
            _ => {
                if let Some(c_char) = ch {
                    // As-you-type translation (`TRAN.AML`) when typing space after an abbreviation
                    if c_char == ' ' && self.translations_enabled && !self.translations.is_empty()
                        && self.try_expand_translation(bid, cid, pos) {
                            let new_pos = self.vm.buffers.cursor(cid).map(|c| c.pos).unwrap_or(pos);
                            if let Some(b) = self.vm.buffers.get_mut(bid) {
                                b.insert_text(new_pos.row, new_pos.col, " ");
                            }
                            if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                                c.move_to(new_pos.row, new_pos.col + 1);
                            }
                            self.ensure_cursor_visible();
                            return;
                        }

                    let s = c_char.to_string();
                    if let Some(b) = self.vm.buffers.get_mut(bid) {
                        if insert_mode {
                            b.insert_text(pos.row, pos.col, &s);
                        } else {
                            b.overlay_text(pos.row, pos.col, &s);
                        }
                    }
                    if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                        c.move_to(pos.row, pos.col + 1);
                    }
                }
            }
        }

        // Extend active mark automatically when moving cursor
        if let Some(mid) = self.vm.buffers.current_mark_id()
            && let Some(new_pos) = self.vm.buffers.cursor(cid).map(|c| c.pos)
                && let Some(m) = self.vm.buffers.mark_mut(mid)
                    && m.buf_id == bid && m.extending {
                        m.end = new_pos;
                    }
        self.ensure_cursor_visible();
    }

    fn try_expand_translation(&mut self, bid: aurora_core::BufId, cid: aurora_core::CursId, pos: Position) -> bool {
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
        if let Some(replacement) = self.translations.get(&word).cloned() {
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
        false
    }

    /// Authentic Aurora/32 two-press marking (`DOC/FUNCTION.DOX` `markline`/`markcolumn`/`markchar`):
    /// - 1st press: opens mark at cursor (`extending = true`, cursor movement resizes it).
    /// - 2nd press: fixes end at cursor and CLOSES mark (`extending = false`, cursor can move freely for Alt+C/M/D).
    /// - Press on closed mark of same type: adjusts end boundary to cursor (stays closed).
    fn handle_mark_toggle(&mut self, bid: aurora_core::BufId, kind: MarkType, pos: Position) {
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
                self.set_status(&format!("{label} mark adjusted"));
                return;
            }
            // Different kind or buffer -> replace old mark
            self.vm.buffers.destroy_mark(mid);
        }
        self.vm.buffers.start_mark(bid, kind, pos);
        self.set_status(&format!("{label} mark opened"));
    }

    fn copy_to_clipboard(&mut self, bid: aurora_core::BufId, pos: Position, cut: bool) {
        let text = if let Some(m) = self
            .vm
            .buffers
            .current_mark_id()
            .and_then(|id| self.vm.buffers.mark(id))
            .filter(|m| m.buf_id == bid)
            .cloned()
        {
            let joined = self
                .vm
                .buffers
                .get(bid)
                .map(|b| b.extract_mark_lines(&m).join("\n"))
                .unwrap_or_default();
            if cut {
                if let Some(b) = self.vm.buffers.get_mut(bid) {
                    b.delete_block(&m);
                }
                self.vm.buffers.destroy_mark(m.id);
            }
            joined
        } else {
            let line = self
                .vm
                .buffers
                .get(bid)
                .map(|b| b.get_text(pos.row, 1, None))
                .unwrap_or_default();
            if cut
                && let Some(b) = self.vm.buffers.get_mut(bid) {
                    b.delete_line(pos.row);
                }
            line
        };

        self.vm.clipboards.insert(String::new(), text.clone());
        self.host.set_system_clipboard(&text);
        self.set_status(if cut { "Cut to clipboard" } else { "Copied to clipboard" });
    }

    fn paste_from_clipboard(&mut self, bid: aurora_core::BufId, cid: aurora_core::CursId, pos: Position) {
        let text = self
            .host
            .get_system_clipboard()
            .or_else(|| self.vm.clipboards.get("").cloned())
            .unwrap_or_default();
        if text.is_empty() {
            self.set_status("Clipboard empty");
            return;
        }
        let lines: Vec<&str> = text.split('\n').map(|l| l.trim_end_matches('\r')).collect();
        let mut new_pos = None;
        if let Some(b) = self.vm.buffers.get_mut(bid) {
            b.undo.begin_group();
            if lines.len() == 1 {
                b.insert_text(pos.row, pos.col, lines[0]);
                new_pos = Some((pos.row, pos.col + lines[0].chars().count()));
            } else {
                b.split_line(pos.row, pos.col);
                b.insert_text(pos.row, pos.col, lines[0]);
                for (i, mid) in lines[1..lines.len() - 1].iter().enumerate() {
                    b.insert_line_after(pos.row + i, *mid);
                }
                let last_row = pos.row + lines.len() - 1;
                let last_line = lines[lines.len() - 1];
                b.insert_text(last_row, 1, last_line);
                new_pos = Some((last_row, last_line.chars().count() + 1));
            }
            b.undo.end_group();
        }
        if let Some((nr, nc)) = new_pos
            && let Some(c) = self.vm.buffers.cursor_mut(cid) {
                c.move_to(nr, nc);
            }
        self.set_status("Pasted from clipboard");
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
        if event == "<wheelup>" {
            self.handle_normal_key("<up>", None);
            return;
        }
        if event == "<wheeldown>" {
            self.handle_normal_key("<down>", None);
            return;
        }
        if event != "<lbutton>" && event != "<ldouble>" {
            return;
        }
        if let Some((wid, reg)) = self.host.wm.window_at(x, y) {
            self.host.wm.bring_to_front(wid);
            self.sync_active_cursor();
            if reg == WindowRegion::CloseButton {
                self.request_close_active_window();
                return;
            }
            if let Some(win) = self.host.wm.get(wid).cloned() {
                // Click sulla riga menubar (y == rect.y1 + 1): apre esattamente la voce cliccata!
                if win.has_menubar && y == win.rect.y1 + 1 {
                    let bar_idx = self.host.wm.menubar_item_at(&win, x).unwrap_or(0);
                    self.open_menubar(bar_idx);
                    return;
                }
                // Click sulla barra drive del File Manager (`<♦>  <C>  <D> ...`, y == rect.y1 + 2)
                if win.kind == WindowKind::FileManager
                    && !win.fmgr_drives.is_empty()
                    && y == win.rect.y1 + 1 + if win.has_menubar { 1 } else { 0 }
                    && let Some(drv) = self.host.wm.drive_at(&win, x) {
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
                    let click_col = win.view_left + (x - cr.x1) as usize;
                    if let Some(cid) = win.cursor_id {
                        let max_r = win
                            .buf_id
                            .and_then(|b| self.vm.buffers.get(b))
                            .map(|b| b.line_count())
                            .unwrap_or(1);
                        if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                            c.move_to(click_row.min(max_r), click_col);
                        }
                    }
                    if event == "<ldouble>" && win.kind == WindowKind::FileManager {
                        self.handle_fmgr_key("<enter>", None);
                    }
                }
            }
        }
    }

    fn save_current_buffer(&mut self) {
        self.sync_active_cursor();
        if let Some(b) = self.vm.buffers.current_mut() {
            if b.readonly {
                return;
            }
            let p = PathBuf::from(&b.name);
            match b.save_file(&p) {
                Ok(_) => self.set_status(&format!("Saved {}", p.display())),
                Err(e) => self.set_status(&format!("Save failed: {e}")),
            }
        }
    }

    fn run_search(&mut self, query: &str) {
        self.sync_active_cursor();
        let Some(top) = self.host.wm.top_window() else { return };
        let Some(cid) = self.host.wm.get(top).and_then(|w| w.cursor_id) else { return };
        let pos = self.vm.buffers.cursor(cid).map(|c| c.pos).unwrap_or(Position::new(1, 1));
        let start = Position::new(pos.row, pos.col + 1);
        let opt = SearchOptions::from_aml_flags("ix");
        if let Ok(Some(m)) = self
            .vm
            .buffers
            .current()
            .map(|b| b.find(query, start, opt, None, false))
            .transpose()
            .map(|o| o.flatten())
        {
            if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                c.move_to(m.row, m.col);
            }
            self.set_status(&format!("Found at {}:{}", m.row, m.col));
            self.ensure_cursor_visible();
        } else {
            self.set_status(&format!("Not found: {query}"));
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
            .map(|b| b.find(query, start, opt, None, false))
            .transpose()
            .map(|o| o.flatten())
        {
            if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                c.move_to(m.row, m.col);
            }
            self.ensure_cursor_visible();
        }
    }

    fn run_replace_all(&mut self, pattern: &str, replacement: &str) {
        self.sync_active_cursor();
        let Some(top) = self.host.wm.top_window() else { return };
        let Some(cid) = self.host.wm.get(top).and_then(|w| w.cursor_id) else { return };
        let opt = SearchOptions::from_aml_flags("ix");
        match self
            .vm
            .buffers
            .current_mut()
            .map(|b| b.replace(pattern, replacement, Position::new(1, 1), opt, None, true))
            .transpose()
        {
            Ok(Some((count, last_pos))) => {
                if let Some(p) = last_pos
                    && let Some(c) = self.vm.buffers.cursor_mut(cid) {
                        c.move_to(p.row, p.col);
                    }
                self.set_status(&format!("Replaced {count} occurrence(s)"));
                self.ensure_cursor_visible();
            }
            Ok(None) => self.set_status("No active buffer"),
            Err(e) => self.set_status(&format!("Replace error: {e}")),
        }
    }

    fn save_all_modified_buffers(&mut self) {
        let ids: Vec<aurora_core::BufId> = self.vm.buffers.buf_ids().to_vec();
        for bid in ids {
            if let Some(b) = self.vm.buffers.get_mut(bid)
                && b.changed && !b.readonly {
                    let p = PathBuf::from(&b.name);
                    let _ = b.save_file(&p);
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
                            self.confirm = Some(ConfirmState {
                                action: ConfirmAction::CloseActiveWindow,
                                title: "Confirm".into(),
                                message: format!("Save changes to {fname}?"),
                                selected_btn: 0,
                            });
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
            self.confirm = Some(ConfirmState {
                action: ConfirmAction::QuitAll,
                title: "Confirm Exit".into(),
                message: msg,
                selected_btn: 0,
            });
            return;
        }
        self.should_quit = true;
    }

    fn handle_confirm_key(&mut self, key: &str, ch: Option<char>) {
        let Some(mut cf) = self.confirm.take() else {
            return;
        };
        let action = cf.action.clone();
        let choice = match (key, ch.map(|c| c.to_ascii_lowercase())) {
            ("<esc>", _) | (_, Some('c')) => Some(2),
            (_, Some('y')) => Some(0),
            (_, Some('n')) => Some(1),
            ("<enter>", _) => Some(cf.selected_btn),
            ("<left>", _) | ("<shift tab>", _) => {
                cf.selected_btn = (cf.selected_btn + 2) % 3;
                self.confirm = Some(cf);
                None
            }
            ("<right>", _) | ("<tab>", _) => {
                cf.selected_btn = (cf.selected_btn + 1) % 3;
                self.confirm = Some(cf);
                None
            }
            _ => {
                self.confirm = Some(cf);
                None
            }
        };

        if let Some(btn) = choice {
            match btn {
                0 => {
                    // Yes -> save & proceed
                    match action {
                        ConfirmAction::CloseActiveWindow => {
                            self.save_current_buffer();
                            self.close_active_window();
                        }
                        ConfirmAction::QuitAll => {
                            self.save_all_modified_buffers();
                            self.should_quit = true;
                        }
                    }
                }
                1 => {
                    // No -> discard & proceed
                    match action {
                        ConfirmAction::CloseActiveWindow => self.close_active_window(),
                        ConfirmAction::QuitAll => self.should_quit = true,
                    }
                }
                _ => {
                    // Cancel -> stay in editor
                }
            }
        }
    }

    fn close_active_window(&mut self) {
        if let Some(top) = self.host.wm.top_window() {
            let buf_id = self.host.wm.get(top).and_then(|w| w.buf_id);
            self.host.wm.destroy_window(top);
            self.fmgr_windows.remove(&top);
            if let Some(bid) = buf_id {
                self.vm.buffers.destroy_buf(bid);
            }
        }
        if self.host.wm.top_window().is_none() {
            self.should_quit = true;
        } else {
            self.sync_active_cursor();
        }
    }

    fn cycle_window(&mut self) {
        self.host.wm.next_window();
        self.sync_active_cursor();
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
        // Sincronizza flag modalità `T A U` / `REC` sulla finestra Edit attiva
        if let Some(top) = self.host.wm.top_window()
            && let Some(w) = self.host.wm.get_mut(top)
                && w.kind == WindowKind::Edit {
                    let t_flag = if self.translations_enabled { "T " } else { "  " };
                    let rec = if self.recording_macro { "R " } else { "" };
                    w.mode_flags = format!("{rec}{t_flag}A U");
                }

        let vm = &self.vm;
        self.host.wm.render(&mut self.host.screen, &vm.buffers, &|name| {
            vm.objects.get(name).and_then(|o| o.syntax.as_ref())
        });

        if let Some(pop) = &mut self.popup {
            render_popup_list(&mut self.host.screen, &mut pop.list, &self.host.wm.palette);
        }

        if let Some(pr) = &self.prompt {
            let title = match pr.kind {
                PromptKind::IncrementalSearch => "Incremental Search",
                PromptKind::FmgrDeleteConfirm { .. } => "Confirm",
                _ => "Prompt",
            };
            render_prompt_dialog(
                &mut self.host.screen,
                title,
                &pr.label,
                &pr.input,
                &self.host.wm.palette,
            );
        }

        if let Some(cf) = &self.confirm {
            render_confirm_dialog(
                &mut self.host.screen,
                &cf.title,
                &cf.message,
                cf.selected_btn,
                &self.host.wm.palette,
            );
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
        let catalog = load_macro_catalog(&self.vm.bootpath);
        let entries: Vec<PopupEntry> = catalog
            .into_iter()
            .map(|(name, desc)| PopupEntry {
                label: format!("{name:<10} {desc}"),
                payload: name,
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
                Ok(ev) => self.handle_event(ev),
                Err(e) => break Err(e),
            }
        };

        let _ = backend.leave();
        loop_res
    }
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
            wm.menus
                .insert(mname.clone(), runtime_to_ui_menu(mname, mitems));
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
