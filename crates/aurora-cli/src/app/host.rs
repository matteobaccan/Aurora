// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

use super::*;


#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AmlAppAction {
    FmgrUp,
    FmgrUpdate,
    FmgrMark(String),
    FmgrSort(String),
    PlayKey(String),
    EnterSizeKeyMode,
    EnterPanMode,
    SetLineDraw(i32),
    SaveDesk(PathBuf),
    OpenDesk(PathBuf),
}

#[derive(Debug, Clone, Default)]
pub struct FmgrMirror {
    pub current_file: String,
    pub marked_count: usize,
    pub sort_code: String,
    pub opt_flags: String,
}

type ModalDriver = Box<dyn FnMut(&mut VirtualScreen) -> Option<InputEvent>>;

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
    /// Scripted input queue for headless testing of nested AML modal loops (`askbox`/`yncbox`/`getdialog`).
    pub modal_scripted_events: std::collections::VecDeque<InputEvent>,
    /// Live terminal callback installed during `run_interactive` for nested AML modal loops.
    pub modal_driver: Option<ModalDriver>,
    /// Pending `LIB.X` actions requiring `AuroraApp` execution (FMGR / key macro replay).
    pub pending_app_actions: Vec<AmlAppAction>,
    /// Read-only snapshot of active File Manager state exposed to AML `f*` queries.
    pub fmgr_mirror: FmgrMirror,
    /// AML `assignkey`/`savekey`/`openkey`/`erasekey` macro store.
    pub aml_key_macros: HashMap<String, String>,
    /// Set by AML `fbreak`.
    pub fmgr_break_requested: bool,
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
            modal_scripted_events: std::collections::VecDeque::new(),
            modal_driver: None,
            pending_app_actions: Vec::new(),
            fmgr_mirror: FmgrMirror::default(),
            aml_key_macros: HashMap::new(),
            fmgr_break_requested: false,
        }
    }

    pub fn has_modal_io(&self) -> bool {
        self.modal_driver.is_some() || !self.modal_scripted_events.is_empty()
    }

    pub fn next_modal_event(&mut self) -> Option<InputEvent> {
        if let Some(ev) = self.modal_scripted_events.pop_front() {
            return Some(ev);
        }
        if let Some(mut drv) = self.modal_driver.take() {
            let ev = drv(&mut self.screen);
            self.modal_driver = Some(drv);
            return ev;
        }
        None
    }

    pub fn run_modal_prompt(&mut self, title: &str, label: &str, initial: &str) -> String {
        let mut input = initial.to_string();
        let mut cursor = input.chars().count();
        loop {
            render_prompt_dialog_styled(
                &mut self.screen,
                title,
                label,
                &input,
                cursor,
                'd',
                &self.wm.palette,
            );
            let Some(ev) = self.next_modal_event() else {
                return String::new();
            };
            if let InputEvent::Key { aml_name, ch } = ev {
                match aml_name.as_str() {
                    "<esc>" => return String::new(),
                    "<enter>" => return input,
                    "<left>" => cursor = cursor.saturating_sub(1),
                    "<right>" => cursor = (cursor + 1).min(input.chars().count()),
                    "<home>" => cursor = 0,
                    "<end>" => cursor = input.chars().count(),
                    "<ctrl u>" | "<alt u>" => {
                        input.clear();
                        cursor = 0;
                    }
                    "<backspace>" => {
                        if cursor > 0 {
                            let mut chars: Vec<char> = input.chars().collect();
                            chars.remove(cursor - 1);
                            input = chars.into_iter().collect();
                            cursor -= 1;
                        }
                    }
                    "<del>" => {
                        let mut chars: Vec<char> = input.chars().collect();
                        if cursor < chars.len() {
                            chars.remove(cursor);
                            input = chars.into_iter().collect();
                        }
                    }
                    _ => {
                        if let Some(c) = ch {
                            let mut chars: Vec<char> = input.chars().collect();
                            let pos = cursor.min(chars.len());
                            chars.insert(pos, c);
                            input = chars.into_iter().collect();
                            cursor = pos + 1;
                        }
                    }
                }
            }
        }
    }

    pub fn run_modal_confirm(&mut self, title: &str, msg: &str, buttons: &[&str]) -> String {
        let n_btns = buttons.len().max(1);
        let mut selected = 0usize;
        loop {
            render_confirm_dialog_buttons(
                &mut self.screen,
                title,
                msg,
                buttons,
                selected,
                &self.wm.palette,
            );
            let Some(ev) = self.next_modal_event() else {
                return buttons.last().copied().unwrap_or("Cancel").to_string();
            };
            if let InputEvent::Key { aml_name, ch } = ev {
                match aml_name.as_str() {
                    "<esc>" => return buttons.last().copied().unwrap_or("Cancel").to_string(),
                    "<enter>" => return buttons.get(selected).copied().unwrap_or("Ok").to_string(),
                    "<left>" | "<shift tab>" => selected = (selected + n_btns - 1) % n_btns,
                    "<right>" | "<tab>" => selected = (selected + 1) % n_btns,
                    _ => {
                        if let Some(c) = ch {
                            let low = c.to_ascii_lowercase();
                            if let Some(lbl) = buttons.iter().copied().find(|b| {
                                b.chars()
                                    .next()
                                    .is_some_and(|fc| fc.to_ascii_lowercase() == low)
                            }) {
                                return lbl.to_string();
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn run_modal_form(&mut self, mut form: FormDialog) -> (String, Vec<String>) {
        let collect_vals = |f: &FormDialog| -> Vec<String> {
            let mut vals: Vec<String> = f.fields.iter().map(|ff| ff.value.clone()).collect();
            if let Some(lb) = &f.listbox {
                vals.push(lb.items.get(lb.selected).cloned().unwrap_or_default());
            }
            vals
        };
        let initial_vals = collect_vals(&form);
        loop {
            render_form_dialog(&mut self.screen, &form, &self.wm.palette);
            let Some(ev) = self.next_modal_event() else {
                return (String::new(), initial_vals);
            };
            if let InputEvent::Key { aml_name, ch } = ev {
                match aml_name.as_str() {
                    "<esc>" => return (String::new(), initial_vals),
                    "<tab>" => form.focus_next(),
                    "<shift tab>" => form.focus_prev(),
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
                    }
                    "<backspace>" => {
                        if let FormFocus::Field(i) = form.focus
                            && let Some(f) = form.fields.get_mut(i)
                        {
                            f.value.pop();
                        }
                    }
                    "<enter>" => {
                        let vals = collect_vals(&form);
                        match form.focus {
                            FormFocus::CancelButton => return (String::new(), vals),
                            FormFocus::Button(i) => {
                                let lbl = form
                                    .custom_buttons
                                    .get(i)
                                    .cloned()
                                    .unwrap_or_else(|| "Ok".into());
                                return (lbl, vals);
                            }
                            FormFocus::Field(i) if i + 1 < form.fields.len() => {
                                form.focus = FormFocus::Field(i + 1);
                            }
                            _ => {
                                let lbl = form
                                    .custom_buttons
                                    .first()
                                    .cloned()
                                    .unwrap_or_else(|| "Ok".into());
                                return (lbl, vals);
                            }
                        }
                    }
                    _ => {
                        if let Some(c) = ch {
                            match form.focus {
                                FormFocus::Field(i) => {
                                    if let Some(f) = form.fields.get_mut(i) {
                                        f.value.push(c);
                                    }
                                }
                                FormFocus::Check(_) if c == ' ' => form.toggle_focused_check(),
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
                    }
                }
            }
        }
    }

    pub fn run_modal_popup(
        &mut self,
        title: &str,
        entries: Vec<PopupEntry>,
        footer: &str,
    ) -> String {
        let mut popup = PopupList::new(title, entries, footer);
        loop {
            render_popup_list(&mut self.screen, &mut popup, &self.wm.palette);
            let Some(ev) = self.next_modal_event() else {
                return String::new();
            };
            if let InputEvent::Key { aml_name, .. } = ev {
                match aml_name.as_str() {
                    "<esc>" => return String::new(),
                    "<up>" => popup.move_up(),
                    "<down>" => popup.move_down(),
                    "<pgup>" => popup.page_up(8),
                    "<pgdn>" => popup.page_down(8),
                    "<enter>" => {
                        return popup
                            .selected_entry()
                            .map(|e| e.payload.clone())
                            .unwrap_or_default();
                    }
                    _ => {}
                }
            }
        }
    }

    pub(super) fn effective_win(&self) -> Option<WinId> {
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
                let rect = if args.len() >= 4 {
                    Rect {
                        x1: a_int(0),
                        y1: a_int(1),
                        x2: a_int(2),
                        y2: a_int(3),
                    }
                } else {
                    desktop
                };
                let id = self.wm.create_window(rect);
                if args.len() >= 4
                    && let Some(w) = self.wm.get_mut(id)
                {
                    w.maximized = false;
                    w.has_border = true;
                    w.resize_video_surface();
                }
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
                let res = win_arg(0, self)
                    .and_then(|w| self.wm.get(w))
                    .map(|w| {
                        if !w.has_border {
                            ""
                        } else if w.border == aurora_tui::BorderStyle::DOUBLE {
                            "2"
                        } else {
                            "1"
                        }
                    })
                    .unwrap_or("");
                Some(AmlValue::Str(res.into()))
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
            "mono?" => Some(AmlValue::from_bool(
                self.wm.palette.get(aurora_core::palette_slot::EDIT_TEXT)
                    == aurora_core::ColorAttr::from_fg_bg(7, 0),
            )),
            "setborder" => {
                if let Some(top) = self.effective_win()
                    && let Some(w) = self.wm.get_mut(top)
                {
                    let spec = a_str(0);
                    if spec.is_empty() || spec == "0" {
                        w.has_border = false;
                    } else if spec.contains('2') {
                        w.has_border = true;
                        w.border = aurora_tui::BorderStyle::DOUBLE;
                    } else {
                        w.has_border = true;
                        w.border = aurora_tui::BorderStyle::SINGLE;
                    }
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
            "hilite" => {
                let len = a_int(0).max(0) as usize;
                let col = a_int(1);
                let row = a_int(2);
                let attr = aurora_core::ColorAttr(a_int(3) as u8);
                if row >= 0 {
                    for dx in 0..len {
                        let x = col + dx as i32;
                        if x >= 0 {
                            let ch = self
                                .screen
                                .get_cell(x as u16, row as u16)
                                .map(|c| c.ch)
                                .unwrap_or(' ');
                            self.screen.set_cell(x, row, ch, attr);
                        }
                    }
                }
                Some(AmlValue::Int(1))
            }
            "setframe" => {
                if let Some(top) = self.effective_win()
                    && let Some(w) = self.wm.get_mut(top)
                {
                    let s = a_str(0);
                    w.apply_style_flags(&s, false);
                    if s.to_ascii_lowercase().contains('s') {
                        w.has_shadow = true;
                    }
                }
                Some(AmlValue::Int(1))
            }
            "setcolor" => {
                let slot = a_int(0).max(1) as usize;
                let attr = aurora_core::ColorAttr(a_int(1) as u8);
                let mut pal = self.wm.palette.clone();
                pal.set(slot, attr);
                self.wm.set_palette(pal);
                Some(AmlValue::Int(1))
            }
            "setdisplay" => {
                self.screen.display_enabled = args.first().map(|v| v.to_int() != 0).unwrap_or(true);
                Some(AmlValue::Int(1))
            }
            "showcursor" | "hidecursor" | "videoborder" | "setvideo" | "showentry" => {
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
                    listbox: None,
                    custom_buttons: Vec::new(),
                    focus: FormFocus::OkButton,
                });
                Some(AmlValue::Int(1))
            }
            "__dlg_button" => {
                if let Some(d) = &mut self.aml_dlg_draft {
                    let lbl = a_str(0);
                    if !lbl.is_empty() {
                        d.custom_buttons.push(lbl);
                        if d.fields.is_empty() && d.checks.is_empty() && d.listbox.is_none() {
                            d.focus = FormFocus::Button(0);
                        }
                    }
                }
                Some(AmlValue::Int(1))
            }
            "__dlg_listbox" => {
                if let Some(d) = &mut self.aml_dlg_draft {
                    let raw = a_str(0);
                    let items: Vec<String> = if raw.is_empty() {
                        Vec::new()
                    } else {
                        raw.split('\n').map(|s| s.to_string()).collect()
                    };
                    let height = a_int(1).clamp(2, 8) as usize;
                    d.listbox = Some(FormListbox {
                        items,
                        selected: 0,
                        scroll_top: 0,
                        height,
                    });
                    if d.fields.is_empty() && d.checks.is_empty() {
                        d.focus = FormFocus::Listbox;
                    }
                }
                Some(AmlValue::Int(1))
            }
            "__win_maximize" => {
                if let Some(top) = self.effective_win()
                    && let Some(w) = self.wm.get_mut(top)
                {
                    if !w.maximized && !w.minimized {
                        w.saved_rect = Some(w.rect);
                    }
                    w.maximized = true;
                    w.minimized = false;
                    w.rect = desktop;
                    w.resize_video_surface();
                    Some(AmlValue::Int(1))
                } else {
                    Some(AmlValue::Int(0))
                }
            }
            "__win_minimize" => {
                if let Some(top) = self.effective_win()
                    && let Some(w) = self.wm.get_mut(top)
                {
                    if !w.minimized {
                        w.saved_min_rect = Some(w.rect);
                    }
                    w.minimized = true;
                    w.maximized = false;
                    w.rect = Rect {
                        x1: w.rect.x1.clamp(0, (desktop.x2 - 12).max(0)),
                        y1: (desktop.y2 - 1).max(0),
                        x2: (w.rect.x1 + 22).min(desktop.x2),
                        y2: desktop.y2,
                    };
                    w.resize_video_surface();
                    Some(AmlValue::Int(1))
                } else {
                    Some(AmlValue::Int(0))
                }
            }
            "__win_restore" => {
                if let Some(top) = self.effective_win()
                    && let Some(w) = self.wm.get_mut(top)
                {
                    let fallback = Rect {
                        x1: 4.min(desktop.x2),
                        y1: 2.min(desktop.y2),
                        x2: (desktop.x2 - 4).max(10),
                        y2: (desktop.y2 - 2).max(5),
                    };
                    w.rect = w
                        .saved_min_rect
                        .take()
                        .or_else(|| w.saved_rect.take())
                        .unwrap_or(fallback);
                    w.maximized = false;
                    w.minimized = false;
                    w.resize_video_surface();
                    Some(AmlValue::Int(1))
                } else {
                    Some(AmlValue::Int(0))
                }
            }
            "__win_is_max" => Some(AmlValue::from_bool(
                self.effective_win()
                    .and_then(|id| self.wm.get(id))
                    .is_some_and(|w| w.maximized),
            )),
            "__win_is_min" => Some(AmlValue::from_bool(
                self.effective_win()
                    .and_then(|id| self.wm.get(id))
                    .is_some_and(|w| w.minimized),
            )),
            "__win_toolbar" => {
                let opt = a_str(0).to_ascii_lowercase();
                if let Some(top) = self.effective_win()
                    && let Some(w) = self.wm.get_mut(top)
                {
                    w.has_toolbar = match opt.as_str() {
                        "on" | "1" | "true" => true,
                        "off" | "0" | "false" => false,
                        _ => !w.has_toolbar,
                    };
                    let on = w.has_toolbar;
                    w.resize_video_surface();
                    Some(AmlValue::from_bool(on))
                } else {
                    Some(AmlValue::Int(0))
                }
            }
            "__ui_winlist" => {
                if self.has_modal_io() {
                    let entries: Vec<PopupEntry> = self
                        .wm
                        .z_order_ids()
                        .iter()
                        .rev()
                        .filter_map(|&wid| {
                            let w = self.wm.get(wid)?;
                            Some(PopupEntry {
                                label: w.title.clone(),
                                payload: wid.as_u32().to_string(),
                            })
                        })
                        .collect();
                    if entries.is_empty() {
                        Some(AmlValue::Int(0))
                    } else {
                        let chosen = self.run_modal_popup(
                            "Windows",
                            entries,
                            "Enter=Switch  Esc=Cancel",
                        );
                        if let Ok(n) = chosen.parse::<u32>() {
                            let id = WinId::new(n);
                            if self.wm.get(id).is_some() {
                                self.target_win = Some(id);
                                self.wm.bring_to_front(id);
                                return Some(AmlValue::Int(n as i32));
                            }
                        }
                        Some(AmlValue::Int(0))
                    }
                } else {
                    Some(AmlValue::Int(self.wm.window_count() as i32))
                }
            }
            "__ui_gotomenu" | "__ui_gotobar" => {
                let target = a_str(0).to_ascii_lowercase();
                let is_fmgr = self
                    .effective_win()
                    .and_then(|id| self.wm.get(id))
                    .is_some_and(|w| w.kind == WindowKind::FileManager);
                let bar = if is_fmgr {
                    self.wm.fmgr_menubar.clone()
                } else {
                    self.wm.edit_menubar.clone()
                };
                let Some(bar) = bar else {
                    return Some(AmlValue::Int(0));
                };
                let mut bar_index = 0usize;
                let mut active_menu_name: Option<String> = None;
                if !target.is_empty() {
                    if let Some((idx, item)) = bar.items.iter().enumerate().find(|(_, it)| {
                        it.submenu
                            .as_deref()
                            .is_some_and(|s| s.to_ascii_lowercase() == target)
                            || it.parsed.display.to_ascii_lowercase() == target
                    }) {
                        bar_index = idx;
                        active_menu_name = item.submenu.clone();
                    } else if let Some((k, _)) = self
                        .wm
                        .menus
                        .iter()
                        .find(|(k, _)| k.to_ascii_lowercase() == target)
                    {
                        active_menu_name = Some(k.clone());
                    }
                } else {
                    active_menu_name = bar.items.first().and_then(|i| i.submenu.clone());
                }
                self.wm.active_menu = Some(ActiveMenuState {
                    bar_index,
                    pulldown_open: true,
                    active_menu_name,
                    item_index: 0,
                });
                Some(AmlValue::Int(1))
            }
            "__fmgr_up" => {
                self.pending_app_actions.push(AmlAppAction::FmgrUp);
                Some(AmlValue::Int(1))
            }
            "__fmgr_update" => {
                self.pending_app_actions.push(AmlAppAction::FmgrUpdate);
                Some(AmlValue::Int(1))
            }
            "__fmgr_mark" => {
                self.pending_app_actions
                    .push(AmlAppAction::FmgrMark(a_str(0)));
                Some(AmlValue::Int(1))
            }
            "__fmgr_is_marked" => Some(AmlValue::from_bool(self.fmgr_mirror.marked_count > 0)),
            "__fmgr_sort" => {
                let s = a_str(0);
                self.fmgr_mirror.sort_code = s.clone();
                self.pending_app_actions.push(AmlAppAction::FmgrSort(s));
                Some(AmlValue::Int(1))
            }
            "__fmgr_getsort" => Some(AmlValue::Str(if self.fmgr_mirror.sort_code.is_empty() {
                "n".into()
            } else {
                self.fmgr_mirror.sort_code.clone()
            })),
            "__fmgr_getopt" => Some(AmlValue::Str(self.fmgr_mirror.opt_flags.clone())),
            "__fmgr_getfile" => Some(AmlValue::Str(self.fmgr_mirror.current_file.clone())),
            "__fmgr_break" => {
                self.fmgr_break_requested = true;
                Some(AmlValue::Int(1))
            }
            "__key_assign" => {
                self.aml_key_macros.insert(a_str(0), a_str(1));
                Some(AmlValue::Int(1))
            }
            "__key_erase" => {
                self.aml_key_macros.remove(&a_str(0));
                Some(AmlValue::Int(1))
            }
            "__key_play" => {
                let k = a_str(0);
                if self.aml_key_macros.contains_key(&k) {
                    self.pending_app_actions.push(AmlAppAction::PlayKey(k));
                    Some(AmlValue::Int(1))
                } else {
                    Some(AmlValue::Int(0))
                }
            }
            "__key_save" => {
                let path = a_str(0);
                let mut keys: Vec<(&String, &String)> = self.aml_key_macros.iter().collect();
                keys.sort_by_key(|(k, _)| *k);
                let mut out = String::new();
                for (k, v) in keys {
                    out.push_str(&format!("KEY {k}\t{v}\n"));
                }
                let ok = std::fs::write(&path, out).is_ok();
                Some(AmlValue::from_bool(ok))
            }
            "__key_open" => {
                let path = a_str(0);
                if let Ok(content) = std::fs::read_to_string(&path) {
                    let mut count = 0i32;
                    for line in content.lines() {
                        if let Some(rest) = line.strip_prefix("KEY ")
                            && let Some((k, v)) = rest.split_once('\t')
                        {
                            self.aml_key_macros.insert(k.to_string(), v.to_string());
                            count += 1;
                        }
                    }
                    Some(AmlValue::Int(count.max(1)))
                } else {
                    Some(AmlValue::Int(0))
                }
            }
            "__win_sizekey" => {
                self.pending_app_actions.push(AmlAppAction::EnterSizeKeyMode);
                Some(AmlValue::Int(1))
            }
            "__win_pankey" => {
                self.pending_app_actions.push(AmlAppAction::EnterPanMode);
                Some(AmlValue::Int(1))
            }
            "__win_setdraw" => {
                self.pending_app_actions
                    .push(AmlAppAction::SetLineDraw(a_int(0)));
                Some(AmlValue::Int(1))
            }
            "__ui_submenu" => {
                let target = a_str(0).to_ascii_lowercase();
                let found = self
                    .wm
                    .menus
                    .keys()
                    .find(|k| k.to_ascii_lowercase() == target)
                    .cloned();
                if let Some(key) = found {
                    self.wm.active_menu = Some(ActiveMenuState {
                        bar_index: 0,
                        pulldown_open: true,
                        active_menu_name: Some(key),
                        item_index: 0,
                    });
                    Some(AmlValue::Int(1))
                } else {
                    Some(AmlValue::Int(0))
                }
            }
            "__ui_list_popup" => {
                let title = a_str(0);
                let entries: Vec<PopupEntry> = a_str(1)
                    .split('\n')
                    .filter(|s| !s.is_empty())
                    .map(|s| PopupEntry {
                        label: s.to_string(),
                        payload: s.to_string(),
                    })
                    .collect();
                if entries.is_empty() {
                    Some(AmlValue::Str(String::new()))
                } else {
                    let choice =
                        self.run_modal_popup(&title, entries, "Enter=Select  Esc=Cancel");
                    Some(AmlValue::Str(choice))
                }
            }
            "__desk_save" => {
                self.pending_app_actions
                    .push(AmlAppAction::SaveDesk(PathBuf::from(a_str(0))));
                Some(AmlValue::Int(1))
            }
            "__desk_open" => {
                let p = PathBuf::from(a_str(0));
                if p.is_file() {
                    self.pending_app_actions.push(AmlAppAction::OpenDesk(p));
                    Some(AmlValue::Int(1))
                } else {
                    Some(AmlValue::Int(0))
                }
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
            "__ui_has_modal" => Some(AmlValue::from_bool(self.has_modal_io())),
            "__ui_ask" => {
                let prompt = a_str(0);
                let title = a_str(1);
                let init = a_str(2);
                let val = self.run_modal_prompt(&title, &prompt, &init);
                Some(AmlValue::Str(val))
            }
            "__ui_msgbox" => {
                let msg = a_str(0);
                let title = a_str(1);
                let kind = a_str(2);
                let buttons: &[&str] = if kind == "ync" {
                    &["Yes", "No", "Cancel"]
                } else {
                    &["Ok"]
                };
                let choice = self.run_modal_confirm(&title, &msg, buttons);
                Some(AmlValue::Str(choice))
            }
            "__ui_popup" => {
                let name = a_str(0);
                let low = name.to_ascii_lowercase();
                let found = self
                    .wm
                    .menus
                    .iter()
                    .find(|(k, _)| k.to_ascii_lowercase() == low)
                    .map(|(_, m)| m.clone());
                if let Some(menu) = found {
                    let entries: Vec<PopupEntry> = menu
                        .items
                        .iter()
                        .filter(|it| !it.parsed.is_separator)
                        .map(|it| PopupEntry {
                            label: it.parsed.display.clone(),
                            payload: it.parsed.display.clone(),
                        })
                        .collect();
                    if entries.is_empty() {
                        Some(AmlValue::Str(String::new()))
                    } else {
                        let choice = self.run_modal_popup(
                            &menu.name,
                            entries,
                            "Enter=Select  Esc=Cancel",
                        );
                        Some(AmlValue::Str(choice))
                    }
                } else {
                    Some(AmlValue::Str(String::new()))
                }
            }
            "__ui_pickfile" => {
                let mask_arg = a_str(0);
                let mask = if mask_arg.is_empty() { "*.*" } else { mask_arg.as_str() };
                let title = {
                    let t = a_str(1);
                    if t.is_empty() { "Pick File".to_string() } else { t }
                };
                let (dir, pat) = if let Some(pos) = mask.rfind(['/', '\\']) {
                    let d = &mask[..pos];
                    let p = &mask[pos + 1..];
                    (
                        if d.is_empty() {
                            PathBuf::from(".")
                        } else {
                            PathBuf::from(d)
                        },
                        if p.is_empty() { "*.*" } else { p },
                    )
                } else {
                    (PathBuf::from("."), mask)
                };
                let mut entries: Vec<PopupEntry> = Vec::new();
                if let Ok(rd) = std::fs::read_dir(&dir) {
                    for ent in rd.flatten() {
                        let fname = ent.file_name().to_string_lossy().to_string();
                        if pat == "*.*" || pat == "*" || pickfile_glob_match(pat, &fname) {
                            let full = ent.path().to_string_lossy().to_string();
                            entries.push(PopupEntry {
                                label: fname,
                                payload: full,
                            });
                        }
                    }
                }
                entries.sort_by(|a, b| {
                    a.label
                        .to_ascii_lowercase()
                        .cmp(&b.label.to_ascii_lowercase())
                });
                if entries.is_empty() {
                    Some(AmlValue::Str(String::new()))
                } else {
                    let choice =
                        self.run_modal_popup(&title, entries, "Enter=Select  Esc=Cancel");
                    Some(AmlValue::Str(choice))
                }
            }
            "__dlg_run" => {
                if let Some(d) = self.aml_dlg_draft.take() {
                    if self.has_modal_io() {
                        let (btn, vals) = self.run_modal_form(d);
                        self.last_dialog_values = vals;
                        Some(AmlValue::Str(btn))
                    } else {
                        let mut vals: Vec<String> =
                            d.fields.iter().map(|f| f.value.clone()).collect();
                        if let Some(lb) = &d.listbox {
                            vals.push(lb.items.get(lb.selected).cloned().unwrap_or_default());
                        }
                        self.last_dialog_values = vals;
                        self.pending_aml_dialog = Some(d);
                        let btn = d_btn_fallback(&self.pending_aml_dialog);
                        Some(AmlValue::Str(btn))
                    }
                } else {
                    Some(AmlValue::Str(String::new()))
                }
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

fn d_btn_fallback(d: &Option<FormDialog>) -> String {
    d.as_ref()
        .and_then(|f| f.custom_buttons.first().cloned())
        .unwrap_or_else(|| "Ok".into())
}

fn pickfile_glob_match(pattern: &str, name: &str) -> bool {
    let p: Vec<char> = pattern.to_ascii_lowercase().chars().collect();
    let s: Vec<char> = name.to_ascii_lowercase().chars().collect();
    let (mut pi, mut si) = (0usize, 0usize);
    let mut star_pi: Option<usize> = None;
    let mut star_si = 0usize;
    while si < s.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == s[si]) {
            pi += 1;
            si += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_pi = Some(pi);
            pi += 1;
            star_si = si;
        } else if let Some(sp) = star_pi {
            pi = sp + 1;
            star_si += 1;
            si = star_si;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}
