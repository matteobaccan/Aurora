// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Lexer per Aurora Macro Language (AML).
//! Supporta sorgenti UTF-8 e legacy CP437, commenti `//` e `/* */`, interi dec/hex (`0x..` e `..h`),
//! stringhe `'...'`/`"..."` con escape, nomi evento/tasto `<ctrl f10>`, direttive `#if`/`#exec`.

use aurora_core::{AuroraError, Result, decode_cp437};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Span {
    pub line: usize,
    pub col: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Keyword {
    And,
    Break,
    By,
    Case,
    Constant,
    Databuf,
    Do,
    Downto,
    Else,
    ElseIf,
    End,
    EndCase,
    EndDatabuf,
    EndDefine,
    EndEvent,
    EndFor,
    EndFunction,
    EndIf,
    EndKey,
    EndLibrary,
    EndLoop,
    EndMenu,
    EndMenuBar,
    EndWhile,
    Event,
    For,
    Forward,
    Function,
    If,
    IfQ,
    Include,
    Item,
    Key,
    KeywordStmt,
    Length,
    Library,
    Loop,
    Menu,
    MenuBar,
    Mod,
    Not,
    Object,
    Or,
    Otherwise,
    Private,
    Public,
    Ref,
    Repeat,
    Return,
    Shl,
    Shr,
    Step,
    Then,
    Times,
    To,
    Until,
    Var,
    When,
    While,
    // Preprocessore
    HashIf,
    HashElseIf,
    HashElse,
    HashEnd,
    HashExec,
    HashEndExec,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    Newline,
    Eof,
    Int(i32),
    Str(String),
    Ident(String),
    Kw(Keyword),
    /// Evento o tasto tra parentesi angolari, es. `<ctrl f10>`, `<lbutton>`, `<paint>` (normalizzato lowercase).
    EventName(String),
    // Operatori e punteggiatura
    Plus,
    Minus,
    Star,
    Slash,
    Amp,
    Pipe,
    Caret,
    Tilde,
    Eq,
    EqEq,
    NotEq,
    Lt,
    Le,
    Gt,
    Ge,
    Dot,
    DotDot,
    Colon,
    Comma,
    Semi,
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    /// Token grezzo usato solo dentro `keyword ...` (es. `#define`, `@foo`).
    HashIdent(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

/// Decodifica i byte di un file `.AML` (UTF-8 se valido, altrimenti CP437).
pub fn decode_aml_source(bytes: &[u8]) -> String {
    let slice = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    // Rimuove eventuale carattere DOS EOF (0x1A) finale.
    let slice = slice.strip_suffix(&[0x1A]).unwrap_or(slice);
    match std::str::from_utf8(slice) {
        Ok(s) => s.to_string(),
        Err(_) => decode_cp437(slice),
    }
}

pub fn tokenize(file: &str, src: &str) -> Result<Vec<Token>> {
    let mut lx = Lexer {
        file,
        chars: src.chars().collect(),
        pos: 0,
        line: 1,
        col: 1,
        prev_was_key_or_event_or_fn: false,
    };
    lx.run()
}

struct Lexer<'a> {
    file: &'a str,
    chars: Vec<char>,
    pos: usize,
    line: usize,
    col: usize,
    prev_was_key_or_event_or_fn: bool,
}

impl<'a> Lexer<'a> {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn peek_at(&self, offset: usize) -> Option<char> {
        self.chars.get(self.pos + offset).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.chars.get(self.pos).copied()?;
        self.pos += 1;
        if ch == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(ch)
    }

    fn span(&self) -> Span {
        Span {
            line: self.line,
            col: self.col,
        }
    }

    fn err(&self, span: Span, msg: impl Into<String>) -> AuroraError {
        AuroraError::Syntax {
            file: self.file.to_string(),
            line: span.line,
            col: span.col,
            message: msg.into(),
        }
    }

    fn run(&mut self) -> Result<Vec<Token>> {
        let mut out = Vec::new();
        while let Some(ch) = self.peek() {
            match ch {
                ' ' | '\t' | '\x0C' | '\x0B' => {
                    self.bump();
                }
                '\r' => {
                    let sp = self.span();
                    self.bump();
                    if self.peek() == Some('\n') {
                        self.bump();
                    }
                    out.push(Token { kind: TokenKind::Newline, span: sp });
                    self.prev_was_key_or_event_or_fn = false;
                }
                '\n' => {
                    let sp = self.span();
                    self.bump();
                    out.push(Token { kind: TokenKind::Newline, span: sp });
                    self.prev_was_key_or_event_or_fn = false;
                }
                // Continuazione di riga con `\` seguito da newline
                '\\' if matches!(self.peek_at(1), Some('\r') | Some('\n')) => {
                    self.bump();
                    if self.peek() == Some('\r') {
                        self.bump();
                    }
                    if self.peek() == Some('\n') {
                        self.bump();
                    }
                }
                '/' if self.peek_at(1) == Some('/') => {
                    while let Some(c) = self.peek() {
                        if c == '\n' || c == '\r' {
                            break;
                        }
                        self.bump();
                    }
                }
                '/' if self.peek_at(1) == Some('*') => {
                    self.bump();
                    self.bump();
                    while let Some(c) = self.peek() {
                        if c == '*' && self.peek_at(1) == Some('/') {
                            self.bump();
                            self.bump();
                            break;
                        }
                        self.bump();
                    }
                }
                '\'' | '"' => {
                    let sp = self.span();
                    let s = self.lex_string(ch)?;
                    out.push(Token { kind: TokenKind::Str(s), span: sp });
                    self.prev_was_key_or_event_or_fn = false;
                }
                '<' => {
                    let sp = self.span();
                    if let Some(ev) = self.try_lex_event_name() {
                        out.push(Token { kind: TokenKind::EventName(ev), span: sp });
                        // Mantieni il flag attivo per sequenze multi-tasto come `key <ctrl k><q>`!
                    } else {
                        self.bump();
                        let kind = match self.peek() {
                            Some('=') => {
                                self.bump();
                                TokenKind::Le
                            }
                            Some('>') => {
                                self.bump();
                                TokenKind::NotEq
                            }
                            _ => TokenKind::Lt,
                        };
                        out.push(Token { kind, span: sp });
                        self.prev_was_key_or_event_or_fn = false;
                    }
                }
                '#' => {
                    let sp = self.span();
                    self.bump();
                    let mut name = String::from("#");
                    while let Some(c) = self.peek() {
                        if is_ident_cont(c) {
                            name.push(c);
                            self.bump();
                        } else {
                            break;
                        }
                    }
                    let kind = match name.to_ascii_lowercase().as_str() {
                        "#if" => TokenKind::Kw(Keyword::HashIf),
                        "#elseif" => TokenKind::Kw(Keyword::HashElseIf),
                        "#else" => TokenKind::Kw(Keyword::HashElse),
                        "#end" | "#endif" => TokenKind::Kw(Keyword::HashEnd),
                        "#exec" => TokenKind::Kw(Keyword::HashExec),
                        "#endexec" => TokenKind::Kw(Keyword::HashEndExec),
                        _ => TokenKind::HashIdent(name),
                    };
                    out.push(Token { kind, span: sp });
                    self.prev_was_key_or_event_or_fn = false;
                }
                c if c.is_ascii_digit() => {
                    let sp = self.span();
                    let n = self.lex_number(sp)?;
                    out.push(Token { kind: TokenKind::Int(n), span: sp });
                    self.prev_was_key_or_event_or_fn = false;
                }
                c if is_ident_start(c) => {
                    let sp = self.span();
                    let mut id = String::new();
                    while let Some(k) = self.peek() {
                        if is_ident_cont(k) {
                            id.push(k);
                            self.bump();
                        } else {
                            break;
                        }
                    }
                    let kind = match_keyword(&id)
                        .map(TokenKind::Kw)
                        .unwrap_or(TokenKind::Ident(id));
                    self.prev_was_key_or_event_or_fn = matches!(
                        kind,
                        TokenKind::Kw(Keyword::Key | Keyword::Event | Keyword::Function)
                    );
                    out.push(Token { kind, span: sp });
                }
                _ => {
                    let sp = self.span();
                    let c = self.bump().unwrap();
                    let kind = match c {
                        '+' => TokenKind::Plus,
                        '-' => TokenKind::Minus,
                        '*' => TokenKind::Star,
                        '/' => TokenKind::Slash,
                        '&' => TokenKind::Amp,
                        '|' => TokenKind::Pipe,
                        '^' => TokenKind::Caret,
                        '~' => TokenKind::Tilde,
                        ',' => TokenKind::Comma,
                        ';' => TokenKind::Semi,
                        ':' => TokenKind::Colon,
                        '(' => TokenKind::LParen,
                        ')' => TokenKind::RParen,
                        '[' => TokenKind::LBracket,
                        ']' => TokenKind::RBracket,
                        '{' => TokenKind::LBrace,
                        '}' => TokenKind::RBrace,
                        '.' => {
                            if self.peek() == Some('.') {
                                self.bump();
                                TokenKind::DotDot
                            } else {
                                TokenKind::Dot
                            }
                        }
                        '=' => {
                            if self.peek() == Some('=') {
                                self.bump();
                                TokenKind::EqEq
                            } else {
                                TokenKind::Eq
                            }
                        }
                        '>' => {
                            if self.peek() == Some('=') {
                                self.bump();
                                TokenKind::Ge
                            } else {
                                TokenKind::Gt
                            }
                        }
                        other => {
                            // Caratteri speciali usati raramente dentro `keyword ...` (es. `@`, `$`, `!`, `\`)
                            TokenKind::HashIdent(other.to_string())
                        }
                    };
                    out.push(Token { kind, span: sp });
                    self.prev_was_key_or_event_or_fn = false;
                }
            }
        }
        out.push(Token {
            kind: TokenKind::Eof,
            span: self.span(),
        });
        Ok(out)
    }

    fn lex_string(&mut self, quote: char) -> Result<String> {
        let sp = self.span();
        self.bump(); // opening quote
        let mut s = String::new();
        while let Some(c) = self.bump() {
            if c == quote {
                return Ok(s);
            }
            if c == '\\' {
                let Some(esc) = self.bump() else {
                    return Err(self.err(sp, "Unterminated string escape"));
                };
                match esc {
                    'a' => s.push('\x07'),
                    'b' => s.push('\x08'),
                    'f' => s.push('\x0C'),
                    'n' => s.push('\n'),
                    'r' => s.push('\r'),
                    't' => s.push('\t'),
                    'v' => s.push('\x0B'),
                    'x' | 'X' => {
                        let h1 = self.bump().ok_or_else(|| self.err(sp, "Bad \\x escape"))?;
                        let h2 = self.bump().ok_or_else(|| self.err(sp, "Bad \\x escape"))?;
                        let val = u8::from_str_radix(&format!("{h1}{h2}"), 16)
                            .map_err(|_| self.err(sp, "Invalid hex escape"))?;
                        s.push(aurora_core::cp437_to_char(val));
                    }
                    other => s.push(other),
                }
            } else {
                s.push(c);
            }
        }
        Err(self.err(sp, "Unterminated string literal"))
    }

    fn lex_number(&mut self, sp: Span) -> Result<i32> {
        // C-style hex `0x...`
        if self.peek() == Some('0') && matches!(self.peek_at(1), Some('x') | Some('X')) {
            self.bump();
            self.bump();
            let mut hex = String::new();
            while let Some(c) = self.peek() {
                if c.is_ascii_hexdigit() {
                    hex.push(c);
                    self.bump();
                } else {
                    break;
                }
            }
            let val = u32::from_str_radix(&hex, 16)
                .map_err(|_| self.err(sp, format!("Invalid hex number 0x{hex}")))?;
            return Ok(val as i32);
        }

        // Raccoglie cifre hex potenziali per controllare eventuale suffisso `h`/`H`
        let start_pos = self.pos;
        let mut raw = String::new();
        while let Some(c) = self.peek() {
            if c.is_ascii_hexdigit() {
                raw.push(c);
                self.bump();
            } else {
                break;
            }
        }
        if matches!(self.peek(), Some('h') | Some('H')) {
            self.bump();
            let val = u32::from_str_radix(&raw, 16)
                .map_err(|_| self.err(sp, format!("Invalid hex number {raw}h")))?;
            return Ok(val as i32);
        }
        // Altrimenti torna indietro e consuma solo cifre decimali!
        self.pos = start_pos;
        let mut dec = String::new();
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                dec.push(c);
                self.bump();
            } else {
                break;
            }
        }
        let val = dec
            .parse::<i64>()
            .map_err(|_| self.err(sp, format!("Invalid decimal number {dec}")))?;
        Ok(val as i32)
    }

    /// Tenta di leggere un nome evento/tasto `<...>`.
    /// Distingue con cura `<ctrl f10>`, `<ctrl >>`, `<esc>`, `<paint>` dall'operatore `<`!
    fn try_lex_event_name(&mut self) -> Option<String> {
        let save_pos = self.pos;
        let save_line = self.line;
        let save_col = self.col;

        if self.bump() != Some('<') {
            return None;
        }
        // Non può essere vuoto o iniziare con spazio/newline/`=`/`>`
        let first = self.peek()?;
        if first == ' ' || first == '\t' || first == '\r' || first == '\n' || first == '=' {
            self.pos = save_pos;
            self.line = save_line;
            self.col = save_col;
            return None;
        }

        let mut content = String::new();
        while let Some(c) = self.peek() {
            if c == '\r' || c == '\n' {
                self.pos = save_pos;
                self.line = save_line;
                self.col = save_col;
                return None;
            }
            if c == '>' {
                // Gestisce il caso speciale `<ctrl >>` o `<alt >>` o `<shift >>` o `<>>`
                if self.peek_at(1) == Some('>') {
                    content.push('>');
                    self.bump();
                    self.bump();
                    break;
                }
                self.bump();
                break;
            }
            content.push(c);
            self.bump();
            if content.len() > 32 {
                self.pos = save_pos;
                self.line = save_line;
                self.col = save_col;
                return None;
            }
        }

        let trimmed = content.trim().to_ascii_lowercase();
        if trimmed.is_empty() {
            self.pos = save_pos;
            self.line = save_line;
            self.col = save_col;
            return None;
        }

        // Se siamo subito dopo `key`/`event`/`function`, qualsiasi `<...>` è un nome evento/tasto.
        // Altrimenti accettiamo solo se corrisponde a un pattern noto di evento/tasto Aurora!
        if self.prev_was_key_or_event_or_fn || looks_like_aurora_event(&trimmed) {
            Some(trimmed)
        } else {
            self.pos = save_pos;
            self.line = save_line;
            self.col = save_col;
            None
        }
    }
}

fn is_ident_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_' || c == '?'
}

fn is_ident_cont(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '?'
}

fn looks_like_aurora_event(s: &str) -> bool {
    if s.chars().count() == 1 {
        return true;
    }
    if s.starts_with("ctrl ")
        || s.starts_with("alt ")
        || s.starts_with("shift ")
        || s.starts_with("grey")
    {
        return true;
    }
    matches!(
        s,
        "f1" | "f2" | "f3" | "f4" | "f5" | "f6" | "f7" | "f8" | "f9" | "f10" | "f11" | "f12"
            | "f13" | "f14" | "f15" | "f16" | "f17" | "f18" | "f19" | "f20" | "f21" | "f22"
            | "f23" | "f24" | "esc" | "enter" | "tab" | "backspace" | "del" | "ins" | "home"
            | "end" | "pgup" | "pgdn" | "up" | "down" | "left" | "right" | "center" | "space"
            | "lbutton" | "lbuttonup" | "rbutton" | "rbuttonup" | "cbutton" | "cbuttonup"
            | "move" | "ldouble" | "rdouble" | "cdouble" | "ltriple" | "rtriple" | "ctriple"
            | "chord" | "compiling" | "destroy" | "display" | "loading" | "paint" | "printing"
            | "saving" | "status" | "shiftkey" | "char" | "otherkey" | "focus" | "killfocus"
            | "resize" | "close" | "timer" | "alarm" | "key" | "mouse"
    )
}

fn match_keyword(s: &str) -> Option<Keyword> {
    Some(match s.to_ascii_lowercase().as_str() {
        "and" => Keyword::And,
        "break" => Keyword::Break,
        "by" => Keyword::By,
        "case" => Keyword::Case,
        "const" | "constant" => Keyword::Constant,
        "databuf" => Keyword::Databuf,
        "do" => Keyword::Do,
        "downto" => Keyword::Downto,
        "else" => Keyword::Else,
        "elseif" => Keyword::ElseIf,
        "end" => Keyword::End,
        "endcase" => Keyword::EndCase,
        "enddatabuf" => Keyword::EndDatabuf,
        "enddefine" => Keyword::EndDefine,
        "endevent" => Keyword::EndEvent,
        "endfor" => Keyword::EndFor,
        "endfunction" => Keyword::EndFunction,
        "endif" => Keyword::EndIf,
        "endkey" => Keyword::EndKey,
        "endlibrary" => Keyword::EndLibrary,
        "endloop" => Keyword::EndLoop,
        "endmenu" => Keyword::EndMenu,
        "endmenubar" => Keyword::EndMenuBar,
        "endwhile" => Keyword::EndWhile,
        "event" => Keyword::Event,
        "for" => Keyword::For,
        "forward" => Keyword::Forward,
        "function" => Keyword::Function,
        "if" => Keyword::If,
        "if?" => Keyword::IfQ,
        "include" => Keyword::Include,
        "item" => Keyword::Item,
        "key" => Keyword::Key,
        "keyword" => Keyword::KeywordStmt,
        "length" => Keyword::Length,
        "library" => Keyword::Library,
        "loop" => Keyword::Loop,
        "menu" => Keyword::Menu,
        "menubar" => Keyword::MenuBar,
        "mod" => Keyword::Mod,
        "not" => Keyword::Not,
        "object" => Keyword::Object,
        "or" => Keyword::Or,
        "otherwise" => Keyword::Otherwise,
        "private" => Keyword::Private,
        "public" => Keyword::Public,
        "ref" => Keyword::Ref,
        "repeat" => Keyword::Repeat,
        "return" => Keyword::Return,
        "shl" => Keyword::Shl,
        "shr" => Keyword::Shr,
        "step" => Keyword::Step,
        "then" => Keyword::Then,
        "times" => Keyword::Times,
        "to" => Keyword::To,
        "until" => Keyword::Until,
        "var" | "variable" => Keyword::Var,
        "when" => Keyword::When,
        "while" => Keyword::While,
        _ => return None,
    })
}
