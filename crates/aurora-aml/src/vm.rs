// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Runtime e Macchina Virtuale per Aurora Macro Language (AML).
//!
//! Implementa:
//! - Sistema oggetti con ereditarietà multipla dinamica (`object`, `settype`, `setobjtype`, `pass`)
//! - Valutazione completa di tutti gli statement/espressioni AML, `#if`, `#exec`, `include`, `eval`
//! - Integrazione diretta con `aurora-buffer`, `aurora-regex`, `aurora-syntax`
//! - Coda eventi e loop ricorsivo `process` / `dispatch` / `endprocess`
//! - Built-in strings, array, oggetti, eventi, file I/O, sistema, buffer, cursori, mark, blocchi, undo, fold, search/replace, syntax.

use crate::ast::*;
use crate::parser::{parse_bytes, parse_source};
use crate::value::{AmlValue, parse_aml_int};
use aurora_buffer::{
    BufferManager, CaseMode, JustifyMode, MarkType, SortOptions, detab_string, entab_string,
};
use aurora_core::{
    AuroraError, AuroraPalette, BufId, ColorAttr, CursId, MarkId, Position, Result, TextEncoding,
    decode_cp437, encode_cp437_lossless,
};
use aurora_regex::{SearchOptions, search_str};
use aurora_syntax::{SyntaxDef, SyntaxOptions};
use std::collections::{HashMap, VecDeque};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Definizione di una funzione, evento o key handler registrata su un oggetto AML.
#[derive(Debug, Clone)]
pub struct FuncDef {
    pub name: String,
    pub params: Vec<String>,
    pub body: Vec<Stmt>,
    pub is_const: bool,
    pub vis: Visibility,
}

/// Voce di menu compilata a runtime.
#[derive(Debug, Clone)]
pub struct RuntimeMenuItem {
    pub label: String,
    pub action: Option<Expr>,
    pub submenu: Option<String>,
}

/// Oggetto AML con variabili, funzioni, ereditarietà multipla, menu e syntax highlighting.
#[derive(Debug, Clone, Default)]
pub struct AmlObject {
    pub name: String,
    pub parents: Vec<String>,
    pub vars: HashMap<String, AmlValue>,
    pub funcs: HashMap<String, FuncDef>,
    pub menus: HashMap<String, Vec<RuntimeMenuItem>>,
    pub menubars: HashMap<String, Vec<RuntimeMenuItem>>,
    pub syntax: Option<SyntaxDef>,
}

impl AmlObject {
    pub fn new(name: impl Into<String>, parents: Vec<String>) -> Self {
        Self {
            name: name.into(),
            parents,
            ..Default::default()
        }
    }
}

/// Evento accodato nella event queue della VM.
#[derive(Debug, Clone)]
pub struct AmlEvent {
    pub target_obj: Option<String>,
    pub name: String,
    pub args: Vec<AmlValue>,
}

/// Frame di chiamata sullo stack della VM.
#[derive(Debug, Clone)]
struct CallFrame {
    /// Oggetto su cui è stata definita la funzione (usato da `pass` per cercare nei genitori).
    def_obj: String,
    /// Oggetto ricevente (usato come `current_obj`).
    #[allow(dead_code)]
    receiver_obj: String,
    fn_name: String,
    locals: HashMap<String, AmlValue>,
    args: Vec<AmlValue>,
    /// Riferimenti passati tramite `ref var`: `param_idx -> (frame_idx_or_none_for_obj, var_name)`.
    ref_bindings: HashMap<String, (Option<usize>, String)>,
}

#[derive(Debug, Clone)]
enum ControlFlow {
    None,
    Break,
    Return(AmlValue),
}

/// Callback opzionale verso l'host TUI (finestre, schermo, tastiera, mouse, timer).
pub trait HostUi {
    fn on_say(&mut self, _msg: &str) {}
    fn on_display(&mut self) {}
    fn on_set_title(&mut self, _title: &str) {}
    fn on_beep(&mut self, _freq: i32, _ms: i32) {}
    fn vid_cols(&self) -> i32 { 80 }
    fn vid_rows(&self) -> i32 { 25 }
    fn poll_event(&mut self) -> Option<AmlEvent> { None }
    fn wait_event(&mut self) -> Option<AmlEvent> { None }
    fn call_ui_builtin(&mut self, _name: &str, _args: &[AmlValue]) -> Option<AmlValue> { None }
    fn get_system_clipboard(&mut self) -> Option<String> { None }
    fn set_system_clipboard(&mut self, _text: &str) -> bool { false }
}

/// Implementazione headless di `HostUi` per test automatici e macro batch.
#[derive(Debug, Default)]
pub struct HeadlessHost {
    pub messages: Vec<String>,
    pub cols: i32,
    pub rows: i32,
}

impl HeadlessHost {
    pub fn new() -> Self {
        Self {
            messages: Vec::new(),
            cols: 80,
            rows: 25,
        }
    }
}

impl HostUi for HeadlessHost {
    fn on_say(&mut self, msg: &str) {
        self.messages.push(msg.to_string());
    }
    fn vid_cols(&self) -> i32 {
        self.cols
    }
    fn vid_rows(&self) -> i32 {
        self.rows
    }
}

/// Timer registrato tramite `settimer`/`setrepeat`/`setalarm`.
#[derive(Debug, Clone)]
pub struct AmlTimer {
    pub id: String,
    pub interval_ms: u64,
    pub repeat: bool,
    pub target_obj: String,
    pub event_name: String,
    pub next_fire: Instant,
}

/// Macchina Virtuale AML completa.
pub struct AmlVm {
    pub objects: HashMap<String, AmlObject>,
    pub current_obj: String,
    pub event_obj: String,
    pub prev_event_obj: Option<String>,
    pub bootpath: PathBuf,
    pub current_file: String,
    pub buffers: BufferManager,
    pub event_queue: VecDeque<AmlEvent>,
    pub event_count: u64,
    pub last_error: (i32, String, usize, usize),
    pub constants: HashMap<String, AmlValue>,
    pub palette: AuroraPalette,
    pub open_files: HashMap<i32, std::fs::File>,
    next_file_handle: i32,
    pub timers: HashMap<String, AmlTimer>,
    pub clipboards: HashMap<String, String>,
    pub mark_slots: HashMap<String, MarkId>,
    pub event_queue_capacity: usize,
    pub current_bookmark: Option<String>,
    pub last_event_name: String,
    pub inherit_keys: bool,
    pub key_macro_playing: bool,
    pub mark_use_mode: String,
    pub fold_options: String,
    pub last_mouse_x: i32,
    pub last_mouse_y: i32,
    pub mouse_buttons: i32,
    pub screen_mode_direct: bool,
    pub active_syntax_by_win: HashMap<u32, (String, bool)>,
    rng_state: u64,
    call_stack: Vec<CallFrame>,
    process_depth: usize,
    end_process_flag: bool,
    pub embedded_lib_aml: Option<String>,
    pub output_log: Vec<String>,
    /// Tracks `(obj_low, key_low)` bindings defined dynamically after boot so live AML `key <...>` overrides native dispatch.
    pub runtime_key_overrides: std::collections::HashSet<(String, String)>,
    pub track_runtime_key_overrides: bool,
}

impl AmlVm {
    pub fn new(bootpath: impl Into<PathBuf>) -> Self {
        let mut objects = HashMap::new();
        objects.insert("prf".into(), AmlObject::new("prf", vec![]));
        objects.insert("a".into(), AmlObject::new("a", vec!["prf".into()]));

        let mut constants = HashMap::new();
        constants.insert("ON".into(), AmlValue::Int(1));
        constants.insert("OFF".into(), AmlValue::Int(0));
        constants.insert("TOGGLE".into(), AmlValue::Int(-1));
        constants.insert("DEFAULT".into(), AmlValue::Int(2));
        constants.insert("TRUE".into(), AmlValue::Int(1));
        constants.insert("true".into(), AmlValue::Int(1));
        constants.insert("FALSE".into(), AmlValue::Int(0));
        constants.insert("false".into(), AmlValue::Int(0));
        constants.insert("TO_END".into(), AmlValue::Int(-1));
        constants.insert("LAST_CHAR".into(), AmlValue::Int(0));
        constants.insert("MAX_COL".into(), AmlValue::Int(32000));

        Self {
            objects,
            current_obj: "a".into(),
            event_obj: "a".into(),
            prev_event_obj: None,
            bootpath: bootpath.into(),
            current_file: String::new(),
            buffers: BufferManager::new(),
            event_queue: VecDeque::new(),
            event_count: 0,
            last_error: (0, String::new(), 0, 0),
            constants,
            palette: AuroraPalette::default(),
            open_files: HashMap::new(),
            next_file_handle: 1,
            timers: HashMap::new(),
            clipboards: HashMap::new(),
            mark_slots: HashMap::new(),
            event_queue_capacity: 256,
            current_bookmark: None,
            last_event_name: String::new(),
            inherit_keys: true,
            key_macro_playing: false,
            mark_use_mode: "T".into(),
            fold_options: String::new(),
            last_mouse_x: 0,
            last_mouse_y: 0,
            mouse_buttons: 0,
            screen_mode_direct: false,
            active_syntax_by_win: HashMap::new(),
            rng_state: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64 ^ 0x9E37_79B9_7F4A_7C15)
                .unwrap_or(0xCAFE_BABE_1234_5678),
            call_stack: Vec::new(),
            process_depth: 0,
            end_process_flag: false,
            embedded_lib_aml: None,
            output_log: Vec::new(),
            runtime_key_overrides: std::collections::HashSet::new(),
            track_runtime_key_overrides: false,
        }
    }

    pub fn eval_source(&mut self, file: &str, src: &str, host: &mut dyn HostUi) -> Result<AmlValue> {
        let prev_file = std::mem::replace(&mut self.current_file, file.to_string());
        let prog = parse_source(file, src)?;
        let res = self.exec_block(&prog.stmts, host);
        self.current_file = prev_file;
        res.map(|(v, _)| v)
    }

    pub fn eval_file(&mut self, path: &Path, host: &mut dyn HostUi) -> Result<AmlValue> {
        self.eval_file_with_args(path, Vec::new(), host)
    }

    /// Evaluates an `.AML` file with explicit `arg 1..N` macro arguments (`runmacro` / Macro List `Tabs e`).
    pub fn eval_file_with_args(
        &mut self,
        path: &Path,
        macro_args: Vec<AmlValue>,
        host: &mut dyn HostUi,
    ) -> Result<AmlValue> {
        let bytes = std::fs::read(path).map_err(|e| AuroraError::Io(e.to_string()))?;
        let name = path.to_string_lossy().to_string();
        let prev_file = std::mem::replace(&mut self.current_file, name.clone());
        let prog = parse_bytes(&name, &bytes)?;
        let pushed = !macro_args.is_empty();
        if pushed {
            self.call_stack.push(CallFrame {
                receiver_obj: self.current_obj.clone(),
                def_obj: self.current_obj.clone(),
                fn_name: name.clone(),
                args: macro_args,
                locals: HashMap::new(),
                ref_bindings: HashMap::new(),
            });
        }
        let res = self.exec_block(&prog.stmts, host);
        if pushed {
            self.call_stack.pop();
        }
        self.current_file = prev_file;
        res.map(|(v, _)| v)
    }

    /// Resolves a `.x` or `.aml` path preferring the `.AML` source over compiled 1998 `.X` binaries (P0 fix!).
    pub fn resolve_aml_source(&self, raw: &str) -> Option<PathBuf> {
        let base = self.resolve_bootpath(raw);
        let is_x = base
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("x"));
        if is_x {
            for ext in ["aml", "AML"] {
                let cand = base.with_extension(ext);
                if cand.is_file() {
                    return Some(cand);
                }
            }
            return None;
        }
        if base.is_file() {
            return Some(base);
        }
        for ext in ["aml", "AML"] {
            let cand = base.with_extension(ext);
            if cand.is_file() {
                return Some(cand);
            }
        }
        None
    }

    /// Polls due timers (`settimer`/`setrepeat`/`setalarm`) and fires queued events on `host`.
    pub fn poll_timers_and_queue(&mut self, host: &mut dyn HostUi) -> usize {
        let now = Instant::now();
        let due_ids: Vec<String> = self
            .timers
            .iter()
            .filter(|(_, t)| now >= t.next_fire)
            .map(|(k, _)| k.clone())
            .collect();
        let mut fired = 0usize;
        for id in due_ids {
            if let Some(t) = self.timers.get(&id).cloned() {
                if t.repeat {
                    if let Some(tm) = self.timers.get_mut(&id) {
                        tm.next_fire = now + std::time::Duration::from_millis(t.interval_ms.max(10));
                    }
                } else {
                    self.timers.remove(&id);
                }
                let _ = self.invoke_on_object(&t.target_obj, &t.event_name, vec![], host);
                fired += 1;
            }
        }
        while let Some(ev) = self.event_queue.pop_front() {
            self.event_count += 1;
            let target = ev.target_obj.unwrap_or_else(|| self.event_obj.clone());
            let _ = self.invoke_on_object(&target, &ev.name, ev.args, host);
            fired += 1;
        }
        fired
    }

    /// Risolve un path AML rispetto al `bootpath` in modo multipiattaforma (`\` -> `/`).
    pub fn resolve_bootpath(&self, rel: &str) -> PathBuf {
        let normalized = rel.replace('\\', std::path::MAIN_SEPARATOR_STR);
        let p = Path::new(&normalized);
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            self.bootpath.join(p)
        }
    }

    /// Cerca una funzione risalendo la gerarchia di ereditarietà multipla (BFS/DFS ordinato).
    pub fn resolve_func(&self, start_obj: &str, fn_name: &str) -> Option<(String, FuncDef)> {
        let mut visited = std::collections::HashSet::new();
        let mut stack = vec![start_obj.to_string()];
        while let Some(name) = stack.pop() {
            if !visited.insert(name.clone()) {
                continue;
            }
            if let Some(obj) = self.objects.get(&name) {
                if let Some(f) = obj.funcs.get(fn_name) {
                    return Some((name, f.clone()));
                }
                // Ereditarietà in ordine dichiarato (push in ordine inverso su stack)
                for parent in obj.parents.iter().rev() {
                    stack.push(parent.clone());
                }
            }
        }
        None
    }

    /// Cerca una funzione nel genitore di `start_obj` (per `pass`).
    pub fn resolve_parent_func(&self, start_obj: &str, fn_name: &str) -> Option<(String, FuncDef)> {
        let parents = self.objects.get(start_obj)?.parents.clone();
        for p in parents {
            if let Some(found) = self.resolve_func(&p, fn_name) {
                return Some(found);
            }
        }
        None
    }

    /// Cerca una variabile d'oggetto risalendo la gerarchia di ereditarietà.
    pub fn lookup_obj_var(&self, start_obj: &str, var_name: &str) -> Option<AmlValue> {
        let mut visited = std::collections::HashSet::new();
        let mut stack = vec![start_obj.to_string()];
        while let Some(name) = stack.pop() {
            if !visited.insert(name.clone()) {
                continue;
            }
            if let Some(obj) = self.objects.get(&name) {
                if let Some(val) = obj.vars.get(var_name) {
                    return Some(val.clone());
                }
                for parent in obj.parents.iter().rev() {
                    stack.push(parent.clone());
                }
            }
        }
        None
    }

    /// Verifica se `obj_name` discende da `ancestor` (`objtype?`).
    pub fn is_obj_type(&self, obj_name: &str, ancestor: &str) -> bool {
        let mut visited = std::collections::HashSet::new();
        let mut stack = vec![obj_name.to_string()];
        while let Some(name) = stack.pop() {
            if name == ancestor {
                return true;
            }
            if !visited.insert(name.clone()) {
                continue;
            }
            if let Some(obj) = self.objects.get(&name) {
                for p in &obj.parents {
                    stack.push(p.clone());
                }
            }
        }
        false
    }

    /// Invoca una funzione o evento su uno specifico oggetto (`sendobject` / `call`).
    pub fn invoke_on_object(
        &mut self,
        obj_name: &str,
        fn_name: &str,
        args: Vec<AmlValue>,
        host: &mut dyn HostUi,
    ) -> Result<Option<AmlValue>> {
        let Some((def_obj, func)) = self.resolve_func(obj_name, fn_name) else {
            return Ok(None);
        };
        let val = self.run_func_def(obj_name, &def_obj, &func, args, HashMap::new(), host)?;
        Ok(Some(val))
    }

    /// Checks whether `obj` (or any ancestor in its inheritance chain) has a
    /// dynamically registered runtime `key <...>` override installed after boot.
    pub fn has_runtime_key_override(&self, obj_name: &str, key_name: &str) -> bool {
        if self.runtime_key_overrides.is_empty() {
            return false;
        }
        let key_low = key_name.to_ascii_lowercase();
        let mut stack = vec![obj_name.to_ascii_lowercase()];
        let mut visited = std::collections::HashSet::new();
        while let Some(cur) = stack.pop() {
            if !visited.insert(cur.clone()) {
                continue;
            }
            if self.runtime_key_overrides.contains(&(cur.clone(), key_low.clone())) {
                return true;
            }
            if let Some(obj) = self.objects.get(&cur) {
                for p in &obj.parents {
                    stack.push(p.to_ascii_lowercase());
                }
            }
        }
        false
    }

    /// Checks whether `obj` (or any ancestor in its inheritance chain) has a
    /// dynamically registered multi-key chord starting with `prefix_key`
    /// (e.g., `key <ctrl k><x>`).
    pub fn has_runtime_prefix_chord(&self, obj_name: &str, prefix_key: &str) -> bool {
        if self.runtime_key_overrides.is_empty() {
            return false;
        }
        let prefix_low = prefix_key.to_ascii_lowercase();
        let mut stack = vec![obj_name.to_ascii_lowercase()];
        let mut visited = std::collections::HashSet::new();
        while let Some(cur) = stack.pop() {
            if !visited.insert(cur.clone()) {
                continue;
            }
            if self
                .runtime_key_overrides
                .iter()
                .any(|(o, k)| o == &cur && k.starts_with(&prefix_low) && k.len() > prefix_low.len())
            {
                return true;
            }
            if let Some(obj) = self.objects.get(&cur) {
                for p in &obj.parents {
                    stack.push(p.to_ascii_lowercase());
                }
            }
        }
        false
    }

    /// Dispatches a `key <...>` handler registered on `obj_name` (or its ancestors).
    /// Returns `None` if no matching key handler exists (ignoring `<otherkey>`).
    pub fn dispatch_aml_key(
        &mut self,
        obj_name: &str,
        key_name: &str,
        host: &mut dyn HostUi,
    ) -> Option<Result<AmlValue>> {
        let key_low = key_name.to_ascii_lowercase();
        if key_low == "<otherkey>" {
            return None;
        }
        let (def_obj, func) = self.resolve_func(obj_name, &key_low)?;
        Some(self.run_func_def(obj_name, &def_obj, &func, vec![], HashMap::new(), host))
    }

    /// Trova un menu per nome risalendo la gerarchia oggetti.
    pub fn find_menu(&self, start_obj: &str, menu_name: &str) -> Option<(String, Vec<RuntimeMenuItem>)> {
        let mut visited = std::collections::HashSet::new();
        let mut stack = vec![start_obj.to_string()];
        while let Some(name) = stack.pop() {
            if !visited.insert(name.clone()) {
                continue;
            }
            if let Some(obj) = self.objects.get(&name) {
                if let Some(items) = obj.menus.get(menu_name) {
                    return Some((name, items.clone()));
                }
                for p in obj.parents.iter().rev() {
                    stack.push(p.clone());
                }
            }
        }
        // Fallback: cerca in tutti gli oggetti registrati (es. `MENU.AML` definisce su `a`)
        for (oname, obj) in &self.objects {
            if let Some(items) = obj.menus.get(menu_name) {
                return Some((oname.clone(), items.clone()));
            }
        }
        None
    }

    /// Esegue l'azione AML associata alla voce `item_idx` di un menu (`MENU.AML`), esattamente come Aurora/32!
    pub fn exec_menu_item(
        &mut self,
        obj_name: &str,
        menu_name: &str,
        item_idx: usize,
        host: &mut dyn HostUi,
    ) -> Result<AmlValue> {
        let Some((_, items)) = self.find_menu(obj_name, menu_name) else {
            return Err(AuroraError::NotFound(format!("Menu '{menu_name}' not found")));
        };
        let Some(item) = items.get(item_idx) else {
            return Err(AuroraError::InvalidArg(format!(
                "Menu item index {item_idx} out of bounds for '{menu_name}'"
            )));
        };
        let Some(action) = item.action.clone() else {
            return Ok(AmlValue::Null);
        };
        let prev_obj = std::mem::replace(&mut self.current_obj, obj_name.to_string());
        let res = self.eval_expr(&action, host);
        self.current_obj = prev_obj;
        res
    }

    fn run_func_def(
        &mut self,
        receiver_obj: &str,
        def_obj: &str,
        func: &FuncDef,
        args: Vec<AmlValue>,
        ref_bindings: HashMap<String, (Option<usize>, String)>,
        host: &mut dyn HostUi,
    ) -> Result<AmlValue> {
        let mut locals = HashMap::new();
        for (idx, param) in func.params.iter().enumerate() {
            let v = args.get(idx).cloned().unwrap_or(AmlValue::Null);
            locals.insert(param.clone(), v);
        }
        let prev_obj = std::mem::replace(&mut self.current_obj, receiver_obj.to_string());
        self.call_stack.push(CallFrame {
            def_obj: def_obj.to_string(),
            receiver_obj: receiver_obj.to_string(),
            fn_name: func.name.clone(),
            locals,
            args,
            ref_bindings,
        });

        let exec_res = self.exec_block(&func.body, host);

        // Propaga eventuali modifiche ai parametri `ref` indietro al frame chiamante!
        let finished = self.call_stack.pop().unwrap();
        for (param_name, (target_frame, target_var)) in finished.ref_bindings {
            if let Some(new_val) = finished.locals.get(&param_name).cloned() {
                match target_frame {
                    Some(fi) => {
                        if let Some(caller) = self.call_stack.get_mut(fi) {
                            caller.locals.insert(target_var, new_val);
                        }
                    }
                    None => {
                        self.objects
                            .entry(prev_obj.clone())
                            .or_insert_with(|| AmlObject::new(prev_obj.clone(), vec![]))
                            .vars
                            .insert(target_var, new_val);
                    }
                }
            }
        }
        self.current_obj = prev_obj;

        match exec_res? {
            (_val, ControlFlow::Return(ret)) => Ok(ret),
            (val, _) => Ok(val),
        }
    }

    fn exec_block(
        &mut self,
        stmts: &[Stmt],
        host: &mut dyn HostUi,
    ) -> Result<(AmlValue, ControlFlow)> {
        let mut last = AmlValue::Null;
        for stmt in stmts {
            let (val, cf) = self.exec_stmt(stmt, host)?;
            last = val;
            if !matches!(cf, ControlFlow::None) {
                return Ok((last, cf));
            }
        }
        Ok((last, ControlFlow::None))
    }

    fn exec_stmt(&mut self, stmt: &Stmt, host: &mut dyn HostUi) -> Result<(AmlValue, ControlFlow)> {
        match stmt {
            Stmt::Expr(Expr::If {
                branches,
                else_branch,
            }) => {
                for (cond, body) in branches {
                    if self.eval_expr(cond, host)?.is_truthy() {
                        return self.exec_block(body, host);
                    }
                }
                self.exec_block(else_branch, host)
            }
            Stmt::Expr(Expr::Case {
                scrutinee,
                arms,
                otherwise,
            }) => {
                let sv = self.eval_expr(scrutinee, host)?;
                for (vals, body) in arms {
                    for vexpr in vals {
                        let candidate = self.eval_expr(vexpr, host)?;
                        if sv.aml_eq(&candidate) {
                            return self.exec_block(body, host);
                        }
                    }
                }
                self.exec_block(otherwise, host)
            }
            Stmt::Expr(e) => Ok((self.eval_expr(e, host)?, ControlFlow::None)),
            Stmt::Object { name, parents, .. } => {
                if let Some(existing) = self.objects.get_mut(name) {
                    if !parents.is_empty() {
                        existing.parents = parents.clone();
                    }
                } else {
                    self.objects
                        .insert(name.clone(), AmlObject::new(name.clone(), parents.clone()));
                }
                self.current_obj = name.clone();
                Ok((AmlValue::Null, ControlFlow::None))
            }
            Stmt::VarDecl { decls, .. } => {
                for (name, init) in decls {
                    let val = match init {
                        Some(e) => self.eval_expr(e, host)?,
                        None => AmlValue::Null,
                    };
                    self.set_var(name, val);
                }
                Ok((AmlValue::Null, ControlFlow::None))
            }
            Stmt::ConstDecl { decls, .. } => {
                for (name, expr) in decls {
                    let val = self.eval_expr(expr, host)?;
                    self.constants.insert(name.clone(), val.clone());
                    self.set_obj_var(&self.current_obj.clone(), name, val);
                }
                Ok((AmlValue::Null, ControlFlow::None))
            }
            Stmt::Forward { is_object, names, .. } => {
                if *is_object {
                    for name in names {
                        self.objects
                            .entry(name.clone())
                            .or_insert_with(|| AmlObject::new(name.clone(), vec![]));
                    }
                }
                Ok((AmlValue::Null, ControlFlow::None))
            }
            Stmt::Function {
                vis,
                is_const,
                name,
                params,
                body,
                ..
            } => {
                let def = FuncDef {
                    name: name.clone(),
                    params: params.clone(),
                    body: body.clone(),
                    is_const: *is_const,
                    vis: *vis,
                };
                self.objects
                    .entry(self.current_obj.clone())
                    .or_insert_with(|| AmlObject::new(self.current_obj.clone(), vec![]))
                    .funcs
                    .insert(name.clone(), def);
                Ok((AmlValue::Null, ControlFlow::None))
            }
            Stmt::Event { vis, name, params, body, .. } => {
                let def = FuncDef {
                    name: name.clone(),
                    params: params.clone(),
                    body: body.clone(),
                    is_const: false,
                    vis: *vis,
                };
                self.objects
                    .entry(self.current_obj.clone())
                    .or_insert_with(|| AmlObject::new(self.current_obj.clone(), vec![]))
                    .funcs
                    .insert(name.clone(), def);
                Ok((AmlValue::Null, ControlFlow::None))
            }
            Stmt::Key {
                vis,
                key_name,
                params,
                body,
                ..
            } => {
                let def = FuncDef {
                    name: key_name.clone(),
                    params: params.clone(),
                    body: body.clone(),
                    is_const: false,
                    vis: *vis,
                };
                self.objects
                    .entry(self.current_obj.clone())
                    .or_insert_with(|| AmlObject::new(self.current_obj.clone(), vec![]))
                    .funcs
                    .insert(key_name.clone(), def);
                if self.track_runtime_key_overrides {
                    self.runtime_key_overrides.insert((
                        self.current_obj.to_ascii_lowercase(),
                        key_name.to_ascii_lowercase(),
                    ));
                }
                Ok((AmlValue::Null, ControlFlow::None))
            }
            Stmt::Include { path_expr, .. } => {
                let raw = self.eval_expr(path_expr, host)?.to_aml_string();
                // Intercetta `include amlfile "lib"` -> usa `lib.aml` open-source se non esiste file su disco!
                let lower = raw.to_ascii_lowercase();
                if lower.ends_with("lib.x") || lower.ends_with("lib.aml") || lower == "lib" {
                    let lib_aml_disk = self.resolve_bootpath("lib.aml");
                    if lib_aml_disk.exists() {
                        let v = self.eval_file(&lib_aml_disk, host)?;
                        return Ok((v, ControlFlow::None));
                    }
                    if let Some(src) = self.embedded_lib_aml.clone() {
                        let v = self.eval_source("lib.aml", &src, host)?;
                        return Ok((v, ControlFlow::None));
                    }
                    return Ok((AmlValue::Null, ControlFlow::None));
                }
                let path = self.resolve_bootpath(&raw);
                if path.exists() {
                    let v = self.eval_file(&path, host)?;
                    Ok((v, ControlFlow::None))
                } else {
                    // Fallback `.x` -> `.aml` automatico!
                    let alt = path.with_extension("aml");
                    if alt.exists() {
                        let v = self.eval_file(&alt, host)?;
                        Ok((v, ControlFlow::None))
                    } else {
                        Err(AuroraError::NotFound(format!(
                            "Include file not found: {}",
                            path.display()
                        )))
                    }
                }
            }
            Stmt::HashIf {
                branches,
                else_branch,
                ..
            } => {
                for (cond, body) in branches {
                    if self.eval_expr(cond, host)?.is_truthy() {
                        return self.exec_block(body, host);
                    }
                }
                self.exec_block(else_branch, host)
            }
            Stmt::HashExec { body, .. } => self.exec_block(body, host),
            Stmt::Menu { name, items, .. } => {
                let mname = self.eval_expr(name, host)?.to_aml_string();
                let compiled = self.compile_menu_items(items, host)?;
                self.objects
                    .entry(self.current_obj.clone())
                    .or_insert_with(|| AmlObject::new(self.current_obj.clone(), vec![]))
                    .menus
                    .insert(mname.clone(), compiled);
                Ok((AmlValue::Str(mname), ControlFlow::None))
            }
            Stmt::MenuBar { name, kind, items, .. } => {
                let mname = self.eval_expr(name, host)?.to_aml_string();
                let kind_id = match kind {
                    Some(k) => self.eval_expr(k, host)?.to_int(),
                    None => 1,
                };
                let key = if mname.is_empty() {
                    format!("__bar_{kind_id}")
                } else {
                    format!("{mname}#{kind_id}")
                };
                let compiled = self.compile_menu_items(items, host)?;
                self.objects
                    .entry(self.current_obj.clone())
                    .or_insert_with(|| AmlObject::new(self.current_obj.clone(), vec![]))
                    .menubars
                    .insert(key.clone(), compiled);
                Ok((AmlValue::Str(key), ControlFlow::None))
            }
            Stmt::Databuf { name, lines, .. } => {
                let bname = self.eval_expr(name, host)?.to_aml_string();
                let existing = self.buffers.find_by_name(&bname);
                let buf_id = existing.unwrap_or_else(|| self.buffers.create_buf(bname));
                let mut evaluated = Vec::new();
                for l in lines {
                    evaluated.push(self.eval_expr(l, host)?.to_aml_string());
                }
                if let Some(buf) = self.buffers.get_mut(buf_id) {
                    if existing.is_none() {
                        buf.lines.clear();
                    }
                    for text in evaluated {
                        buf.lines.push(aurora_buffer::Line::new(text));
                    }
                    if buf.lines.is_empty() {
                        buf.lines.push(aurora_buffer::Line::new(""));
                    }
                    buf.changed = false;
                }
                Ok((AmlValue::Int(buf_id.as_u32() as i32), ControlFlow::None))
            }
            Stmt::KeywordList { words, .. } => {
                let obj = self
                    .objects
                    .entry(self.current_obj.clone())
                    .or_insert_with(|| AmlObject::new(self.current_obj.clone(), vec![]));
                let syn = obj
                    .syntax
                    .get_or_insert_with(|| SyntaxDef::new(obj.name.clone()));
                syn.add_keywords(words.iter().map(|s| s.as_str()));
                Ok((AmlValue::Int(words.len() as i32), ControlFlow::None))
            }
            Stmt::Library { .. } => {
                // Gestito tramite shim multipiattaforma in `call_builtin` (es. SetConsoleTitle, ShellExecute).
                Ok((AmlValue::Null, ControlFlow::None))
            }
            Stmt::While { cond, body, .. } => {
                let mut last = AmlValue::Null;
                while self.eval_expr(cond, host)?.is_truthy() {
                    let (v, cf) = self.exec_block(body, host)?;
                    last = v;
                    match cf {
                        ControlFlow::None => {}
                        ControlFlow::Break => break,
                        ControlFlow::Return(r) => return Ok((r.clone(), ControlFlow::Return(r))),
                    }
                }
                Ok((last, ControlFlow::None))
            }
            Stmt::Repeat { body, until, .. } => {
                let mut last;
                loop {
                    let (v, cf) = self.exec_block(body, host)?;
                    last = v;
                    match cf {
                        ControlFlow::None => {}
                        ControlFlow::Break => break,
                        ControlFlow::Return(r) => return Ok((r.clone(), ControlFlow::Return(r))),
                    }
                    if self.eval_expr(until, host)?.is_truthy() {
                        break;
                    }
                }
                Ok((last, ControlFlow::None))
            }
            Stmt::For {
                var,
                start,
                stop,
                downto,
                step,
                body,
                ..
            } => {
                let mut cur = self.eval_expr(start, host)?.to_int();
                let end = self.eval_expr(stop, host)?.to_int();
                let st = match step {
                    Some(e) => self.eval_expr(e, host)?.to_int().abs().max(1),
                    None => 1,
                };
                let mut last = AmlValue::Null;
                while if *downto { cur >= end } else { cur <= end } {
                    self.set_var(var, AmlValue::Int(cur));
                    let (v, cf) = self.exec_block(body, host)?;
                    last = v;
                    match cf {
                        ControlFlow::None => {}
                        ControlFlow::Break => break,
                        ControlFlow::Return(r) => return Ok((r.clone(), ControlFlow::Return(r))),
                    }
                    cur = if *downto {
                        cur.saturating_sub(st)
                    } else {
                        cur.saturating_add(st)
                    };
                }
                Ok((last, ControlFlow::None))
            }
            Stmt::Loop { times, body, .. } => {
                let limit = match times {
                    Some(e) => Some(self.eval_expr(e, host)?.to_int().max(0) as usize),
                    None => None,
                };
                let mut count = 0usize;
                let mut last = AmlValue::Null;
                while limit.is_none_or(|n| count < n) {
                    let (v, cf) = self.exec_block(body, host)?;
                    last = v;
                    match cf {
                        ControlFlow::None => {}
                        ControlFlow::Break => break,
                        ControlFlow::Return(r) => return Ok((r.clone(), ControlFlow::Return(r))),
                    }
                    count += 1;
                }
                Ok((last, ControlFlow::None))
            }
            Stmt::Break(_) => Ok((AmlValue::Null, ControlFlow::Break)),
            Stmt::Return(expr, _) => {
                let val = match expr {
                    Some(e) => self.eval_expr(e, host)?,
                    None => AmlValue::Null,
                };
                Ok((val.clone(), ControlFlow::Return(val)))
            }
        }
    }

    fn compile_menu_items(
        &mut self,
        items: &[MenuItem],
        host: &mut dyn HostUi,
    ) -> Result<Vec<RuntimeMenuItem>> {
        let mut out = Vec::new();
        for it in items {
            if !it.raw_stmts.is_empty() {
                let _ = self.exec_block(&it.raw_stmts, host)?;
                continue;
            }
            let label = self.eval_expr(&it.label, host)?.to_aml_string();
            let submenu = match &it.action {
                Some(Expr::Str(s)) => Some(s.clone()),
                _ => None,
            };
            out.push(RuntimeMenuItem {
                label,
                action: it.action.clone(),
                submenu,
            });
        }
        Ok(out)
    }

    fn eval_expr(&mut self, expr: &Expr, host: &mut dyn HostUi) -> Result<AmlValue> {
        match expr {
            Expr::Int(n) => Ok(AmlValue::Int(*n)),
            Expr::Str(s) => Ok(AmlValue::Str(s.clone())),
            Expr::EventName(ev) => Ok(AmlValue::Str(format!("<{ev}>"))),
            Expr::Paren(inner) => self.eval_expr(inner, host),
            Expr::ArrayLit(elems) => {
                let mut v = Vec::with_capacity(elems.len());
                for e in elems {
                    v.push(self.eval_expr(e, host)?);
                }
                Ok(AmlValue::Array(v))
            }
            Expr::MenuExpr { name, items } => {
                let mname = self.eval_expr(name, host)?.to_aml_string();
                let compiled = self.compile_menu_items(items, host)?;
                let key = if mname.is_empty() {
                    format!("__anon_menu_{}", self.event_count)
                } else {
                    mname
                };
                self.objects
                    .entry(self.current_obj.clone())
                    .or_insert_with(|| AmlObject::new(self.current_obj.clone(), vec![]))
                    .menus
                    .insert(key.clone(), compiled);
                Ok(AmlValue::Str(key))
            }
            Expr::MenuBarExpr { name, items, .. } => {
                let mname = self.eval_expr(name, host)?.to_aml_string();
                let compiled = self.compile_menu_items(items, host)?;
                self.objects
                    .entry(self.current_obj.clone())
                    .or_insert_with(|| AmlObject::new(self.current_obj.clone(), vec![]))
                    .menubars
                    .insert(mname.clone(), compiled);
                Ok(AmlValue::Str(mname))
            }
            Expr::DatabufExpr { name, lines } => {
                let (v, _) = self.exec_stmt(
                    &Stmt::Databuf {
                        name: (**name).clone(),
                        lines: lines.clone(),
                        span: Default::default(),
                    },
                    host,
                )?;
                Ok(v)
            }
            Expr::Ref(inner) => self.eval_expr(inner, host),
            Expr::Ident(name) => {
                // 1. Variabile locale
                if let Some(frame) = self.call_stack.last()
                    && let Some(v) = frame.locals.get(name) {
                        return Ok(v.clone());
                    }
                // 2. Variabile d'oggetto nella gerarchia
                if let Some(v) = self.lookup_obj_var(&self.current_obj, name) {
                    return Ok(v);
                }
                // 3. Costante
                if let Some(v) = self.constants.get(name) {
                    return Ok(v.clone());
                }
                // 4. Funzione 0-arg (built-in o definita in oggetto!)
                if self.resolve_func(&self.current_obj, name).is_some() {
                    return Ok(self
                        .invoke_on_object(&self.current_obj.clone(), name, vec![], host)?
                        .unwrap_or(AmlValue::Null));
                }
                if let Some(v) = self.try_call_builtin(name, &[], host)? {
                    return Ok(v);
                }
                if let Some(v) = host.call_ui_builtin(name, &[]) {
                    return Ok(v);
                }
                Ok(AmlValue::Null)
            }
            Expr::Unary { op, expr } => {
                let v = self.eval_expr(expr, host)?;
                Ok(match op {
                    UnaryOp::Plus => AmlValue::Int(v.to_int()),
                    UnaryOp::Neg => AmlValue::Int(v.to_int().wrapping_neg()),
                    UnaryOp::BitNot => AmlValue::Int(!v.to_int()),
                    UnaryOp::LogNot => AmlValue::from_bool(!v.is_truthy()),
                    UnaryOp::Length => AmlValue::Int(v.aml_length()),
                })
            }
            Expr::Binary { op, left, right } => {
                // Short-circuit per `and` / `or`!
                if *op == BinOp::LogAnd {
                    let lv = self.eval_expr(left, host)?;
                    if !lv.is_truthy() {
                        return Ok(AmlValue::Int(0));
                    }
                    let rv = self.eval_expr(right, host)?;
                    return Ok(AmlValue::from_bool(rv.is_truthy()));
                }
                if *op == BinOp::LogOr {
                    let lv = self.eval_expr(left, host)?;
                    if lv.is_truthy() {
                        return Ok(AmlValue::Int(1));
                    }
                    let rv = self.eval_expr(right, host)?;
                    return Ok(AmlValue::from_bool(rv.is_truthy()));
                }
                let lv = self.eval_expr(left, host)?;
                let rv = self.eval_expr(right, host)?;
                Ok(match op {
                    BinOp::Add => lv.add(&rv),
                    BinOp::Sub => AmlValue::Int(lv.to_int().wrapping_sub(rv.to_int())),
                    BinOp::Mul => AmlValue::Int(lv.to_int().wrapping_mul(rv.to_int())),
                    BinOp::Div => {
                        let d = rv.to_int();
                        AmlValue::Int(if d == 0 { 0 } else { lv.to_int().wrapping_div(d) })
                    }
                    BinOp::Mod => {
                        let d = rv.to_int();
                        AmlValue::Int(if d == 0 { 0 } else { lv.to_int().wrapping_rem(d) })
                    }
                    BinOp::Shl => AmlValue::Int(lv.to_int().wrapping_shl(rv.to_int() as u32)),
                    BinOp::Shr => AmlValue::Int(lv.to_int().wrapping_shr(rv.to_int() as u32)),
                    BinOp::BitAnd => AmlValue::Int(lv.to_int() & rv.to_int()),
                    BinOp::BitXor => AmlValue::Int(lv.to_int() ^ rv.to_int()),
                    BinOp::BitOr => AmlValue::Int(lv.to_int() | rv.to_int()),
                    BinOp::Eq => AmlValue::from_bool(lv.aml_eq(&rv)),
                    BinOp::NotEq => AmlValue::from_bool(!lv.aml_eq(&rv)),
                    BinOp::Lt => AmlValue::from_bool(lv.aml_cmp(&rv).is_lt()),
                    BinOp::Gt => AmlValue::from_bool(lv.aml_cmp(&rv).is_gt()),
                    BinOp::Le => AmlValue::from_bool(lv.aml_cmp(&rv).is_le()),
                    BinOp::Ge => AmlValue::from_bool(lv.aml_cmp(&rv).is_ge()),
                    BinOp::LogAnd | BinOp::LogOr => unreachable!(),
                })
            }
            Expr::Assign { target, value } => {
                let val = self.eval_expr(value, host)?;
                self.assign_target(target, val.clone(), host)?;
                Ok(val)
            }
            Expr::Member { object, member } => {
                let obj_name = match &**object {
                    Expr::Ident(n) => n.clone(),
                    other => self.eval_expr(other, host)?.to_aml_string(),
                };
                if let Some(v) = self.lookup_obj_var(&obj_name, member) {
                    return Ok(v);
                }
                if let Some(v) = self.invoke_on_object(&obj_name, member, vec![], host)? {
                    return Ok(v);
                }
                Ok(AmlValue::Null)
            }
            Expr::Subscript { target, sub } => {
                let base = self.eval_expr(target, host)?;
                match sub {
                    Subscript::Index(idx) => {
                        let i = self.eval_expr(idx, host)?.to_int();
                        Ok(base.index_single(i))
                    }
                    Subscript::Range(a, b) => {
                        let s = self.eval_expr(a, host)?.to_int();
                        let e = self.eval_expr(b, host)?.to_int();
                        Ok(base.slice_range(s, e))
                    }
                    Subscript::SliceLen(a, len) => {
                        let s = self.eval_expr(a, host)?.to_int();
                        let n = self.eval_expr(len, host)?.to_int();
                        Ok(base.slice_len(s, n))
                    }
                }
            }
            Expr::Format { value, width, pad } => {
                let v = self.eval_expr(value, host)?;
                let w = self.eval_expr(width, host)?.to_int();
                let p = match pad {
                    Some(pe) => Some(self.eval_expr(pe, host)?.to_aml_string()),
                    None => None,
                };
                Ok(AmlValue::Str(v.format_field(w, p.as_deref())))
            }
            Expr::Call { callee, args } => self.eval_call(callee, args, host),
            Expr::If {
                branches,
                else_branch,
            } => {
                for (cond, body) in branches {
                    if self.eval_expr(cond, host)?.is_truthy() {
                        let (v, _) = self.exec_block(body, host)?;
                        return Ok(v);
                    }
                }
                let (v, _) = self.exec_block(else_branch, host)?;
                Ok(v)
            }
            Expr::IfQ {
                cond,
                then_expr,
                else_expr,
            } => {
                if self.eval_expr(cond, host)?.is_truthy() {
                    self.eval_expr(then_expr, host)
                } else if let Some(ee) = else_expr {
                    self.eval_expr(ee, host)
                } else {
                    Ok(AmlValue::Null)
                }
            }
            Expr::Case {
                scrutinee,
                arms,
                otherwise,
            } => {
                let sv = self.eval_expr(scrutinee, host)?;
                for (vals, body) in arms {
                    for vexpr in vals {
                        let candidate = self.eval_expr(vexpr, host)?;
                        if sv.aml_eq(&candidate) {
                            let (res, _) = self.exec_block(body, host)?;
                            return Ok(res);
                        }
                    }
                }
                let (res, _) = self.exec_block(otherwise, host)?;
                Ok(res)
            }
        }
    }

    fn eval_call(
        &mut self,
        callee: &Expr,
        arg_exprs: &[Expr],
        host: &mut dyn HostUi,
    ) -> Result<AmlValue> {
        let mut eval_args = Vec::with_capacity(arg_exprs.len());
        let mut ref_indices: Vec<(usize, String)> = Vec::new();
        for (i, ae) in arg_exprs.iter().enumerate() {
            let mut cur = ae;
            while let Expr::Paren(p) = cur {
                cur = p;
            }
            if let Expr::Ref(inner) = cur {
                if let Expr::Ident(vname) = &**inner {
                    ref_indices.push((i, vname.clone()));
                }
                eval_args.push(self.eval_expr(inner, host)?);
            } else {
                eval_args.push(self.eval_expr(ae, host)?);
            }
        }

        let (target_obj, fn_name) = match callee {
            Expr::Ident(n) => (self.current_obj.clone(), n.clone()),
            Expr::Member { object, member } => {
                let o = match &**object {
                    Expr::Ident(n) => n.clone(),
                    other => self.eval_expr(other, host)?.to_aml_string(),
                };
                (o, member.clone())
            }
            other => (
                self.current_obj.clone(),
                self.eval_expr(other, host)?.to_aml_string(),
            ),
        };

        // 1. Funzione definita sull'oggetto (o gerarchia)
        if let Some((def_obj, func)) = self.resolve_func(&target_obj, &fn_name) {
            let mut ref_bindings = HashMap::new();
            let caller_frame = if self.call_stack.is_empty() {
                None
            } else {
                Some(self.call_stack.len() - 1)
            };
            for (idx, var_name) in ref_indices {
                if let Some(pname) = func.params.get(idx) {
                    ref_bindings.insert(pname.clone(), (caller_frame, var_name));
                }
            }
            return self.run_func_def(&target_obj, &def_obj, &func, eval_args, ref_bindings, host);
        }

        // 2. Built-in del motore
        if let Some(v) = self.try_call_builtin(&fn_name, &eval_args, host)? {
            return Ok(v);
        }

        // 3. Built-in UI sull'host
        if let Some(v) = host.call_ui_builtin(&fn_name, &eval_args) {
            return Ok(v);
        }

        Ok(AmlValue::Null)
    }

    fn assign_target(&mut self, target: &Expr, val: AmlValue, host: &mut dyn HostUi) -> Result<()> {
        match target {
            Expr::Ident(name) => {
                self.set_var(name, val);
                Ok(())
            }
            Expr::Member { object, member } => {
                let obj_name = match &**object {
                    Expr::Ident(n) => n.clone(),
                    other => self.eval_expr(other, host)?.to_aml_string(),
                };
                self.set_obj_var(&obj_name, member, val);
                Ok(())
            }
            Expr::Subscript { target: base, sub } => {
                if let Expr::Ident(name) = &**base {
                    let cur = self.get_var(name).unwrap_or(AmlValue::Null);
                    match (cur, sub) {
                        (AmlValue::Array(mut arr), Subscript::Index(idx_e)) => {
                            let i = self.eval_expr(idx_e, host)?.to_int();
                            if i >= 1 {
                                let ui = (i - 1) as usize;
                                if ui >= arr.len() {
                                    arr.resize(ui + 1, AmlValue::Null);
                                }
                                arr[ui] = val;
                                self.set_var(name, AmlValue::Array(arr));
                            }
                        }
                        (other, Subscript::Index(idx_e)) => {
                            let i = self.eval_expr(idx_e, host)?.to_int();
                            let mut chars: Vec<char> = other.to_aml_string().chars().collect();
                            if i >= 1 && (i as usize) <= chars.len() {
                                if let Some(ch) = val.to_aml_string().chars().next() {
                                    chars[(i - 1) as usize] = ch;
                                }
                                self.set_var(name, AmlValue::Str(chars.into_iter().collect()));
                            }
                        }
                        (other, Subscript::Range(a, b)) => {
                            let s = self.eval_expr(a, host)?.to_int().max(1) as usize;
                            let e = self.eval_expr(b, host)?.to_int();
                            let orig = other.to_aml_string();
                            let chars: Vec<char> = orig.chars().collect();
                            let end = if e <= 0 {
                                chars.len()
                            } else {
                                (e as usize).min(chars.len())
                            };
                            let mut out = String::new();
                            for c in chars.iter().take(s - 1) {
                                out.push(*c);
                            }
                            out.push_str(&val.to_aml_string());
                            for c in chars.iter().skip(end) {
                                out.push(*c);
                            }
                            self.set_var(name, AmlValue::Str(out));
                        }
                        _ => {}
                    }
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn get_var(&self, name: &str) -> Option<AmlValue> {
        if name.eq_ignore_ascii_case("this") {
            return Some(AmlValue::Str(self.current_obj.clone()));
        }
        if let Some(frame) = self.call_stack.last()
            && let Some(v) = frame.locals.get(name) {
                return Some(v.clone());
            }
        self.lookup_obj_var(&self.current_obj, name)
            .or_else(|| self.constants.get(name).cloned())
    }

    fn set_var(&mut self, name: &str, val: AmlValue) {
        if let Some(frame) = self.call_stack.last_mut() {
            frame.locals.insert(name.to_string(), val);
        } else {
            self.set_obj_var(&self.current_obj.clone(), name, val);
        }
    }

    fn set_obj_var(&mut self, obj_name: &str, var_name: &str, val: AmlValue) {
        self.objects
            .entry(obj_name.to_string())
            .or_insert_with(|| AmlObject::new(obj_name.to_string(), vec![]))
            .vars
            .insert(var_name.to_string(), val);
    }

    // -----------------------------------------------------------------------
    // Built-in Engine Functions (`03-BUILTIN-FUNCTIONS.md`)
    // -----------------------------------------------------------------------

    fn try_call_builtin(
        &mut self,
        name: &str,
        args: &[AmlValue],
        host: &mut dyn HostUi,
    ) -> Result<Option<AmlValue>> {
        let a_str = |i: usize| args.get(i).map(|v| v.to_aml_string()).unwrap_or_default();
        let a_int = |i: usize| args.get(i).map(|v| v.to_int()).unwrap_or(0);

        let res = match name {
            // --- Objects ---
            "createobject" => {
                let oname = a_str(0);
                let parents: Vec<String> = args.iter().skip(1).map(|v| v.to_aml_string()).collect();
                self.objects
                    .insert(oname.clone(), AmlObject::new(oname.clone(), parents));
                AmlValue::Str(oname)
            }
            "destroyobject" => {
                let oname = if args.is_empty() { self.current_obj.clone() } else { a_str(0) };
                let _ = self.invoke_on_object(&oname, "<destroy>", vec![], host);
                AmlValue::from_bool(self.objects.remove(&oname).is_some())
            }
            "object?" => AmlValue::from_bool(self.objects.contains_key(&a_str(0))),
            "objtype?" => {
                let obj = if args.len() >= 2 { a_str(1) } else { self.current_obj.clone() };
                AmlValue::from_bool(self.is_obj_type(&obj, &a_str(0)))
            }
            "getcurrobj" => AmlValue::Str(self.current_obj.clone()),
            "geteventobj" => AmlValue::Str(self.event_obj.clone()),
            "seteventobj" => {
                self.prev_event_obj = Some(self.event_obj.clone());
                self.event_obj = a_str(0);
                AmlValue::Str(self.event_obj.clone())
            }
            "settype" => {
                let parents: Vec<String> = args.iter().map(|v| v.to_aml_string()).collect();
                if let Some(o) = self.objects.get_mut(&self.current_obj) {
                    o.parents = parents;
                }
                AmlValue::Int(1)
            }
            "setobjtype" => {
                let oname = a_str(0);
                let parents: Vec<String> = args.iter().skip(1).map(|v| v.to_aml_string()).collect();
                if let Some(o) = self.objects.get_mut(&oname) {
                    o.parents = parents;
                }
                AmlValue::Int(1)
            }
            "lookup" => {
                let var = a_str(0);
                let obj = if args.len() >= 2 { a_str(1) } else { self.current_obj.clone() };
                self.lookup_obj_var(&obj, &var).unwrap_or(AmlValue::Null)
            }
            "set" => {
                let var = a_str(0);
                let val = args.get(1).cloned().unwrap_or(AmlValue::Null);
                let obj = if args.len() >= 3 { a_str(2) } else { self.current_obj.clone() };
                self.set_obj_var(&obj, &var, val.clone());
                // Sync dynamic keywords on syntax objects (`HILITEWD.AML`: `set word attr sobj`)
                if let Some(o) = self.objects.get_mut(&obj)
                    && let Some(syn) = o.syntax.as_mut()
                {
                    let custom = match &val {
                        AmlValue::Int(n) => Some(ColorAttr((*n & 0xFF) as u8)),
                        _ => None,
                    };
                    syn.set_dynamic_keyword(&var, custom);
                }
                val
            }
            "destroyvar" => {
                let var = a_str(0);
                let obj = if args.len() >= 2 { a_str(1) } else { self.current_obj.clone() };
                let removed = if let Some(o) = self.objects.get_mut(&obj) {
                    if let Some(syn) = o.syntax.as_mut() {
                        syn.remove_dynamic_keyword(&var);
                    }
                    o.vars.remove(&var).is_some()
                } else {
                    false
                };
                AmlValue::from_bool(removed)
            }
            "variable?" => {
                let var = a_str(0);
                let obj = if args.len() >= 2 { a_str(1) } else { self.current_obj.clone() };
                AmlValue::from_bool(self.lookup_obj_var(&obj, &var).is_some())
            }
            "function?" => {
                let f = a_str(0);
                let obj = if args.len() >= 2 { a_str(1) } else { self.current_obj.clone() };
                AmlValue::from_bool(self.resolve_func(&obj, &f).is_some())
            }

            // --- Events ---
            "call" => {
                let f = a_str(0);
                let fargs = args.get(1..).unwrap_or(&[]).to_vec();
                self.invoke_on_object(&self.current_obj.clone(), &f, fargs, host)?
                    .unwrap_or(AmlValue::Null)
            }
            "send" => {
                let f = a_str(0);
                let fargs = args.get(1..).unwrap_or(&[]).to_vec();
                self.invoke_on_object(&self.event_obj.clone(), &f, fargs, host)?
                    .unwrap_or(AmlValue::Null)
            }
            "sendobject" => {
                let obj = a_str(0);
                let f = a_str(1);
                let fargs = args.get(2..).unwrap_or(&[]).to_vec();
                self.invoke_on_object(&obj, &f, fargs, host)?
                    .unwrap_or(AmlValue::Null)
            }
            "pass" => {
                if let Some(frame) = self.call_stack.last().cloned() {
                    let pass_args = if args.is_empty() { frame.args.clone() } else { args.to_vec() };
                    if let Some((parent_obj, func)) = self.resolve_parent_func(&frame.def_obj, &frame.fn_name) {
                        self.run_func_def(&frame.receiver_obj, &parent_obj, &func, pass_args, HashMap::new(), host)?
                    } else {
                        AmlValue::Null
                    }
                } else {
                    AmlValue::Null
                }
            }
            "queue" => {
                self.event_queue.push_back(AmlEvent {
                    target_obj: None,
                    name: a_str(0),
                    args: args.get(1..).unwrap_or(&[]).to_vec(),
                });
                AmlValue::Int(1)
            }
            "queueobject" => {
                self.event_queue.push_back(AmlEvent {
                    target_obj: Some(a_str(0)),
                    name: a_str(1),
                    args: args.get(2..).unwrap_or(&[]).to_vec(),
                });
                AmlValue::Int(1)
            }
            "event?" => AmlValue::from_bool(!self.event_queue.is_empty()),
            "purgequeue" => {
                self.event_queue.clear();
                AmlValue::Int(1)
            }
            "geteventcount" => AmlValue::Int(self.event_count as i32),
            "dispatch" => {
                let ev = self.event_queue.pop_front().or_else(|| host.wait_event());
                if let Some(ev) = ev {
                    self.event_count += 1;
                    let target = ev.target_obj.unwrap_or_else(|| self.event_obj.clone());
                    let _ = self.invoke_on_object(&target, &ev.name, ev.args, host)?;
                    AmlValue::Int(1)
                } else {
                    AmlValue::Int(0)
                }
            }
            "process" => {
                self.process_depth += 1;
                self.end_process_flag = false;
                while !self.end_process_flag {
                    let ev = self.event_queue.pop_front().or_else(|| host.wait_event());
                    let Some(ev) = ev else { break };
                    self.event_count += 1;
                    let target = ev.target_obj.unwrap_or_else(|| self.event_obj.clone());
                    let _ = self.invoke_on_object(&target, &ev.name, ev.args, host)?;
                }
                self.end_process_flag = false;
                self.process_depth = self.process_depth.saturating_sub(1);
                AmlValue::Int(1)
            }
            "endprocess" => {
                self.end_process_flag = true;
                AmlValue::Int(1)
            }

            // --- Macro Compile & Exec ---
            "eval" => {
                let code = a_str(0);
                self.eval_source("<eval>", &code, host)?
            }
            "getcurrfile" => AmlValue::Str(self.current_file.clone()),
            "geterror" => {
                let opt = a_str(0).to_ascii_lowercase();
                match opt.as_str() {
                    "s" => AmlValue::Str(self.last_error.1.clone()),
                    "f" => AmlValue::Str(self.current_file.clone()),
                    "l" => AmlValue::Int(self.last_error.2 as i32),
                    "k" => AmlValue::Int(self.last_error.3 as i32),
                    _ => AmlValue::Int(self.last_error.0),
                }
            }
            "seterror" => {
                self.last_error.0 = a_int(0);
                AmlValue::Int(self.last_error.0)
            }
            "loadobject" | "runmacro" => {
                let raw = a_str(0);
                let obj_arg = args.get(1).map(|v| v.to_aml_string()).unwrap_or_default();
                let macro_args: Vec<AmlValue> = args.to_vec();
                if let Some(target) = self.resolve_aml_source(&raw) {
                    let prev_obj = self.current_obj.clone();
                    if !obj_arg.is_empty() {
                        self.objects
                            .entry(obj_arg.clone())
                            .or_insert_with(|| AmlObject::new(obj_arg.clone(), vec![self.event_obj.clone()]));
                        self.current_obj = obj_arg.clone();
                    }
                    let val = self.eval_file_with_args(&target, macro_args, host)?;
                    self.current_obj = prev_obj;
                    if name == "loadobject" && !obj_arg.is_empty() {
                        AmlValue::Str(obj_arg)
                    } else {
                        val
                    }
                } else {
                    AmlValue::Null
                }
            }
            "resident" => AmlValue::Int(1),

            // --- Strings ---
            "upcase" => AmlValue::Str(a_str(0).to_uppercase()),
            "locase" => AmlValue::Str(a_str(0).to_lowercase()),
            "flipcase" => {
                let s: String = a_str(0)
                    .chars()
                    .flat_map(|c| {
                        if c.is_uppercase() {
                            c.to_lowercase().collect::<Vec<_>>()
                        } else {
                            c.to_uppercase().collect::<Vec<_>>()
                        }
                    })
                    .collect();
                AmlValue::Str(s)
            }
            "icompare" => AmlValue::from_bool(a_str(0).eq_ignore_ascii_case(&a_str(1))),
            "concat" => {
                let mut out = String::new();
                for a in args {
                    out.push_str(&a.to_aml_string());
                }
                AmlValue::Str(out)
            }
            "copystr" => AmlValue::Str(a_str(0).repeat(a_int(1).max(0) as usize)),
            "char" => {
                let mut s = String::new();
                for a in args {
                    s.push(aurora_core::cp437_to_char((a.to_int() & 0xFF) as u8));
                }
                AmlValue::Str(s)
            }
            "char2" => {
                let v = a_int(0) as u16;
                let mut s = String::new();
                s.push(aurora_core::cp437_to_char((v & 0xFF) as u8));
                s.push(aurora_core::cp437_to_char((v >> 8) as u8));
                AmlValue::Str(s)
            }
            "char4" => {
                let v = a_int(0) as u32;
                let mut s = String::new();
                for b in v.to_le_bytes() {
                    s.push(aurora_core::cp437_to_char(b));
                }
                AmlValue::Str(s)
            }
            "bin2int" => {
                let bytes = a_str(0).into_bytes();
                let v = match bytes.len() {
                    0 => 0,
                    1 => bytes[0] as i32,
                    2 => u16::from_le_bytes([bytes[0], bytes[1]]) as i32,
                    _ => i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
                };
                AmlValue::Int(v)
            }
            "bin2hex" => {
                let s: String = a_str(0).bytes().map(|b| format!("{b:02X}")).collect();
                AmlValue::Str(s)
            }
            "hex2bin" => {
                let h = a_str(0);
                let mut out = String::new();
                let bytes = h.as_bytes();
                let mut i = 0;
                while i + 1 < bytes.len() {
                    if let Ok(b) = u8::from_str_radix(&h[i..i + 2], 16) {
                        out.push(b as char);
                    }
                    i += 2;
                }
                AmlValue::Str(out)
            }
            "splitstr" => {
                let sep = a_str(0);
                let text = a_str(1);
                let parts: Vec<AmlValue> = if sep.is_empty() {
                    text.split_whitespace()
                        .map(|s| AmlValue::Str(s.to_string()))
                        .collect()
                } else {
                    text.split(&sep)
                        .map(|s| AmlValue::Str(s.to_string()))
                        .collect()
                };
                AmlValue::Array(parts)
            }
            "joinstr" => {
                let sep = a_str(0);
                let mut items = Vec::new();
                if let Some(AmlValue::Array(arr)) = args.get(1) {
                    for v in arr {
                        items.push(v.to_aml_string());
                    }
                } else {
                    for v in args.iter().skip(1) {
                        items.push(v.to_aml_string());
                    }
                }
                AmlValue::Str(items.join(&sep))
            }
            "parse" => {
                let pattern = a_str(0);
                let haystack = a_str(1);
                let opts = SearchOptions::from_aml_flags(&a_str(2));
                if let Some(m) = search_str(&haystack, &pattern, 0, 0, None, opts)? {
                    let mut groups = vec![AmlValue::Str(haystack[m.start_byte..m.end_byte].to_string())];
                    for cap in m.captures.iter().skip(1) {
                        if let Some((s, e)) = cap {
                            let seg: String = haystack.chars().skip(*s).take(e.saturating_sub(*s)).collect();
                            groups.push(AmlValue::Str(seg));
                        } else {
                            groups.push(AmlValue::Str(String::new()));
                        }
                    }
                    AmlValue::Array(groups)
                } else {
                    AmlValue::Array(vec![])
                }
            }
            "pos" => {
                let needle = a_str(0);
                let haystack = a_str(1);
                let opts = SearchOptions::from_aml_flags(&a_str(2));
                let from = if opts.reverse { haystack.chars().count() } else { 0 };
                let found = search_str(&haystack, &needle, from, 0, None, opts)?;
                AmlValue::Int(found.map(|m| (m.start_char + 1) as i32).unwrap_or(0))
            }
            "poschar" => {
                let set = a_str(0);
                let haystack = a_str(1);
                let rev = a_str(2).contains('r');
                let chars: Vec<char> = haystack.chars().collect();
                let idx = if rev {
                    (0..chars.len()).rev().find(|&i| set.contains(chars[i]))
                } else {
                    (0..chars.len()).find(|&i| set.contains(chars[i]))
                };
                AmlValue::Int(idx.map(|i| (i + 1) as i32).unwrap_or(0))
            }
            "posnot" => {
                let set = a_str(0);
                let haystack = a_str(1);
                let rev = a_str(2).contains('r');
                let chars: Vec<char> = haystack.chars().collect();
                let idx = if rev {
                    (0..chars.len()).rev().find(|&i| !set.contains(chars[i]))
                } else {
                    (0..chars.len()).find(|&i| !set.contains(chars[i]))
                };
                AmlValue::Int(idx.map(|i| (i + 1) as i32).unwrap_or(0))
            }
            "sub" => {
                // Official Aurora `sub`: replaces ALL occurrences (`FUNCTION.DOX`)!
                let needle = a_str(0);
                let repl = a_str(1);
                let mut haystack = a_str(2);
                let opts = SearchOptions::from_aml_flags(&a_str(3));
                if !needle.is_empty() {
                    let mut from_char = 0usize;
                    let mut guard = 0usize;
                    while guard < 10_000 {
                        guard += 1;
                        let Some(m) = search_str(&haystack, &needle, from_char, 0, None, opts)? else {
                            break;
                        };
                        let expanded = if opts.regexp {
                            m.expand_replacement(&haystack, &repl)
                        } else {
                            repl.clone()
                        };
                        let adv = expanded.chars().count().max(1);
                        haystack.replace_range(m.start_byte..m.end_byte, &expanded);
                        from_char = m.start_char + adv;
                        if from_char > haystack.chars().count() {
                            break;
                        }
                    }
                }
                AmlValue::Str(haystack)
            }
            "thousands" => {
                let n = a_int(0);
                let neg = n < 0;
                let s = n.unsigned_abs().to_string();
                let mut out = String::new();
                for (i, ch) in s.chars().rev().enumerate() {
                    if i > 0 && i % 3 == 0 {
                        out.push(',');
                    }
                    out.push(ch);
                }
                let formatted: String = out.chars().rev().collect();
                AmlValue::Str(if neg { format!("-{formatted}") } else { formatted })
            }
            "base" => {
                let n = a_int(0) as u32;
                let radix = a_int(1).clamp(2, 36) as u32;
                AmlValue::Str(format_radix(n, radix))
            }

            // --- Misc ---
            "arg" => {
                if let Some(frame) = self.call_stack.last() {
                    if args.is_empty() {
                        AmlValue::Int(frame.args.len() as i32)
                    } else {
                        let i = a_int(0);
                        if i >= 1 {
                            frame.args.get((i - 1) as usize).cloned().unwrap_or(AmlValue::Null)
                        } else {
                            AmlValue::Null
                        }
                    }
                } else {
                    AmlValue::Int(0)
                }
            }
            "array" => {
                let len = a_int(0).max(0) as usize;
                AmlValue::Array(vec![AmlValue::Null; len])
            }
            "array?" => AmlValue::from_bool(matches!(args.first(), Some(AmlValue::Array(_)))),
            "numeric?" => AmlValue::from_bool(args.first().is_some_and(|v| v.is_numeric())),
            "beep" => {
                host.on_beep(a_int(0), a_int(1));
                AmlValue::Int(1)
            }
            "delay" => {
                std::thread::sleep(std::time::Duration::from_millis(a_int(0).max(0) as u64));
                AmlValue::Int(1)
            }
            "say" => {
                let msg = a_str(0);
                self.output_log.push(msg.clone());
                host.on_say(&msg);
                AmlValue::Int(1)
            }
            "display" => {
                host.on_display();
                AmlValue::Int(1)
            }
            "getvidcols" => AmlValue::Int(host.vid_cols()),
            "getvidrows" => AmlValue::Int(host.vid_rows()),

            // --- Buffers & Cursors ---
            "createbuf" => {
                let id = self.buffers.create_buf(a_str(0));
                let _ = self.buffers.create_cursor(id);
                AmlValue::Int(id.as_u32() as i32)
            }
            "createbbuf" => {
                let id = self.buffers.create_binary_buf(a_str(0), a_int(1).max(16) as usize);
                let _ = self.buffers.create_cursor(id);
                AmlValue::Int(id.as_u32() as i32)
            }
            "destroybuf" => {
                let id = if args.is_empty() {
                    self.buffers.current_buf_id()
                } else {
                    Some(BufId::new(a_int(0) as u32))
                };
                AmlValue::from_bool(id.is_some_and(|b| self.buffers.destroy_buf(b)))
            }
            "getcurrbuf" => AmlValue::Int(
                self.buffers.current_buf_id().map(|b| b.as_u32() as i32).unwrap_or(0),
            ),
            "currbuf" | "gotobuf" => {
                let id = BufId::new(a_int(0) as u32);
                AmlValue::from_bool(self.buffers.set_current_buf(id))
            }
            "findbuf" => AmlValue::Int(
                self.buffers
                    .find_by_name(&a_str(0))
                    .map(|b| b.as_u32() as i32)
                    .unwrap_or(0),
            ),
            "getbufname" => AmlValue::Str(
                self.buffers
                    .current()
                    .map(|b| b.name.clone())
                    .unwrap_or_default(),
            ),
            "setbufname" => {
                if let Some(b) = self.buffers.current_mut() {
                    b.name = a_str(0);
                }
                AmlValue::Int(1)
            }
            "getlines" => AmlValue::Int(
                self.buffers.current().map(|b| b.line_count() as i32).unwrap_or(0),
            ),
            "getlinelen" | "getlinesize" => {
                let row = if args.is_empty() {
                    self.current_cursor_pos().row
                } else {
                    a_int(0).max(1) as usize
                };
                let len = self
                    .buffers
                    .current()
                    .and_then(|b| b.line(row))
                    .map(|l| l.char_len() as i32)
                    .unwrap_or(0);
                AmlValue::Int(len)
            }
            "gettext" | "getrealtext" => {
                let pos = self.current_cursor_pos();
                let col = if args.is_empty() { 1 } else { a_int(0).max(1) as usize };
                let len = if args.len() >= 2 { Some(a_int(1).max(0) as usize) } else { None };
                let row = if args.len() >= 3 { a_int(2).max(1) as usize } else { pos.row };
                let s = self
                    .buffers
                    .current()
                    .map(|b| b.get_text(row, col, len))
                    .unwrap_or_default();
                AmlValue::Str(s)
            }
            "addline" => {
                if let Some(b) = self.buffers.current_mut() {
                    b.add_line(a_str(0));
                }
                AmlValue::Int(1)
            }
            "insline" => {
                let row = if args.len() >= 2 {
                    a_int(1).max(1) as usize
                } else {
                    self.current_cursor_pos().row
                };
                if let Some(b) = self.buffers.current_mut() {
                    b.insert_line_after(row, a_str(0));
                }
                AmlValue::Int(1)
            }
            "insabove" => {
                let row = if args.len() >= 2 {
                    a_int(1).max(1) as usize
                } else {
                    self.current_cursor_pos().row
                };
                if let Some(b) = self.buffers.current_mut() {
                    b.insert_line_above(row, a_str(0));
                }
                AmlValue::Int(1)
            }
            "delline" => {
                // Official `delline` returns deleted 1-based row (`DOC/FUNCTION.DOX:1918`, fixes `DELDUP.AML`!)
                let count = if args.is_empty() { 1 } else { a_int(0).max(1) as usize };
                let row = if args.len() >= 2 {
                    a_int(1).max(1) as usize
                } else {
                    self.current_cursor_pos().row
                };
                if let Some(b) = self.buffers.current_mut() {
                    let max_r = b.line_count();
                    if row > max_r {
                        return Ok(Some(AmlValue::Int(0)));
                    }
                    for _ in 0..count {
                        b.delete_line(row);
                    }
                    let lines = b.line_count();
                    let cur = self.current_cursor_pos();
                    if cur.row > lines {
                        self.move_current_cursor(lines, cur.col);
                    }
                    AmlValue::Int(row as i32)
                } else {
                    AmlValue::Int(0)
                }
            }
            "instext" | "writetext" => {
                let pos = self.current_cursor_pos();
                let text = a_str(0);
                let col = if args.len() >= 2 { a_int(1).max(1) as usize } else { pos.col };
                let row = if args.len() >= 3 { a_int(2).max(1) as usize } else { pos.row };
                let char_len = text.chars().count();
                if let Some(b) = self.buffers.current_mut() {
                    b.insert_text(row, col, &text);
                }
                // `writetext` advances cursor past inserted text (`RULER.AML`!)
                if name == "writetext" {
                    self.move_current_cursor(row, col + char_len);
                }
                AmlValue::Int(1)
            }
            "ovltext" => {
                let pos = self.current_cursor_pos();
                let text = a_str(0);
                let col = if args.len() >= 2 { a_int(1).max(1) as usize } else { pos.col };
                let row = if args.len() >= 3 { a_int(2).max(1) as usize } else { pos.row };
                if let Some(b) = self.buffers.current_mut() {
                    b.overlay_text(row, col, &text);
                }
                AmlValue::Int(1)
            }
            "delchar" => {
                let pos = self.current_cursor_pos();
                let count = if args.is_empty() { 1 } else { a_int(0).max(0) as usize };
                let col = if args.len() >= 2 { a_int(1).max(1) as usize } else { pos.col };
                let row = if args.len() >= 3 { a_int(2).max(1) as usize } else { pos.row };
                if let Some(b) = self.buffers.current_mut() {
                    b.delete_chars(row, col, count);
                }
                AmlValue::Int(1)
            }
            "splitline" => {
                let pos = self.current_cursor_pos();
                if let Some(b) = self.buffers.current_mut() {
                    b.split_line(pos.row, pos.col);
                }
                AmlValue::Int(1)
            }
            "joinline" => {
                let pos = self.current_cursor_pos();
                let ok = self
                    .buffers
                    .current_mut()
                    .is_some_and(|b| b.join_line(pos.row));
                AmlValue::from_bool(ok)
            }
            "getrow" => AmlValue::Int(self.current_cursor_pos().row as i32),
            "getcol" => AmlValue::Int(self.current_cursor_pos().col as i32),
            "row" => {
                let r = a_int(0).max(1) as usize;
                let c = self.current_cursor_pos().col;
                self.move_current_cursor(r, c);
                AmlValue::Int(r as i32)
            }
            "col" => {
                let r = self.current_cursor_pos().row;
                let c = a_int(0).max(1) as usize;
                self.move_current_cursor(r, c);
                AmlValue::Int(c as i32)
            }
            "gotopos" => {
                let c = a_int(0).max(1) as usize;
                let r = a_int(1).max(1) as usize;
                self.move_current_cursor(r, c);
                AmlValue::Int(1)
            }
            "down" => {
                let d = if args.is_empty() { 1 } else { a_int(0) };
                let pos = self.current_cursor_pos();
                let max_r = self.buffers.current().map(|b| b.line_count()).unwrap_or(1);
                let nr = (pos.row as isize + d as isize).clamp(1, max_r as isize) as usize;
                self.move_current_cursor(nr, pos.col);
                AmlValue::from_bool(nr != pos.row)
            }
            "up" => {
                let d = if args.is_empty() { 1 } else { a_int(0) };
                let pos = self.current_cursor_pos();
                let nr = pos.row.saturating_sub(d.max(0) as usize).max(1);
                self.move_current_cursor(nr, pos.col);
                AmlValue::from_bool(nr != pos.row)
            }
            "left" => {
                let d = if args.is_empty() { 1 } else { a_int(0) };
                let pos = self.current_cursor_pos();
                let nc = pos.col.saturating_sub(d.max(0) as usize).max(1);
                self.move_current_cursor(pos.row, nc);
                AmlValue::from_bool(nc != pos.col)
            }
            "right" => {
                let d = if args.is_empty() { 1 } else { a_int(0) };
                let pos = self.current_cursor_pos();
                let nc = pos.col + d.max(0) as usize;
                self.move_current_cursor(pos.row, nc);
                AmlValue::Int(1)
            }
            "pushcursor" => {
                if let Some(cid) = self.buffers.current_cursor_id()
                    && let Some(c) = self.buffers.cursor_mut(cid) {
                        c.push();
                    }
                AmlValue::Int(1)
            }
            "popcursor" => {
                let ok = self
                    .buffers
                    .current_cursor_id()
                    .and_then(|cid| self.buffers.cursor_mut(cid))
                    .is_some_and(|c| c.pop());
                AmlValue::from_bool(ok)
            }
            "undobegin" => {
                if let Some(b) = self.buffers.current_mut() {
                    b.undo.begin_group();
                }
                AmlValue::Int(1)
            }
            "undoend" => {
                if let Some(b) = self.buffers.current_mut() {
                    b.undo.end_group();
                }
                AmlValue::Int(1)
            }
            "undo" => {
                let pos = self.buffers.current_mut().and_then(|b| b.undo());
                if let Some(p) = pos {
                    self.move_current_cursor(p.row, p.col);
                }
                AmlValue::Int(1)
            }
            "redo" => {
                let pos = self.buffers.current_mut().and_then(|b| b.redo());
                if let Some(p) = pos {
                    self.move_current_cursor(p.row, p.col);
                }
                AmlValue::Int(1)
            }
            "find" => {
                let needle = a_str(0);
                let flags = a_str(1);
                let low = flags.to_ascii_lowercase();
                let opts = SearchOptions::from_aml_flags(&flags);
                let in_block = low.contains('b');
                let global = low.contains('g');
                let count_all = low.contains('a');
                let cur_line_only = low.contains('l');
                let no_advance = flags.contains('*');
                let skip_folds = low.contains('s');

                let mark_bound = if in_block {
                    self.buffers
                        .current_mark_id()
                        .and_then(|id| self.buffers.mark(id))
                        .cloned()
                } else if cur_line_only {
                    let r = self.current_cursor_pos().row;
                    self.buffers.current_buf_id().map(|bid| {
                        let mut m = aurora_buffer::Mark::new(
                            MarkId::new(0),
                            bid,
                            MarkType::Line,
                            Position::new(r, 1),
                        );
                        m.end = Position::new(r, 1);
                        m
                    })
                } else {
                    None
                };

                if count_all {
                    // `'a'` returns total count of matches (fixes `COUNTWRD.AML`!)
                    let hits = self
                        .buffers
                        .current()
                        .and_then(|b| b.find_all(&needle, opts, mark_bound.as_ref()).ok())
                        .unwrap_or_default();
                    AmlValue::Int(hits.len() as i32)
                } else {
                    let pos = self.current_cursor_pos();
                    let start = if global {
                        if let Some(m) = &mark_bound {
                            Position::new(m.top(), m.left())
                        } else if opts.reverse {
                            let max_r = self.buffers.current().map(|b| b.line_count()).unwrap_or(1);
                            Position::new(max_r, 32_000)
                        } else {
                            Position::new(1, 1)
                        }
                    } else if no_advance {
                        pos
                    } else if opts.reverse {
                        Position::new(pos.row, pos.col.saturating_sub(1).max(1))
                    } else {
                        Position::new(pos.row, pos.col)
                    };
                    let found = self
                        .buffers
                        .current()
                        .map(|b| b.find(&needle, start, opts, mark_bound.as_ref(), skip_folds))
                        .transpose()?
                        .flatten();
                    if let Some(m) = found {
                        self.move_current_cursor(m.row, m.col);
                        AmlValue::Int(m.len_chars as i32)
                    } else {
                        AmlValue::Int(0)
                    }
                }
            }
            "replace" => {
                let needle = a_str(0);
                let repl = a_str(1);
                let flags = a_str(2);
                let low = flags.to_ascii_lowercase();
                let opts = SearchOptions::from_aml_flags(&flags);
                let all = low.contains('a');
                let in_block = low.contains('b');
                let global = low.contains('g');
                let mark_bound = if in_block {
                    self.buffers
                        .current_mark_id()
                        .and_then(|id| self.buffers.mark(id))
                        .cloned()
                } else {
                    None
                };
                let start = if global {
                    mark_bound
                        .as_ref()
                        .map(|m| Position::new(m.top(), m.left()))
                        .unwrap_or(Position::new(1, 1))
                } else {
                    self.current_cursor_pos()
                };
                let res = self
                    .buffers
                    .current_mut()
                    .map(|b| b.replace(&needle, &repl, start, opts, mark_bound.as_ref(), all))
                    .transpose()?;
                if let Some((count, last_pos)) = res {
                    if let Some(p) = last_pos {
                        self.move_current_cursor(p.row, p.col);
                    }
                    AmlValue::Int(count as i32)
                } else {
                    AmlValue::Int(0)
                }
            }

            // --- Syntax ---
            "syntax" => {
                let mut syn = SyntaxDef::new(self.current_obj.clone());
                syn.options = SyntaxOptions::from_aml_flags(&a_str(0));
                syn.symbol_set_1 = a_str(1);
                syn.symbol_set_2 = a_str(2);
                syn.string_chars = a_str(3);
                syn.escape_char = a_str(4).chars().next();
                syn.numeric_symbol = a_str(5);
                syn.eol_comment_1 = a_str(6);
                syn.eol_comment_1_col = a_int(7).max(0) as usize;
                syn.eol_comment_2 = a_str(8);
                syn.eol_comment_2_col = a_int(9).max(0) as usize;
                syn.block_comment_1_start = a_str(10);
                syn.block_comment_1_end = a_str(11);
                syn.block_comment_2_start = a_str(12);
                syn.block_comment_2_end = a_str(13);
                syn.scan_back_lines = a_int(14).max(0) as usize;
                if args.len() >= 24 {
                    syn.colors.keyword = ColorAttr(a_int(15) as u8);
                    syn.colors.symbol1 = ColorAttr(a_int(16) as u8);
                    syn.colors.symbol2 = ColorAttr(a_int(17) as u8);
                    syn.colors.string = ColorAttr(a_int(18) as u8);
                    syn.colors.numeric = ColorAttr(a_int(19) as u8);
                    syn.colors.eol_comment1 = ColorAttr(a_int(20) as u8);
                    syn.colors.eol_comment2 = ColorAttr(a_int(21) as u8);
                    syn.colors.block_comment1 = ColorAttr(a_int(22) as u8);
                    syn.colors.block_comment2 = ColorAttr(a_int(23) as u8);
                }
                self.objects
                    .entry(self.current_obj.clone())
                    .or_insert_with(|| AmlObject::new(self.current_obj.clone(), vec![]))
                    .syntax = Some(syn);
                AmlValue::Int(1)
            }

            // --- File System & System Info ---
            "bootpath" | "getbootpath" => {
                let rel = a_str(0);
                let full = if rel.is_empty() {
                    self.bootpath.clone()
                } else {
                    self.resolve_bootpath(&rel)
                };
                AmlValue::Str(full.to_string_lossy().to_string())
            }
            "file?" => AmlValue::from_bool(self.resolve_bootpath(&a_str(0)).is_file()),
            "directory?" => AmlValue::from_bool(self.resolve_bootpath(&a_str(0)).is_dir()),
            "getcurrpath" => AmlValue::Str(
                std::env::current_dir()
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_default(),
            ),
            "getenv" => AmlValue::Str(std::env::var(a_str(0)).unwrap_or_default()),
            "getos" => AmlValue::Str(
                if cfg!(windows) {
                    "Win32Console"
                } else if cfg!(target_os = "macos") {
                    "macOS"
                } else {
                    "Linux"
                }
                .to_string(),
            ),
            "getversion" => AmlValue::Str("3.3-rs".to_string()),
            "getexe" => AmlValue::Str(
                std::env::current_exe()
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_else(|_| "aurora".to_string()),
            ),
            "loadbuf" => {
                let raw = a_str(0);
                if is_clipboard_spec(&raw) {
                    if let Some(text) = host.get_system_clipboard()
                        && !text.is_empty()
                    {
                        let buf_name = if args.len() >= 2 && !a_str(1).is_empty() {
                            a_str(1)
                        } else {
                            raw
                        };
                        let id = self.buffers.load_bytes(
                            buf_name,
                            text.as_bytes(),
                            None,
                            TextEncoding::Utf8,
                        );
                        let _ = self.buffers.create_cursor(id);
                        AmlValue::Int(id.as_u32() as i32)
                    } else {
                        AmlValue::Null
                    }
                } else {
                    let p = self.resolve_bootpath(&raw);
                    let id = self.buffers.load_file(&p, None, TextEncoding::Cp437)?;
                    let _ = self.buffers.create_cursor(id);
                    AmlValue::Int(id.as_u32() as i32)
                }
            }
            "savebuf" => {
                let raw_target = if args.is_empty() {
                    self.buffers.current().map(|b| b.name.clone())
                } else {
                    Some(a_str(0))
                };
                if let Some(ref raw) = raw_target
                    && is_clipboard_spec(raw)
                {
                    let serialized = self.buffers.current_mut().map(|b| {
                        let s = b.to_clipboard_text();
                        b.changed = false;
                        for l in &mut b.lines {
                            l.flags.modified = false;
                        }
                        s
                    });
                    if let Some(text) = serialized {
                        let ok = host.set_system_clipboard(&text);
                        AmlValue::from_bool(ok)
                    } else {
                        AmlValue::Int(0)
                    }
                } else {
                    let target = raw_target.map(|raw| self.resolve_bootpath(&raw));
                    if let (Some(p), Some(b)) = (target, self.buffers.current_mut()) {
                        b.save_file(&p)?;
                        AmlValue::Int(1)
                    } else {
                        AmlValue::Int(0)
                    }
                }
            }
            "setpalette" => {
                let start = a_int(0).max(1) as usize;
                let data = a_str(1);
                let raw_bytes = encode_cp437_lossless(&data);
                self.palette.set_range(start, &raw_bytes);
                AmlValue::Int(raw_bytes.len() as i32)
            }
            "getpalette" => {
                if args.is_empty() {
                    AmlValue::Str(decode_cp437(&self.palette.as_bytes()))
                } else {
                    let idx = a_int(0).max(1) as usize;
                    AmlValue::Int(self.palette.get(idx).0 as i32)
                }
            }
            // --- Marks & Blocks & Folds & Bookmarks ---
            "markline" | "markcolumn" | "markchar" | "markstream" => {
                let kind = match name {
                    "markline" => MarkType::Line,
                    "markcolumn" => MarkType::Column,
                    "markchar" => MarkType::Char,
                    _ => MarkType::Stream,
                };
                let pos = self.current_cursor_pos();
                if let Some(bid) = self.buffers.current_buf_id() {
                    // Support explicit coordinate arguments (`FUNCTION.DOX`, fixes COUNTCHR/DRAWBOX/TABS/COMPRESS!):
                    // markline row1 [row2] | markcolumn/markchar/markstream col1 col2 [row1 row2]
                    if !args.is_empty() {
                        let (anchor, end) = match kind {
                            MarkType::Line => {
                                let r1 = a_int(0).max(1) as usize;
                                let r2 = if args.len() >= 2 { a_int(1).max(1) as usize } else { r1 };
                                (Position::new(r1, 1), Position::new(r2, 1))
                            }
                            _ => {
                                let c1 = a_int(0).max(1) as usize;
                                let c2 = if args.len() >= 2 { a_int(1).max(1) as usize } else { c1 };
                                let r1 = if args.len() >= 3 { a_int(2).max(1) as usize } else { pos.row };
                                let r2 = if args.len() >= 4 { a_int(3).max(1) as usize } else { r1 };
                                (Position::new(r1, c1), Position::new(r2, c2))
                            }
                        };
                        let slot_key = self.mark_use_mode.clone();
                        if let Some(old_id) = self.mark_slots.remove(&slot_key) {
                            self.buffers.destroy_mark(old_id);
                        }
                        let mid = self.buffers.start_mark(bid, kind, anchor);
                        if let Some(m) = self.buffers.mark_mut(mid) {
                            m.end = end;
                            m.extending = false;
                        }
                        self.mark_slots.insert(slot_key, mid);
                        return Ok(Some(AmlValue::Int(mid.as_u32() as i32)));
                    }

                    if let Some(mid) = self.buffers.current_mark_id() {
                        if let Some(m) = self.buffers.mark_mut(mid)
                            && m.buf_id == bid && m.kind == kind {
                                if m.extending {
                                    m.end = pos;
                                    m.extending = false;
                                } else {
                                    m.end = pos;
                                }
                                return Ok(Some(AmlValue::Int(mid.as_u32() as i32)));
                            }
                        self.buffers.destroy_mark(mid);
                    }
                    let mid = self.buffers.start_mark(bid, kind, pos);
                    self.mark_slots.insert(self.mark_use_mode.clone(), mid);
                    AmlValue::Int(mid.as_u32() as i32)
                } else {
                    AmlValue::Int(0)
                }
            }
            "destroymark" => {
                let ok = self
                    .buffers
                    .current_mark_id()
                    .is_some_and(|mid| self.buffers.destroy_mark(mid));
                AmlValue::from_bool(ok)
            }
            "stopmark" => {
                if let Some(mid) = self.buffers.current_mark_id()
                    && let Some(m) = self.buffers.mark_mut(mid) {
                        m.extending = false;
                    }
                AmlValue::Int(1)
            }
            "mark?" => AmlValue::from_bool(self.buffers.current_mark_id().is_some()),
            "inmark?" => {
                let pos = self.current_cursor_pos();
                let inside = self
                    .buffers
                    .current_mark_id()
                    .and_then(|mid| self.buffers.mark(mid))
                    .is_some_and(|m| {
                        Some(m.buf_id) == self.buffers.current_buf_id()
                            && m.contains(pos.row, pos.col)
                    });
                AmlValue::from_bool(inside)
            }
            "getmarktop" => AmlValue::Int(
                self.buffers
                    .current_mark_id()
                    .and_then(|mid| self.buffers.mark(mid))
                    .map(|m| m.top() as i32)
                    .unwrap_or(0),
            ),
            "getmarkbot" => AmlValue::Int(
                self.buffers
                    .current_mark_id()
                    .and_then(|mid| self.buffers.mark(mid))
                    .map(|m| m.bottom() as i32)
                    .unwrap_or(0),
            ),
            "getmarkleft" => AmlValue::Int(
                self.buffers
                    .current_mark_id()
                    .and_then(|mid| self.buffers.mark(mid))
                    .map(|m| m.left() as i32)
                    .unwrap_or(0),
            ),
            "getmarkright" => AmlValue::Int(
                self.buffers
                    .current_mark_id()
                    .and_then(|mid| self.buffers.mark(mid))
                    .map(|m| m.right().min(i32::MAX as usize) as i32)
                    .unwrap_or(0),
            ),
            "getmarkbuf" => AmlValue::Int(
                self.buffers
                    .current_mark_id()
                    .and_then(|mid| self.buffers.mark(mid))
                    .map(|m| m.buf_id.as_u32() as i32)
                    .unwrap_or(0),
            ),
            "deleteblock" => {
                if let Some(m) = self.buffers.current_mark_id().and_then(|id| self.buffers.mark(id)).cloned() {
                    if let Some(b) = self.buffers.get_mut(m.buf_id) {
                        b.delete_block(&m);
                    }
                    self.buffers.destroy_mark(m.id);
                    AmlValue::Int(1)
                } else {
                    AmlValue::Int(0)
                }
            }
            "shiftblock" => {
                let delta = a_int(0) as isize;
                if let Some(m) = self.buffers.current_mark_id().and_then(|id| self.buffers.mark(id)).cloned() {
                    if let Some(b) = self.buffers.get_mut(m.buf_id) {
                        b.shift_block(&m, delta);
                    }
                    AmlValue::Int(1)
                } else {
                    AmlValue::Int(0)
                }
            }
            "caseblock" => {
                let mode = match a_str(0).chars().next().unwrap_or('u').to_ascii_lowercase() {
                    'l' => CaseMode::Lower,
                    'f' => CaseMode::Flip,
                    'c' => CaseMode::Capitalize,
                    _ => CaseMode::Upper,
                };
                if let Some(m) = self.buffers.current_mark_id().and_then(|id| self.buffers.mark(id)).cloned() {
                    if let Some(b) = self.buffers.get_mut(m.buf_id) {
                        b.case_block(&m, mode);
                    }
                    AmlValue::Int(1)
                } else {
                    AmlValue::Int(0)
                }
            }
            "sortblock" => {
                let flags = a_str(0).to_ascii_lowercase();
                let opt = SortOptions {
                    descending: flags.contains('d'),
                    ignore_case: flags.contains('i'),
                    numeric: flags.contains('n'),
                };
                if let Some(m) = self.buffers.current_mark_id().and_then(|id| self.buffers.mark(id)).cloned() {
                    if let Some(b) = self.buffers.get_mut(m.buf_id) {
                        b.sort_block(&m, opt);
                    }
                    AmlValue::Int(1)
                } else {
                    AmlValue::Int(0)
                }
            }
            "fillblock" => {
                let pat = a_str(0);
                if let Some(m) = self.buffers.current_mark_id().and_then(|id| self.buffers.mark(id)).cloned() {
                    if let Some(b) = self.buffers.get_mut(m.buf_id) {
                        b.fill_block(&m, &pat);
                    }
                    AmlValue::Int(1)
                } else {
                    AmlValue::Int(0)
                }
            }
            "copyblock" | "copyblockover" => {
                let overlay = name == "copyblockover";
                let pos = self.current_cursor_pos();
                if let (Some(mid), Some(dst)) = (self.buffers.current_mark_id(), self.buffers.current_buf_id()) {
                    let _ = self.buffers.copy_block(mid, dst, pos, overlay);
                    AmlValue::Int(1)
                } else {
                    AmlValue::Int(0)
                }
            }
            "createfold" => {
                let row = self.current_cursor_pos().row;
                let ok = self.buffers.current_mut().is_some_and(|b| b.create_fold(row, row, false));
                AmlValue::from_bool(ok)
            }
            "closefold" => {
                let row = self.current_cursor_pos().row;
                let ok = self.buffers.current_mut().is_some_and(|b| b.close_fold(row));
                AmlValue::from_bool(ok)
            }
            "openfold" => {
                let row = self.current_cursor_pos().row;
                let ok = self.buffers.current_mut().is_some_and(|b| b.open_fold(row, a_str(0).contains('s')));
                AmlValue::from_bool(ok)
            }
            "destroyfold" => {
                let row = self.current_cursor_pos().row;
                let ok = self.buffers.current_mut().is_some_and(|b| b.destroy_fold(row));
                AmlValue::from_bool(ok)
            }
            "setbook" => {
                let bname = a_str(0);
                let pos = self.current_cursor_pos();
                if let Some(bid) = self.buffers.current_buf_id() {
                    self.buffers.set_bookmark(bname, bid, pos);
                    AmlValue::Int(1)
                } else {
                    AmlValue::Int(0)
                }
            }
            "gotobook" => {
                let bname = a_str(0);
                if let Some(bk) = self.buffers.get_bookmark(&bname).cloned() {
                    self.buffers.set_current_buf(bk.buf_id);
                    self.move_current_cursor(bk.pos.row, bk.pos.col);
                    AmlValue::Int(1)
                } else {
                    AmlValue::Int(0)
                }
            }
            "book?" => AmlValue::from_bool(self.buffers.get_bookmark(&a_str(0)).is_some()),
            "destroybook" => AmlValue::from_bool(self.buffers.destroy_bookmark(&a_str(0))),
            "SetConsoleTitle" | "SetConsoleTitleA" => {
                host.on_set_title(&a_str(0));
                AmlValue::Int(1)
            }
            "wintype?" => AmlValue::from_bool(self.is_obj_type(&self.event_obj, &a_str(0))),
            "breakoff" | "break?" => AmlValue::Int(0),
            // No-op compatibili con `SYSTEM.AML`
            "cursorsize" | "kbdoptions" | "speaker" | "international" | "memoptions"
            | "swapfiles" | "printformat" => AmlValue::Int(1),

            // --- Additional Object / Event / Macro built-ins ---
            "inheritkeys" => {
                let v = if args.is_empty() {
                    self.inherit_keys
                } else {
                    let arg = a_int(0);
                    self.inherit_keys = if arg < 0 { !self.inherit_keys } else { arg != 0 };
                    self.inherit_keys
                };
                AmlValue::from_bool(v)
            }
            "setfunction" => {
                let fname = a_str(0);
                let target_obj = if args.len() >= 3 { a_str(2) } else { self.current_obj.clone() };
                let src_name = a_str(1);
                if let Some((_, fdef)) = self.resolve_func(&self.current_obj, &src_name) {
                    self.objects
                        .entry(target_obj.clone())
                        .or_insert_with(|| AmlObject::new(target_obj, vec![]))
                        .funcs
                        .insert(fname, fdef);
                    AmlValue::Int(1)
                } else {
                    AmlValue::Int(0)
                }
            }
            "passprev" => {
                let prev = self.prev_event_obj.clone();
                if let (Some(pobj), Some(frame)) = (prev, self.call_stack.last().cloned()) {
                    let pass_args = if args.is_empty() { frame.args.clone() } else { args.to_vec() };
                    self.invoke_on_object(&pobj, &frame.fn_name, pass_args, host)?
                        .unwrap_or(AmlValue::Null)
                } else {
                    AmlValue::Null
                }
            }
            "sizequeue" => {
                if !args.is_empty() {
                    self.event_queue_capacity = a_int(0).clamp(1, 10_000) as usize;
                }
                AmlValue::Int(self.event_queue_capacity as i32)
            }
            "compilemacro" => {
                let raw = a_str(0);
                let target = self.resolve_aml_source(&raw);
                match target.and_then(|p| {
                    std::fs::read(&p)
                        .ok()
                        .map(|b| parse_bytes(&p.to_string_lossy(), &b))
                }) {
                    Some(Ok(_)) => AmlValue::Int(1),
                    Some(Err(e)) => {
                        self.last_error = (1, e.to_string(), 0, 0);
                        AmlValue::Int(0)
                    }
                    None => {
                        self.last_error = (2, format!("File not found: {raw}"), 0, 0);
                        AmlValue::Int(0)
                    }
                }
            }
            "geteventname" => AmlValue::Str(self.last_event_name.clone()),
            "geteventcode" => AmlValue::Int(
                self.last_event_name
                    .bytes()
                    .fold(0i32, |acc, b| acc.wrapping_mul(31).wrapping_add(b as i32)),
            ),
            "keyhit?" => AmlValue::from_bool(!self.event_queue.is_empty()),
            "queuekey" => {
                let k = a_str(0);
                self.event_queue.push_back(AmlEvent {
                    target_obj: None,
                    name: k,
                    args: vec![],
                });
                AmlValue::Int(1)
            }
            "sendkey" => {
                let k = a_str(0);
                self.last_event_name = k.clone();
                self.invoke_on_object(&self.event_obj.clone(), &k, vec![], host)?
                    .unwrap_or(AmlValue::Null)
            }
            "shiftkey?" => AmlValue::Int(0),
            "playing?" => AmlValue::from_bool(self.key_macro_playing),
            "getmenu" => {
                let mname = a_str(0);
                let exists = self
                    .objects
                    .get(&self.current_obj)
                    .is_some_and(|o| o.menus.contains_key(&mname))
                    || self.objects.values().any(|o| o.menus.contains_key(&mname));
                AmlValue::from_bool(exists)
            }
            "getmenubar" => {
                let mname = a_str(0);
                let exists = self
                    .objects
                    .get(&self.current_obj)
                    .is_some_and(|o| o.menubars.contains_key(&mname))
                    || self.objects.values().any(|o| o.menubars.contains_key(&mname));
                AmlValue::from_bool(exists)
            }
            "hilitebar" => AmlValue::Int(1),
            "getsyntax" => {
                let win = if args.is_empty() { 0 } else { a_int(0) as u32 };
                if let Some((name, _)) = self.active_syntax_by_win.get(&win) {
                    AmlValue::Str(name.clone())
                } else if self
                    .objects
                    .get(&self.current_obj)
                    .and_then(|o| o.syntax.as_ref())
                    .is_some()
                {
                    AmlValue::Str(self.current_obj.clone())
                } else {
                    AmlValue::Str(String::new())
                }
            }
            "setsyntax" => {
                // Supports both `setsyntax obj` and official `setsyntax [0/1] obj [win]`
                let (enable, obj_name, win_id) = if args.len() >= 2 && matches!(args[0], AmlValue::Int(_)) {
                    (a_int(0) != 0, a_str(1), a_int(2) as u32)
                } else {
                    (true, a_str(0), 0u32)
                };
                self.active_syntax_by_win.insert(win_id, (obj_name.clone(), enable));
                if let Some(s) = self.objects.get(&obj_name).and_then(|o| o.syntax.clone()) {
                    self.objects
                        .entry(self.current_obj.clone())
                        .or_insert_with(|| AmlObject::new(self.current_obj.clone(), vec![]))
                        .syntax = Some(s);
                    AmlValue::Int(1)
                } else {
                    AmlValue::Int(0)
                }
            }

            // --- System / Date / Time / Random / Shell / Timers ---
            "rand" => {
                self.rng_state ^= self.rng_state << 13;
                self.rng_state ^= self.rng_state >> 7;
                self.rng_state ^= self.rng_state << 17;
                let max_v = a_int(0);
                if max_v > 0 {
                    AmlValue::Int((self.rng_state % (max_v as u64)) as i32)
                } else {
                    AmlValue::Int((self.rng_state & 0x7FFF_FFFF) as i32)
                }
            }
            "getrawtime" => {
                let secs = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_secs() as i32)
                    .unwrap_or(0);
                AmlValue::Int(secs)
            }
            "getdate" => {
                let (y, m, d, _, _, _) = utc_ymdhms();
                AmlValue::Str(format!("{y:04}-{m:02}-{d:02}"))
            }
            "gettime" => {
                let (_, _, _, hh, mm, ss) = utc_ymdhms();
                AmlValue::Str(format!("{hh:02}:{mm:02}:{ss:02}"))
            }
            "halt" => {
                self.end_process_flag = true;
                AmlValue::Int(a_int(0))
            }
            "system" => {
                let cmd = a_str(0);
                if cmd.is_empty() {
                    AmlValue::Int(0)
                } else {
                    let status = if cfg!(windows) {
                        std::process::Command::new("cmd").args(["/C", &cmd]).status()
                    } else {
                        std::process::Command::new("sh").args(["-c", &cmd]).status()
                    };
                    match status {
                        Ok(st) => AmlValue::Int(st.code().unwrap_or(0)),
                        Err(_) => AmlValue::Int(-1),
                    }
                }
            }
            "runcap" => {
                let cmd = a_str(0);
                let out = if cfg!(windows) {
                    std::process::Command::new("cmd").args(["/C", &cmd]).output()
                } else {
                    std::process::Command::new("sh").args(["-c", &cmd]).output()
                };
                match out {
                    Ok(o) => {
                        let mut text = String::from_utf8_lossy(&o.stdout).to_string();
                        if !o.stderr.is_empty() {
                            if !text.is_empty() && !text.ends_with('\n') {
                                text.push('\n');
                            }
                            text.push_str(&String::from_utf8_lossy(&o.stderr));
                        }
                        AmlValue::Str(text)
                    }
                    Err(e) => AmlValue::Str(format!("Error: {e}")),
                }
            }
            "settimer" | "setrepeat" | "setalarm" => {
                let id = a_str(0);
                let ms = a_int(1).max(1) as u64;
                let target_obj = if args.len() >= 3 && !a_str(2).is_empty() {
                    a_str(2)
                } else {
                    self.current_obj.clone()
                };
                let ev = if args.len() >= 4 && !a_str(3).is_empty() {
                    a_str(3)
                } else {
                    id.clone()
                };
                self.timers.insert(
                    id.clone(),
                    AmlTimer {
                        id,
                        interval_ms: ms,
                        repeat: name == "setrepeat",
                        target_obj,
                        event_name: ev,
                        next_fire: Instant::now() + std::time::Duration::from_millis(ms),
                    },
                );
                AmlValue::Int(1)
            }
            "destroytimer" => AmlValue::from_bool(self.timers.remove(&a_str(0)).is_some()),
            "timer?" => AmlValue::from_bool(self.timers.contains_key(&a_str(0))),
            "addr" | "machine" | "peek" | "poke" => {
                self.last_error = (99, format!("{name} is not supported in portable Aurora-RS"), 0, 0);
                AmlValue::Int(0)
            }

            // --- File System I/O (`03-BUILTIN-FUNCTIONS.md` §19) ---
            "setbootpath" => {
                let p = a_str(0);
                if !p.is_empty() {
                    self.bootpath = PathBuf::from(p);
                }
                AmlValue::Str(self.bootpath.to_string_lossy().to_string())
            }
            "currpath" => {
                let p = a_str(0);
                if p.is_empty() {
                    AmlValue::Str(
                        std::env::current_dir()
                            .map(|d| d.to_string_lossy().to_string())
                            .unwrap_or_default(),
                    )
                } else {
                    AmlValue::from_bool(std::env::set_current_dir(&p).is_ok())
                }
            }
            "getdisk" => {
                let opt = a_str(0).to_ascii_lowercase();
                match opt.as_str() {
                    "f" | "c" => AmlValue::Int(1_073_741_824), // 1 GB fallback when statvfs unavailable
                    "m" | "n" => {
                        if cfg!(windows) {
                            let mut list = String::new();
                            for c in b'A'..=b'Z' {
                                let root = format!("{}:\\", c as char);
                                if Path::new(&root).exists() {
                                    list.push(c as char);
                                }
                            }
                            AmlValue::Str(list)
                        } else {
                            AmlValue::Str("/".into())
                        }
                    }
                    _ => {
                        let cur = std::env::current_dir()
                            .map(|d| d.to_string_lossy().to_string())
                            .unwrap_or_default();
                        let disk = cur.chars().take(2).collect::<String>();
                        AmlValue::Str(disk)
                    }
                }
            }
            "qualify" => {
                let raw = a_str(0);
                if is_clipboard_spec(&raw) {
                    return Ok(Some(AmlValue::Str(raw)));
                }
                let base = if args.len() >= 2 && !a_str(1).is_empty() {
                    PathBuf::from(a_str(1))
                } else {
                    std::env::current_dir().unwrap_or_else(|_| self.bootpath.clone())
                };
                let p = PathBuf::from(raw.replace('\\', std::path::MAIN_SEPARATOR_STR));
                let joined = if p.is_absolute() { p } else { base.join(p) };
                let resolved = std::fs::canonicalize(&joined).unwrap_or(joined);
                let s = resolved.to_string_lossy();
                let cleaned = s.strip_prefix(r"\\?\").unwrap_or(&s).to_string();
                AmlValue::Str(cleaned)
            }
            "locatefile" => {
                let raw = a_str(0);
                let candidates = [
                    PathBuf::from(&raw),
                    std::env::current_dir().unwrap_or_default().join(&raw),
                    self.resolve_bootpath(&raw),
                ];
                let found = candidates.into_iter().find(|c| c.exists());
                AmlValue::Str(
                    found
                        .map(|p| p.to_string_lossy().to_string())
                        .unwrap_or_default(),
                )
            }
            "openfile" => {
                let path = self.resolve_bootpath(&a_str(0));
                let mode = a_str(1).to_ascii_lowercase();
                let mut opts = std::fs::OpenOptions::new();
                if mode.contains('w') {
                    opts.write(true).create(true).truncate(true);
                    if mode.contains('r') {
                        opts.read(true);
                    }
                } else if mode.contains('a') {
                    opts.write(true).create(true).append(true);
                } else if mode.contains('+') {
                    opts.read(true).write(true).create(true);
                } else {
                    opts.read(true);
                }
                match opts.open(&path) {
                    Ok(f) => {
                        let h = self.next_file_handle;
                        self.next_file_handle += 1;
                        self.open_files.insert(h, f);
                        AmlValue::Int(h)
                    }
                    Err(_) => AmlValue::Int(0),
                }
            }
            "closefile" => {
                let h = a_int(0);
                AmlValue::from_bool(self.open_files.remove(&h).is_some())
            }
            "readfile" => {
                let h = a_int(0);
                let len = if args.len() >= 2 { a_int(1).max(0) as usize } else { 4096 };
                if let Some(f) = self.open_files.get_mut(&h) {
                    let mut buf = vec![0u8; len];
                    match f.read(&mut buf) {
                        Ok(n) => {
                            buf.truncate(n);
                            AmlValue::Str(String::from_utf8_lossy(&buf).to_string())
                        }
                        Err(_) => AmlValue::Str(String::new()),
                    }
                } else {
                    AmlValue::Str(String::new())
                }
            }
            "writefile" => {
                let h = a_int(0);
                let data = a_str(1);
                if let Some(f) = self.open_files.get_mut(&h) {
                    match f.write(data.as_bytes()) {
                        Ok(n) => AmlValue::Int(n as i32),
                        Err(_) => AmlValue::Int(-1),
                    }
                } else {
                    AmlValue::Int(-1)
                }
            }
            "filepos" => {
                let h = a_int(0);
                if let Some(f) = self.open_files.get_mut(&h) {
                    if args.len() >= 2 {
                        let offset = a_int(1) as i64;
                        let from = match a_str(2).to_ascii_lowercase().as_str() {
                            "c" => SeekFrom::Current(offset),
                            "e" => SeekFrom::End(offset),
                            _ => SeekFrom::Start(offset.max(0) as u64),
                        };
                        AmlValue::Int(f.seek(from).map(|p| p as i32).unwrap_or(-1))
                    } else {
                        AmlValue::Int(f.stream_position().map(|p| p as i32).unwrap_or(-1))
                    }
                } else {
                    AmlValue::Int(-1)
                }
            }
            "copyfile" => {
                let src = self.resolve_bootpath(&a_str(0));
                let dst = self.resolve_bootpath(&a_str(1));
                AmlValue::from_bool(std::fs::copy(src, dst).is_ok())
            }
            "deletefile" => {
                let p = self.resolve_bootpath(&a_str(0));
                let ok = if p.is_dir() {
                    std::fs::remove_dir(p).is_ok()
                } else {
                    std::fs::remove_file(p).is_ok()
                };
                AmlValue::from_bool(ok)
            }
            "renamefile" => {
                let src = self.resolve_bootpath(&a_str(0));
                let dst = self.resolve_bootpath(&a_str(1));
                AmlValue::from_bool(std::fs::rename(src, dst).is_ok())
            }
            "createdir" => {
                let p = self.resolve_bootpath(&a_str(0));
                AmlValue::from_bool(std::fs::create_dir_all(p).is_ok())
            }
            "touchfile" => {
                let p = self.resolve_bootpath(&a_str(0));
                let ok = if p.exists() {
                    std::fs::OpenOptions::new().write(true).open(&p).is_ok()
                } else {
                    std::fs::File::create(&p).is_ok()
                };
                AmlValue::from_bool(ok)
            }
            "fileattr?" => {
                let p = self.resolve_bootpath(&a_str(0));
                let attr = a_str(1).to_ascii_lowercase();
                let res = std::fs::metadata(&p).map(|m| {
                    if attr.contains('d') {
                        m.is_dir()
                    } else if attr.contains('r') {
                        m.permissions().readonly()
                    } else {
                        true
                    }
                }).unwrap_or(false);
                AmlValue::from_bool(res)
            }
            "setfileattr" => {
                let p = self.resolve_bootpath(&a_str(0));
                let attr = a_str(1).to_ascii_lowercase();
                let ok = std::fs::metadata(&p)
                    .and_then(|m| {
                        let mut perms = m.permissions();
                        perms.set_readonly(attr.contains('r'));
                        std::fs::set_permissions(&p, perms)
                    })
                    .is_ok();
                AmlValue::from_bool(ok)
            }
            "getfileinfo" => {
                let p = self.resolve_bootpath(&a_str(0));
                let opt = a_str(1).to_ascii_lowercase();
                if opt == "e" {
                    return Ok(Some(AmlValue::from_bool(p.exists())));
                }
                if let Ok(m) = std::fs::metadata(&p) {
                    match opt.as_str() {
                        "a" => {
                            let mut a = String::new();
                            if m.is_dir() { a.push('d'); }
                            if m.permissions().readonly() { a.push('r'); }
                            if !m.is_dir() { a.push('a'); }
                            AmlValue::Str(a)
                        }
                        "r" => {
                            let secs = m
                                .modified()
                                .ok()
                                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                                .map(|d| d.as_secs() as i32)
                                .unwrap_or(0);
                            AmlValue::Int(secs)
                        }
                        "d" => AmlValue::Str(format_utc_date_simple(
                            m.modified()
                                .ok()
                                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                                .map(|d| d.as_secs())
                                .unwrap_or(0),
                        )),
                        "t" => AmlValue::Str(format_utc_time_simple(
                            m.modified()
                                .ok()
                                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                                .map(|d| d.as_secs())
                                .unwrap_or(0),
                        )),
                        _ => AmlValue::Int(m.len().min(i32::MAX as u64) as i32),
                    }
                } else if opt == "a" || opt == "d" || opt == "t" {
                    AmlValue::Str(String::new())
                } else {
                    AmlValue::Int(-1)
                }
            }
            "scanfile" => {
                let path = self.resolve_bootpath(&a_str(0));
                let needle = a_str(1);
                let opts = SearchOptions::from_aml_flags(&a_str(2));
                if let Ok(content) = std::fs::read_to_string(&path) {
                    let mut found_line = 0i32;
                    for (idx, line) in content.lines().enumerate() {
                        if search_str(line, &needle, 0, 0, None, opts)?.is_some() {
                            found_line = (idx + 1) as i32;
                            break;
                        }
                    }
                    AmlValue::Int(found_line)
                } else {
                    AmlValue::Int(0)
                }
            }

            // --- Additional Buffer / Cursor / Bookmark / Mark / Block / Fold built-ins ---
            "buffer?" => {
                let id = BufId::new(a_int(0) as u32);
                AmlValue::from_bool(self.buffers.get(id).is_some())
            }
            "bufchanged?" => {
                let b = if args.is_empty() {
                    self.buffers.current()
                } else {
                    self.buffers.get(BufId::new(a_int(0) as u32))
                };
                AmlValue::from_bool(b.is_some_and(|buf| buf.changed))
            }
            "bufferflag" => {
                let flag = a_str(0);
                let low = flag.to_ascii_lowercase();
                if let Some(b) = self.buffers.current_mut() {
                    if low.contains('?') {
                        let mut out = String::new();
                        if b.readonly { out.push('r'); }
                        if b.changed { out.push('m'); }
                        if b.binary_len.is_some() { out.push('b'); }
                        return Ok(Some(AmlValue::Str(out)));
                    }
                    if low.contains("+r") {
                        b.readonly = true;
                    } else if low.contains("-r") {
                        b.readonly = false;
                    }
                    if low.contains("+m") {
                        b.changed = true;
                    } else if low.contains("-m") {
                        b.changed = false;
                    }
                    if low.contains('c') {
                        for l in &mut b.lines {
                            l.flags.modified = false;
                        }
                    }
                    AmlValue::Int(1)
                } else {
                    AmlValue::Int(0)
                }
            }
            "getprevbuf" => {
                let cur = if args.is_empty() {
                    self.buffers.current_buf_id()
                } else {
                    Some(BufId::new(a_int(0) as u32))
                };
                let prev = cur.and_then(|id| self.buffers.prev_buf_id(id));
                AmlValue::Int(prev.map(|b| b.as_u32() as i32).unwrap_or(0))
            }
            "getbinarylen" => AmlValue::Int(
                self.buffers
                    .current()
                    .and_then(|b| b.binary_len)
                    .unwrap_or(0) as i32,
            ),
            "getbuftabs" => AmlValue::Int(
                self.buffers.current().map(|b| b.tab_width as i32).unwrap_or(8),
            ),
            "setbuftabs" => {
                let tw = a_int(0).clamp(1, 32) as usize;
                if let Some(b) = self.buffers.current_mut() {
                    b.tab_width = tw;
                }
                AmlValue::Int(tw as i32)
            }
            "getchar" => {
                let pos = self.current_cursor_pos();
                let col = if args.is_empty() { pos.col } else { a_int(0).max(1) as usize };
                let row = if args.len() >= 2 { a_int(1).max(1) as usize } else { pos.row };
                let s = self
                    .buffers
                    .current()
                    .map(|b| b.get_text(row, col, Some(1)))
                    .unwrap_or_default();
                AmlValue::Str(s)
            }
            "getlinebeg" => {
                let row = if args.is_empty() {
                    self.current_cursor_pos().row
                } else {
                    a_int(0).max(1) as usize
                };
                let beg = self
                    .buffers
                    .current()
                    .and_then(|b| b.line(row))
                    .map(|l| {
                        l.text
                            .chars()
                            .take_while(|c| *c == ' ' || *c == '\t')
                            .count()
                            + 1
                    })
                    .unwrap_or(1);
                AmlValue::Int(beg as i32)
            }
            "actualcol" => {
                let pos = self.current_cursor_pos();
                let app = if args.is_empty() { pos.col } else { a_int(0).max(1) as usize };
                let row = if args.len() >= 2 { a_int(1).max(1) as usize } else { pos.row };
                let res = self
                    .buffers
                    .current()
                    .and_then(|b| b.line(row).map(|l| l.actual_col(app, b.tab_width)))
                    .unwrap_or(app);
                AmlValue::Int(res as i32)
            }
            "apparentcol" => {
                let pos = self.current_cursor_pos();
                let act = if args.is_empty() { pos.col } else { a_int(0).max(1) as usize };
                let row = if args.len() >= 2 { a_int(1).max(1) as usize } else { pos.row };
                let res = self
                    .buffers
                    .current()
                    .and_then(|b| b.line(row).map(|l| l.apparent_col(act, b.tab_width)))
                    .unwrap_or(act);
                AmlValue::Int(res as i32)
            }
            "actualrow" => {
                let pos = self.current_cursor_pos();
                let delta = a_int(0) as isize;
                let res = self
                    .buffers
                    .current()
                    .map(|b| b.actual_row_from(pos.row, delta))
                    .unwrap_or(pos.row);
                AmlValue::Int(res as i32)
            }
            "apparentrow" => {
                let pos = self.current_cursor_pos();
                let target = if args.is_empty() { pos.row } else { a_int(0).max(1) as usize };
                let res = self
                    .buffers
                    .current()
                    .map(|b| b.apparent_row_distance(1, target) + 1)
                    .unwrap_or(target as isize);
                AmlValue::Int(res as i32)
            }
            "asciibuf" => {
                let bid = self.buffers.create_buf("ASCII Table");
                if let Some(b) = self.buffers.get_mut(bid) {
                    b.lines.clear();
                    for code in 0u8..=255 {
                        let ch = aurora_core::cp437_to_char(code);
                        let disp = if code < 32 { '.' } else { ch };
                        b.lines.push(aurora_buffer::Line::new(format!(
                            " {code:3}   0x{code:02X}   '{disp}'"
                        )));
                    }
                    b.changed = false;
                }
                let _ = self.buffers.create_cursor(bid);
                AmlValue::Int(bid.as_u32() as i32)
            }
            "insertbuf" => {
                let raw = a_str(0);
                let pos = self.current_cursor_pos();
                if is_clipboard_spec(&raw) {
                    if let Some(content) = host.get_system_clipboard() {
                        if let Some(b) = self.buffers.current_mut() {
                            b.undo.begin_group();
                            for (i, line) in content.split('\n').enumerate() {
                                b.insert_line_after(pos.row + i, line.trim_end_matches('\r'));
                            }
                            b.undo.end_group();
                        }
                        AmlValue::Int(1)
                    } else {
                        AmlValue::Int(0)
                    }
                } else {
                    let p = self.resolve_bootpath(&raw);
                    if let Ok(content) = std::fs::read_to_string(&p) {
                        if let Some(b) = self.buffers.current_mut() {
                            b.undo.begin_group();
                            for (i, line) in content.lines().enumerate() {
                                b.insert_line_after(pos.row + i, line);
                            }
                            b.undo.end_group();
                        }
                        AmlValue::Int(1)
                    } else {
                        AmlValue::Int(0)
                    }
                }
            }
            "lineflag" => {
                let flag = a_str(0);
                let row = if args.len() >= 2 {
                    a_int(1).max(1) as usize
                } else {
                    self.current_cursor_pos().row
                };
                if let Some(l) = self.buffers.current_mut().and_then(|b| b.line_mut(row)) {
                    if flag.contains("+m") {
                        l.flags.modified = true;
                    } else if flag.contains("-m") {
                        l.flags.modified = false;
                    }
                    AmlValue::from_bool(l.flags.modified)
                } else {
                    AmlValue::Int(0)
                }
            }
            "getloadinfo" => AmlValue::Str(
                self.buffers
                    .current()
                    .map(|b| format!("{:?}/{:?}", b.encoding, b.line_ending))
                    .unwrap_or_default(),
            ),
            "undosize" => {
                if !args.is_empty() {
                    let sz = a_int(0).max(0) as usize;
                    if let Some(b) = self.buffers.current_mut() {
                        b.undo.set_size(sz);
                    }
                    AmlValue::Int(sz as i32)
                } else {
                    AmlValue::Int(
                        self.buffers
                            .current()
                            .map(|b| b.undo.undo_count() as i32)
                            .unwrap_or(0),
                    )
                }
            }
            "getcursbuf" => {
                let cid = if args.is_empty() {
                    self.buffers.current_cursor_id()
                } else {
                    Some(CursId::new(a_int(0) as u32))
                };
                let bid = cid
                    .and_then(|c| self.buffers.cursor(c))
                    .map(|c| c.buf_id.as_u32() as i32)
                    .unwrap_or(0);
                AmlValue::Int(bid)
            }
            "undocursor" => AmlValue::Int(1),
            "printbuf" | "printblock" => AmlValue::Int(1),

            // --- Additional Cursor built-ins ---
            "createcursor" => {
                let bid = if args.is_empty() {
                    self.buffers.current_buf_id()
                } else {
                    Some(BufId::new(a_int(0) as u32))
                };
                if let Some(b) = bid {
                    match self.buffers.create_cursor(b) {
                        Ok(c) => AmlValue::Int(c.as_u32() as i32),
                        Err(_) => AmlValue::Int(0),
                    }
                } else {
                    AmlValue::Int(0)
                }
            }
            "destroycursor" => {
                let cid = if args.is_empty() {
                    self.buffers.current_cursor_id()
                } else {
                    Some(CursId::new(a_int(0) as u32))
                };
                AmlValue::from_bool(cid.is_some_and(|c| self.buffers.destroy_cursor(c)))
            }
            "currcursor" => {
                let cid = CursId::new(a_int(0) as u32);
                AmlValue::from_bool(self.buffers.set_current_cursor(cid))
            }
            "cursor?" => {
                let cid = CursId::new(a_int(0) as u32);
                AmlValue::from_bool(self.buffers.cursor(cid).is_some())
            }
            "getcurrcurs" => AmlValue::Int(
                self.buffers
                    .current_cursor_id()
                    .map(|c| c.as_u32() as i32)
                    .unwrap_or(0),
            ),
            "getprevcurs" => {
                let cid = if args.is_empty() {
                    self.buffers.current_cursor_id()
                } else {
                    Some(CursId::new(a_int(0) as u32))
                };
                AmlValue::Int(
                    cid.and_then(|c| self.buffers.prev_cursor_id(c))
                        .map(|c| c.as_u32() as i32)
                        .unwrap_or(0),
                )
            }
            "getcurswin" => host
                .call_ui_builtin("getcurrwin", &[])
                .unwrap_or(AmlValue::Int(0)),
            "insert?" => AmlValue::from_bool(
                self.buffers
                    .current_cursor_id()
                    .and_then(|cid| self.buffers.cursor(cid))
                    .map(|c| c.insert_mode)
                    .unwrap_or(true),
            ),
            "setcursor" | "colorcursor" => {
                if name == "setcursor" && !args.is_empty() {
                    let v = a_int(0);
                    if let Some(cid) = self.buffers.current_cursor_id()
                        && let Some(c) = self.buffers.cursor_mut(cid) {
                            c.insert_mode = if v < 0 { !c.insert_mode } else { v != 0 };
                        }
                }
                AmlValue::Int(1)
            }
            "movepos" => {
                let dc = a_int(0) as isize;
                let dr = a_int(1) as isize;
                let pos = self.current_cursor_pos();
                let max_r = self.buffers.current().map(|b| b.line_count()).unwrap_or(1);
                let nr = (pos.row as isize + dr).clamp(1, max_r as isize) as usize;
                let nc = (pos.col as isize + dc).max(1) as usize;
                self.move_current_cursor(nr, nc);
                AmlValue::Int(1)
            }
            "lastpos" => {
                if let Some(cid) = self.buffers.current_cursor_id()
                    && let Some(c) = self.buffers.cursor_mut(cid) {
                        c.goto_last_pos();
                        return Ok(Some(AmlValue::Int(1)));
                    }
                AmlValue::Int(0)
            }

            // --- Additional Bookmark built-ins ---
            "currbook" => {
                let bname = a_str(0);
                if self.buffers.get_bookmark(&bname).is_some() {
                    self.current_bookmark = Some(bname);
                    AmlValue::Int(1)
                } else {
                    AmlValue::Int(0)
                }
            }
            "getcurrbook" => AmlValue::Str(self.current_bookmark.clone().unwrap_or_default()),
            "getbookbuf" => {
                let bname = if args.is_empty() {
                    self.current_bookmark.clone().unwrap_or_default()
                } else {
                    a_str(0)
                };
                AmlValue::Int(
                    self.buffers
                        .get_bookmark(&bname)
                        .map(|bk| bk.buf_id.as_u32() as i32)
                        .unwrap_or(0),
                )
            }
            "getprevbook" => {
                let names = self.buffers.bookmark_names();
                let cur = if args.is_empty() {
                    self.current_bookmark.clone().unwrap_or_default()
                } else {
                    a_str(0)
                };
                let prev = names
                    .iter()
                    .position(|n| n == &cur)
                    .and_then(|i| if i > 0 { Some(names[i - 1].clone()) } else { None })
                    .unwrap_or_default();
                AmlValue::Str(prev)
            }

            // --- Additional Mark & Block & Fold built-ins ---
            "currmark" => {
                let mid = MarkId::new(a_int(0) as u32);
                AmlValue::from_bool(self.buffers.set_current_mark(mid))
            }
            "getcurrmark" => AmlValue::Int(
                self.buffers
                    .current_mark_id()
                    .map(|m| m.as_u32() as i32)
                    .unwrap_or(0),
            ),
            "getprevmark" => {
                let mid = if args.is_empty() {
                    self.buffers.current_mark_id()
                } else {
                    Some(MarkId::new(a_int(0) as u32))
                };
                AmlValue::Int(
                    mid.and_then(|m| self.buffers.prev_mark_id(m))
                        .map(|m| m.as_u32() as i32)
                        .unwrap_or(0),
                )
            }
            "copymark" => {
                let mid = if args.is_empty() {
                    self.buffers.current_mark_id()
                } else {
                    Some(MarkId::new(a_int(0) as u32))
                };
                AmlValue::Int(
                    mid.and_then(|m| self.buffers.copy_mark(m))
                        .map(|m| m.as_u32() as i32)
                        .unwrap_or(0),
                )
            }
            "extendmark" => {
                let pos = self.current_cursor_pos();
                if let Some(mid) = self.buffers.current_mark_id()
                    && let Some(m) = self.buffers.mark_mut(mid) {
                        m.end = pos;
                        m.extending = true;
                        return Ok(Some(AmlValue::Int(1)));
                    }
                AmlValue::Int(0)
            }
            "getmarkrows" => AmlValue::Int(
                self.buffers
                    .current_mark_id()
                    .and_then(|mid| self.buffers.mark(mid))
                    .map(|m| (m.bottom().saturating_sub(m.top()) + 1) as i32)
                    .unwrap_or(0),
            ),
            "getmarkcols" => AmlValue::Int(
                self.buffers
                    .current_mark_id()
                    .and_then(|mid| self.buffers.mark(mid))
                    .map(|m| (m.right().saturating_sub(m.left()) + 1).min(i32::MAX as usize) as i32)
                    .unwrap_or(0),
            ),
            "getmarktype" => {
                let t = self
                    .buffers
                    .current_mark_id()
                    .and_then(|mid| self.buffers.mark(mid))
                    .map(|m| match m.kind {
                        MarkType::Line => "l",
                        MarkType::Column => "k",
                        MarkType::Char => "c",
                        MarkType::Stream => "s",
                    })
                    .unwrap_or("");
                AmlValue::Str(t.to_string())
            }
            "usemark" => {
                let m = a_str(0);
                if !m.is_empty() {
                    // Save current mark into previous slot, switch active mark to new slot!
                    if let Some(cur_mid) = self.buffers.current_mark_id() {
                        self.mark_slots.insert(self.mark_use_mode.clone(), cur_mid);
                    }
                    self.mark_use_mode = m.clone();
                    if let Some(&slot_mid) = self.mark_slots.get(&m) {
                        self.buffers.set_current_mark(slot_mid);
                    }
                }
                AmlValue::Str(self.mark_use_mode.clone())
            }
            "getmarkuse" => AmlValue::Str(self.mark_use_mode.clone()),
            "colormark" => AmlValue::Int(1),
            "moveblock" => {
                let pos = self.current_cursor_pos();
                if let (Some(mid), Some(dst)) = (self.buffers.current_mark_id(), self.buffers.current_buf_id()) {
                    let ok = self.buffers.move_block(mid, dst, pos).is_ok();
                    AmlValue::from_bool(ok)
                } else {
                    AmlValue::Int(0)
                }
            }
            "justblock" => {
                let mode = match a_str(0).chars().next().unwrap_or('l').to_ascii_lowercase() {
                    'r' => JustifyMode::Right,
                    'c' => JustifyMode::Center,
                    _ => JustifyMode::Left,
                };
                let lm = if args.len() >= 2 { a_int(1).max(1) as usize } else { 1 };
                let rm = if args.len() >= 3 { a_int(2).max(10) as usize } else { 78 };
                if let Some(m) = self.buffers.current_mark_id().and_then(|id| self.buffers.mark(id)).cloned() {
                    if let Some(b) = self.buffers.get_mut(m.buf_id) {
                        b.justify_block(&m, mode, lm, rm);
                    }
                    AmlValue::Int(1)
                } else {
                    AmlValue::Int(0)
                }
            }
            "formatblock" => {
                let lm = if args.is_empty() { 1 } else { a_int(0).max(1) as usize };
                let rm = if args.len() >= 2 { a_int(1).max(10) as usize } else { 78 };
                if let Some(m) = self.buffers.current_mark_id().and_then(|id| self.buffers.mark(id)).cloned() {
                    if let Some(b) = self.buffers.get_mut(m.buf_id) {
                        b.format_block(&m, lm, rm);
                    }
                    AmlValue::Int(1)
                } else {
                    AmlValue::Int(0)
                }
            }
            "tabblock" => {
                // Official Aurora `tabblock`: signed integer `+N` = detab, `-N` = entab (default 8, fixes TABS.AML!)
                let raw = a_str(0);
                let entab = if let Ok(n) = raw.trim().parse::<i32>() {
                    n < 0
                } else {
                    !raw.to_ascii_lowercase().contains('d')
                };
                if let Some(m) = self.buffers.current_mark_id().and_then(|id| self.buffers.mark(id)).cloned() {
                    if let Some(b) = self.buffers.get_mut(m.buf_id) {
                        b.tab_block(&m, entab);
                    }
                    AmlValue::Int(1)
                } else {
                    AmlValue::Int(0)
                }
            }
            "saveblock" => {
                let raw = a_str(0);
                if let Some(m) = self.buffers.current_mark_id().and_then(|id| self.buffers.mark(id)).cloned() {
                    if is_clipboard_spec(&raw) {
                        let sep = if cfg!(windows) { "\r\n" } else { "\n" };
                        let text = self.buffers.get(m.buf_id).map(|b| {
                            let lines = b.extract_mark_lines(&m);
                            if lines.len() <= 1 {
                                lines.into_iter().next().unwrap_or_default()
                            } else {
                                lines.join(sep)
                            }
                        });
                        if let Some(t) = text {
                            AmlValue::from_bool(host.set_system_clipboard(&t))
                        } else {
                            AmlValue::Int(0)
                        }
                    } else {
                        let p = self.resolve_bootpath(&raw);
                        let ok = self
                            .buffers
                            .get(m.buf_id)
                            .is_some_and(|b| b.save_block(&m, &p).is_ok());
                        AmlValue::from_bool(ok)
                    }
                } else {
                    AmlValue::Int(0)
                }
            }
            "foldblock" => {
                let opt = a_str(0).to_ascii_lowercase();
                let all_buf = a_str(1) == "*a";
                if all_buf {
                    if let Some(b) = self.buffers.current_mut() {
                        let act = if opt.contains('d') {
                            'd'
                        } else if opt.contains('o') {
                            'o'
                        } else {
                            'c'
                        };
                        let n = b.fold_range_action(1, b.line_count(), act);
                        return Ok(Some(AmlValue::Int(n as i32)));
                    }
                    return Ok(Some(AmlValue::Int(0)));
                }
                if let Some(m) = self.buffers.current_mark_id().and_then(|id| self.buffers.mark(id)).cloned() {
                    if let Some(b) = self.buffers.get_mut(m.buf_id) {
                        if opt.contains('d') {
                            let n = b.fold_range_action(m.top(), m.bottom(), 'd');
                            return Ok(Some(AmlValue::Int(n as i32)));
                        } else if opt.contains('o') {
                            let n = b.fold_range_action(m.top(), m.bottom(), 'o');
                            return Ok(Some(AmlValue::Int(n as i32)));
                        } else {
                            let ok = b.create_fold(m.top(), m.bottom(), opt.contains('c'));
                            return Ok(Some(AmlValue::from_bool(ok)));
                        }
                    }
                    AmlValue::Int(0)
                } else {
                    AmlValue::Int(0)
                }
            }
            "getmousex" => AmlValue::Int(self.last_mouse_x),
            "getmousey" => AmlValue::Int(self.last_mouse_y),
            "button?" => {
                let mask = if args.is_empty() { 7 } else { a_int(0) };
                AmlValue::from_bool((self.mouse_buttons & mask) != 0)
            }
            "gotoscreen" => {
                self.screen_mode_direct = true;
                AmlValue::Int(1)
            }
            "fold?" => {
                let row = if args.is_empty() {
                    self.current_cursor_pos().row
                } else {
                    a_int(0).max(1) as usize
                };
                let is_fold = self
                    .buffers
                    .current()
                    .and_then(|b| b.line(row))
                    .is_some_and(|l| l.flags.fold_open || l.flags.fold_closed || l.flags.fold_depth > 0);
                AmlValue::from_bool(is_fold)
            }
            "getfold" => {
                let row = if args.is_empty() {
                    self.current_cursor_pos().row
                } else {
                    a_int(0).max(1) as usize
                };
                let depth = self
                    .buffers
                    .current()
                    .and_then(|b| b.line(row))
                    .map(|l| l.flags.fold_depth as i32)
                    .unwrap_or(0);
                AmlValue::Int(depth)
            }
            "foldoptions" => {
                if !args.is_empty() {
                    self.fold_options = a_str(0);
                }
                AmlValue::Str(self.fold_options.clone())
            }
            "matchbracket" => {
                let pos = self.current_cursor_pos();
                if let Some(target) = self.buffers.current().and_then(|b| b.find_matching_bracket(pos)) {
                    self.move_current_cursor(target.row, target.col);
                    AmlValue::Int(1)
                } else {
                    AmlValue::Int(0)
                }
            }

            // --- Clipboard built-ins (named internal + OS system clipboard) ---
            "getclip" => {
                let cname = a_str(0);
                if (cname.is_empty() || cname.eq_ignore_ascii_case("system"))
                    && let Some(sys) = host.get_system_clipboard() {
                        return Ok(Some(AmlValue::Str(sys)));
                    }
                AmlValue::Str(self.clipboards.get(&cname).cloned().unwrap_or_default())
            }
            "setclip" => {
                let text = a_str(0);
                let cname = if args.len() >= 2 { a_str(1) } else { String::new() };
                if cname.is_empty() || cname.eq_ignore_ascii_case("system") {
                    host.set_system_clipboard(&text);
                }
                self.clipboards.insert(cname, text);
                AmlValue::Int(1)
            }

            // Helper compile-time usati nei file `.AML` (in caso chiamati senza `DEFINE.AML`)
            "color" if args.len() >= 3 => {
                let fg = a_int(0);
                let bg = a_int(2);
                AmlValue::Int(bg * 16 + fg)
            }
            "amlfile" => {
                let base = a_str(0);
                let aml = self.resolve_bootpath(&format!("{base}.aml"));
                AmlValue::Str(aml.to_string_lossy().to_string())
            }
            "macfile" => {
                let base = a_str(0);
                let aml = self.resolve_bootpath(&format!("macro/{base}.aml"));
                AmlValue::Str(aml.to_string_lossy().to_string())
            }
            _ => return Ok(None),
        };
        let _ = (
            CaseMode::Upper,
            JustifyMode::Left,
            MarkType::Line,
            SortOptions::default(),
            detab_string,
            entab_string,
            parse_aml_int,
        );
        Ok(Some(res))
    }

    fn current_cursor_pos(&self) -> Position {
        self.buffers
            .current_cursor_id()
            .and_then(|cid| self.buffers.cursor(cid))
            .map(|c| c.pos)
            .unwrap_or(Position::new(1, 1))
    }

    fn move_current_cursor(&mut self, row: usize, col: usize) {
        if let Some(cid) = self.buffers.current_cursor_id()
            && let Some(c) = self.buffers.cursor_mut(cid) {
                c.move_to(row, col);
            }
    }
}

fn format_radix(mut n: u32, radix: u32) -> String {
    if n == 0 {
        return "0".to_string();
    }
    const DIGITS: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let mut out = Vec::new();
    while n > 0 {
        out.push(DIGITS[(n % radix) as usize] as char);
        n /= radix;
    }
    out.into_iter().rev().collect()
}

/// Converte l'epoch Unix UTC corrente in `(year, month, day, hour, min, sec)` senza dipendenze esterne.
fn utc_ymdhms() -> (i64, u32, u32, u32, u32, u32) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    utc_ymdhms_from_secs(secs)
}

fn utc_ymdhms_from_secs(secs: i64) -> (i64, u32, u32, u32, u32, u32) {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400) as u32;
    let hh = rem / 3600;
    let mm = (rem % 3600) / 60;
    let ss = rem % 60;
    // Howard Hinnant civil-from-days algorithm
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m, d, hh, mm, ss)
}

fn format_utc_date_simple(secs: u64) -> String {
    let (y, m, d, _, _, _) = utc_ymdhms_from_secs(secs as i64);
    format!("{:02}-{:02}-{:02}", d, m, y.rem_euclid(100))
}

fn format_utc_time_simple(secs: u64) -> String {
    let (_, _, _, hh, mm, ss) = utc_ymdhms_from_secs(secs as i64);
    format!("{hh:02}:{mm:02}:{ss:02}")
}

fn is_clipboard_spec(s: &str) -> bool {
    s.starts_with("^:")
}
