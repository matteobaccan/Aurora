// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Applicazione interattiva completa di Aurora-RS:
//! - Avvia `MAIN.AML` (caricando `COLOR.AML` 74 slot, `MENU.AML` 23 menu, `KBD.AML`, `SYNTAX.AML`)
//! - Se lanciato senza file, apre subito il **File Manager** (`WindowKind::FileManager`, verde `FMGR_*`)
//!   da cui navigare le cartelle e aprire file con `Invio` o doppio click
//! - Apre finestre **Edit** (`WindowKind::Edit`, blu `EDIT_*`) con syntax highlighting automatico
//! - Menu bar e menu a tendina reali da `MENU.AML` (`F10`, `Alt+<lettera>`, click mouse) con esecuzione azioni
//! - Prompt inline (`Ctrl+F` cerca, `Alt+E` apri, `Save As`) e barra di stato classica in basso.

use crate::fmgr::{FileManagerState, FmgrSort};
use aurora_aml::{AmlValue, AmlVm, HostUi, RuntimeMenuItem};
use aurora_buffer::MarkType;
use aurora_core::{Position, Result, TextEncoding, WinId, palette_slot};
use aurora_lib::EMBEDDED_LIB_AML;
use aurora_regex::SearchOptions;
use aurora_tui::{
    ActiveMenuState, AnsiTerminalBackend, HeadlessBackend, InputEvent, RawTerminal, Rect,
    TerminalBackend, UiMenu, UiMenuItem, VirtualScreen, WindowKind, WindowManager, WindowRegion,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PromptKind {
    OpenFile,
    SaveAs,
    Search,
}

#[derive(Debug, Clone)]
pub struct PromptState {
    pub kind: PromptKind,
    pub label: String,
    pub input: String,
}

pub struct TuiHost {
    pub screen: VirtualScreen,
    pub wm: WindowManager,
    pub messages: Vec<String>,
    pub headless: HeadlessBackend,
}

impl TuiHost {
    pub fn new(cols: u16, rows: u16) -> Self {
        Self {
            screen: VirtualScreen::new(cols, rows),
            wm: WindowManager::new(),
            messages: Vec::new(),
            headless: HeadlessBackend::new(cols, rows),
        }
    }
}

impl HostUi for TuiHost {
    fn on_say(&mut self, msg: &str) {
        self.messages.push(msg.to_string());
        if let Some(top) = self.wm.top_window() {
            if let Some(w) = self.wm.get_mut(top) {
                w.status_msg = msg.to_string();
            }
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

    fn call_ui_builtin(&mut self, name: &str, args: &[AmlValue]) -> Option<AmlValue> {
        match name {
            "createwindow" => {
                let id = self.wm.create_window(Rect {
                    x1: 0,
                    y1: 0,
                    x2: self.screen.width as i32 - 1,
                    y2: (self.screen.height as i32 - 2).max(3),
                });
                Some(AmlValue::Int(id.as_u32() as i32))
            }
            "destroywindow" => {
                let ok = self
                    .wm
                    .top_window()
                    .is_some_and(|w| self.wm.destroy_window(w));
                Some(AmlValue::from_bool(ok))
            }
            "getcurrwin" => Some(AmlValue::Int(
                self.wm.top_window().map(|w| w.as_u32() as i32).unwrap_or(0),
            )),
            "settitle" => {
                if let Some(top) = self.wm.top_window() {
                    if let Some(w) = self.wm.get_mut(top) {
                        w.title = args.first().map(|v| v.to_aml_string()).unwrap_or_default();
                    }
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
    pub status_hint: String,
    pub should_quit: bool,
    pub start_dir: PathBuf,
    pub last_search: String,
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

        let mut app = Self {
            vm,
            host,
            fmgr_windows: HashMap::new(),
            prompt: None,
            status_hint: String::new(),
            should_quit: false,
            start_dir: start_dir.to_path_buf(),
            last_search: String::new(),
        };

        // 3. Comportamento classico Aurora: senza argomenti parte nel File Manager della cartella corrente!
        if initial_files.is_empty() {
            app.open_file_manager(start_dir)?;
        } else {
            for f in initial_files {
                if f.is_dir() {
                    app.open_file_manager(f)?;
                } else {
                    app.open_edit_file(f)?;
                }
            }
        }

        Ok(app)
    }

    /// Area desktop utilizzabile dalle finestre (lascia 1 riga in basso per la status line).
    fn desktop_rect(&self) -> Rect {
        Rect {
            x1: 0,
            y1: 0,
            x2: (self.host.screen.width as i32 - 1).max(10),
            y2: (self.host.screen.height as i32 - 2).max(5),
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
        if let Some(win) = self.host.wm.get_mut(wid) {
            win.title = format!("File Manager: {}", fmgr.dir.display());
            win.has_menubar = has_bar;
            win.has_shadow = false;
            win.eot_string = format!("-- {} items --", fmgr.entries.len());
            win.buf_id = Some(bid);
            win.cursor_id = Some(cid);
            win.view_top = 1;
            win.view_left = 1;
        }
        self.fmgr_windows.insert(wid, fmgr);
        self.vm.event_obj = "fmgr".into();
        self.status_hint = "Enter:Open  BkSp:Up  Space:Mark  F5:Refresh  F10:Menu  Alt+X:Exit".into();
        Ok(wid)
    }

    pub fn open_edit_file(&mut self, path: &Path) -> Result<WinId> {
        let bid = if path.is_file() {
            self.vm
                .buffers
                .load_file(path, None, TextEncoding::Cp437)?
        } else {
            self.vm
                .buffers
                .create_buf(path.to_string_lossy().to_string())
        };
        let cid = self.vm.buffers.create_cursor(bid)?;
        self.vm.buffers.set_current_cursor(cid);

        let syn_obj = self.resolve_syntax_for_path(path);
        let wid = self
            .host
            .wm
            .create_window_of_kind(self.desktop_rect(), WindowKind::Edit);
        let has_bar = self.host.wm.edit_menubar.is_some();
        if let Some(win) = self.host.wm.get_mut(wid) {
            win.title = path.to_string_lossy().to_string();
            win.has_menubar = has_bar;
            win.has_shadow = false;
            win.buf_id = Some(bid);
            win.cursor_id = Some(cid);
            win.syntax_obj = syn_obj;
            win.view_top = 1;
            win.view_left = 1;
        }
        self.vm.event_obj = "edit".into();
        self.status_hint = "F3:Save  F4:Files  F10:Menu  Ctrl+F:Find  Ctrl+U:Undo  Alt+Q:Close".into();
        Ok(wid)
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
        // Carica on-demand da `<bootpath>/SYN/<obj>.AML`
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
        if let Some(top) = self.host.wm.top_window() {
            if let Some(win) = self.host.wm.get(top) {
                if let Some(cid) = win.cursor_id {
                    self.vm.buffers.set_current_cursor(cid);
                }
                self.vm.event_obj = match win.kind {
                    WindowKind::FileManager => "fmgr".into(),
                    _ => "edit".into(),
                };
            }
        }
    }

    /// Gestisce un singolo evento tastiera/mouse/resize (usato sia dal loop live che dai test!).
    pub fn handle_event(&mut self, ev: InputEvent) {
        match ev {
            InputEvent::Resize { cols, rows } => {
                self.host.screen.resize(cols, rows);
                let rect = self.desktop_rect();
                if let Some(top) = self.host.wm.top_window() {
                    if let Some(w) = self.host.wm.get_mut(top) {
                        w.rect = rect;
                        w.resize_video_surface();
                    }
                }
            }
            InputEvent::Key { aml_name, ch } => {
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

    fn handle_prompt_key(&mut self, key: &str, ch: Option<char>) {
        match key {
            "<esc>" => {
                self.prompt = None;
            }
            "<enter>" => {
                if let Some(pr) = self.prompt.take() {
                    let val = pr.input.trim().to_string();
                    if !val.is_empty() {
                        match pr.kind {
                            PromptKind::OpenFile => {
                                let p = PathBuf::from(&val);
                                let full = if p.is_absolute() { p } else { self.start_dir.join(p) };
                                if full.is_dir() {
                                    let _ = self.open_file_manager(&full);
                                } else {
                                    let _ = self.open_edit_file(&full);
                                }
                            }
                            PromptKind::SaveAs => {
                                let p = PathBuf::from(&val);
                                if let Some(b) = self.vm.buffers.current_mut() {
                                    b.name = p.to_string_lossy().to_string();
                                    match b.save_file(&p) {
                                        Ok(_) => self.set_status(&format!("Saved {}", p.display())),
                                        Err(e) => self.set_status(&format!("Save error: {e}")),
                                    }
                                    if let Some(top) = self.host.wm.top_window() {
                                        if let Some(w) = self.host.wm.get_mut(top) {
                                            w.title = p.to_string_lossy().to_string();
                                        }
                                    }
                                }
                            }
                            PromptKind::Search => {
                                self.last_search = val.clone();
                                self.run_search(&val);
                            }
                        }
                    }
                }
            }
            "<backspace>" => {
                if let Some(pr) = &mut self.prompt {
                    pr.input.pop();
                }
            }
            _ => {
                if let Some(c) = ch {
                    if let Some(pr) = &mut self.prompt {
                        pr.input.push(c);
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
                    if let Some(it) = m.items.get(idx) {
                        if let Some(sub) = &it.submenu {
                            st.active_menu_name = Some(sub.clone());
                            st.item_index = 0;
                            self.host.wm.active_menu = Some(st);
                            return;
                        }
                    }
                    self.host.wm.active_menu = None;
                    self.execute_menu_action(&m.name, idx);
                } else {
                    self.host.wm.active_menu = None;
                }
            }
            _ => {
                if let Some(c) = ch {
                    if let Some(m) = &cur_menu {
                        if let Some(idx) = st.select_by_hotkey(m, c) {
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
                    }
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
        if label.contains("open..") || label.contains("open binary") {
            self.prompt = Some(PromptState {
                kind: PromptKind::OpenFile,
                label: "Open file/dir: ".into(),
                input: String::new(),
            });
            return;
        }
        if label.contains("save as") {
            self.prompt = Some(PromptState {
                kind: PromptKind::SaveAs,
                label: "Save as: ".into(),
                input: self
                    .vm
                    .buffers
                    .current()
                    .map(|b| b.name.clone())
                    .unwrap_or_default(),
            });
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
        if label.trim_start().starts_with("save") {
            self.save_current_buffer();
            return;
        }
        if label.contains("file manager") {
            let dir = self.start_dir.clone();
            let _ = self.open_file_manager(&dir);
            return;
        }
        if label.contains("close all") {
            self.should_quit = true;
            return;
        }
        if label.trim_start().starts_with("close") {
            self.close_active_window();
            return;
        }
        if label.contains("find..") {
            self.prompt = Some(PromptState {
                kind: PromptKind::Search,
                label: "Find (Aurora regex/text): ".into(),
                input: self.last_search.clone(),
            });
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
        if menu_name == "fmgrSort" {
            let sort = if label.contains("ext") {
                FmgrSort::Extension
            } else if label.contains("size") {
                FmgrSort::Size
            } else {
                FmgrSort::Name
            };
            if let Some(top) = self.host.wm.top_window() {
                if let Some(fm) = self.fmgr_windows.get_mut(&top) {
                    fm.sort = sort;
                    let _ = fm.refresh();
                    if let Some(bid) = self.host.wm.get(top).and_then(|w| w.buf_id) {
                        if let Some(buf) = self.vm.buffers.get_mut(bid) {
                            fm.populate_buffer(buf);
                        }
                    }
                }
            }
            return;
        }

        // Per tutte le altre voci (Mark, Block, Undo, Redo, Fold, About, macro, ecc.) esegue l'AML reale da `MENU.AML`!
        let _ = self.vm.exec_menu_item(obj, menu_name, item_idx, &mut self.host);
        self.ensure_cursor_visible();
    }

    fn handle_normal_key(&mut self, key: &str, ch: Option<char>) {
        // Scorciatoie globali di Aurora (`KBD.AML`)
        match key {
            "<alt x>" => {
                self.should_quit = true;
                return;
            }
            "<alt q>" => {
                self.close_active_window();
                return;
            }
            "<f10>" => {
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
                self.prompt = Some(PromptState {
                    kind: PromptKind::OpenFile,
                    label: "Open file/dir: ".into(),
                    input: String::new(),
                });
                return;
            }
            "<ctrl a>" => {
                self.cycle_window();
                return;
            }
            _ => {}
        }

        // Alt+<hotkey menu bar> (es. `<alt f>` apre `&File`, `<alt w>` `&Window`, ecc.)
        if let Some(rest) = key.strip_prefix("<alt ").and_then(|s| s.strip_suffix('>')) {
            if rest.len() == 1 {
                let hk = rest.chars().next().unwrap();
                let bar = if self.active_window_kind() == Some(WindowKind::FileManager) {
                    self.host.wm.fmgr_menubar.clone()
                } else {
                    self.host.wm.edit_menubar.clone()
                };
                if let Some(bar) = bar {
                    if let Some(idx) = bar.find_hotkey(hk) {
                        self.open_menubar(idx);
                        return;
                    }
                }
            }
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
            "<backspace>" => {
                let parent = self
                    .fmgr_windows
                    .get(&top)
                    .and_then(|fm| fm.dir.parent().map(|p| p.to_path_buf()));
                if let Some(p) = parent {
                    self.fmgr_enter_dir(top, &p);
                }
            }
            "<f5>" => {
                let cur_dir = self.fmgr_windows.get(&top).map(|fm| fm.dir.clone());
                if let Some(d) = cur_dir {
                    self.fmgr_enter_dir(top, &d);
                }
            }
            _ if ch == Some(' ') => {
                let row = self.vm.buffers.cursor(cid).map(|c| c.pos.row).unwrap_or(1);
                if let Some(fm) = self.fmgr_windows.get_mut(&top) {
                    if fm.toggle_mark(row) {
                        let mc = fm.marked_count();
                        if let Some(bid) = self.host.wm.get(top).and_then(|w| w.buf_id) {
                            if let Some(buf) = self.vm.buffers.get_mut(bid) {
                                fm.populate_buffer(buf);
                            }
                        }
                        if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                            c.move_rel(1, 0, max_row);
                        }
                        self.status_hint = format!("{mc} marked | Enter:Open  BkSp:Up  Space:Mark  F10:Menu  Alt+X:Exit");
                    }
                }
            }
            _ => {}
        }
        self.ensure_cursor_visible();
    }

    fn fmgr_enter_dir(&mut self, wid: WinId, dir: &Path) {
        if let Some(fm) = self.fmgr_windows.get_mut(&wid) {
            fm.dir = crate::fmgr::clean_display_path(
                std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf()),
            );
            if fm.refresh().is_ok() {
                let title = format!("File Manager: {}", fm.dir.display());
                let eot = format!("-- {} items --", fm.entries.len());
                if let Some(bid) = self.host.wm.get(wid).and_then(|w| w.buf_id) {
                    if let Some(buf) = self.vm.buffers.get_mut(bid) {
                        fm.populate_buffer(buf);
                    }
                }
                if let Some(cid) = self.host.wm.get(wid).and_then(|w| w.cursor_id) {
                    if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                        c.move_to(1, 1);
                    }
                }
                if let Some(w) = self.host.wm.get_mut(wid) {
                    w.title = title;
                    w.eot_string = eot;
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
            "<ctrl home>" | "<ctrl pgup>" => {
                if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                    c.move_to(1, 1);
                }
            }
            "<ctrl end>" | "<ctrl pgdn>" => {
                if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                    c.move_to(max_row, 1);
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
            "<f3>" | "<ctrl s>" => {
                self.save_current_buffer();
            }
            "<ctrl u>" => {
                if let Some(b) = self.vm.buffers.get_mut(bid) {
                    if let Some(p) = b.undo() {
                        if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                            c.move_to(p.row, p.col);
                        }
                    }
                }
            }
            "<ctrl r>" => {
                if let Some(b) = self.vm.buffers.get_mut(bid) {
                    if let Some(p) = b.redo() {
                        if let Some(c) = self.vm.buffers.cursor_mut(cid) {
                            c.move_to(p.row, p.col);
                        }
                    }
                }
            }
            "<ctrl f>" => {
                self.prompt = Some(PromptState {
                    kind: PromptKind::Search,
                    label: "Find: ".into(),
                    input: self.last_search.clone(),
                });
            }
            "<alt l>" => {
                self.vm.buffers.start_mark(bid, MarkType::Line, pos);
            }
            "<alt b>" => {
                self.vm.buffers.start_mark(bid, MarkType::Column, pos);
            }
            "<alt u>" => {
                if let Some(mid) = self.vm.buffers.current_mark_id() {
                    self.vm.buffers.destroy_mark(mid);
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
                }
            }
            "<alt h>" => {
                if let Some(b) = self.vm.buffers.get_mut(bid) {
                    b.hex_mode = !b.hex_mode;
                }
            }
            _ => {
                if let Some(c_char) = ch {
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
        self.ensure_cursor_visible();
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
                self.close_active_window();
                return;
            }
            if let Some(win) = self.host.wm.get(wid) {
                // Click sulla riga menubar (y == rect.y1 + 1)
                if win.has_menubar && y == win.rect.y1 + 1 {
                    self.open_menubar(0);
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
        // Porta la finestra più in fondo in cima (stile `nextwindow`)
        // (usa le chiavi in fmgr/buffers tramite WindowManager)
        self.sync_active_cursor();
    }

    fn set_status(&mut self, msg: &str) {
        self.status_hint = msg.to_string();
        if let Some(top) = self.host.wm.top_window() {
            if let Some(w) = self.host.wm.get_mut(top) {
                w.status_msg = msg.to_string();
            }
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

    /// Disegna l'intero schermo (finestre MDI + menu bar + pulldown + status line / prompt bar).
    pub fn render(&mut self) {
        let vm = &self.vm;
        self.host.wm.render(&mut self.host.screen, &vm.buffers, &|name| {
            vm.objects.get(name).and_then(|o| o.syntax.as_ref())
        });

        let y = (self.host.screen.height as i32 - 1).max(0);
        let w = self.host.screen.width as i32;
        let pal = &self.host.wm.palette;

        if let Some(pr) = &self.prompt {
            let attr = pal.get(palette_slot::EDIT_TITLE);
            for x in 0..w {
                self.host.screen.set_cell(x, y, ' ', attr);
            }
            let text = format!(" {}{}", pr.label, pr.input);
            self.host.screen.write_str(0, y, &text, attr);
            let cx = (text.chars().count() as i32).min(w - 1) as u16;
            self.host.screen.cursor_pos = Some((cx, y as u16));
        } else {
            let attr = pal.get(palette_slot::EDIT_MENU);
            for x in 0..w {
                self.host.screen.set_cell(x, y, ' ', attr);
            }
            let info = if let Some(top) = self.host.wm.top_window() {
                if let Some(win) = self.host.wm.get(top) {
                    let pos = win
                        .cursor_id
                        .and_then(|cid| self.vm.buffers.cursor(cid))
                        .map(|c| c.pos)
                        .unwrap_or(Position::new(1, 1));
                    let ins = win
                        .cursor_id
                        .and_then(|cid| self.vm.buffers.cursor(cid))
                        .map(|c| if c.insert_mode { "INS" } else { "OVR" })
                        .unwrap_or("INS");
                    let mod_flag = win
                        .buf_id
                        .and_then(|bid| self.vm.buffers.get(bid))
                        .map(|b| if b.changed { "*" } else { " " })
                        .unwrap_or(" ");
                    format!(" L:{:<4} C:{:<3} {ins} {mod_flag} | {}", pos.row, pos.col, self.status_hint)
                } else {
                    self.status_hint.clone()
                }
            } else {
                self.status_hint.clone()
            };
            let clipped: String = info.chars().take(w as usize).collect();
            self.host.screen.write_str(0, y, &clipped, attr);
        }
    }

    /// Avvia il loop interattivo reale sul terminale (Windows / Linux / macOS).
    pub fn run_interactive(&mut self) -> Result<()> {
        let mut raw = RawTerminal::enter()?;
        let (cols, rows) = raw.size();
        self.host.screen.resize(cols, rows);
        let rect = self.desktop_rect();
        if let Some(top) = self.host.wm.top_window() {
            if let Some(w) = self.host.wm.get_mut(top) {
                w.rect = rect;
                w.resize_video_surface();
            }
        }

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
    wm.menus.clear();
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
