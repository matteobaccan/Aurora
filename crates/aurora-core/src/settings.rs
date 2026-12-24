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
}
