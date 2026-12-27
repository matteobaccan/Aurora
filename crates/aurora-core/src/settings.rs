// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Per-window Aurora/32 settings (`DefaultSet` / `editSet`) and `CONFIG.AML` editor options.

/// Per-window toggle flags matching Aurora/32 `DefaultSet` and `MENU.AML` -> `editSet`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowSettings {
    /// `A` — AutoIndent on Enter / Split / Insert Line
    pub autoindent: bool,
    /// `B` — Create `.bak` backup before overwriting existing file
    pub backup: bool,
    /// `D` — Line Draw mode active
    pub draw_mode: bool,
    /// `H` — Split Hex View active on this window
    pub hex_view: bool,
    /// `I` — Insert mode (false = Overstrike `O`)
    pub insert_mode: bool,
    /// `L` — Live Word Wrap (continuous paragraph reflow)
    pub live_word_wrap: bool,
    /// `M` — Auto-insert matching delimiter `()`, `[]`, `{}`
    pub match_char: bool,
    /// `S` — Smart Tabs (align to previous line word columns)
    pub smart_tabs: bool,
    /// `T` — As-you-type Translations (`TRAN.AML`)
    pub translate: bool,
    /// `U` — Undo stack enabled
    pub undo_enabled: bool,
    /// `V` — Variable Tabs (`VarTabs` stop list)
    pub variable_tabs: bool,
    /// `W` — Word Wrap at `RMargin`
    pub word_wrap: bool,
    /// `X` — Syntax Highlighting enabled
    pub syntax_highlight: bool,
    /// `R` — Column Ruler visible on top client row
    pub show_ruler: bool,
    /// Synchronized scrolling peer flag (`Synch`)
    pub sync_scroll: bool,
}

impl Default for WindowSettings {
    fn default() -> Self {
        Self::from_default_set("aitux")
    }
}

impl WindowSettings {
    /// Initializes settings from an Aurora/32 `DefaultSet` string (e.g. `"aitux"`).
    pub fn from_default_set(s: &str) -> Self {
        let mut st = Self {
            autoindent: false,
            backup: false,
            draw_mode: false,
            hex_view: false,
            insert_mode: false,
            live_word_wrap: false,
            match_char: false,
            smart_tabs: false,
            translate: false,
            undo_enabled: false,
            variable_tabs: false,
            word_wrap: false,
            syntax_highlight: false,
            show_ruler: false,
            sync_scroll: false,
        };
        for ch in s.chars() {
            st.set_flag(ch, true);
        }
        st
    }

    pub fn get_flag(&self, ch: char) -> bool {
        match ch.to_ascii_uppercase() {
            'A' => self.autoindent,
            'B' => self.backup,
            'D' => self.draw_mode,
            'H' => self.hex_view,
            'I' => self.insert_mode,
            'L' => self.live_word_wrap,
            'M' => self.match_char,
            'S' => self.smart_tabs,
            'T' => self.translate,
            'U' => self.undo_enabled,
            'V' => self.variable_tabs,
            'W' => self.word_wrap,
            'X' => self.syntax_highlight,
            _ => false,
        }
    }

    pub fn set_flag(&mut self, ch: char, val: bool) {
        match ch.to_ascii_uppercase() {
            'A' => self.autoindent = val,
            'B' => self.backup = val,
            'D' => self.draw_mode = val,
            'H' => self.hex_view = val,
            'I' => self.insert_mode = val,
            'L' => self.live_word_wrap = val,
            'M' => self.match_char = val,
            'S' => self.smart_tabs = val,
            'T' => self.translate = val,
            'U' => self.undo_enabled = val,
            'V' => self.variable_tabs = val,
            'W' => self.word_wrap = val,
            'X' => self.syntax_highlight = val,
            _ => {}
        }
    }

    pub fn toggle_flag(&mut self, ch: char) -> bool {
        let next = !self.get_flag(ch);
        self.set_flag(ch, next);
        next
    }

    /// Formats active status flags for Row 0 (matching Aurora/32 `USER.DOX` status line).
    pub fn format_mode_flags(&self, extra_prefix: &str) -> String {
        let mut out = String::new();
        if !extra_prefix.is_empty() {
            out.push_str(extra_prefix);
        }
        if self.hex_view {
            out.push_str("H ");
        }
        if self.backup {
            out.push_str("B ");
        }
        if self.live_word_wrap {
            out.push_str("L ");
        } else if self.word_wrap {
            out.push_str("W ");
        }
        if self.smart_tabs {
            out.push_str("S ");
        } else if self.variable_tabs {
            out.push_str("V ");
        }
        if self.match_char {
            out.push_str("M ");
        }
        if self.translate {
            out.push_str("T ");
        }
        if self.autoindent {
            out.push_str("A ");
        }
        if self.undo_enabled {
            out.push('U');
        }
        out.trim_end().to_string()
    }
}

/// Global editor configuration modeled directly after `D:\a\CONFIG.AML`.
#[derive(Debug, Clone)]
pub struct EditorConfig {
    pub default_set: String,
    pub lmargin: usize,
    pub rmargin: usize,
    pub tab_width: usize,
    pub var_tabs: Vec<usize>,
    pub tab_opt: String,
    pub format_opt: String,
    pub save_opt: String,
    pub backup_dir: String,
    pub backup_ext: String,
    pub auto_save_mins: u64,
    pub binary_length: usize,
    pub enter_ins: char,
    pub enter_ovl: char,
    pub del_join: bool,
    pub bak_join: bool,
    pub bak_ovl: bool,
    pub ins_above: bool,
    pub copy_line: bool,
    pub del_line: bool,
    pub clip_line: bool,
    pub cur_high: bool,
    pub mult_copy: bool,
    pub undo_size: usize,
    pub clip_name: String,
    pub fold_sign: String,
    pub prompt_style: char,
    pub hist_size: usize,
    pub save_history: bool,
    pub save_position: bool,
    pub boot_opt: char,
    pub exit_open: bool,
    pub fmgr_opt: String,
    pub fmgr_sort: char,
    pub fmgr_quit: bool,
    pub con_del: bool,
    pub con_rpl: bool,
    pub con_tch: bool,
    pub date_opt: String,
    pub date_sep: char,
    pub time_opt: String,
    pub time_sep: char,
    pub thousand_sep: char,
    /// Default mouse drag mark mode (`'s'` Stream, `'k'` Column, `'l'` Line — `MOUSE.AML` `_MouMark`).
    pub mou_mark: char,
    /// Default mouse double-click mark mode (`'l'` Line, `'k'` Column, `'s'` Stream — `MOUSE.AML` `_MouMarkD`).
    pub mou_mark_d: char,
    /// Save & reload key macros (`aurora.mac`) automatically (`CONFIG.AML` `SaveMac`).
    pub save_mac: bool,
    /// Maximum line length at file load (`0` = unlimited, `CONFIG.AML` `TruncLength`).
    pub trunc_length: usize,
    /// Restored MDI window border style (`'1'` Single, `'2'` Double, `'n'` None).
    pub win_border: char,
    /// File Manager filename display case (`'o'` Original, `'l'` lower, `'u'` UPPER, `'c'` Capitalized).
    pub fmgr_name_case: char,
    /// Automatically reconstruct folds from `FoldSign` markers when opening files.
    pub auto_load_folds: bool,
    /// Default file extensions probed when opening extensionless filenames (`CONFIG.AML` `DefExt`).
    pub def_ext: String,
    /// Highlight modified lines in Edit windows (`FEATURES.DOC` / `COLOR.AML` `EDIT_MOD_TEXT`).
    pub mod_line_high: bool,
    /// International language ID (`CONFIG.AML` `Language = 1..11`; 4=English, 7=Italiano).
    pub language: u8,
    /// Long date format template (`CONFIG.AML` `LDateOpt`, e.g. `"$D $d $M $y"`).
    pub ldate_opt: String,
    /// Custom End-Of-Text display string (`CONFIG.AML` `EOTLine`, empty = default).
    pub eot_line: String,
    /// Default hex line delimiter (`CONFIG.AML` `LineDlm`, e.g. `"0D0A"`, `"0A"`, `"0D"`, or custom 1-2 byte hex).
    pub line_dlm: String,
    /// Filename display case in window titles (`CONFIG.AML` `NameStyle`: `' '` as-is, `'l'`, `'u'`, `'c'`).
    pub name_style: char,
    /// Default window placement when opening files (`CONFIG.AML` `OpenOpt`: `'e'`/`'z'` max, `'c'` cascade, `'h'` horz, `'v'` vert).
    pub open_opt: char,
    /// Default search option flags (`CONFIG.AML` `SearchOpt`, e.g. `"gi"`).
    pub search_opt: String,
    /// Default replace option flags (`CONFIG.AML` `ReplaceOpt`).
    pub replace_opt: String,
    /// Default sort option flags (`CONFIG.AML` `SortOpt`, e.g. `"ac"`, `"i"`, `"d"`, `"n"`).
    pub sort_opt: String,
    /// Default line draw style (`CONFIG.AML` `LineStyle`, 0=Off, 1=Single, 2=Double, 3=HorzDouble, 4=VertDouble).
    pub line_style: u8,
    /// Desktop background fill character/string (`CONFIG.AML` `VidStr`).
    pub vid_str: String,
    /// Remember dialog box fields (`CONFIG.AML` `SaveDialog`).
    pub save_dialog: bool,
    /// Edit window style flags (`CONFIG.AML` `EditStyle`).
    pub edit_style: String,
    /// File Manager window style flags (`CONFIG.AML` `FmgrStyle`).
    pub fmgr_style: String,
    /// Classic `CONFIG.AML` `AutoSave` interval in **seconds** (0 = use `auto_save_mins` or disabled).
    pub auto_save_secs: u64,
    /// Printer settings hydrated from `CONFIG.AML` (`Prt*`).
    pub prt_dev: String,
    pub prt_pag: usize,
    pub prt_space: usize,
    pub prt_cop: usize,
    pub prt_ini: String,
    pub prt_top: usize,
    pub prt_bot: usize,
    pub prt_left: usize,
    pub prt_right: usize,
    pub prt_opt: String,
}

impl Default for EditorConfig {
    fn default() -> Self {
        Self {
            default_set: "aitux".into(),
            lmargin: 1,
            rmargin: 72,
            tab_width: 4,
            var_tabs: vec![4, 8, 16, 24, 50, 72],
            tab_opt: "oh".into(),
            format_opt: "kr".into(),
            save_opt: "tx".into(),
            backup_dir: String::new(),
            backup_ext: "bak".into(),
            auto_save_mins: 0,
            binary_length: 80,
            enter_ins: 's',
            enter_ovl: 'n',
            del_join: true,
            bak_join: true,
            bak_ovl: false,
            ins_above: false,
            copy_line: false,
            del_line: false,
            clip_line: false,
            cur_high: true,
            mult_copy: true,
            undo_size: 1024,
            clip_name: "clip".into(),
            fold_sign: " [fold]  ".into(),
            prompt_style: 'd',
            hist_size: 32,
            save_history: true,
            save_position: true,
            boot_opt: 'f',
            exit_open: false,
            fmgr_opt: "vdfh1".into(),
            fmgr_sort: 'n',
            fmgr_quit: false,
            con_del: true,
            con_rpl: true,
            con_tch: false,
            date_opt: "dmy".into(),
            date_sep: '-',
            time_opt: "24".into(),
            time_sep: ':',
            thousand_sep: '.',
            mou_mark: 's',
            mou_mark_d: 'l',
            save_mac: false,
            trunc_length: 0,
            win_border: '1',
            fmgr_name_case: 'o',
            auto_load_folds: true,
            def_ext: "prg c h cpp doc aml dox txt asm pas inc bat hpp htm html java rs py js ts md toml json".into(),
            mod_line_high: true,
            language: 4,
            ldate_opt: "$D, $M $d, $y".into(),
            eot_line: String::new(),
            line_dlm: if cfg!(windows) { "0D0A".into() } else { "0A".into() },
            name_style: ' ',
            open_opt: 'e',
            search_opt: "gi".into(),
            replace_opt: String::new(),
            sort_opt: "ac".into(),
            line_style: 0,
            vid_str: String::new(),
            save_dialog: true,
            edit_style: "n".into(),
            fmgr_style: "nsvm".into(),
            auto_save_secs: 0,
            prt_dev: "prn".into(),
            prt_pag: 0,
            prt_space: 1,
            prt_cop: 1,
            prt_ini: String::new(),
            prt_top: 0,
            prt_bot: 0,
            prt_left: 0,
            prt_right: 0,
            prt_opt: "hpe".into(),
        }
    }
}

impl EditorConfig {
    /// Parses space-separated variable tab stops (e.g. `"4 8 16 24 50 72"`).
    pub fn parse_var_tabs(s: &str) -> Vec<usize> {
        let mut stops: Vec<usize> = s
            .split_whitespace()
            .filter_map(|p| p.parse::<usize>().ok())
            .filter(|&n| n > 0)
            .collect();
        stops.sort_unstable();
        stops.dedup();
        stops
    }

    /// Computes next tab stop column (1-based) according to fixed / variable / smart rules.
    pub fn next_tab_col(&self, cur_col_1: usize, settings: &WindowSettings, prev_line: Option<&str>) -> usize {
        if settings.variable_tabs && !self.var_tabs.is_empty() {
            for &stop in &self.var_tabs {
                if stop > cur_col_1 {
                    return stop;
                }
            }
        }
        if settings.smart_tabs
            && let Some(prev) = prev_line
        {
            let chars: Vec<char> = prev.chars().collect();
            let mut idx = cur_col_1.saturating_sub(1);
            // Skip current word then skip whitespace to next word start
            while idx < chars.len() && !chars[idx].is_whitespace() {
                idx += 1;
            }
            while idx < chars.len() && chars[idx].is_whitespace() {
                idx += 1;
            }
            if idx < chars.len() {
                return idx + 1;
            }
        }
        let tw = self.tab_width.max(1);
        ((cur_col_1 - 1) / tw + 1) * tw + 1
    }

    /// Computes previous tab stop column (1-based) for `<shift tab>`.
    pub fn prev_tab_col(&self, cur_col_1: usize, settings: &WindowSettings) -> usize {
        if cur_col_1 <= 1 {
            return 1;
        }
        if settings.variable_tabs && !self.var_tabs.is_empty() {
            for &stop in self.var_tabs.iter().rev() {
                if stop < cur_col_1 {
                    return stop;
                }
            }
            return 1;
        }
        let tw = self.tab_width.max(1);
        ((cur_col_1 - 2) / tw) * tw + 1
    }

    /// Decodes `self.line_dlm` hex (`"0D0A"`, `"0A"`, `"0D"`, or custom 1-2 byte hex) into `LineEnding`.
    pub fn default_line_ending(&self) -> crate::LineEnding {
        let clean = self.line_dlm.trim().to_ascii_uppercase();
        match clean.as_str() {
            "0D0A" => crate::LineEnding::CrLf,
            "0A" => crate::LineEnding::Lf,
            "0D" => crate::LineEnding::Cr,
            s if s.len() == 2 => u8::from_str_radix(s, 16)
                .map(crate::LineEnding::Custom1)
                .unwrap_or(crate::LineEnding::Lf),
            s if s.len() == 4 => {
                if let (Ok(a), Ok(b)) = (u8::from_str_radix(&s[..2], 16), u8::from_str_radix(&s[2..], 16)) {
                    crate::LineEnding::Custom2(a, b)
                } else {
                    crate::LineEnding::Lf
                }
            }
            _ => {
                if cfg!(windows) {
                    crate::LineEnding::CrLf
                } else {
                    crate::LineEnding::Lf
                }
            }
        }
    }

    /// Formats a displayed title/filename according to `self.name_style` (`' '` as-is, `'l'`, `'u'`, `'c'`).
    pub fn format_title_name(&self, name: &str) -> String {
        match self.name_style.to_ascii_lowercase() {
            'l' => name.to_lowercase(),
            'u' => name.to_uppercase(),
            'c' => {
                let mut chars = name.chars();
                match chars.next() {
                    Some(first) => {
                        let mut out = first.to_uppercase().to_string();
                        out.push_str(&chars.as_str().to_lowercase());
                        out
                    }
                    None => String::new(),
                }
            }
            _ => name.to_string(),
        }
    }

    /// If `path` has no file extension and does not exist verbatim on disk, probes
    /// `<path>.<ext>` across `self.def_ext` (`CONFIG.AML` `DefExt`) and returns the first match.
    pub fn resolve_with_def_ext(&self, path: &std::path::Path) -> std::path::PathBuf {
        if path.exists() || path.extension().is_some() {
            return path.to_path_buf();
        }
        let raw = path.to_string_lossy();
        if raw.is_empty() || raw.ends_with(['/', '\\']) {
            return path.to_path_buf();
        }
        for ext in self.def_ext.split_whitespace() {
            let clean = ext.trim_start_matches('.');
            if clean.is_empty() {
                continue;
            }
            let cand = std::path::PathBuf::from(format!("{raw}.{clean}"));
            if cand.is_file() {
                return cand;
            }
        }
        path.to_path_buf()
    }

    /// Saves all `EditorConfig` fields to a portable plain-text `aurora.cfg` file.
    pub fn save_config_file(&self, path: &std::path::Path) -> std::io::Result<()> {
        let vt = self
            .var_tabs
            .iter()
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join(" ");
        let out = format!(
            "# Aurora-RS Configuration (aurora.cfg)\n\
             DefaultSet={}\n\
             LMargin={}\n\
             RMargin={}\n\
             TabWidth={}\n\
             VarTabs={vt}\n\
             TabOpt={}\n\
             FormatOpt={}\n\
             SaveOpt={}\n\
             BackupDir={}\n\
             BackupExt={}\n\
             AutoSave={}\n\
             BinaryLength={}\n\
             DelJoin={}\n\
             BakJoin={}\n\
             BakOvl={}\n\
             EnterIns={}\n\
             EnterOvl={}\n\
             InsAbove={}\n\
             OpenOpt={}\n\
             CopyLine={}\n\
             DelLine={}\n\
             ClipLine={}\n\
             CurHigh={}\n\
             MultCopy={}\n\
             ExitOpen={}\n\
             ConTch={}\n\
             EOTLine={}\n\
             LineDlm={}\n\
             NameStyle={}\n\
             UndoSize={}\n\
             ClipName={}\n\
             FoldSign={}\n\
             AutoLoadFolds={}\n\
             PromptStyle={}\n\
             HistSize={}\n\
             SaveHistory={}\n\
             SavePosition={}\n\
             BootOpt={}\n\
             FmgrOpt={}\n\
             FmgrSort={}\n\
             FmgrQuit={}\n\
             FmgrNameCase={}\n\
             ConDel={}\n\
             ConRpl={}\n\
             MouMark={}\n\
             MouMarkD={}\n\
             SaveMac={}\n\
             TruncLength={}\n\
             WinBorder={}\n\
             DefExt={}\n\
             ModLineHigh={}\n\
             Language={}\n\
             LDateOpt={}\n\
             DateOpt={}\n\
             DateSep={}\n\
             TimeOpt={}\n\
             TimeSep={}\n\
             ThousandSep={}\n\
             SearchOpt={}\n\
             ReplaceOpt={}\n\
             SortOpt={}\n\
             LineStyle={}\n\
             VidStr={}\n\
             SaveDialog={}\n\
             EditStyle={}\n\
             FmgrStyle={}\n\
             AutoSaveSecs={}\n\
             PrtDev={}\n\
             PrtPag={}\n\
             PrtSpace={}\n\
             PrtCop={}\n\
             PrtIni={}\n\
             PrtTop={}\n\
             PrtBot={}\n\
             PrtLeft={}\n\
             PrtRight={}\n\
             PrtOpt={}\n",
            self.default_set,
            self.lmargin,
            self.rmargin,
            self.tab_width,
            self.tab_opt,
            self.format_opt,
            self.save_opt,
            self.backup_dir,
            self.backup_ext,
            self.auto_save_mins,
            self.binary_length,
            u8::from(self.del_join),
            u8::from(self.bak_join),
            u8::from(self.bak_ovl),
            self.enter_ins,
            self.enter_ovl,
            u8::from(self.ins_above),
            self.open_opt,
            u8::from(self.copy_line),
            u8::from(self.del_line),
            u8::from(self.clip_line),
            u8::from(self.cur_high),
            u8::from(self.mult_copy),
            u8::from(self.exit_open),
            u8::from(self.con_tch),
            self.eot_line,
            self.line_dlm,
            self.name_style,
            self.undo_size,
            self.clip_name,
            self.fold_sign,
            u8::from(self.auto_load_folds),
            self.prompt_style,
            self.hist_size,
            u8::from(self.save_history),
            u8::from(self.save_position),
            self.boot_opt,
            self.fmgr_opt,
            self.fmgr_sort,
            u8::from(self.fmgr_quit),
            self.fmgr_name_case,
            u8::from(self.con_del),
            u8::from(self.con_rpl),
            self.mou_mark,
            self.mou_mark_d,
            u8::from(self.save_mac),
            self.trunc_length,
            self.win_border,
            self.def_ext,
            u8::from(self.mod_line_high),
            self.language,
            self.ldate_opt,
            self.date_opt,
            self.date_sep,
            self.time_opt,
            self.time_sep,
            self.thousand_sep,
            self.search_opt,
            self.replace_opt,
            self.sort_opt,
            self.line_style,
            self.vid_str,
            u8::from(self.save_dialog),
            self.edit_style,
            self.fmgr_style,
            self.auto_save_secs,
            self.prt_dev,
            self.prt_pag,
            self.prt_space,
            self.prt_cop,
            self.prt_ini,
            self.prt_top,
            self.prt_bot,
            self.prt_left,
            self.prt_right,
            self.prt_opt,
        );
        std::fs::write(path, out)
    }

    /// Applies overrides from an `aurora.cfg` file onto `self` (returns true if file existed).
    pub fn apply_config_file(&mut self, path: &std::path::Path) -> bool {
        let Ok(content) = std::fs::read_to_string(path) else {
            return false;
        };
        for raw in content.lines() {
            let line = raw.trim_end_matches('\r');
            if line.trim().is_empty() || line.trim_start().starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let key = k.trim();
            let val = v.trim();
            let as_bool = |s: &str| matches!(s, "1" | "true" | "y" | "Y" | "yes");
            match key {
                "DefaultSet" if !val.is_empty() => self.default_set = val.to_ascii_lowercase(),
                "LMargin" => { if let Ok(n) = val.parse::<usize>() { self.lmargin = n.max(1); } }
                "RMargin" => { if let Ok(n) = val.parse::<usize>() { self.rmargin = n.max(10); } }
                "TabWidth" => { if let Ok(n) = val.parse::<usize>() { self.tab_width = n.clamp(1, 32); } }
                "VarTabs" => {
                    let parsed = Self::parse_var_tabs(val);
                    if !parsed.is_empty() { self.var_tabs = parsed; }
                }
                "TabOpt" => self.tab_opt = val.to_ascii_lowercase(),
                "FormatOpt" => self.format_opt = val.to_ascii_lowercase(),
                "SaveOpt" => self.save_opt = val.to_ascii_lowercase(),
                "BackupDir" => self.backup_dir = val.to_string(),
                "BackupExt" if !val.is_empty() => self.backup_ext = val.to_string(),
                "AutoSave" => { if let Ok(n) = val.parse::<u64>() { self.auto_save_mins = n; } }
                "BinaryLength" => { if let Ok(n) = val.parse::<usize>() { self.binary_length = n.max(1); } }
                "DelJoin" => self.del_join = as_bool(val),
                "BakJoin" => self.bak_join = as_bool(val),
                "BakOvl" => self.bak_ovl = as_bool(val),
                "EnterIns" => { if let Some(c) = val.chars().next() { self.enter_ins = c.to_ascii_lowercase(); } }
                "EnterOvl" => { if let Some(c) = val.chars().next() { self.enter_ovl = c.to_ascii_lowercase(); } }
                "InsAbove" => self.ins_above = as_bool(val),
                "OpenOpt" => { if let Some(c) = val.chars().next() { self.open_opt = c.to_ascii_lowercase(); } }
                "CopyLine" => self.copy_line = as_bool(val),
                "DelLine" => self.del_line = as_bool(val),
                "ClipLine" => self.clip_line = as_bool(val),
                "CurHigh" => self.cur_high = as_bool(val),
                "MultCopy" => self.mult_copy = as_bool(val),
                "ExitOpen" => self.exit_open = as_bool(val),
                "ConTch" => self.con_tch = as_bool(val),
                "EOTLine" => self.eot_line = v.to_string(),
                "LineDlm" if !val.is_empty() => self.line_dlm = val.to_ascii_uppercase(),
                "NameStyle" => { if let Some(c) = v.chars().next() { self.name_style = c.to_ascii_lowercase(); } }
                "UndoSize" => { if let Ok(n) = val.parse::<usize>() { self.undo_size = n.max(16); } }
                "ClipName" if !val.is_empty() => self.clip_name = val.to_string(),
                "FoldSign" if !v.is_empty() => self.fold_sign = v.to_string(),
                "AutoLoadFolds" => self.auto_load_folds = as_bool(val),
                "PromptStyle" => { if let Some(c) = val.chars().next() { self.prompt_style = c.to_ascii_lowercase(); } }
                "HistSize" => { if let Ok(n) = val.parse::<usize>() { self.hist_size = n.max(4); } }
                "SaveHistory" => self.save_history = as_bool(val),
                "SavePosition" => self.save_position = as_bool(val),
                "BootOpt" => { if let Some(c) = val.chars().next() { self.boot_opt = c.to_ascii_lowercase(); } }
                "FmgrOpt" if !val.is_empty() => self.fmgr_opt = val.to_ascii_lowercase(),
                "FmgrSort" => { if let Some(c) = val.chars().next() { self.fmgr_sort = c.to_ascii_lowercase(); } }
                "FmgrQuit" => self.fmgr_quit = as_bool(val),
                "FmgrNameCase" => { if let Some(c) = val.chars().next() { self.fmgr_name_case = c.to_ascii_lowercase(); } }
                "ConDel" => self.con_del = as_bool(val),
                "ConRpl" => self.con_rpl = as_bool(val),
                "MouMark" => { if let Some(c) = val.chars().next() { self.mou_mark = c.to_ascii_lowercase(); } }
                "MouMarkD" => { if let Some(c) = val.chars().next() { self.mou_mark_d = c.to_ascii_lowercase(); } }
                "SaveMac" => self.save_mac = as_bool(val),
                "TruncLength" => { if let Ok(n) = val.parse::<usize>() { self.trunc_length = n; } }
                "WinBorder" => { if let Some(c) = val.chars().next() { self.win_border = c.to_ascii_lowercase(); } }
                "DefExt" => self.def_ext = val.to_string(),
                "ModLineHigh" => self.mod_line_high = as_bool(val),
                "Language" => { if let Ok(n) = val.parse::<u8>() { self.language = n.clamp(1, 11); } }
                "LDateOpt" if !val.is_empty() => self.ldate_opt = val.to_string(),
                "DateOpt" if !val.is_empty() => self.date_opt = val.to_ascii_lowercase(),
                "DateSep" => { if let Some(c) = val.chars().next() { self.date_sep = c; } }
                "TimeOpt" if !val.is_empty() => self.time_opt = val.to_ascii_lowercase(),
                "TimeSep" => { if let Some(c) = val.chars().next() { self.time_sep = c; } }
                "ThousandSep" => { if let Some(c) = v.chars().next() { self.thousand_sep = c; } }
                "SearchOpt" => self.search_opt = val.to_ascii_lowercase(),
                "ReplaceOpt" => self.replace_opt = val.to_ascii_lowercase(),
                "SortOpt" => self.sort_opt = val.to_ascii_lowercase(),
                "LineStyle" => { if let Ok(n) = val.parse::<u8>() { self.line_style = n.min(4); } }
                "VidStr" => self.vid_str = v.to_string(),
                "SaveDialog" => self.save_dialog = as_bool(val),
                "EditStyle" => self.edit_style = val.to_ascii_lowercase(),
                "FmgrStyle" => self.fmgr_style = val.to_ascii_lowercase(),
                "AutoSaveSecs" => { if let Ok(n) = val.parse::<u64>() { self.auto_save_secs = n; } }
                "PrtDev" if !val.is_empty() => self.prt_dev = val.to_string(),
                "PrtPag" => { if let Ok(n) = val.parse::<usize>() { self.prt_pag = n; } }
                "PrtSpace" => { if let Ok(n) = val.parse::<usize>() { self.prt_space = n.max(1); } }
                "PrtCop" => { if let Ok(n) = val.parse::<usize>() { self.prt_cop = n.max(1); } }
                "PrtIni" => self.prt_ini = v.to_string(),
                "PrtTop" => { if let Ok(n) = val.parse::<usize>() { self.prt_top = n; } }
                "PrtBot" => { if let Ok(n) = val.parse::<usize>() { self.prt_bot = n; } }
                "PrtLeft" => { if let Ok(n) = val.parse::<usize>() { self.prt_left = n; } }
                "PrtRight" => { if let Ok(n) = val.parse::<usize>() { self.prt_right = n; } }
                "PrtOpt" => self.prt_opt = val.to_ascii_lowercase(),
                _ => {}
            }
        }
        true
    }
}
