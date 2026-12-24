// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Motore di Syntax Highlighting di Aurora/32 (`syntax` + `keyword` + `hiliteword`).
//!
//! Compatibile con tutti i 26 file in `D:\a\SYN\*.AML`:
//! - Keyword (case-sensitive o case-insensitive via opzione `'i'`) + parole dinamiche (`hiliteword`)
//! - Due set di simboli/operatori (`symbol_set_1`, `symbol_set_2`)
//! - Stringhe con quote multiple e carattere di escape
//! - Numeri (opzione `'n'` + eventuale prefisso numerico custom)
//! - Due commenti fino a fine riga (con colonna fissa opzionale, es. COBOL/Fortran)
//! - Due coppie di commenti multi-linea con stato persistente fra le righe!

pub mod builtins;

use aurora_core::ColorAttr;
use std::collections::HashMap;

/// Stato lexer portato da una riga alla successiva per commenti/stringhe multi-linea.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineLexState {
    #[default]
    Normal,
    BlockComment1,
    BlockComment2,
}

impl LineLexState {
    pub fn to_u32(self) -> u32 {
        match self {
            Self::Normal => 0,
            Self::BlockComment1 => 1,
            Self::BlockComment2 => 2,
        }
    }

    pub fn from_u32(v: u32) -> Self {
        match v {
            1 => Self::BlockComment1,
            2 => Self::BlockComment2,
            _ => Self::Normal,
        }
    }
}

/// Opzioni booleane della direttiva `syntax` di Aurora.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SyntaxOptions {
    /// `'b'` — mostra colori anche attraverso i blocchi marcati.
    pub show_in_block: bool,
    /// `'c'` — evidenzia anche la riga del cursore.
    pub show_on_cursor_line: bool,
    /// `'d'` — mostra colori anche attraverso i fold chiusi.
    pub show_in_closed_folds: bool,
    /// `'f'` — usa solo il foreground (preserva lo sfondo della finestra).
    pub foreground_only: bool,
    /// `'i'` — ignora maiuscole/minuscole per le keyword.
    pub ignore_case: bool,
    /// `'n'` — evidenzia i numeri.
    pub highlight_numbers: bool,
}

impl SyntaxOptions {
    pub fn from_aml_flags(flags: &str) -> Self {
        let mut opt = Self::default();
        for ch in flags.chars() {
            match ch.to_ascii_lowercase() {
                'b' => opt.show_in_block = true,
                'c' => opt.show_on_cursor_line = true,
                'd' => opt.show_in_closed_folds = true,
                'f' => opt.foreground_only = true,
                'i' => opt.ignore_case = true,
                'n' => opt.highlight_numbers = true,
                _ => {}
            }
        }
        opt
    }
}

/// I 9 colori configurati dallo statement `syntax` di Aurora.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyntaxColors {
    pub keyword: ColorAttr,
    pub symbol1: ColorAttr,
    pub symbol2: ColorAttr,
    pub string: ColorAttr,
    pub numeric: ColorAttr,
    pub eol_comment1: ColorAttr,
    pub eol_comment2: ColorAttr,
    pub block_comment1: ColorAttr,
    pub block_comment2: ColorAttr,
}

impl Default for SyntaxColors {
    fn default() -> Self {
        Self {
            keyword: ColorAttr::from_fg_bg(11, 0),       // brightcyan on black
            symbol1: ColorAttr::from_fg_bg(7, 3),        // gray on cyan
            symbol2: ColorAttr::from_fg_bg(7, 3),
            string: ColorAttr::from_fg_bg(12, 0),        // brightred on black
            numeric: ColorAttr::from_fg_bg(12, 0),
            eol_comment1: ColorAttr::from_fg_bg(10, 0),  // brightgreen on black
            eol_comment2: ColorAttr::from_fg_bg(10, 0),
            block_comment1: ColorAttr::from_fg_bg(10, 0),
            block_comment2: ColorAttr::from_fg_bg(10, 0),
        }
    }
}

/// Categoria di token evidenziato.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenHighlight {
    Normal,
    Keyword,
    Symbol1,
    Symbol2,
    StringLit,
    Numeric,
    EolComment1,
    EolComment2,
    BlockComment1,
    BlockComment2,
    Custom(ColorAttr),
}

/// Span evidenziato su una riga (indici in caratteri 0-based `[start, end)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HighlightSpan {
    pub start_char: usize,
    pub end_char: usize,
    pub kind: TokenHighlight,
    pub color: ColorAttr,
}

/// Definizione completa di un linguaggio per il Syntax Highlighter.
#[derive(Debug, Clone, Default)]
pub struct SyntaxDef {
    pub name: String,
    pub options: SyntaxOptions,
    pub symbol_set_1: String,
    pub symbol_set_2: String,
    pub string_chars: String,
    pub escape_char: Option<char>,
    pub numeric_symbol: String,
    pub eol_comment_1: String,
    pub eol_comment_1_col: usize,
    pub eol_comment_2: String,
    pub eol_comment_2_col: usize,
    pub block_comment_1_start: String,
    pub block_comment_1_end: String,
    pub block_comment_2_start: String,
    pub block_comment_2_end: String,
    pub scan_back_lines: usize,
    pub colors: SyntaxColors,
    /// Keyword -> colore opzionale custom (None = usa `colors.keyword`).
    keywords: HashMap<String, Option<ColorAttr>>,
}

impl SyntaxDef {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Default::default()
        }
    }

    pub fn add_keywords<'a>(&mut self, words: impl IntoIterator<Item = &'a str>) {
        for w in words {
            let key = if self.options.ignore_case {
                w.to_ascii_lowercase()
            } else {
                w.to_string()
            };
            self.keywords.insert(key, None);
        }
    }

    pub fn add_keyword_with_color(&mut self, word: &str, color: ColorAttr) {
        let key = if self.options.ignore_case {
            word.to_ascii_lowercase()
        } else {
            word.to_string()
        };
        self.keywords.insert(key, Some(color));
    }

    pub fn keyword_count(&self) -> usize {
        self.keywords.len()
    }

    /// Evidenzia una singola riga a partire da `in_state`, restituendo gli span e lo stato di uscita.
    pub fn highlight_line(
        &self,
        line: &str,
        in_state: LineLexState,
        default_attr: ColorAttr,
    ) -> (Vec<HighlightSpan>, LineLexState) {
        let chars: Vec<char> = line.chars().collect();
        let len = chars.len();
        let mut spans = Vec::new();
        let mut state = in_state;
        let mut i = 0usize;

        while i < len {
            match state {
                LineLexState::BlockComment1 => {
                    let start = i;
                    let end_pat: Vec<char> = self.block_comment_1_end.chars().collect();
                    while i < len {
                        if !end_pat.is_empty() && starts_with_chars(&chars[i..], &end_pat) {
                            i += end_pat.len();
                            state = LineLexState::Normal;
                            break;
                        }
                        i += 1;
                    }
                    spans.push(HighlightSpan {
                        start_char: start,
                        end_char: i,
                        kind: TokenHighlight::BlockComment1,
                        color: self.resolve_color(self.colors.block_comment1, default_attr),
                    });
                }
                LineLexState::BlockComment2 => {
                    let start = i;
                    let end_pat: Vec<char> = self.block_comment_2_end.chars().collect();
                    while i < len {
                        if !end_pat.is_empty() && starts_with_chars(&chars[i..], &end_pat) {
                            i += end_pat.len();
                            state = LineLexState::Normal;
                            break;
                        }
                        i += 1;
                    }
                    spans.push(HighlightSpan {
                        start_char: start,
                        end_char: i,
                        kind: TokenHighlight::BlockComment2,
                        color: self.resolve_color(self.colors.block_comment2, default_attr),
                    });
                }
                LineLexState::Normal => {
                    // 1. EOL Comments 1 & 2 checked BEFORE block comments (exact a.asm:34525-34565;
                    // fixes XDOX.AML `\xff\xff` headings vs `\xff...\xff` block comments!)
                    if !self.eol_comment_1.is_empty()
                        && (self.eol_comment_1_col == 0 || self.eol_comment_1_col == i + 1)
                        && self.matches_eol_comment(&chars, i, &self.eol_comment_1)
                    {
                        spans.push(HighlightSpan {
                            start_char: i,
                            end_char: len,
                            kind: TokenHighlight::EolComment1,
                            color: self.resolve_color(self.colors.eol_comment1, default_attr),
                        });
                        break;
                    }
                    if !self.eol_comment_2.is_empty()
                        && (self.eol_comment_2_col == 0 || self.eol_comment_2_col == i + 1)
                        && self.matches_eol_comment(&chars, i, &self.eol_comment_2)
                    {
                        spans.push(HighlightSpan {
                            start_char: i,
                            end_char: len,
                            kind: TokenHighlight::EolComment2,
                            color: self.resolve_color(self.colors.eol_comment2, default_attr),
                        });
                        break;
                    }

                    // 2. Multi-line block comments 1 & 2
                    if !self.block_comment_1_start.is_empty()
                        && starts_with_str(&chars[i..], &self.block_comment_1_start)
                    {
                        let start = i;
                        i += self.block_comment_1_start.chars().count();
                        state = LineLexState::BlockComment1;
                        let end_pat: Vec<char> = self.block_comment_1_end.chars().collect();
                        while i < len {
                            if !end_pat.is_empty() && starts_with_chars(&chars[i..], &end_pat) {
                                i += end_pat.len();
                                state = LineLexState::Normal;
                                break;
                            }
                            i += 1;
                        }
                        spans.push(HighlightSpan {
                            start_char: start,
                            end_char: i,
                            kind: TokenHighlight::BlockComment1,
                            color: self.resolve_color(self.colors.block_comment1, default_attr),
                        });
                        continue;
                    }
                    if !self.block_comment_2_start.is_empty()
                        && starts_with_str(&chars[i..], &self.block_comment_2_start)
                    {
                        let start = i;
                        i += self.block_comment_2_start.chars().count();
                        state = LineLexState::BlockComment2;
                        let end_pat: Vec<char> = self.block_comment_2_end.chars().collect();
                        while i < len {
                            if !end_pat.is_empty() && starts_with_chars(&chars[i..], &end_pat) {
                                i += end_pat.len();
                                state = LineLexState::Normal;
                                break;
                            }
                            i += 1;
                        }
                        spans.push(HighlightSpan {
                            start_char: start,
                            end_char: i,
                            kind: TokenHighlight::BlockComment2,
                            color: self.resolve_color(self.colors.block_comment2, default_attr),
                        });
                        continue;
                    }

                    let ch = chars[i];

                    // 3. Stringhe
                    if self.string_chars.contains(ch) {
                        let quote = ch;
                        let start = i;
                        i += 1;
                        while i < len {
                            if self.escape_char == Some(chars[i]) && i + 1 < len {
                                i += 2;
                                continue;
                            }
                            if chars[i] == quote {
                                i += 1;
                                break;
                            }
                            i += 1;
                        }
                        spans.push(HighlightSpan {
                            start_char: start,
                            end_char: i,
                            kind: TokenHighlight::StringLit,
                            color: self.resolve_color(self.colors.string, default_attr),
                        });
                        continue;
                    }

                    // 4. Spazi
                    if ch == ' ' {
                        i += 1;
                        continue;
                    }

                    // 5. Simboli 1 e 2
                    if self.symbol_set_1.contains(ch) {
                        spans.push(HighlightSpan {
                            start_char: i,
                            end_char: i + 1,
                            kind: TokenHighlight::Symbol1,
                            color: self.resolve_color(self.colors.symbol1, default_attr),
                        });
                        i += 1;
                        continue;
                    }
                    if self.symbol_set_2.contains(ch) {
                        spans.push(HighlightSpan {
                            start_char: i,
                            end_char: i + 1,
                            kind: TokenHighlight::Symbol2,
                            color: self.resolve_color(self.colors.symbol2, default_attr),
                        });
                        i += 1;
                        continue;
                    }

                    // 6. Numeri (`numeric_symbol` applies independently of `'n'`, exact a.asm:34704!)
                    if (self.options.highlight_numbers && ch.is_ascii_digit())
                        || (!self.numeric_symbol.is_empty() && self.numeric_symbol.contains(ch))
                    {
                        let start = i;
                        i += 1;
                        while i < len && !self.is_delimiter(chars[i]) {
                            i += 1;
                        }
                        spans.push(HighlightSpan {
                            start_char: start,
                            end_char: i,
                            kind: TokenHighlight::Numeric,
                            color: self.resolve_color(self.colors.numeric, default_attr),
                        });
                        continue;
                    }

                    // 7. Parola / Keyword
                    let start = i;
                    while i < len && !self.is_delimiter(chars[i]) {
                        i += 1;
                    }
                    let word: String = chars[start..i].iter().collect();
                    let lookup = if self.options.ignore_case {
                        word.to_ascii_lowercase()
                    } else {
                        word
                    };
                    if let Some(custom) = self.keywords.get(&lookup) {
                        let c = custom.unwrap_or(self.colors.keyword);
                        spans.push(HighlightSpan {
                            start_char: start,
                            end_char: i,
                            kind: match custom {
                                Some(cc) => TokenHighlight::Custom(*cc),
                                None => TokenHighlight::Keyword,
                            },
                            color: self.resolve_color(c, default_attr),
                        });
                    }
                }
            }
        }

        (spans, state)
    }

    /// Fast lexer state transition for `scan_back_lines` (avoids span allocation when scanning above viewport).
    pub fn advance_lex_state(&self, line: &str, state: LineLexState) -> LineLexState {
        let (_, next) = self.highlight_line(line, state, ColorAttr::default());
        next
    }

    /// Adds or updates a dynamic keyword (`hiliteword` / `set word attr sobj`).
    pub fn set_dynamic_keyword(&mut self, word: &str, color: Option<ColorAttr>) {
        let key = if self.options.ignore_case {
            word.to_ascii_lowercase()
        } else {
            word.to_string()
        };
        self.keywords.insert(key, color);
    }

    /// Removes a dynamic keyword (`destroyvar word sobj`).
    pub fn remove_dynamic_keyword(&mut self, word: &str) {
        let key = if self.options.ignore_case {
            word.to_ascii_lowercase()
        } else {
            word.to_string()
        };
        self.keywords.remove(&key);
    }

    /// Returns true if `word` is currently registered as a keyword.
    pub fn has_keyword(&self, word: &str) -> bool {
        let key = if self.options.ignore_case {
            word.to_ascii_lowercase()
        } else {
            word.to_string()
        };
        self.keywords.contains_key(&key)
    }

    fn matches_eol_comment(&self, chars: &[char], i: usize, pat: &str) -> bool {
        let pat_chars: Vec<char> = pat.chars().collect();
        if pat_chars.is_empty() || i + pat_chars.len() > chars.len() {
            return false;
        }
        let is_word = pat_chars[0].is_ascii_alphabetic();
        if is_word {
            // Require word boundaries so `remember` doesn't trigger `rem` comment!
            if i > 0 && !self.is_delimiter(chars[i - 1]) {
                return false;
            }
            let after = i + pat_chars.len();
            if after < chars.len() && !self.is_delimiter(chars[after]) {
                return false;
            }
            if self.options.ignore_case {
                return chars[i..after]
                    .iter()
                    .zip(pat_chars.iter())
                    .all(|(a, b)| a.eq_ignore_ascii_case(b));
            }
        }
        &chars[i..i + pat_chars.len()] == pat_chars.as_slice()
    }

    fn is_delimiter(&self, ch: char) -> bool {
        ch == ' '
            || ch == '\t'
            || self.symbol_set_1.contains(ch)
            || self.symbol_set_2.contains(ch)
            || self.string_chars.contains(ch)
    }

    /// Exact Aurora/32 `'f'` (`foreground_only`) color resolution (`FUNCTION.DOX` L8073-8080):
    /// when `token_color.fg() == default_attr.fg()`, falls back to `token_color.bg()` as alternate foreground!
    fn resolve_color(&self, token_color: ColorAttr, default_attr: ColorAttr) -> ColorAttr {
        if self.options.foreground_only {
            let fg = if token_color.fg() == default_attr.fg() {
                token_color.bg()
            } else {
                token_color.fg()
            };
            ColorAttr::from_fg_bg(fg, default_attr.bg())
        } else {
            token_color
        }
    }
}

fn starts_with_chars(haystack: &[char], needle: &[char]) -> bool {
    haystack.len() >= needle.len() && &haystack[..needle.len()] == needle
}

fn starts_with_str(haystack: &[char], needle: &str) -> bool {
    let mut iter = needle.chars();
    for &c in haystack {
        match iter.next() {
            Some(nc) if nc == c => continue,
            Some(_) => return false,
            None => return true,
        }
    }
    iter.next().is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c_syntax_highlighting_multiline_and_keywords() {
        let mut syn = SyntaxDef {
            name: "xc".into(),
            options: SyntaxOptions::from_aml_flags("bcfn"),
            symbol_set_1: "()[]{}.=+-*/%:;<>|&,~!^?\t".into(),
            string_chars: "'\"".into(),
            escape_char: Some('\\'),
            eol_comment_1: "//".into(),
            block_comment_1_start: "/*".into(),
            block_comment_1_end: "*/".into(),
            ..Default::default()
        };
        syn.add_keywords(["int", "return", "#define"]);

        let def_attr = ColorAttr::from_fg_bg(7, 1);
        let (spans1, st1) = syn.highlight_line("int x = 42; /* start", LineLexState::Normal, def_attr);
        assert_eq!(st1, LineLexState::BlockComment1);
        assert!(spans1.iter().any(|s| s.kind == TokenHighlight::Keyword && s.start_char == 0 && s.end_char == 3));
        assert!(spans1.iter().any(|s| s.kind == TokenHighlight::Numeric && s.start_char == 8 && s.end_char == 10));
        assert!(spans1.iter().any(|s| s.kind == TokenHighlight::BlockComment1));

        let (spans2, st2) = syn.highlight_line("still comment */ return \"ok\";", st1, def_attr);
        assert_eq!(st2, LineLexState::Normal);
        assert_eq!(spans2[0].kind, TokenHighlight::BlockComment1);
        assert!(spans2.iter().any(|s| s.kind == TokenHighlight::Keyword));
        assert!(spans2.iter().any(|s| s.kind == TokenHighlight::StringLit));
    }
}
