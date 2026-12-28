// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Interactive Aurora/32 Configuration & Setup Hub (`CFGMAIN.AML`–`CFGUPD.AML`)
//! and Context-Sensitive Help lookup (`Shift+F1` / `Shift+F2`).

use aurora_core::{EditorConfig, WindowSettings};
use aurora_tui::{FormCheck, FormDialog, FormField, FormFocus, FormKind, PopupEntry};

pub const CFG_SEC_DEFAULTS: u8 = 1;
pub const CFG_SEC_EDITING: u8 = 2;
pub const CFG_SEC_SAVING: u8 = 3;
pub const CFG_SEC_FMGR: u8 = 4;
pub const CFG_SEC_MOUSE_PROMPT: u8 = 5;
pub const CFG_SEC_INTNL: u8 = 6;
pub const CFG_SEC_EDITING2: u8 = 7;
pub const CFG_SEC_DELIM: u8 = 8;
pub const CFG_SEC_SEARCH_STYLE: u8 = 9;

/// Returns the classic `CFGMAIN.AML` categories for `Set -> Configuration and Setup..`.
pub fn config_hub_entries() -> Vec<PopupEntry> {
    const ITEMS: &[(&str, &str)] = &[
        ("1. Default Window Settings   (DefaultSet: A/B/I/L/M/S/T/U/V/W/X)", "defaults"),
        ("2. Margins & Tabs              (LMargin, RMargin, TabWidth, TabOpt, FormatOpt)", "margins"),
        ("3. Editing Behavior            (DelJoin, BakJoin, BakOvl, InsAbove, Undo, Fold)", "editing"),
        ("3b. Advanced Editing & Windows (EnterIns/Ovl, OpenOpt, Copy/Del, ExitOpen)", "editing2"),
        ("4. Saving & Backups            (SaveOpt, BackupDir/Ext, AutoSave, DefExt)", "saving"),
        ("5. Line Delimiters & Titles    (LineDlm hex, NameStyle, EOTLine)", "delim"),
        ("6. File Manager Options        (Sort, Case, BootOpt, FmgrOpt, Confirm)", "fmgr"),
        ("7. Mouse, Borders & Prompts    (MouMark/D, WinBorder, PromptStyle, Hist)", "mouse"),
        ("8. International Date & Time   (DateOpt, DateSep, TimeOpt, ThousSep, Lang)", "intnl"),
        ("8b. Search, Sort & Styles      (SearchOpt, ReplaceOpt, SortOpt, Styles)", "search_style"),
        ("9. Printer Settings            (Device, PageLen, Header/Footer, Flags)", "print"),
        ("10. Color Palette              (6 VGA Themes with Live Preview)", "palette"),
        ("11. Keyboard Style             (Aurora/CUA/Brief/WordStar/QEdit/ME/WP)", "style"),
        ("12. Save Configuration Now     (Write aurora.cfg & default.prj)", "save"),
    ];
    ITEMS
        .iter()
        .map(|&(label, payload)| PopupEntry {
            label: label.to_string(),
            payload: payload.to_string(),
        })
        .collect()
}

/// Builds a `FormDialog` for one of the interactive `CFG/*.AML` sections.
pub fn build_config_section_dialog(section: u8, cfg: &EditorConfig) -> FormDialog {
    match section {
        CFG_SEC_DEFAULTS => {
            let ws = WindowSettings::from_default_set(&cfg.default_set);
            FormDialog {
                kind: FormKind::ConfigSection(CFG_SEC_DEFAULTS),
                title: "Default Window Settings (DefaultSet)".into(),
                fields: vec![],
                checks: vec![
                    FormCheck { label: "AutoIndent (A)".into(), checked: ws.autoindent, hotkey: 'a' },
                    FormCheck { label: "Backup .bak (B)".into(), checked: ws.backup, hotkey: 'b' },
                    FormCheck { label: "Insert Mode (I)".into(), checked: ws.insert_mode, hotkey: 'i' },
                    FormCheck { label: "Live Wrap (L)".into(), checked: ws.live_word_wrap, hotkey: 'l' },
                    FormCheck { label: "Match Char (M)".into(), checked: ws.match_char, hotkey: 'm' },
                    FormCheck { label: "Smart Tabs (S)".into(), checked: ws.smart_tabs, hotkey: 's' },
                    FormCheck { label: "Translate (T)".into(), checked: ws.translate, hotkey: 't' },
                    FormCheck { label: "Undo Stack (U)".into(), checked: ws.undo_enabled, hotkey: 'u' },
                    FormCheck { label: "Var Tabs (V)".into(), checked: ws.variable_tabs, hotkey: 'v' },
                    FormCheck { label: "Word Wrap (W)".into(), checked: ws.word_wrap, hotkey: 'w' },
                    FormCheck { label: "Syntax Color (X)".into(), checked: ws.syntax_highlight, hotkey: 'x' },
                ],
                listbox: None,
                custom_buttons: Vec::new(),
                focus: FormFocus::Check(0),
            }
        }
        CFG_SEC_EDITING => FormDialog {
            kind: FormKind::ConfigSection(CFG_SEC_EDITING),
            title: "Editing Behavior (CFGEDIT1)".into(),
            fields: vec![
                FormField { label: "UndoSize:".into(), value: cfg.undo_size.to_string() },
                FormField { label: "BinLen:".into(), value: cfg.binary_length.to_string() },
                FormField { label: "ClipName:".into(), value: cfg.clip_name.clone() },
                FormField { label: "FoldSign:".into(), value: cfg.fold_sign.clone() },
            ],
            checks: vec![
                FormCheck { label: "Del joins".into(), checked: cfg.del_join, hotkey: 'd' },
                FormCheck { label: "BkSp joins".into(), checked: cfg.bak_join, hotkey: 'b' },
                FormCheck { label: "BkSp ovl sp".into(), checked: cfg.bak_ovl, hotkey: 'o' },
                FormCheck { label: "Ins above".into(), checked: cfg.ins_above, hotkey: 'i' },
                FormCheck { label: "Auto folds".into(), checked: cfg.auto_load_folds, hotkey: 'f' },
                FormCheck { label: "Mod lines".into(), checked: cfg.mod_line_high, hotkey: 'm' },
            ],
            listbox: None,
            custom_buttons: Vec::new(),
            focus: FormFocus::Field(0),
        },
        CFG_SEC_EDITING2 => FormDialog {
            kind: FormKind::ConfigSection(CFG_SEC_EDITING2),
            title: "Advanced Editing & Windows (CFGEDIT2)".into(),
            fields: vec![
                FormField { label: "EnterIns:".into(), value: cfg.enter_ins.to_string() },
                FormField { label: "EnterOvl:".into(), value: cfg.enter_ovl.to_string() },
                FormField { label: "OpenOpt:".into(), value: cfg.open_opt.to_string() },
                FormField { label: "TruncLen:".into(), value: cfg.trunc_length.to_string() },
            ],
            checks: vec![
                FormCheck { label: "Cur high".into(), checked: cfg.cur_high, hotkey: 'h' },
                FormCheck { label: "Mult copy".into(), checked: cfg.mult_copy, hotkey: 'm' },
                FormCheck { label: "Copy line".into(), checked: cfg.copy_line, hotkey: 'c' },
                FormCheck { label: "Del line".into(), checked: cfg.del_line, hotkey: 'd' },
                FormCheck { label: "Clip line".into(), checked: cfg.clip_line, hotkey: 'l' },
                FormCheck { label: "Exit open".into(), checked: cfg.exit_open, hotkey: 'e' },
            ],
            listbox: None,
            custom_buttons: Vec::new(),
            focus: FormFocus::Field(0),
        },
        CFG_SEC_SAVING => FormDialog {
            kind: FormKind::ConfigSection(CFG_SEC_SAVING),
            title: "Saving & Backups (CFGSAVE)".into(),
            fields: vec![
                FormField { label: "SaveOpt:".into(), value: cfg.save_opt.clone() },
                FormField { label: "BakDir:".into(), value: cfg.backup_dir.clone() },
                FormField { label: "BakExt:".into(), value: cfg.backup_ext.clone() },
                FormField { label: "AutoMin:".into(), value: cfg.auto_save_mins.to_string() },
                FormField { label: "DefExt:".into(), value: cfg.def_ext.clone() },
                FormField { label: "AutoSec:".into(), value: cfg.auto_save_secs.to_string() },
            ],
            checks: vec![
                FormCheck { label: "Auto folds".into(), checked: cfg.auto_load_folds, hotkey: 'f' },
            ],
            listbox: None,
            custom_buttons: Vec::new(),
            focus: FormFocus::Field(0),
        },
        CFG_SEC_DELIM => FormDialog {
            kind: FormKind::ConfigSection(CFG_SEC_DELIM),
            title: "Line Delimiters & Titles (CFGDELIM)".into(),
            fields: vec![
                FormField { label: "LineDlm:".into(), value: cfg.line_dlm.clone() },
                FormField { label: "NameSty:".into(), value: cfg.name_style.to_string() },
                FormField { label: "EOTLine:".into(), value: cfg.eot_line.clone() },
                FormField { label: "VidStr:".into(), value: cfg.vid_str.clone() },
            ],
            checks: vec![
                FormCheck { label: "Apply to current buf".into(), checked: true, hotkey: 'a' },
            ],
            listbox: None,
            custom_buttons: Vec::new(),
            focus: FormFocus::Field(0),
        },
        CFG_SEC_FMGR => FormDialog {
            kind: FormKind::ConfigSection(CFG_SEC_FMGR),
            title: "File Manager Configuration (CFGFMGR)".into(),
            fields: vec![
                FormField { label: "Sort:".into(), value: cfg.fmgr_sort.to_string() },
                FormField { label: "Case:".into(), value: cfg.fmgr_name_case.to_string() },
                FormField { label: "BootOpt:".into(), value: cfg.boot_opt.to_string() },
                FormField { label: "FmgrOpt:".into(), value: cfg.fmgr_opt.clone() },
            ],
            checks: vec![
                FormCheck { label: "Conf Del".into(), checked: cfg.con_del, hotkey: 'd' },
                FormCheck { label: "Conf Rpl".into(), checked: cfg.con_rpl, hotkey: 'r' },
                FormCheck { label: "Conf Tch".into(), checked: cfg.con_tch, hotkey: 't' },
                FormCheck { label: "Quit Open".into(), checked: cfg.fmgr_quit, hotkey: 'q' },
                FormCheck { label: "Var fmt".into(), checked: cfg.fmgr_opt.to_ascii_lowercase().contains('v'), hotkey: 'v' },
                FormCheck { label: "Show hid".into(), checked: cfg.fmgr_opt.to_ascii_lowercase().contains('h'), hotkey: 'h' },
            ],
            listbox: None,
            custom_buttons: Vec::new(),
            focus: FormFocus::Field(0),
        },
        CFG_SEC_MOUSE_PROMPT => FormDialog {
            kind: FormKind::ConfigSection(CFG_SEC_MOUSE_PROMPT),
            title: "Mouse, Borders & Prompts (CFGMOUSE/CFGPROM)".into(),
            fields: vec![
                FormField { label: "MouMark:".into(), value: cfg.mou_mark.to_string() },
                FormField { label: "MouMarkD:".into(), value: cfg.mou_mark_d.to_string() },
                FormField { label: "Border:".into(), value: cfg.win_border.to_string() },
                FormField { label: "PrmStyle:".into(), value: cfg.prompt_style.to_string() },
                FormField { label: "HistSize:".into(), value: cfg.hist_size.to_string() },
            ],
            checks: vec![
                FormCheck { label: "Save Hist".into(), checked: cfg.save_history, hotkey: 'h' },
                FormCheck { label: "Save Pos".into(), checked: cfg.save_position, hotkey: 'p' },
                FormCheck { label: "Save Mac".into(), checked: cfg.save_mac, hotkey: 'm' },
            ],
            listbox: None,
            custom_buttons: Vec::new(),
            focus: FormFocus::Field(0),
        },
        CFG_SEC_SEARCH_STYLE => FormDialog {
            kind: FormKind::ConfigSection(CFG_SEC_SEARCH_STYLE),
            title: "Search, Sort & Window Styles".into(),
            fields: vec![
                FormField { label: "SearchOpt:".into(), value: cfg.search_opt.clone() },
                FormField { label: "ReplOpt:".into(), value: cfg.replace_opt.clone() },
                FormField { label: "SortOpt:".into(), value: cfg.sort_opt.clone() },
                FormField { label: "LineSty:".into(), value: cfg.line_style.to_string() },
                FormField { label: "EditSty:".into(), value: cfg.edit_style.clone() },
                FormField { label: "FmgrSty:".into(), value: cfg.fmgr_style.clone() },
            ],
            checks: vec![
                FormCheck { label: "Save Dlg".into(), checked: cfg.save_dialog, hotkey: 's' },
            ],
            listbox: None,
            custom_buttons: Vec::new(),
            focus: FormFocus::Field(0),
        },
        _ => FormDialog {
            kind: FormKind::ConfigSection(CFG_SEC_INTNL),
            title: "International Date & Time (CFGINTNL)".into(),
            fields: vec![
                FormField { label: "DateOpt:".into(), value: cfg.date_opt.clone() },
                FormField { label: "DateSep:".into(), value: cfg.date_sep.to_string() },
                FormField { label: "TimeOpt:".into(), value: cfg.time_opt.clone() },
                FormField { label: "TimeSep:".into(), value: cfg.time_sep.to_string() },
                FormField { label: "ThousSep:".into(), value: cfg.thousand_sep.to_string() },
                FormField { label: "Lang(1-11):".into(), value: cfg.language.to_string() },
            ],
            checks: vec![],
            listbox: None,
            custom_buttons: Vec::new(),
            focus: FormFocus::Field(0),
        },
    }
}

/// Applies submitted `ConfigSection` form values directly onto `EditorConfig`.
pub fn apply_config_section_dialog(section: u8, form: &FormDialog, cfg: &mut EditorConfig) -> String {
    match section {
        CFG_SEC_DEFAULTS => {
            const FLAGS: [char; 11] = ['a', 'b', 'i', 'l', 'm', 's', 't', 'u', 'v', 'w', 'x'];
            let mut s = String::new();
            for (i, ch) in FLAGS.iter().enumerate() {
                if form.checks.get(i).is_some_and(|c| c.checked) {
                    s.push(*ch);
                }
            }
            cfg.default_set = s.clone();
            format!("Updated DefaultSet = \"{s}\"")
        }
        CFG_SEC_EDITING => {
            if let Some(v) = form.fields.first().and_then(|f| f.value.trim().parse::<usize>().ok()) {
                cfg.undo_size = v.max(16);
            }
            if let Some(v) = form.fields.get(1).and_then(|f| f.value.trim().parse::<usize>().ok()) {
                cfg.binary_length = v.max(1);
            }
            if let Some(f) = form.fields.get(2)
                && !f.value.trim().is_empty()
            {
                cfg.clip_name = f.value.trim().to_string();
            }
            if let Some(f) = form.fields.get(3)
                && !f.value.is_empty()
            {
                cfg.fold_sign = f.value.clone();
            }
            cfg.del_join = form.checks.first().is_some_and(|c| c.checked);
            cfg.bak_join = form.checks.get(1).is_some_and(|c| c.checked);
            cfg.bak_ovl = form.checks.get(2).is_some_and(|c| c.checked);
            cfg.ins_above = form.checks.get(3).is_some_and(|c| c.checked);
            cfg.auto_load_folds = form.checks.get(4).is_some_and(|c| c.checked);
            cfg.mod_line_high = form.checks.get(5).is_some_and(|c| c.checked);
            "Updated editing behavior settings".into()
        }
        CFG_SEC_EDITING2 => {
            if let Some(c) = form.fields.first().and_then(|f| f.value.trim().chars().next()) {
                let lc = c.to_ascii_lowercase();
                if matches!(lc, 's' | 'i' | 'n') {
                    cfg.enter_ins = lc;
                }
            }
            if let Some(c) = form.fields.get(1).and_then(|f| f.value.trim().chars().next()) {
                let lc = c.to_ascii_lowercase();
                if matches!(lc, 's' | 'i' | 'n') {
                    cfg.enter_ovl = lc;
                }
            }
            if let Some(c) = form.fields.get(2).and_then(|f| f.value.trim().chars().next()) {
                let lc = c.to_ascii_lowercase();
                if matches!(lc, 'z' | 'c' | 'h' | 'v' | 'e') {
                    cfg.open_opt = lc;
                }
            }
            if let Some(v) = form.fields.get(3).and_then(|f| f.value.trim().parse::<usize>().ok()) {
                cfg.trunc_length = v;
            }
            cfg.cur_high = form.checks.first().is_some_and(|c| c.checked);
            cfg.mult_copy = form.checks.get(1).is_some_and(|c| c.checked);
            cfg.copy_line = form.checks.get(2).is_some_and(|c| c.checked);
            cfg.del_line = form.checks.get(3).is_some_and(|c| c.checked);
            cfg.clip_line = form.checks.get(4).is_some_and(|c| c.checked);
            cfg.exit_open = form.checks.get(5).is_some_and(|c| c.checked);
            format!(
                "Updated EnterIns='{}' EnterOvl='{}' OpenOpt='{}'",
                cfg.enter_ins, cfg.enter_ovl, cfg.open_opt
            )
        }
        CFG_SEC_SAVING => {
            if let Some(f) = form.fields.first() {
                cfg.save_opt = f.value.trim().to_ascii_lowercase();
            }
            if let Some(f) = form.fields.get(1) {
                cfg.backup_dir = f.value.trim().to_string();
            }
            if let Some(f) = form.fields.get(2)
                && !f.value.trim().is_empty()
            {
                cfg.backup_ext = f.value.trim().to_string();
            }
            if let Some(v) = form.fields.get(3).and_then(|f| f.value.trim().parse::<u64>().ok()) {
                cfg.auto_save_mins = v;
            }
            if let Some(f) = form.fields.get(4) {
                cfg.def_ext = f.value.trim().to_string();
            }
            if let Some(v) = form.fields.get(5).and_then(|f| f.value.trim().parse::<u64>().ok()) {
                cfg.auto_save_secs = v;
            }
            cfg.auto_load_folds = form.checks.first().is_some_and(|c| c.checked);
            format!("Updated saving options (SaveOpt=\"{}\")", cfg.save_opt)
        }
        CFG_SEC_DELIM => {
            if let Some(f) = form.fields.first()
                && !f.value.trim().is_empty()
            {
                cfg.line_dlm = f.value.trim().to_ascii_uppercase();
            }
            if let Some(f) = form.fields.get(1) {
                cfg.name_style = f
                    .value
                    .chars()
                    .next()
                    .map(|c| c.to_ascii_lowercase())
                    .unwrap_or(' ');
            }
            if let Some(f) = form.fields.get(2) {
                cfg.eot_line = f.value.clone();
            }
            if let Some(f) = form.fields.get(3) {
                cfg.vid_str = f.value.clone();
            }
            format!(
                "Updated LineDlm={} NameStyle='{}'",
                cfg.line_dlm, cfg.name_style
            )
        }
        CFG_SEC_FMGR => {
            if let Some(c) = form.fields.first().and_then(|f| f.value.trim().chars().next()) {
                cfg.fmgr_sort = c.to_ascii_lowercase();
            }
            if let Some(c) = form.fields.get(1).and_then(|f| f.value.trim().chars().next()) {
                cfg.fmgr_name_case = c.to_ascii_lowercase();
            }
            if let Some(c) = form.fields.get(2).and_then(|f| f.value.trim().chars().next()) {
                let lc = c.to_ascii_lowercase();
                if matches!(lc, 'f' | 'n' | 'd' | 'o' | 't') {
                    cfg.boot_opt = lc;
                }
            }
            if let Some(f) = form.fields.get(3) {
                cfg.fmgr_opt = f.value.trim().to_ascii_lowercase();
            }
            cfg.con_del = form.checks.first().is_some_and(|c| c.checked);
            cfg.con_rpl = form.checks.get(1).is_some_and(|c| c.checked);
            cfg.con_tch = form.checks.get(2).is_some_and(|c| c.checked);
            cfg.fmgr_quit = form.checks.get(3).is_some_and(|c| c.checked);
            let var_fmt = form.checks.get(4).is_some_and(|c| c.checked);
            let show_hid = form.checks.get(5).is_some_and(|c| c.checked);
            let mut opt: String = cfg
                .fmgr_opt
                .chars()
                .filter(|c| !matches!(c.to_ascii_lowercase(), 'v' | 'h'))
                .collect();
            if show_hid {
                opt.push('h');
            }
            if var_fmt {
                opt.insert(0, 'v');
            }
            cfg.fmgr_opt = opt;
            format!("Updated File Manager config (FmgrOpt=\"{}\")", cfg.fmgr_opt)
        }
        CFG_SEC_MOUSE_PROMPT => {
            if let Some(c) = form.fields.first().and_then(|f| f.value.trim().chars().next()) {
                let lc = c.to_ascii_lowercase();
                if matches!(lc, 's' | 'k' | 'l') {
                    cfg.mou_mark = lc;
                }
            }
            if let Some(c) = form.fields.get(1).and_then(|f| f.value.trim().chars().next()) {
                let lc = c.to_ascii_lowercase();
                if matches!(lc, 's' | 'k' | 'l') {
                    cfg.mou_mark_d = lc;
                }
            }
            if let Some(c) = form.fields.get(2).and_then(|f| f.value.trim().chars().next()) {
                let lc = c.to_ascii_lowercase();
                if matches!(lc, '1' | '2' | 'n') {
                    cfg.win_border = lc;
                }
            }
            if let Some(c) = form.fields.get(3).and_then(|f| f.value.trim().chars().next()) {
                let lc = c.to_ascii_lowercase();
                if matches!(lc, 'd' | 'c' | '1' | '2') {
                    cfg.prompt_style = lc;
                }
            }
            if let Some(v) = form.fields.get(4).and_then(|f| f.value.trim().parse::<usize>().ok()) {
                cfg.hist_size = v.max(4);
            }
            cfg.save_history = form.checks.first().is_some_and(|c| c.checked);
            cfg.save_position = form.checks.get(1).is_some_and(|c| c.checked);
            cfg.save_mac = form.checks.get(2).is_some_and(|c| c.checked);
            format!(
                "Updated Mouse='{}/{}' Border='{}' Prompt='{}'",
                cfg.mou_mark, cfg.mou_mark_d, cfg.win_border, cfg.prompt_style
            )
        }
        CFG_SEC_SEARCH_STYLE => {
            if let Some(f) = form.fields.first() {
                cfg.search_opt = f.value.trim().to_ascii_lowercase();
            }
            if let Some(f) = form.fields.get(1) {
                cfg.replace_opt = f.value.trim().to_ascii_lowercase();
            }
            if let Some(f) = form.fields.get(2) {
                cfg.sort_opt = f.value.trim().to_ascii_lowercase();
            }
            if let Some(v) = form.fields.get(3).and_then(|f| f.value.trim().parse::<u8>().ok()) {
                cfg.line_style = v.min(4);
            }
            if let Some(f) = form.fields.get(4) {
                cfg.edit_style = f.value.trim().to_ascii_lowercase();
            }
            if let Some(f) = form.fields.get(5) {
                cfg.fmgr_style = f.value.trim().to_ascii_lowercase();
            }
            cfg.save_dialog = form.checks.first().is_some_and(|c| c.checked);
            format!(
                "Updated Search={} Repl={} Sort={} EditSty={} FmgrSty={}",
                cfg.search_opt, cfg.replace_opt, cfg.sort_opt, cfg.edit_style, cfg.fmgr_style
            )
        }
        _ => {
            if let Some(f) = form.fields.first()
                && !f.value.trim().is_empty()
            {
                cfg.date_opt = f.value.trim().to_ascii_lowercase();
            }
            if let Some(c) = form.fields.get(1).and_then(|f| f.value.chars().next()) {
                cfg.date_sep = c;
            }
            if let Some(f) = form.fields.get(2)
                && !f.value.trim().is_empty()
            {
                cfg.time_opt = f.value.trim().to_ascii_lowercase();
            }
            if let Some(c) = form.fields.get(3).and_then(|f| f.value.chars().next()) {
                cfg.time_sep = c;
            }
            if let Some(c) = form.fields.get(4).and_then(|f| f.value.chars().next()) {
                cfg.thousand_sep = c;
            }
            if let Some(v) = form.fields.get(5).and_then(|f| f.value.trim().parse::<u8>().ok()) {
                cfg.language = v.clamp(1, 11);
            }
            format!(
                "Updated Date={} Time={} Sep='{}' Lang={}",
                cfg.date_opt, cfg.time_opt, cfg.thousand_sep, cfg.language
            )
        }
    }
}

/// Context-sensitive AML function quick-reference lookup for `Shift+F1` / `Shift+F2`.
pub fn lookup_aml_word_help(word: &str) -> Option<String> {
    let low = word.trim().to_ascii_lowercase();
    if low.is_empty() {
        return None;
    }
    const REF: &[(&str, &str, &str)] = &[
        ("find", "find pattern [options]", "Searches forward/backward using Aurora RegExp (options: i,x,r,w,b,l,g,*,s)."),
        ("replace", "replace pattern repl [options]", "Replaces occurrences using Aurora RegExp tags \\0..\\9 (options: i,x,r,w,b,a,g)."),
        ("createbuf", "createbuf [name]", "Creates a new empty text buffer and returns its BufId."),
        ("createbbuf", "createbbuf name record_len", "Creates a fixed-record binary buffer."),
        ("loadbuf", "loadbuf file [options] [binlen]", "Loads a disk file into a new buffer and returns its BufId."),
        ("savebuf", "savebuf [file] [options]", "Saves the current buffer to disk."),
        ("gotobuf", "gotobuf buf_id", "Switches the active buffer to buf_id."),
        ("findbuf", "findbuf name", "Finds an open buffer by filename or databuf name."),
        ("gettext", "gettext [col [len [row]]]", "Returns text from the current buffer."),
        ("instext", "instext text [col [row]]", "Inserts text at cursor or specified position."),
        ("ovltext", "ovltext text [col [row]]", "Overwrites text in place at cursor or specified position."),
        ("writetext", "writetext text", "Inserts text and advances the current cursor."),
        ("delline", "delline [count [row]]", "Deletes line(s) and returns the deleted 1-based row."),
        ("insline", "insline [text [row]]", "Inserts a new line below row."),
        ("insabove", "insabove [text [row]]", "Inserts a new line above row."),
        ("splitline", "splitline [col [row]]", "Splits a line into two at col."),
        ("joinline", "joinline [row]", "Joins row with row+1."),
        ("createfold", "createfold top bot [closed]", "Creates a text fold spanning lines top..bot."),
        ("openfold", "openfold [row [recursive]]", "Opens the closed fold at row."),
        ("closefold", "closefold [row]", "Closes the open fold at row."),
        ("destroyfold", "destroyfold [row]", "Removes the fold structure at row."),
        ("foldblock", "foldblock options [mark]", "Folds/opens/closes/destroys folds in marked block or *a (all)."),
        ("markline", "markline [top [bot]]", "Starts or sets a line mark."),
        ("markcolumn", "markcolumn [c1 r1 c2 r2]", "Starts or sets a rectangular column mark."),
        ("markchar", "markchar [c1 r1 c2 r2]", "Starts or sets a character mark."),
        ("markstream", "markstream", "Starts a CUA stream mark."),
        ("copyblock", "copyblock [mark]", "Copies the marked block to the current cursor."),
        ("moveblock", "moveblock [mark]", "Moves the marked block to the current cursor."),
        ("deleteblock", "deleteblock [mark]", "Deletes the marked block."),
        ("sortblock", "sortblock [options]", "Sorts lines in the marked block (i=ignore case, d=desc, n=numeric)."),
        ("tabblock", "tabblock width", "Detabs (+N) or entabs (-N) the marked block."),
        ("formatblock", "formatblock [lmargin rmargin]", "Reformats paragraph lines inside the marked block."),
        ("createwindow", "createwindow [x1 y1 x2 y2]", "Creates a new MDI window and returns its WinId."),
        ("destroywindow", "destroywindow [win_id]", "Destroys the specified or current window."),
        ("windowflag", "windowflag flags [win_id]", "Gets (?) or sets (+h/-h/+p/+s/+z) window flags."),
        ("getregion", "getregion x y", "Returns the Aurora region code at screen coordinates (x, y)."),
        ("dialog", "dialog title width height [color]", "Begins building an interactive TUI FormDialog."),
        ("field", "field label x y width [default]", "Adds a text input field to the current AML dialog."),
        ("groupbox", "groupbox label x y width [items]", "Adds a checkbox option to the current AML dialog."),
        ("showdialog", "showdialog", "Displays the constructed AML dialog interactively."),
        ("getdialog", "getdialog [v1..v5]", "Displays the AML dialog and retrieves submitted field value."),
        ("setbook", "setbook name", "Places a named bookmark at the current cursor."),
        ("gotobook", "gotobook name", "Jumps to a named bookmark across windows."),
        ("sub", "sub old new str [options]", "Replaces all occurrences of old with new inside str."),
        ("pos", "pos pattern str [options]", "Returns 1-based position of pattern in str (0 if not found)."),
        ("upcase", "upcase str", "Converts str to uppercase."),
        ("locase", "locase str", "Converts str to lowercase."),
        ("say", "say message", "Displays a message in the active window's Row 0 status bar."),
        ("setting", "setting opt [ON|OFF] [obj]", "Toggles or sets an editor setting flag."),
        ("loadobject", "loadobject file [args...]", "Loads and executes an external .AML object/macro file."),
        ("runmacro", "runmacro file [args...]", "Runs an external .AML macro file with optional arguments."),
    ];
    for &(name, sig, desc) in REF {
        if name == low {
            return Some(format!(
                "=== Aurora AML Reference: {name} ===\n\n\
                 Signature:\n  {sig}\n\n\
                 Description:\n  {desc}\n"
            ));
        }
    }
    None
}
