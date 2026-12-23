// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Parser per il dialetto Regular Expression di Aurora/32 (`DOC/REGEXP.DOX`).
//!
//! Precedenza esatta di Aurora (dalla più alta alla più bassa):
//! 1. Atomo: letterale, `.`, `[...]`, `[~...]`, `{ expr }`, `^`, `$`
//! 2. Quantificatore: `?`, `*` (lazy), `+` (lazy), `@` (greedy), `#` (greedy)
//! 3. Alternanza: `|` (lega più stretto della concatenazione: `thes|me` = `the(s|m)e`)
//! 4. Concatenazione: sequenza di rami

use aurora_core::{AuroraError, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClassItem {
    Single(char),
    Range(char, char),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CharClass {
    pub negated: bool,
    pub items: Vec<ClassItem>,
}

impl CharClass {
    /// Le classi di caratteri in Aurora sono SEMPRE case-sensitive (anche con opzione `'i'`).
    pub fn matches(&self, ch: char) -> bool {
        let found = self.items.iter().any(|item| match *item {
            ClassItem::Single(c) => ch == c,
            ClassItem::Range(a, b) => ch >= a && ch <= b,
        });
        if self.negated { !found } else { found }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuantKind {
    /// `?` — 0 o 1 (greedy)
    Optional,
    /// `*` — 0 o più, chiusura minima (lazy)
    ZeroOrMoreLazy,
    /// `+` — 1 o più, chiusura minima (lazy)
    OneOrMoreLazy,
    /// `@` — 0 o più, chiusura massima (greedy)
    ZeroOrMoreGreedy,
    /// `#` — 1 o più, chiusura massima (greedy)
    OneOrMoreGreedy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    Empty,
    AnchorStart,
    AnchorEnd,
    AnyChar,
    Literal(char),
    Class(CharClass),
    Group { index: usize, inner: Box<Expr> },
    Repeat { inner: Box<Expr>, kind: QuantKind },
    Alt(Vec<Expr>),
    Concat(Vec<Expr>),
}

pub struct ParsedPattern {
    pub expr: Expr,
    pub group_count: usize,
}

pub fn parse(pattern: &str) -> Result<ParsedPattern> {
    let mut p = Parser {
        chars: pattern.chars().collect(),
        pos: 0,
        next_group: 1,
    };
    let expr = p.parse_concat(false)?;
    if p.pos < p.chars.len() {
        return Err(AuroraError::InvalidArg(format!(
            "Unexpected character '{}' at position {} in regex",
            p.chars[p.pos], p.pos
        )));
    }
    Ok(ParsedPattern {
        expr,
        group_count: p.next_group - 1,
    })
}

struct Parser {
    chars: Vec<char>,
    pos: usize,
    next_group: usize,
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.chars.get(self.pos).copied()?;
        self.pos += 1;
        Some(ch)
    }

    fn parse_concat(&mut self, in_group: bool) -> Result<Expr> {
        let mut items = Vec::new();
        while let Some(ch) = self.peek() {
            if in_group && ch == '}' {
                break;
            }
            items.push(self.parse_alt(in_group)?);
        }
        Ok(match items.len() {
            0 => Expr::Empty,
            1 => items.pop().unwrap(),
            _ => Expr::Concat(items),
        })
    }

    fn parse_alt(&mut self, in_group: bool) -> Result<Expr> {
        let first = self.parse_quantified(in_group)?;
        if self.peek() != Some('|') {
            return Ok(first);
        }
        let mut branches = vec![first];
        while self.peek() == Some('|') {
            self.bump();
            if self.peek().is_none() || (in_group && self.peek() == Some('}')) {
                branches.push(Expr::Empty);
            } else {
                branches.push(self.parse_quantified(in_group)?);
            }
        }
        Ok(Expr::Alt(branches))
    }

    fn parse_quantified(&mut self, in_group: bool) -> Result<Expr> {
        let mut node = self.parse_atom(in_group)?;
        while let Some(q) = self.peek().and_then(quant_from_char) {
            self.bump();
            node = Expr::Repeat {
                inner: Box::new(node),
                kind: q,
            };
        }
        Ok(node)
    }

    fn parse_atom(&mut self, _in_group: bool) -> Result<Expr> {
        let ch = match self.bump() {
            Some(c) => c,
            None => return Ok(Expr::Empty),
        };
        match ch {
            '^' => Ok(Expr::AnchorStart),
            '$' => Ok(Expr::AnchorEnd),
            '.' => Ok(Expr::AnyChar),
            '\\' => Ok(Expr::Literal(self.parse_escape()?)),
            '[' => Ok(Expr::Class(self.parse_class()?)),
            '{' => {
                let idx = self.next_group;
                self.next_group += 1;
                let inner = self.parse_concat(true)?;
                if self.bump() != Some('}') {
                    return Err(AuroraError::InvalidArg(
                        "Unclosed '{' group in Aurora regex".into(),
                    ));
                }
                Ok(Expr::Group {
                    index: idx,
                    inner: Box::new(inner),
                })
            }
            other => Ok(Expr::Literal(other)),
        }
    }

    fn parse_escape(&mut self) -> Result<char> {
        let Some(c) = self.bump() else {
            return Ok('\\');
        };
        Ok(match c {
            'a' => '\x07',
            'b' => '\x08',
            'f' => '\x0C',
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            'v' => '\x0B',
            'x' | 'X' => {
                let h1 = self.bump().ok_or_else(|| {
                    AuroraError::InvalidArg("Incomplete \\xHH escape in regex".into())
                })?;
                let h2 = self.bump().ok_or_else(|| {
                    AuroraError::InvalidArg("Incomplete \\xHH escape in regex".into())
                })?;
                let val = hex_val(h1)
                    .and_then(|a| hex_val(h2).map(|b| (a << 4) | b))
                    .ok_or_else(|| {
                        AuroraError::InvalidArg(format!("Invalid hex escape \\x{h1}{h2}"))
                    })?;
                char::from(val)
            }
            other => other,
        })
    }

    fn parse_class(&mut self) -> Result<CharClass> {
        let negated = if self.peek() == Some('~') {
            self.bump();
            true
        } else {
            false
        };

        let mut items = Vec::new();
        let mut first = true;

        loop {
            let Some(ch) = self.peek() else {
                return Err(AuroraError::InvalidArg(
                    "Unclosed '[' character class in Aurora regex".into(),
                ));
            };
            if ch == ']' && !first {
                self.bump();
                break;
            }
            first = false;

            let start = self.parse_class_char()?;
            // Controlla intervallo `a-b` solo se `-` non è subito seguito da `]`.
            if self.peek() == Some('-') && self.chars.get(self.pos + 1).copied() != Some(']') {
                self.bump(); // consuma '-'
                let end = self.parse_class_char()?;
                let (lo, hi) = if start <= end { (start, end) } else { (end, start) };
                items.push(ClassItem::Range(lo, hi));
            } else {
                items.push(ClassItem::Single(start));
            }
        }

        Ok(CharClass { negated, items })
    }

    fn parse_class_char(&mut self) -> Result<char> {
        match self.bump() {
            Some('\\') => self.parse_escape(),
            Some(c) => Ok(c),
            None => Err(AuroraError::InvalidArg(
                "Unexpected end inside character class".into(),
            )),
        }
    }
}

fn quant_from_char(ch: char) -> Option<QuantKind> {
    match ch {
        '?' => Some(QuantKind::Optional),
        '*' => Some(QuantKind::ZeroOrMoreLazy),
        '+' => Some(QuantKind::OneOrMoreLazy),
        '@' => Some(QuantKind::ZeroOrMoreGreedy),
        '#' => Some(QuantKind::OneOrMoreGreedy),
        _ => None,
    }
}

pub(crate) fn hex_val(ch: char) -> Option<u8> {
    match ch {
        '0'..='9' => Some(ch as u8 - b'0'),
        'a'..='f' => Some(ch as u8 - b'a' + 10),
        'A'..='F' => Some(ch as u8 - b'A' + 10),
        _ => None,
    }
}
