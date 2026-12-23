// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Motore Regular Expression per il dialetto di Aurora/32 (`DOC/REGEXP.DOX`).
//!
//! Caratteristiche fedeli ad Aurora/32:
//! - `^` / `$`: inizio e fine riga (o limiti del blocco marcato con opzione `'b'`).
//! - `.`: qualsiasi carattere singolo.
//! - `[...]`, `[a-z]`, `[~...]`: classi e classi negate (**sempre case-sensitive**).
//! - `?`: 0 o 1 occorrenza.
//! - `|`: alternanza con precedenza **locale all'atomo** (`thes|me` matcha `these`/`theme`).
//! - `*`, `+`: chiusura **minima** (lazy).
//! - `@`, `#`: chiusura **massima** (greedy).
//! - `{ ... }`: raggruppamento e capture tag (`\1`..`\9`, `\0` = intero match).
//! - `\a`, `\b`, `\f`, `\n`, `\r`, `\t`, `\v`, `\xHH`, `\\` e escape letterali.

mod engine;
mod parser;

use aurora_core::Result;
use engine::{Inst, char_eq_ignore_case, compile_expr, match_at};
use parser::{hex_val, parse};

/// Opzioni di ricerca compatibili con `find`, `replace`, `pos`, `parse` di Aurora.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SearchOptions {
    /// `'i'` — ignora maiuscole/minuscole (tranne nelle classi `[...]`).
    pub ignore_case: bool,
    /// `'w'` — solo parole intere (whole word).
    pub whole_word: bool,
    /// `'x'` — interpreta il pattern come Regular Expression Aurora.
    pub regexp: bool,
    /// `'r'` — ricerca all'indietro (reverse).
    pub reverse: bool,
}

impl SearchOptions {
    /// Parsa una stringa di opzioni AML (es. `"ix"`, `"irw"`, `"x"`).
    pub fn from_aml_flags(flags: &str) -> Self {
        let mut opt = Self::default();
        for ch in flags.chars() {
            match ch.to_ascii_lowercase() {
                'i' => opt.ignore_case = true,
                'w' => opt.whole_word = true,
                'x' => opt.regexp = true,
                'r' => opt.reverse = true,
                _ => {}
            }
        }
        opt
    }
}

/// Risultato di un match su una riga/stringa (indici in caratteri 0-based e byte offset).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    /// Indice carattere di inizio (0-based).
    pub start_char: usize,
    /// Indice carattere di fine esclusivo (0-based).
    pub end_char: usize,
    /// Byte offset di inizio nella `&str` sorgente.
    pub start_byte: usize,
    /// Byte offset di fine esclusivo nella `&str` sorgente.
    pub end_byte: usize,
    /// Gruppi catturati: indice 0 = intero match, indici 1..=9 = `{...}` tags (come byte range).
    pub captures: [Option<(usize, usize)>; 10],
}

impl Match {
    pub fn as_str<'a>(&self, haystack: &'a str) -> &'a str {
        &haystack[self.start_byte..self.end_byte]
    }

    pub fn group<'a>(&self, haystack: &'a str, idx: usize) -> Option<&'a str> {
        let (s, e) = (*self.captures.get(idx)?)?;
        Some(&haystack[s..e])
    }

    /// Espande un pattern di sostituzione Aurora (`\0`, `\1`..`\9`, `\\`, `\n`, `\t`, `\xHH`, ecc.).
    pub fn expand_replacement(&self, haystack: &str, replacement: &str) -> String {
        expand_replacement(haystack, self, replacement)
    }
}

/// Espressione regolare Aurora compilata.
#[derive(Debug, Clone)]
pub struct AuroraRegex {
    code: Vec<Inst>,
    group_count: usize,
}

impl AuroraRegex {
    pub fn compile(pattern: &str) -> Result<Self> {
        let parsed = parse(pattern)?;
        let code = compile_expr(&parsed.expr);
        Ok(Self {
            code,
            group_count: parsed.group_count,
        })
    }

    pub fn group_count(&self) -> usize {
        self.group_count
    }

    /// Cerca la prima occorrenza da `from_char` in avanti (entro i limiti opzionali `[bound_start, bound_end]`).
    pub fn find_in_bounds(
        &self,
        haystack: &str,
        from_char: usize,
        bound_start: usize,
        bound_end: Option<usize>,
        options: SearchOptions,
    ) -> Option<Match> {
        let (chars, byte_offsets) = index_chars(haystack);
        let len = chars.len();
        let b_start = bound_start.min(len);
        let b_end = bound_end.unwrap_or(len).min(len).max(b_start);

        if options.reverse {
            // In ricerca inversa, scansiona da sinistra a destra entro `start_limit`
            // e restituisce l'ultimo match non sovrapposto (es. `[a-z]#` su "foo bar baz" -> "baz").
            let start_limit = from_char.min(b_end);
            let mut last_match: Option<Match> = None;
            let mut pos = b_start;
            while pos <= start_limit {
                if let Some(raw) =
                    match_at(&self.code, &chars, pos, b_start, b_end, options.ignore_case)
                {
                    if raw.start <= start_limit
                        && (!options.whole_word || is_whole_word(&chars, raw.start, raw.end))
                    {
                        let next_pos = if raw.end > pos { raw.end } else { pos + 1 };
                        last_match = Some(raw_to_match(raw, &byte_offsets));
                        pos = next_pos;
                        continue;
                    }
                }
                pos += 1;
            }
            last_match
        } else {
            let start_from = from_char.max(b_start);
            if start_from > b_end {
                return None;
            }
            for pos in start_from..=b_end {
                if let Some(raw) =
                    match_at(&self.code, &chars, pos, b_start, b_end, options.ignore_case)
                {
                    if !options.whole_word || is_whole_word(&chars, raw.start, raw.end) {
                        return Some(raw_to_match(raw, &byte_offsets));
                    }
                }
            }
            None
        }
    }

    /// Scorciatoia per cercare su tutta la stringa da inizio (o da fine se `options.reverse`).
    pub fn find(&self, haystack: &str, options: SearchOptions) -> Option<Match> {
        let from = if options.reverse {
            haystack.chars().count()
        } else {
            0
        };
        self.find_in_bounds(haystack, from, 0, None, options)
    }
}

/// Ricerca unificata (letterale o RegExp a seconda di `options.regexp`).
pub fn search_str(
    haystack: &str,
    needle: &str,
    from_char: usize,
    bound_start: usize,
    bound_end: Option<usize>,
    options: SearchOptions,
) -> Result<Option<Match>> {
    if options.regexp {
        let re = AuroraRegex::compile(needle)?;
        return Ok(re.find_in_bounds(haystack, from_char, bound_start, bound_end, options));
    }
    Ok(find_literal_in_bounds(
        haystack,
        needle,
        from_char,
        bound_start,
        bound_end,
        options,
    ))
}

/// Ricerca letterale con supporto `ignore_case`, `whole_word`, `reverse` e bounds.
pub fn find_literal_in_bounds(
    haystack: &str,
    needle: &str,
    from_char: usize,
    bound_start: usize,
    bound_end: Option<usize>,
    options: SearchOptions,
) -> Option<Match> {
    let (chars, byte_offsets) = index_chars(haystack);
    let n_chars: Vec<char> = needle.chars().collect();
    let len = chars.len();
    let b_start = bound_start.min(len);
    let b_end = bound_end.unwrap_or(len).min(len).max(b_start);
    let n_len = n_chars.len();

    if n_len > b_end - b_start {
        return None;
    }

    let max_start = b_end - n_len;
    let check_at = |pos: usize| -> bool {
        for i in 0..n_len {
            let ok = if options.ignore_case {
                char_eq_ignore_case(chars[pos + i], n_chars[i])
            } else {
                chars[pos + i] == n_chars[i]
            };
            if !ok {
                return false;
            }
        }
        !options.whole_word || is_whole_word(&chars, pos, pos + n_len)
    };

    let found_pos = if options.reverse {
        let start_limit = from_char.min(max_start);
        if start_limit < b_start {
            return None;
        }
        (b_start..=start_limit).rev().find(|&pos| check_at(pos))
    } else {
        let start_from = from_char.max(b_start);
        if start_from > max_start {
            return None;
        }
        (start_from..=max_start).find(|&pos| check_at(pos))
    }?;

    let end_char = found_pos + n_len;
    let start_byte = byte_offsets[found_pos];
    let end_byte = byte_offsets[end_char];
    let mut captures = [None; 10];
    captures[0] = Some((start_byte, end_byte));
    Some(Match {
        start_char: found_pos,
        end_char,
        start_byte,
        end_byte,
        captures,
    })
}

/// Espande un pattern di sostituzione Aurora (`\0`, `\1`..`\9`, `\\`, `\n`, `\r`, `\t`, `\xHH`, ecc.).
pub fn expand_replacement(haystack: &str, m: &Match, replacement: &str) -> String {
    let mut out = String::with_capacity(replacement.len());
    let chars: Vec<char> = replacement.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\\' && i + 1 < chars.len() {
            i += 1;
            match chars[i] {
                '0'..='9' => {
                    let idx = (chars[i] as u8 - b'0') as usize;
                    if let Some(s) = m.group(haystack, idx) {
                        out.push_str(s);
                    }
                }
                'a' => out.push('\x07'),
                'b' => out.push('\x08'),
                'f' => out.push('\x0C'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                'v' => out.push('\x0B'),
                'x' | 'X' if i + 2 < chars.len() => {
                    if let (Some(a), Some(b)) = (hex_val(chars[i + 1]), hex_val(chars[i + 2])) {
                        out.push(char::from((a << 4) | b));
                        i += 2;
                    } else {
                        out.push(chars[i]);
                    }
                }
                other => out.push(other),
            }
        } else {
            out.push(chars[i]);
        }
        i += 1;
    }
    out
}

fn index_chars(s: &str) -> (Vec<char>, Vec<usize>) {
    let mut chars = Vec::new();
    let mut offsets = Vec::new();
    for (idx, ch) in s.char_indices() {
        chars.push(ch);
        offsets.push(idx);
    }
    offsets.push(s.len());
    (chars, offsets)
}

fn raw_to_match(raw: engine::RawMatch, offsets: &[usize]) -> Match {
    let mut captures = [None; 10];
    for i in 0..10 {
        if let Some((cs, ce)) = raw.groups[i] {
            captures[i] = Some((offsets[cs], offsets[ce]));
        }
    }
    Match {
        start_char: raw.start,
        end_char: raw.end,
        start_byte: offsets[raw.start],
        end_byte: offsets[raw.end],
        captures,
    }
}

#[inline]
fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

fn is_whole_word(chars: &[char], start: usize, end: usize) -> bool {
    let left_ok = start == 0 || !is_word_char(chars[start - 1]);
    let right_ok = end >= chars.len() || !is_word_char(chars[end]);
    left_ok && right_ok
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rx(pat: &str) -> AuroraRegex {
        AuroraRegex::compile(pat).expect("valid aurora regex")
    }

    #[test]
    fn anchors_and_dot() {
        let opt = SearchOptions { regexp: true, ..Default::default() };
        assert_eq!(rx("^apples").find("apples and oranges", opt).unwrap().as_str("apples and oranges"), "apples");
        assert!(rx("^apples").find("  apples", opt).is_none());
        assert_eq!(rx("oranges$").find("apples and oranges", opt).unwrap().as_str("apples and oranges"), "oranges");
        assert_eq!(rx("t.o").find("two", opt).unwrap().as_str("two"), "two");
        assert!(rx("t.o").find("true", opt).is_none());
    }

    #[test]
    fn char_classes_negation_and_case_sensitivity() {
        let opt_ci = SearchOptions { regexp: true, ignore_case: true, ..Default::default() };
        // In Aurora `[...]` è SEMPRE case-sensitive anche con opzione 'i'!
        assert!(rx("[a-z]").find("ABC", opt_ci).is_none());
        assert_eq!(rx("[a-z]").find("ABc", opt_ci).unwrap().as_str("ABc"), "c");
        assert_eq!(rx("[~0-9]").find("123x45", opt_ci).unwrap().as_str("123x45"), "x");
        assert_eq!(rx("[-+0-9]").find("abc-5", opt_ci).unwrap().as_str("abc-5"), "-");
    }

    #[test]
    fn local_alternation_precedence_from_regexp_dox() {
        let opt = SearchOptions { regexp: true, ..Default::default() };
        // `the|in` matcha "then" o "thin", NON "the" o "in"!
        assert_eq!(rx("the|in").find("thin", opt).unwrap().as_str("thin"), "thin");
        assert_eq!(rx("the|in").find("then", opt).unwrap().as_str("then"), "then");
        assert!(rx("the|in").find("the", opt).is_none());
        assert!(rx("the|in").find("in", opt).is_none());

        // `thes|m|r| e` matcha these, theme, there, "the e"
        let r = rx("thes|m|r| e");
        for s in ["these", "theme", "there", "the e"] {
            assert_eq!(r.find(s, opt).unwrap().as_str(s), s);
        }

        // `{apples}|{oranges}|{bananas}`
        let fruit = rx("{apples}|{oranges}|{bananas}");
        assert_eq!(fruit.find("I like oranges!", opt).unwrap().as_str("I like oranges!"), "oranges");
    }

    #[test]
    fn lazy_vs_greedy_closures_from_regexp_dox() {
        let opt = SearchOptions { regexp: true, ..Default::default() };
        // `*` è chiusura MINIMA: `ab*b` su "abbbbbbb" -> "ab"
        assert_eq!(rx("ab*b").find("abbbbbbb", opt).unwrap().as_str("abbbbbbb"), "ab");
        // `@` è chiusura MASSIMA: `ab@b` su "abbbbbbb" -> "abbbbbbb"
        assert_eq!(rx("ab@b").find("abbbbbbb", opt).unwrap().as_str("abbbbbbb"), "abbbbbbb");
        // `+` è 1+ minima, `#` è 1+ massima
        assert_eq!(rx("ab+b").find("abbbbbbb", opt).unwrap().as_str("abbbbbbb"), "abb");
        assert_eq!(rx("[a-zA-Z]#").find("123hello456", opt).unwrap().as_str("123hello456"), "hello");
        assert_eq!(rx("string2#").find("string222!", opt).unwrap().as_str("string222!"), "string222");
    }

    #[test]
    fn groups_tags_and_replacements_from_regexp_dox() {
        let opt = SearchOptions { regexp: true, ..Default::default() };
        let s = "hello   world";
        let m = rx("{[a-zA-Z]#} +{[a-zA-Z]#}").find(s, opt).unwrap();
        assert_eq!(m.group(s, 1), Some("hello"));
        assert_eq!(m.group(s, 2), Some("world"));
        assert_eq!(m.expand_replacement(s, r"\2 and \1"), "world and hello");

        // `"{.*}"` -> `'\1'`
        let q = r#"say "hi" now"#;
        let mq = rx(r#""{.*}""#).find(q, opt).unwrap();
        assert_eq!(mq.expand_replacement(q, r"'\1'"), "'hi'");

        // `\0` intera occorrenza + `\\` letterale
        let line = "abc";
        let m0 = rx("^.+$").find(line, opt).unwrap();
        assert_eq!(m0.expand_replacement(line, r"(\0)\\"), r"(abc)\");
    }

    #[test]
    fn escapes_and_hex() {
        let opt = SearchOptions { regexp: true, ..Default::default() };
        assert!(rx(r"\t\t").find("a\t\tb", opt).is_some());
        assert_eq!(rx(r"\x00|\r").find("a\rb", opt).unwrap().as_str("a\rb"), "\r");
        assert_eq!(rx(r"c:\\file\.?txt").find(r"c:\file.txt", opt).unwrap().as_str(r"c:\file.txt"), r"c:\file.txt");
    }

    #[test]
    fn bounded_mark_search_and_reverse_and_whole_word() {
        let opt = SearchOptions { regexp: true, ..Default::default() };
        // `^` e `$` ancorano ai limiti del blocco [3, 8]
        let s = "xx_hello_yy";
        let m = rx("^hello$").find_in_bounds(s, 3, 3, Some(8), opt).unwrap();
        assert_eq!(m.as_str(s), "hello");

        // Ricerca inversa
        let rev = SearchOptions { regexp: true, reverse: true, ..Default::default() };
        let mrev = rx("[a-z]#").find("foo bar baz", rev).unwrap();
        assert_eq!(mrev.as_str("foo bar baz"), "baz");

        // Whole word
        let ww = SearchOptions::from_aml_flags("iw");
        let ml = search_str("foobar bar baz", "BAR", 0, 0, None, ww).unwrap().unwrap();
        assert_eq!(ml.start_char, 7);
        assert_eq!(ml.as_str("foobar bar baz"), "bar");
    }

    #[test]
    fn nested_groups_trailing_ws_and_empty_loop_safety() {
        let opt = SearchOptions { regexp: true, ..Default::default() };
        // Esempio esatto da REGEXP.DOX: `{{ab}|{xy}}#`
        let r = rx("{{ab}|{xy}}#");
        let m = r.find("zz abxyab zz", opt).unwrap();
        assert_eq!(m.as_str("zz abxyab zz"), "abxyab");

        // Esempio reale da TRIMLINE.AML: `{ |\x09}+$`
        let ws = rx(r"{ |\x09}+$");
        let line = "hello \t  ";
        let mw = ws.find(line, opt).unwrap();
        assert_eq!(mw.as_str(line), " \t  ");

        // Protezione contro loop infiniti su sub-espressioni che consumano 0 caratteri
        let empty = rx("{a*}@");
        assert!(empty.find("aaa", opt).is_some());
    }
}
