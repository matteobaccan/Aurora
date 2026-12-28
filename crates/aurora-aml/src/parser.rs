// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Parser completo per Aurora Macro Language (AML).
//!
//! Gestisce le peculiarità sintattiche di AML:
//! - Chiamate a funzione senza parentesi (`gotopos 1 10`, `bootpath "config.aml"`)
//! - `if ... then ... else ... end` e `case ... when ... end` sia come statement che come espressioni
//! - `function` / `key` / `event` sia in forma single-line che multi-line con `end`
//! - Precedenza esatta su 13 livelli (`LANGUAGE.DOX`)
//! - `menu`, `menubar`, `databuf`, `keyword`, `library`, `#if`, `#exec`, `include`

use crate::ast::*;
use crate::token::{Keyword, Span, Token, TokenKind, decode_aml_source, tokenize};
use aurora_core::{AuroraError, Result};
use std::collections::HashSet;

pub fn parse_source(file: &str, src: &str) -> Result<Program> {
    let tokens = tokenize(file, src)?;
    let mut p = Parser::new(file, tokens);
    p.parse_program()
}

pub fn parse_bytes(file: &str, bytes: &[u8]) -> Result<Program> {
    let src = decode_aml_source(bytes);
    parse_source(file, &src)
}

struct Parser<'a> {
    file: &'a str,
    tokens: Vec<Token>,
    pos: usize,
    /// Insieme di nomi noti come funzioni (built-in + dichiarate `function`/`forward`/`constant function`/`library`)
    /// per disambiguare le chiamate senza parentesi (`fn arg1 arg2` vs variabile `x`).
    known_funcs: HashSet<String>,
    /// Evita di interpretare `:` come operatore di formato dentro `[start : len]`.
    in_subscript: bool,
}

impl<'a> Parser<'a> {
    fn new(file: &'a str, tokens: Vec<Token>) -> Self {
        let mut known_funcs = builtin_and_lib_function_names();
        // Pre-scansione veloce del file per registrare funzioni / forward / library definiti nel file!
        prescan_functions(&tokens, &mut known_funcs);
        Self {
            file,
            tokens,
            pos: 0,
            known_funcs,
            in_subscript: false,
        }
    }

    fn peek(&self) -> &TokenKind {
        self.tokens
            .get(self.pos)
            .map(|t| &t.kind)
            .unwrap_or(&TokenKind::Eof)
    }

    fn peek_at(&self, offset: usize) -> &TokenKind {
        self.tokens
            .get(self.pos + offset)
            .map(|t| &t.kind)
            .unwrap_or(&TokenKind::Eof)
    }

    fn span(&self) -> Span {
        self.tokens
            .get(self.pos)
            .map(|t| t.span)
            .unwrap_or_default()
    }

    fn bump(&mut self) -> Token {
        if self.pos < self.tokens.len() {
            let t = self.tokens[self.pos].clone();
            self.pos += 1;
            t
        } else {
            Token {
                kind: TokenKind::Eof,
                span: Span::default(),
            }
        }
    }

    fn skip_seps(&mut self) {
        while matches!(self.peek(), TokenKind::Newline | TokenKind::Semi) {
            self.bump();
        }
    }

    fn at_stmt_end(&self) -> bool {
        matches!(
            self.peek(),
            TokenKind::Newline
                | TokenKind::Semi
                | TokenKind::Eof
                | TokenKind::RParen
                | TokenKind::RBracket
                | TokenKind::Kw(
                    Keyword::End
                        | Keyword::EndIf
                        | Keyword::EndFor
                        | Keyword::EndWhile
                        | Keyword::EndLoop
                        | Keyword::EndCase
                        | Keyword::EndFunction
                        | Keyword::EndKey
                        | Keyword::EndEvent
                        | Keyword::EndMenu
                        | Keyword::EndMenuBar
                        | Keyword::EndDatabuf
                        | Keyword::EndLibrary
                        | Keyword::Else
                        | Keyword::ElseIf
                        | Keyword::Then
                        | Keyword::Do
                        | Keyword::Until
                        | Keyword::When
                        | Keyword::Otherwise
                        | Keyword::HashElse
                        | Keyword::HashElseIf
                        | Keyword::HashEnd
                        | Keyword::HashEndExec
                )
        )
    }

    fn err(&self, span: Span, msg: impl Into<String>) -> AuroraError {
        AuroraError::Syntax {
            file: self.file.to_string(),
            line: span.line,
            col: span.col,
            message: msg.into(),
        }
    }

    fn parse_program(&mut self) -> Result<Program> {
        let mut stmts = Vec::new();
        self.skip_seps();
        while !matches!(self.peek(), TokenKind::Eof) {
            stmts.push(self.parse_stmt()?);
            self.skip_seps();
        }
        Ok(Program { stmts })
    }

    fn parse_block_until(&mut self, stop: impl Fn(&TokenKind) -> bool) -> Result<Vec<Stmt>> {
        let mut stmts = Vec::new();
        self.skip_seps();
        while !matches!(self.peek(), TokenKind::Eof) && !stop(self.peek()) {
            stmts.push(self.parse_stmt()?);
            self.skip_seps();
        }
        Ok(stmts)
    }

    fn parse_stmt(&mut self) -> Result<Stmt> {
        let sp = self.span();
        // Modificatore opzionale `public` / `private`
        let vis = match self.peek() {
            TokenKind::Kw(Keyword::Public) => {
                self.bump();
                Visibility::Public
            }
            TokenKind::Kw(Keyword::Private) => {
                self.bump();
                Visibility::Private
            }
            _ => Visibility::Default,
        };

        match self.peek().clone() {
            TokenKind::Kw(Keyword::Object) => self.parse_object(sp),
            TokenKind::Kw(Keyword::Var) => self.parse_var_decl(vis, sp),
            TokenKind::Kw(Keyword::Constant) => self.parse_const_or_const_fn(vis, sp),
            TokenKind::Kw(Keyword::Forward) => self.parse_forward(vis, sp),
            TokenKind::Kw(Keyword::Function) => self.parse_function(vis, false, sp),
            TokenKind::Kw(Keyword::Event) => self.parse_event(vis, sp),
            TokenKind::Kw(Keyword::Key) => self.parse_key(vis, sp),
            TokenKind::Kw(Keyword::Include) => {
                self.bump();
                let path_expr = self.parse_expr(0)?;
                Ok(Stmt::Include { path_expr, span: sp })
            }
            TokenKind::Kw(Keyword::HashIf) => self.parse_hash_if(sp),
            TokenKind::Kw(Keyword::HashExec) => {
                self.bump();
                let body = self.parse_block_until(|k| {
                    matches!(k, TokenKind::Kw(Keyword::HashEndExec | Keyword::HashEnd))
                })?;
                if matches!(self.peek(), TokenKind::Kw(Keyword::HashEndExec | Keyword::HashEnd)) {
                    self.bump();
                }
                Ok(Stmt::HashExec { body, span: sp })
            }
            TokenKind::Kw(Keyword::Menu) => self.parse_menu(sp),
            TokenKind::Kw(Keyword::MenuBar) => self.parse_menubar(sp),
            TokenKind::Kw(Keyword::Databuf) => self.parse_databuf(sp),
            TokenKind::Kw(Keyword::KeywordStmt) => self.parse_keyword_list(sp),
            TokenKind::Kw(Keyword::Library) => self.parse_library(sp),
            TokenKind::Kw(Keyword::While) => self.parse_while(sp),
            TokenKind::Kw(Keyword::Repeat) => self.parse_repeat(sp),
            TokenKind::Kw(Keyword::For) => self.parse_for(sp),
            TokenKind::Kw(Keyword::Loop) => self.parse_loop(sp),
            TokenKind::Kw(Keyword::Break) => {
                self.bump();
                Ok(Stmt::Break(sp))
            }
            TokenKind::Kw(Keyword::Return) => {
                self.bump();
                let val = if self.at_stmt_end() {
                    None
                } else {
                    Some(self.parse_expr(0)?)
                };
                Ok(Stmt::Return(val, sp))
            }
            _ => {
                let e = self.parse_expr(0)?;
                Ok(Stmt::Expr(e))
            }
        }
    }

    fn parse_object(&mut self, sp: Span) -> Result<Stmt> {
        self.bump(); // `object`
        let name = self.expect_fn_name()?;
        let mut parents = Vec::new();
        if matches!(self.peek(), TokenKind::LParen) {
            self.bump();
            while !matches!(self.peek(), TokenKind::RParen | TokenKind::Eof) {
                if matches!(self.peek(), TokenKind::Comma | TokenKind::Newline) {
                    self.bump();
                    continue;
                }
                parents.push(self.expect_fn_name()?);
            }
            if matches!(self.peek(), TokenKind::RParen) {
                self.bump();
            }
        }
        Ok(Stmt::Object { name, parents, span: sp })
    }

    fn parse_var_decl(&mut self, vis: Visibility, sp: Span) -> Result<Stmt> {
        self.bump(); // `var`/`variable`
        let mut decls = Vec::new();
        loop {
            while matches!(self.peek(), TokenKind::Newline) {
                self.bump();
            }
            if self.at_stmt_end() {
                break;
            }
            let name = self.expect_name()?;
            let init = if matches!(self.peek(), TokenKind::Eq) {
                self.bump();
                Some(self.parse_expr(0)?)
            } else {
                None
            };
            decls.push((name, init));
            if matches!(self.peek(), TokenKind::Comma) {
                self.bump();
            } else {
                break;
            }
        }
        Ok(Stmt::VarDecl { vis, decls, span: sp })
    }

    fn parse_const_or_const_fn(&mut self, vis: Visibility, sp: Span) -> Result<Stmt> {
        self.bump(); // `const`/`constant`
        if matches!(self.peek(), TokenKind::Kw(Keyword::Function)) {
            return self.parse_function(vis, true, sp);
        }
        let mut decls = Vec::new();
        loop {
            if self.at_stmt_end() {
                break;
            }
            let name = self.expect_name()?;
            if matches!(self.peek(), TokenKind::Eq) {
                self.bump();
            }
            let val = self.parse_expr(0)?;
            decls.push((name, val));
            if matches!(self.peek(), TokenKind::Comma) {
                self.bump();
                while matches!(self.peek(), TokenKind::Newline) {
                    self.bump();
                }
            } else {
                break;
            }
        }
        Ok(Stmt::ConstDecl { vis, decls, span: sp })
    }

    fn parse_forward(&mut self, vis: Visibility, sp: Span) -> Result<Stmt> {
        self.bump(); // `forward`
        let is_object = if matches!(self.peek(), TokenKind::Kw(Keyword::Object)) {
            self.bump();
            true
        } else {
            false
        };
        let mut names = Vec::new();
        loop {
            if self.at_stmt_end() {
                break;
            }
            let name = self.expect_name()?;
            if !is_object {
                self.known_funcs.insert(name.clone());
            }
            names.push(name);
            if matches!(self.peek(), TokenKind::Comma) {
                self.bump();
            } else {
                break;
            }
        }
        Ok(Stmt::Forward { vis, is_object, names, span: sp })
    }

    fn parse_param_list(&mut self) -> Result<Vec<String>> {
        let mut params = Vec::new();
        if matches!(self.peek(), TokenKind::LParen) {
            self.bump();
            while !matches!(self.peek(), TokenKind::RParen | TokenKind::Eof) {
                if matches!(self.peek(), TokenKind::Comma | TokenKind::Newline) {
                    self.bump();
                    continue;
                }
                params.push(self.expect_name()?);
            }
            if matches!(self.peek(), TokenKind::RParen) {
                self.bump();
            }
        }
        Ok(params)
    }

    fn parse_function(&mut self, vis: Visibility, is_const: bool, sp: Span) -> Result<Stmt> {
        self.bump(); // `function`
        let name = self.expect_fn_name()?;
        self.known_funcs.insert(name.clone());
        let params = self.parse_param_list()?;
        let body = if matches!(self.peek(), TokenKind::Kw(Keyword::End | Keyword::EndFunction)) {
            self.bump();
            Vec::new()
        } else if matches!(self.peek(), TokenKind::Newline | TokenKind::Eof) {
            let b = self.parse_block_until(|k| {
                matches!(k, TokenKind::Kw(Keyword::End | Keyword::EndFunction))
            })?;
            if matches!(self.peek(), TokenKind::Kw(Keyword::End | Keyword::EndFunction)) {
                self.bump();
            }
            b
        } else {
            // Forma single-line: `function foo  bar 1 2` (con `end` opzionale sulla riga successiva)
            let stmt = self.parse_stmt()?;
            self.consume_optional_trailing_end(Keyword::EndFunction);
            vec![stmt]
        };
        Ok(Stmt::Function {
            vis,
            is_const,
            name,
            params,
            body,
            span: sp,
        })
    }

    fn parse_event(&mut self, vis: Visibility, sp: Span) -> Result<Stmt> {
        self.bump(); // `event`
        let name = self.expect_fn_name()?;
        let params = self.parse_param_list()?;
        let body = if matches!(self.peek(), TokenKind::Kw(Keyword::End | Keyword::EndEvent)) {
            self.bump();
            Vec::new()
        } else if matches!(self.peek(), TokenKind::Newline | TokenKind::Eof) {
            let b = self.parse_block_until(|k| {
                matches!(k, TokenKind::Kw(Keyword::End | Keyword::EndEvent))
            })?;
            if matches!(self.peek(), TokenKind::Kw(Keyword::End | Keyword::EndEvent)) {
                self.bump();
            }
            b
        } else {
            let stmt = self.parse_stmt()?;
            self.consume_optional_trailing_end(Keyword::EndEvent);
            vec![stmt]
        };
        Ok(Stmt::Event {
            vis,
            name,
            params,
            body,
            span: sp,
        })
    }

    fn parse_key(&mut self, vis: Visibility, sp: Span) -> Result<Stmt> {
        self.bump(); // `key`
        let mut key_name = self.expect_fn_name()?;
        // Supporto sequenze multi-tasto: `key <ctrl k><q> close`
        while let TokenKind::EventName(next_ev) = self.peek().clone() {
            self.bump();
            key_name.push('<');
            key_name.push_str(&next_ev);
            key_name.push('>');
        }
        let params = self.parse_param_list()?;
        let body = if matches!(self.peek(), TokenKind::Kw(Keyword::End | Keyword::EndKey)) {
            self.bump();
            Vec::new()
        } else if matches!(self.peek(), TokenKind::Newline | TokenKind::Eof) {
            let b = self.parse_block_until(|k| {
                matches!(k, TokenKind::Kw(Keyword::End | Keyword::EndKey))
            })?;
            if matches!(self.peek(), TokenKind::Kw(Keyword::End | Keyword::EndKey)) {
                self.bump();
            }
            b
        } else {
            let stmt = self.parse_stmt()?;
            self.consume_optional_trailing_end(Keyword::EndKey);
            vec![stmt]
        };
        Ok(Stmt::Key {
            vis,
            key_name,
            params,
            body,
            span: sp,
        })
    }

    fn parse_hash_if(&mut self, sp: Span) -> Result<Stmt> {
        self.bump(); // `#if`
        let cond = self.parse_expr(0)?;
        let body = self.parse_block_until(|k| {
            matches!(
                k,
                TokenKind::Kw(Keyword::HashElseIf | Keyword::HashElse | Keyword::HashEnd)
            )
        })?;
        let mut branches = vec![(cond, body)];
        while matches!(self.peek(), TokenKind::Kw(Keyword::HashElseIf)) {
            self.bump();
            let c = self.parse_expr(0)?;
            let b = self.parse_block_until(|k| {
                matches!(
                    k,
                    TokenKind::Kw(Keyword::HashElseIf | Keyword::HashElse | Keyword::HashEnd)
                )
            })?;
            branches.push((c, b));
        }
        let else_branch = if matches!(self.peek(), TokenKind::Kw(Keyword::HashElse)) {
            self.bump();
            self.parse_block_until(|k| matches!(k, TokenKind::Kw(Keyword::HashEnd)))?
        } else {
            Vec::new()
        };
        if matches!(self.peek(), TokenKind::Kw(Keyword::HashEnd)) {
            self.bump();
        }
        Ok(Stmt::HashIf {
            branches,
            else_branch,
            span: sp,
        })
    }

    fn parse_menu(&mut self, sp: Span) -> Result<Stmt> {
        self.bump(); // `menu`
        let name = self.parse_expr(0)?;
        let items = self.parse_menu_items(false)?;
        Ok(Stmt::Menu { name, items, span: sp })
    }

    fn parse_menubar(&mut self, sp: Span) -> Result<Stmt> {
        self.bump(); // `menubar`
        let name = self.parse_primary()?;
        let kind = if !self.at_stmt_end() {
            Some(self.parse_expr(0)?)
        } else {
            None
        };
        let items = self.parse_menu_items(true)?;
        Ok(Stmt::MenuBar {
            name,
            kind,
            items,
            span: sp,
        })
    }

    fn parse_menu_items(&mut self, is_bar: bool) -> Result<Vec<MenuItem>> {
        let mut items = Vec::new();
        self.skip_seps();
        while !matches!(self.peek(), TokenKind::Eof) {
            if matches!(
                self.peek(),
                TokenKind::Kw(Keyword::End | Keyword::EndMenu | Keyword::EndMenuBar)
            ) {
                self.bump();
                break;
            }
            if matches!(self.peek(), TokenKind::Kw(Keyword::Item)) {
                self.bump();
                let label = self.parse_primary()?;
                let action = if !self.at_stmt_end() {
                    Some(self.parse_expr(0)?)
                } else {
                    None
                };
                items.push(MenuItem {
                    label,
                    action,
                    raw_stmts: Vec::new(),
                });
            } else {
                // Supporta `#if ... #end` o espressioni dentro menu/menubar
                let st = self.parse_stmt()?;
                items.push(MenuItem {
                    label: Expr::Str(String::new()),
                    action: None,
                    raw_stmts: vec![st],
                });
            }
            self.skip_seps();
        }
        let _ = is_bar;
        Ok(items)
    }

    fn parse_databuf(&mut self, sp: Span) -> Result<Stmt> {
        self.bump(); // `databuf`
        let name = self.parse_expr(0)?;
        let mut lines = Vec::new();
        self.skip_seps();
        while !matches!(
            self.peek(),
            TokenKind::Eof | TokenKind::Kw(Keyword::End | Keyword::EndDatabuf)
        ) {
            lines.push(self.parse_expr(0)?);
            self.skip_seps();
        }
        if matches!(self.peek(), TokenKind::Kw(Keyword::End | Keyword::EndDatabuf)) {
            self.bump();
        }
        Ok(Stmt::Databuf { name, lines, span: sp })
    }

    fn parse_keyword_list(&mut self, sp: Span) -> Result<Stmt> {
        self.bump(); // `keyword`
        let mut words = Vec::new();
        loop {
            while matches!(self.peek(), TokenKind::Newline) {
                self.bump();
            }
            if matches!(self.peek(), TokenKind::Eof) {
                break;
            }
            let mut word = String::new();
            while !matches!(self.peek(), TokenKind::Comma | TokenKind::Newline | TokenKind::Eof) {
                let piece = match self.peek().clone() {
                    TokenKind::Ident(s) | TokenKind::Str(s) | TokenKind::HashIdent(s) => {
                        self.bump();
                        s
                    }
                    TokenKind::Kw(kw) => {
                        self.bump();
                        keyword_text(&kw).to_string()
                    }
                    TokenKind::Int(n) => {
                        self.bump();
                        n.to_string()
                    }
                    TokenKind::EventName(ev) => {
                        self.bump();
                        format!("<{ev}>")
                    }
                    TokenKind::Colon => { self.bump(); ":".into() }
                    TokenKind::Dot => { self.bump(); ".".into() }
                    TokenKind::DotDot => { self.bump(); "..".into() }
                    TokenKind::Minus => { self.bump(); "-".into() }
                    TokenKind::Plus => { self.bump(); "+".into() }
                    TokenKind::Star => { self.bump(); "*".into() }
                    TokenKind::Slash => { self.bump(); "/".into() }
                    TokenKind::Amp => { self.bump(); "&".into() }
                    TokenKind::Pipe => { self.bump(); "|".into() }
                    TokenKind::Caret => { self.bump(); "^".into() }
                    TokenKind::Tilde => { self.bump(); "~".into() }
                    TokenKind::Eq => { self.bump(); "=".into() }
                    TokenKind::EqEq => { self.bump(); "==".into() }
                    TokenKind::NotEq => { self.bump(); "<>".into() }
                    TokenKind::Lt => { self.bump(); "<".into() }
                    TokenKind::Le => { self.bump(); "<=".into() }
                    TokenKind::Gt => { self.bump(); ">".into() }
                    TokenKind::Ge => { self.bump(); ">=".into() }
                    _ => break,
                };
                word.push_str(&piece);
            }
            if word.is_empty() {
                break;
            }
            words.push(word);
            if matches!(self.peek(), TokenKind::Comma) {
                self.bump();
                continue;
            }
            break;
        }
        Ok(Stmt::KeywordList { words, span: sp })
    }

    fn parse_library(&mut self, sp: Span) -> Result<Stmt> {
        self.bump(); // `library`
        let optional = matches!(self.peek(), TokenKind::Ident(s) if s.eq_ignore_ascii_case("optional"));
        if optional {
            self.bump();
        }
        let dll_name = self.parse_expr(0)?;
        let mut entries = Vec::new();
        self.skip_seps();
        while !matches!(
            self.peek(),
            TokenKind::Eof | TokenKind::Kw(Keyword::End | Keyword::EndLibrary)
        ) {
            // `[int|integer] FuncName (type [desc] ...) [, Alias...]`
            let first = self.expect_name()?;
            let name = if first.eq_ignore_ascii_case("int") || first.eq_ignore_ascii_case("integer")
            {
                self.expect_name()?
            } else {
                first
            };
            self.known_funcs.insert(name.clone());
            let mut arg_types = Vec::new();
            if matches!(self.peek(), TokenKind::LParen) {
                self.bump();
                while !matches!(self.peek(), TokenKind::RParen | TokenKind::Eof) {
                    if matches!(self.peek(), TokenKind::Comma | TokenKind::Newline) {
                        self.bump();
                        continue;
                    }
                    arg_types.push(self.expect_name()?);
                }
                if matches!(self.peek(), TokenKind::RParen) {
                    self.bump();
                }
            }
            let mut aliases = Vec::new();
            while matches!(self.peek(), TokenKind::Comma) {
                self.bump();
                while matches!(self.peek(), TokenKind::Newline) {
                    self.bump();
                }
                let alias = self.expect_name()?;
                self.known_funcs.insert(alias.clone());
                aliases.push(alias);
            }
            entries.push(LibraryEntry {
                name,
                aliases,
                arg_types,
            });
            self.skip_seps();
        }
        if matches!(self.peek(), TokenKind::Kw(Keyword::End | Keyword::EndLibrary)) {
            self.bump();
        }
        Ok(Stmt::Library {
            optional,
            dll_name,
            entries,
            span: sp,
        })
    }

    fn parse_while(&mut self, sp: Span) -> Result<Stmt> {
        self.bump(); // `while`
        let cond = self.parse_expr(0)?;
        while matches!(self.peek(), TokenKind::Newline) {
            self.bump();
        }
        if matches!(self.peek(), TokenKind::Kw(Keyword::Do)) {
            self.bump();
        }
        let body = self.parse_block_until(|k| {
            matches!(k, TokenKind::Kw(Keyword::End | Keyword::EndWhile))
        })?;
        if matches!(self.peek(), TokenKind::Kw(Keyword::End | Keyword::EndWhile)) {
            self.bump();
        }
        Ok(Stmt::While { cond, body, span: sp })
    }

    fn parse_repeat(&mut self, sp: Span) -> Result<Stmt> {
        self.bump(); // `repeat`
        let body = self.parse_block_until(|k| matches!(k, TokenKind::Kw(Keyword::Until)))?;
        if matches!(self.peek(), TokenKind::Kw(Keyword::Until)) {
            self.bump();
        }
        let until = self.parse_expr(0)?;
        Ok(Stmt::Repeat { body, until, span: sp })
    }

    fn parse_for(&mut self, sp: Span) -> Result<Stmt> {
        self.bump(); // `for`
        let var = self.expect_name()?;
        if matches!(self.peek(), TokenKind::Eq) {
            self.bump();
        }
        let start = self.parse_expr(0)?;
        let downto = if matches!(self.peek(), TokenKind::Kw(Keyword::Downto)) {
            self.bump();
            true
        } else {
            if matches!(self.peek(), TokenKind::Kw(Keyword::To)) {
                self.bump();
            }
            false
        };
        let stop = self.parse_expr(0)?;
        let step = if matches!(self.peek(), TokenKind::Kw(Keyword::Step | Keyword::By)) {
            self.bump();
            Some(self.parse_expr(0)?)
        } else {
            None
        };
        if matches!(self.peek(), TokenKind::Kw(Keyword::Do)) {
            self.bump();
        }
        let body = self.parse_block_until(|k| {
            matches!(k, TokenKind::Kw(Keyword::End | Keyword::EndFor))
        })?;
        if matches!(self.peek(), TokenKind::Kw(Keyword::End | Keyword::EndFor)) {
            self.bump();
        }
        Ok(Stmt::For {
            var,
            start,
            stop,
            downto,
            step,
            body,
            span: sp,
        })
    }

    fn parse_loop(&mut self, sp: Span) -> Result<Stmt> {
        self.bump(); // `loop`
        let times = if !matches!(self.peek(), TokenKind::Newline | TokenKind::Eof) {
            let e = self.parse_expr(0)?;
            while matches!(self.peek(), TokenKind::Newline) {
                self.bump();
            }
            if matches!(self.peek(), TokenKind::Kw(Keyword::Times)) {
                self.bump();
            }
            Some(e)
        } else {
            None
        };
        let body = self.parse_block_until(|k| {
            matches!(k, TokenKind::Kw(Keyword::End | Keyword::EndLoop))
        })?;
        if matches!(self.peek(), TokenKind::Kw(Keyword::End | Keyword::EndLoop)) {
            self.bump();
        }
        Ok(Stmt::Loop { times, body, span: sp })
    }

    // -----------------------------------------------------------------------
    // Pratt Expression Parser (13 livelli di precedenza esatti di AML)
    // -----------------------------------------------------------------------

    fn parse_expr(&mut self, min_prec: u8) -> Result<Expr> {
        let mut lhs = self.parse_prefix_and_call(min_prec)?;

        loop {
            // Assegnamento `=` (precedenza minima = 1, associativo a destra)
            if matches!(self.peek(), TokenKind::Eq) && min_prec <= 1 {
                self.bump();
                while matches!(self.peek(), TokenKind::Newline) {
                    self.bump();
                }
                let rhs = self.parse_expr(1)?;
                lhs = Expr::Assign {
                    target: Box::new(lhs),
                    value: Box::new(rhs),
                };
                continue;
            }

            // Format operator `:` / `: :` (precedenza alta = 12), disabilitato dentro `[start : len]`
            if !self.in_subscript && matches!(self.peek(), TokenKind::Colon) && min_prec <= 12 {
                self.bump();
                while matches!(self.peek(), TokenKind::Newline) {
                    self.bump();
                }
                let width = self.parse_expr(13)?;
                let pad = if matches!(self.peek(), TokenKind::Colon) {
                    self.bump();
                    while matches!(self.peek(), TokenKind::Newline) {
                        self.bump();
                    }
                    Some(Box::new(self.parse_expr(13)?))
                } else {
                    None
                };
                lhs = Expr::Format {
                    value: Box::new(lhs),
                    width: Box::new(width),
                    pad,
                };
                continue;
            }

            let Some((op, prec)) = binary_op_prec(self.peek()) else {
                break;
            };
            if prec < min_prec {
                break;
            }
            self.bump();
            // AML permette di andare a capo subito dopo un operatore binario!
            while matches!(self.peek(), TokenKind::Newline) {
                self.bump();
            }
            let rhs = self.parse_expr(prec + 1)?;
            lhs = Expr::Binary {
                op,
                left: Box::new(lhs),
                right: Box::new(rhs),
            };
        }

        Ok(lhs)
    }

    fn parse_prefix_and_call(&mut self, min_prec: u8) -> Result<Expr> {
        let head = self.parse_unary()?;

        // Caso speciale: `syntax` in Aurora prende 24 argomenti su più righe senza parentesi (cfr. SYN/*.AML)
        if matches!(&head, Expr::Ident(n) if n == "syntax") && min_prec <= 11 {
            let mut args = Vec::new();
            for _ in 0..24 {
                while matches!(self.peek(), TokenKind::Newline) {
                    self.bump();
                }
                if !self.can_start_arg() {
                    break;
                }
                // Ogni argomento può essere `color fg on bg` oppure un letterale/espressione singola
                if matches!(self.peek(), TokenKind::Ident(s) if s == "color") {
                    let c_head = self.parse_unary()?;
                    let mut c_args = Vec::new();
                    for _ in 0..3 {
                        if self.can_start_arg() {
                            c_args.push(self.parse_unary()?);
                        }
                    }
                    args.push(Expr::Call {
                        callee: Box::new(c_head),
                        args: c_args,
                    });
                } else {
                    args.push(self.parse_call_arg()?);
                }
            }
            return Ok(Expr::Call {
                callee: Box::new(head),
                args,
            });
        }

        // Se `head` è un identificatore funzione noto (e NON 0-arg!) ed è seguito da argomenti
        // sulla stessa riga senza operatore binario in mezzo, raccoglie gli argomenti della chiamata!
        if min_prec <= 11 && self.is_callable_head(&head) && self.can_start_arg() {
            let mut args = Vec::new();
            while self.can_start_arg() {
                args.push(self.parse_call_arg()?);
            }
            return Ok(Expr::Call {
                callee: Box::new(head),
                args,
            });
        }

        Ok(head)
    }

    fn parse_call_arg(&mut self) -> Result<Expr> {
        if matches!(self.peek(), TokenKind::Kw(Keyword::Ref)) {
            self.bump();
            let inner = self.parse_unary()?;
            return Ok(Expr::Ref(Box::new(inner)));
        }
        // Un argomento AML può contenere aritmetica/concatenazione senza parentesi
        // (es. `loadbuf spath + "*.*" ''`, `writestr ' ' c x * 2 y`) ma non `=` / `and` / `or` / confronti.
        // Evitiamo di fondere `-1` (argomento negativo attaccato) come sottrazione binaria se precede solo uno spazio?
        // In `value -1`, `-` ha spazio a sinistra e cifra attaccata a destra: in `if? (arg) value -1`, `-1` è argomento separato!
        let mut lhs = self.parse_unary()?;
        loop {
            // Operatore di formato `:` / `::` (es. `time1:-8`, `'':\n (expr)`) dentro argomenti di chiamata
            if !self.in_subscript && matches!(self.peek(), TokenKind::Colon) {
                self.bump();
                while matches!(self.peek(), TokenKind::Newline) {
                    self.bump();
                }
                let width = self.parse_unary()?;
                let pad = if matches!(self.peek(), TokenKind::Colon) {
                    self.bump();
                    while matches!(self.peek(), TokenKind::Newline) {
                        self.bump();
                    }
                    Some(Box::new(self.parse_unary()?))
                } else {
                    None
                };
                lhs = Expr::Format {
                    value: Box::new(lhs),
                    width: Box::new(width),
                    pad,
                };
                continue;
            }
            // Se vediamo `-` seguito da cifra/ident ATTACCATO senza spazio (es. `value -1`) e non c'è spazio dopo `-`,
            // controlliamo se `-` è preceduto da spazio e seguito senza spazio -> argomento unario separato!
            if matches!(self.peek(), TokenKind::Minus | TokenKind::Plus) {
                let adj_right = self
                    .tokens
                    .get(self.pos)
                    .zip(self.tokens.get(self.pos + 1))
                    .is_some_and(|(a, b)| a.span.line == b.span.line && b.span.col == a.span.col + 1);
                if adj_right && matches!(self.peek_at(1), TokenKind::Int(_)) {
                    break;
                }
            }
            let Some((op, prec)) = binary_op_prec(self.peek()) else {
                break;
            };
            if prec < 9 {
                break;
            }
            self.bump();
            while matches!(self.peek(), TokenKind::Newline) {
                self.bump();
            }
            let rhs = self.parse_expr(prec + 1)?;
            lhs = Expr::Binary {
                op,
                left: Box::new(lhs),
                right: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn is_callable_head(&self, expr: &Expr) -> bool {
        match expr {
            Expr::Ident(name) => {
                !is_zero_arg_builtin(name) && self.known_funcs.contains(name)
            }
            Expr::Member { member, .. } => {
                !is_zero_arg_builtin(member) && self.known_funcs.contains(member)
            }
            _ => false,
        }
    }

    fn can_start_arg(&self) -> bool {
        match self.peek() {
            TokenKind::Int(_)
            | TokenKind::Str(_)
            | TokenKind::EventName(_)
            | TokenKind::Ident(_)
            | TokenKind::LParen
            | TokenKind::LBrace
            | TokenKind::Tilde
            | TokenKind::Kw(
                Keyword::Ref
                    | Keyword::Not
                    | Keyword::Length
                    | Keyword::If
                    | Keyword::IfQ
                    | Keyword::Case
                    | Keyword::Menu
                    | Keyword::MenuBar
                    | Keyword::Databuf,
            ) => true,
            // `-1` come argomento (es. `rollrow -1`) solo se `-` è attaccato al token successivo (nessuno spazio)
            TokenKind::Minus | TokenKind::Plus => {
                let adj = self.tokens.get(self.pos).zip(self.tokens.get(self.pos + 1)).is_some_and(
                    |(a, b)| a.span.line == b.span.line && b.span.col == a.span.col + 1,
                );
                adj && matches!(
                    self.peek_at(1),
                    TokenKind::Int(_) | TokenKind::Ident(_) | TokenKind::LParen
                )
            }
            _ => false,
        }
    }

    fn parse_unary(&mut self) -> Result<Expr> {
        match self.peek() {
            TokenKind::Plus => {
                self.bump();
                Ok(Expr::Unary {
                    op: UnaryOp::Plus,
                    expr: Box::new(self.parse_unary()?),
                })
            }
            TokenKind::Minus => {
                self.bump();
                Ok(Expr::Unary {
                    op: UnaryOp::Neg,
                    expr: Box::new(self.parse_unary()?),
                })
            }
            TokenKind::Tilde => {
                self.bump();
                Ok(Expr::Unary {
                    op: UnaryOp::BitNot,
                    expr: Box::new(self.parse_unary()?),
                })
            }
            TokenKind::Kw(Keyword::Not) => {
                self.bump();
                Ok(Expr::Unary {
                    op: UnaryOp::LogNot,
                    expr: Box::new(self.parse_prefix_and_call(11)?),
                })
            }
            TokenKind::Kw(Keyword::Length) => {
                self.bump();
                Ok(Expr::Unary {
                    op: UnaryOp::Length,
                    expr: Box::new(self.parse_unary()?),
                })
            }
            TokenKind::Kw(Keyword::Ref) => {
                self.bump();
                Ok(Expr::Ref(Box::new(self.parse_unary()?)))
            }
            _ => self.parse_postfix(),
        }
    }

    fn parse_postfix(&mut self) -> Result<Expr> {
        let mut expr = self.parse_primary()?;
        loop {
            match self.peek() {
                TokenKind::Dot => {
                    self.bump();
                    let member = self.expect_name()?;
                    expr = Expr::Member {
                        object: Box::new(expr),
                        member,
                    };
                }
                TokenKind::LBracket => {
                    self.bump();
                    let prev_sub = self.in_subscript;
                    self.in_subscript = true;
                    let first = self.parse_expr(0)?;
                    let sub = if matches!(self.peek(), TokenKind::DotDot) {
                        self.bump();
                        let second = self.parse_expr(0)?;
                        Subscript::Range(Box::new(first), Box::new(second))
                    } else if matches!(self.peek(), TokenKind::Colon) {
                        self.bump();
                        let len = self.parse_expr(0)?;
                        Subscript::SliceLen(Box::new(first), Box::new(len))
                    } else {
                        Subscript::Index(Box::new(first))
                    };
                    self.in_subscript = prev_sub;
                    if matches!(self.peek(), TokenKind::RBracket) {
                        self.bump();
                    }
                    expr = Expr::Subscript {
                        target: Box::new(expr),
                        sub,
                    };
                }
                _ => break,
            }
        }
        Ok(expr)
    }

    fn parse_primary(&mut self) -> Result<Expr> {
        let sp = self.span();
        match self.peek().clone() {
            TokenKind::Int(n) => {
                self.bump();
                Ok(Expr::Int(n))
            }
            TokenKind::Str(s) => {
                self.bump();
                Ok(Expr::Str(s))
            }
            TokenKind::EventName(ev) => {
                self.bump();
                Ok(Expr::EventName(ev))
            }
            TokenKind::Ident(id) => {
                self.bump();
                Ok(Expr::Ident(id))
            }
            TokenKind::LParen => {
                self.bump();
                while matches!(self.peek(), TokenKind::Newline) {
                    self.bump();
                }
                // Supporta chiamate multi-linea racchiuse tra parentesi, es:
                // `(char \n color white on blue \n color black on gray \n )`
                let mut inner = self.parse_expr(0)?;
                while matches!(self.peek(), TokenKind::Newline) {
                    self.bump();
                }
                if !matches!(self.peek(), TokenKind::RParen | TokenKind::Eof) {
                    // Ulteriori argomenti su righe successive dentro `(...)`!
                    let mut extra = Vec::new();
                    while !matches!(self.peek(), TokenKind::RParen | TokenKind::Eof) {
                        extra.push(self.parse_expr(0)?);
                        while matches!(self.peek(), TokenKind::Newline) {
                            self.bump();
                        }
                    }
                    inner = match inner {
                        Expr::Call { callee, mut args } => {
                            args.extend(extra);
                            Expr::Call { callee, args }
                        }
                        other => Expr::Call {
                            callee: Box::new(other),
                            args: extra,
                        },
                    };
                }
                if matches!(self.peek(), TokenKind::RParen) {
                    self.bump();
                }
                Ok(Expr::Paren(Box::new(inner)))
            }
            TokenKind::LBrace => {
                self.bump();
                let mut elems = Vec::new();
                while !matches!(self.peek(), TokenKind::RBrace | TokenKind::Eof) {
                    while matches!(self.peek(), TokenKind::Newline | TokenKind::Comma) {
                        self.bump();
                    }
                    if matches!(self.peek(), TokenKind::RBrace | TokenKind::Eof) {
                        break;
                    }
                    elems.push(self.parse_call_arg()?);
                }
                if matches!(self.peek(), TokenKind::RBrace) {
                    self.bump();
                }
                Ok(Expr::ArrayLit(elems))
            }
            TokenKind::Kw(Keyword::Menu) => {
                self.bump();
                let name = self.parse_expr(0)?;
                let items = self.parse_menu_items(false)?;
                Ok(Expr::MenuExpr {
                    name: Box::new(name),
                    items,
                })
            }
            TokenKind::Kw(Keyword::MenuBar) => {
                self.bump();
                let name = self.parse_primary()?;
                let kind = if !self.at_stmt_end() {
                    Some(Box::new(self.parse_expr(0)?))
                } else {
                    None
                };
                let items = self.parse_menu_items(true)?;
                Ok(Expr::MenuBarExpr {
                    name: Box::new(name),
                    kind,
                    items,
                })
            }
            TokenKind::Kw(Keyword::Databuf) => {
                self.bump();
                let name = self.parse_expr(0)?;
                let mut lines = Vec::new();
                self.skip_seps();
                while !matches!(
                    self.peek(),
                    TokenKind::Eof | TokenKind::Kw(Keyword::End | Keyword::EndDatabuf)
                ) {
                    lines.push(self.parse_expr(0)?);
                    self.skip_seps();
                }
                if matches!(self.peek(), TokenKind::Kw(Keyword::End | Keyword::EndDatabuf)) {
                    self.bump();
                }
                Ok(Expr::DatabufExpr {
                    name: Box::new(name),
                    lines,
                })
            }
            TokenKind::Kw(Keyword::If) => self.parse_if_expr(),
            TokenKind::Kw(Keyword::IfQ) => self.parse_ifq_expr(),
            TokenKind::Kw(Keyword::Case) => self.parse_case_expr(),
            other => Err(self.err(sp, format!("Unexpected token in expression: {other:?}"))),
        }
    }

    fn parse_if_expr(&mut self) -> Result<Expr> {
        self.bump(); // `if`
        let cond = self.parse_if_cond()?;
        if matches!(self.peek(), TokenKind::Kw(Keyword::Then)) {
            self.bump();
        }
        let body = self.parse_block_until(|k| {
            matches!(
                k,
                TokenKind::Kw(Keyword::ElseIf | Keyword::Else | Keyword::End | Keyword::EndIf)
            )
        })?;
        let mut branches = vec![(cond, body)];
        while matches!(self.peek(), TokenKind::Kw(Keyword::ElseIf)) {
            self.bump();
            let c = self.parse_if_cond()?;
            if matches!(self.peek(), TokenKind::Kw(Keyword::Then)) {
                self.bump();
            }
            let b = self.parse_block_until(|k| {
                matches!(
                    k,
                    TokenKind::Kw(Keyword::ElseIf | Keyword::Else | Keyword::End | Keyword::EndIf)
                )
            })?;
            branches.push((c, b));
        }
        let else_branch = if matches!(self.peek(), TokenKind::Kw(Keyword::Else)) {
            self.bump();
            self.parse_block_until(|k| {
                matches!(k, TokenKind::Kw(Keyword::End | Keyword::EndIf))
            })?
        } else {
            Vec::new()
        };
        if matches!(self.peek(), TokenKind::Kw(Keyword::End | Keyword::EndIf)) {
            self.bump();
        }
        Ok(Expr::If {
            branches,
            else_branch,
        })
    }

    fn parse_ifq_expr(&mut self) -> Result<Expr> {
        self.bump(); // `if?`
        let cond = self.parse_expr(2)?;
        let then_expr = self.parse_call_arg()?;
        let else_expr = if self.can_start_arg() {
            Some(Box::new(self.parse_call_arg()?))
        } else {
            None
        };
        Ok(Expr::IfQ {
            cond: Box::new(cond),
            then_expr: Box::new(then_expr),
            else_expr,
        })
    }

    fn parse_case_expr(&mut self) -> Result<Expr> {
        self.bump(); // `case`
        let scrutinee = self.parse_expr(0)?;
        self.skip_seps();
        let mut arms = Vec::new();
        loop {
            self.skip_seps();
            // Supporta direttive `#if` / `#else` / `#end` intorno ai rami `when` (es. ERRORAML.AML)
            if matches!(self.peek(), TokenKind::Kw(Keyword::HashIf | Keyword::HashElseIf)) {
                self.bump();
                let _ = self.parse_expr(0)?;
                continue;
            }
            if matches!(self.peek(), TokenKind::Kw(Keyword::HashElse | Keyword::HashEnd)) {
                self.bump();
                continue;
            }
            if !matches!(self.peek(), TokenKind::Kw(Keyword::When)) {
                break;
            }
            self.bump();
            let mut vals = Vec::new();
            loop {
                while matches!(self.peek(), TokenKind::Newline) {
                    self.bump();
                }
                vals.push(self.parse_unary()?);
                if matches!(self.peek(), TokenKind::Comma) {
                    self.bump();
                } else {
                    break;
                }
            }
            let body = self.parse_block_until(|k| {
                matches!(
                    k,
                    TokenKind::Kw(
                        Keyword::When
                            | Keyword::Otherwise
                            | Keyword::End
                            | Keyword::EndCase
                            | Keyword::HashIf
                            | Keyword::HashElseIf
                            | Keyword::HashElse
                            | Keyword::HashEnd
                    )
                )
            })?;
            arms.push((vals, body));
        }
        let otherwise = if matches!(self.peek(), TokenKind::Kw(Keyword::Otherwise)) {
            self.bump();
            self.parse_block_until(|k| {
                matches!(k, TokenKind::Kw(Keyword::End | Keyword::EndCase))
            })?
        } else {
            Vec::new()
        };
        if matches!(self.peek(), TokenKind::Kw(Keyword::End | Keyword::EndCase)) {
            self.bump();
        }
        Ok(Expr::Case {
            scrutinee: Box::new(scrutinee),
            arms,
            otherwise,
        })
    }

    fn expect_name(&mut self) -> Result<String> {
        let sp = self.span();
        match self.bump().kind {
            TokenKind::Ident(s) => Ok(s),
            TokenKind::Kw(kw) => Ok(keyword_text(&kw).to_string()),
            other => Err(self.err(sp, format!("Expected identifier, got {other:?}"))),
        }
    }

    fn expect_fn_name(&mut self) -> Result<String> {
        let sp = self.span();
        match self.bump().kind {
            TokenKind::Ident(s) | TokenKind::Str(s) => Ok(s),
            TokenKind::EventName(ev) => Ok(format!("<{ev}>")),
            TokenKind::Kw(kw) => Ok(keyword_text(&kw).to_string()),
            other => Err(self.err(sp, format!("Expected function/event/key name, got {other:?}"))),
        }
    }

    fn parse_if_cond(&mut self) -> Result<Expr> {
        let mut cond = self.parse_expr(0)?;
        loop {
            let save = self.pos;
            let mut saw_nl = false;
            while matches!(self.peek(), TokenKind::Newline) {
                saw_nl = true;
                self.bump();
            }
            if matches!(
                self.peek(),
                TokenKind::Kw(Keyword::Then | Keyword::End | Keyword::EndIf) | TokenKind::Eof
            ) {
                break;
            }
            // Se `then` è omesso (es. `if not file \n file = ask ...`), NON mangiare uno statement successivo!
            if saw_nl && matches!(self.peek_at(1), TokenKind::Eq) {
                self.pos = save;
                break;
            }
            // Continuazione multi-linea della condizione (es. `if copyfile (src)\n (dst)\n then` o `and`/`or` su nuova riga)
            if let Some((op, prec)) = binary_op_prec(self.peek()) {
                self.bump();
                while matches!(self.peek(), TokenKind::Newline) {
                    self.bump();
                }
                let rhs = self.parse_expr(prec + 1)?;
                cond = Expr::Binary {
                    op,
                    left: Box::new(cond),
                    right: Box::new(rhs),
                };
            } else if (!saw_nl || is_call_like(&cond)) && self.can_start_arg() {
                let extra = self.parse_call_arg()?;
                cond = append_call_arg(cond, extra);
            } else {
                self.pos = save;
                break;
            }
        }
        Ok(cond)
    }

    fn consume_optional_trailing_end(&mut self, specific_end: Keyword) {
        let save = self.pos;
        while matches!(self.peek(), TokenKind::Newline | TokenKind::Semi) {
            self.bump();
        }
        if matches!(self.peek(), TokenKind::Kw(k) if *k == Keyword::End || *k == specific_end) {
            self.bump();
        } else {
            self.pos = save;
        }
    }
}

fn is_call_like(e: &Expr) -> bool {
    match e {
        Expr::Call { .. } => true,
        Expr::Unary { expr, .. } => is_call_like(expr),
        _ => false,
    }
}

fn append_call_arg(e: Expr, extra: Expr) -> Expr {
    match e {
        Expr::Call { callee, mut args } => {
            args.push(extra);
            Expr::Call { callee, args }
        }
        Expr::Unary { op, expr } => Expr::Unary {
            op,
            expr: Box::new(append_call_arg(*expr, extra)),
        },
        other => Expr::Call {
            callee: Box::new(other),
            args: vec![extra],
        },
    }
}

fn is_zero_arg_builtin(name: &str) -> bool {
    matches!(
        name,
        "getrow"
            | "getcol"
            | "getlines"
            | "getcurrbuf"
            | "getcurrwin"
            | "getcurrcurs"
            | "getcurrobj"
            | "geteventobj"
            | "getviewtop"
            | "getviewbot"
            | "getviewleft"
            | "getviewright"
            | "getviewcols"
            | "getviewrows"
            | "getvidcols"
            | "getvidrows"
            | "getvidtop"
            | "getvidbot"
            | "getvidleft"
            | "getvidright"
            | "getos"
            | "getversion"
            | "getexe"
            | "getcurrfile"
            | "getcurrpath"
            | "getdate"
            | "gettime"
            | "getrawtime"
            | "getmousex"
            | "getmousey"
            | "getx"
            | "gety"
            | "inmark?"
            | "insert?"
            | "bufchanged?"
            | "mono?"
            | "playing?"
            | "break?"
            | "keyhit?"
            | "max?"
            | "min?"
            | "rand"
            | "getmarktop"
            | "getmarkbot"
            | "getmarkleft"
            | "getmarkright"
            | "getmarkrows"
            | "getmarkcols"
            | "getmarkbuf"
            | "getmarktype"
            | "getmarkuse"
            | "getcurrmark"
            | "__ui_has_modal"
            | "__dlg_run"
            | "__win_maximize"
            | "__win_minimize"
            | "__win_restore"
            | "__win_is_max"
            | "__win_is_min"
            | "__ui_winlist"
            | "__fmgr_up"
            | "__fmgr_update"
            | "__fmgr_is_marked"
            | "__fmgr_getsort"
            | "__fmgr_getopt"
            | "__fmgr_getfile"
            | "__fmgr_break"
            | "__win_sizekey"
            | "__win_pankey"
    )
}

fn binary_op_prec(kind: &TokenKind) -> Option<(BinOp, u8)> {
    // Precedenze crescenti (più alto = lega più stretto), coerenti con i 13 livelli di LANGUAGE.DOX
    Some(match kind {
        TokenKind::Kw(Keyword::Or) => (BinOp::LogOr, 2),
        TokenKind::Kw(Keyword::And) => (BinOp::LogAnd, 3),
        TokenKind::Pipe => (BinOp::BitOr, 4),
        TokenKind::Caret => (BinOp::BitXor, 5),
        TokenKind::Amp => (BinOp::BitAnd, 6),
        TokenKind::EqEq => (BinOp::Eq, 7),
        TokenKind::NotEq => (BinOp::NotEq, 7),
        TokenKind::Lt => (BinOp::Lt, 8),
        TokenKind::Gt => (BinOp::Gt, 8),
        TokenKind::Le => (BinOp::Le, 8),
        TokenKind::Ge => (BinOp::Ge, 8),
        TokenKind::Kw(Keyword::Shl) => (BinOp::Shl, 9),
        TokenKind::Kw(Keyword::Shr) => (BinOp::Shr, 9),
        TokenKind::Plus => (BinOp::Add, 10),
        TokenKind::Minus => (BinOp::Sub, 10),
        TokenKind::Star => (BinOp::Mul, 11),
        TokenKind::Slash => (BinOp::Div, 11),
        TokenKind::Kw(Keyword::Mod) => (BinOp::Mod, 11),
        _ => return None,
    })
}

fn keyword_text(kw: &Keyword) -> &'static str {
    match kw {
        Keyword::And => "and",
        Keyword::Break => "break",
        Keyword::By => "by",
        Keyword::Case => "case",
        Keyword::Constant => "constant",
        Keyword::Databuf => "databuf",
        Keyword::Do => "do",
        Keyword::Downto => "downto",
        Keyword::Else => "else",
        Keyword::ElseIf => "elseif",
        Keyword::End => "end",
        Keyword::EndCase => "endcase",
        Keyword::EndDatabuf => "enddatabuf",
        Keyword::EndDefine => "enddefine",
        Keyword::EndEvent => "endevent",
        Keyword::EndFor => "endfor",
        Keyword::EndFunction => "endfunction",
        Keyword::EndIf => "endif",
        Keyword::EndKey => "endkey",
        Keyword::EndLibrary => "endlibrary",
        Keyword::EndLoop => "endloop",
        Keyword::EndMenu => "endmenu",
        Keyword::EndMenuBar => "endmenubar",
        Keyword::EndWhile => "endwhile",
        Keyword::Event => "event",
        Keyword::For => "for",
        Keyword::Forward => "forward",
        Keyword::Function => "function",
        Keyword::If => "if",
        Keyword::IfQ => "if?",
        Keyword::Include => "include",
        Keyword::Item => "item",
        Keyword::Key => "key",
        Keyword::KeywordStmt => "keyword",
        Keyword::Length => "length",
        Keyword::Library => "library",
        Keyword::Loop => "loop",
        Keyword::Menu => "menu",
        Keyword::MenuBar => "menubar",
        Keyword::Mod => "mod",
        Keyword::Not => "not",
        Keyword::Object => "object",
        Keyword::Or => "or",
        Keyword::Otherwise => "otherwise",
        Keyword::Private => "private",
        Keyword::Public => "public",
        Keyword::Ref => "ref",
        Keyword::Repeat => "repeat",
        Keyword::Return => "return",
        Keyword::Shl => "shl",
        Keyword::Shr => "shr",
        Keyword::Step => "step",
        Keyword::Then => "then",
        Keyword::Times => "times",
        Keyword::To => "to",
        Keyword::Until => "until",
        Keyword::Var => "var",
        Keyword::When => "when",
        Keyword::While => "while",
        Keyword::HashIf => "#if",
        Keyword::HashElseIf => "#elseif",
        Keyword::HashElse => "#else",
        Keyword::HashEnd => "#end",
        Keyword::HashExec => "#exec",
        Keyword::HashEndExec => "#endexec",
    }
}

fn prescan_functions(tokens: &[Token], out: &mut HashSet<String>) {
    for i in 0..tokens.len() {
        match &tokens[i].kind {
            TokenKind::Kw(Keyword::Function) => {
                if let Some(Token { kind: TokenKind::Ident(name), .. }) = tokens.get(i + 1) {
                    out.insert(name.clone());
                }
            }
            TokenKind::Kw(Keyword::Forward) => {
                let mut j = i + 1;
                if matches!(tokens.get(j).map(|t| &t.kind), Some(TokenKind::Kw(Keyword::Object))) {
                    continue;
                }
                while let Some(tok) = tokens.get(j) {
                    match &tok.kind {
                        TokenKind::Ident(name) => {
                            out.insert(name.clone());
                            j += 1;
                        }
                        TokenKind::Comma => j += 1,
                        _ => break,
                    }
                }
            }
            _ => {}
        }
    }
}

/// Set di tutte le funzioni built-in + library + extension + compile-time standard di Aurora/32.
pub fn builtin_and_lib_function_names() -> HashSet<String> {
    const NAMES: &[&str] = &[
        // Compile-time helpers da DEFINE.AML
        "amlfile", "macfile", "color",
        // Objects
        "createobject", "destroyobject", "destroyvar", "function?", "getcurrobj", "geteventobj",
        "inheritkeys", "lookup", "object?", "objtype?", "set", "seteventobj", "setfunction",
        "setobjtype", "settype", "variable?",
        // Events
        "call", "dispatch", "endprocess", "event?", "geteventcount", "pass", "passprev",
        "process", "purgequeue", "queue", "queueobject", "send", "sendobject", "sizequeue",
        // Compile/exec
        "compilemacro", "eval", "geterror", "getcurrfile", "loadobject", "resident", "runmacro",
        "seterror",
        // Strings
        "bin2hex", "bin2int", "char", "char2", "char4", "concat", "copystr", "flipcase",
        "hex2bin", "icompare", "joinstr", "locase", "parse", "pos", "poschar", "posnot",
        "splitstr", "sub", "thousands", "upcase",
        // Misc
        "addr", "arg", "array", "array?", "base", "beep", "delay", "halt", "machine", "numeric?",
        "peek", "poke", "rand", "system",
        // Buffers
        "actualcol", "actualrow", "addline", "apparentcol", "apparentrow", "asciibuf",
        "bufchanged?", "buffer?", "bufferflag", "createbbuf", "createbuf", "currbuf", "delchar",
        "delline", "destroybuf", "findbuf", "getbinarylen", "getbufname", "getbuftabs", "getchar",
        "getcurrbuf", "getlinebeg", "getlinelen", "getlines", "getlinesize", "getloadinfo",
        "getprevbuf", "getrealtext", "gettext", "gotobuf", "insabove", "insertbuf", "insline",
        "instext", "joinline", "lineflag", "loadbuf", "ovltext", "printbuf", "savebuf",
        "setbufname", "setbuftabs", "splitline", "undosize", "writetext",
        // Cursors
        "col", "colorcursor", "createcursor", "currcursor", "cursor?", "destroycursor", "down",
        "getcol", "getcursbuf", "getcurrcurs", "getcurswin", "getprevcurs", "getrow", "gotopos", "insert?",
        "lastpos", "left", "movepos", "popcursor", "pushcursor", "right", "row", "setcursor", "up",
        // Bookmarks
        "book?", "currbook", "destroybook", "getbookbuf", "getcurrbook", "getprevbook", "gotobook",
        "setbook",
        // Marks
        "colormark", "copymark", "currmark", "destroymark", "extendmark", "getcurrmark",
        "getmarkbot", "getmarkbuf", "getmarkcols", "getmarkleft", "getmarkright", "getmarkrows",
        "getmarktop", "getmarktype", "getmarkuse", "getprevmark", "inmark?", "mark?", "markchar",
        "markcolumn", "markline", "markstream", "stopmark", "usemark",
        // Blocks
        "caseblock", "copyblock", "copyblockover", "deleteblock", "fillblock", "foldblock",
        "formatblock", "justblock", "moveblock", "printblock", "saveblock", "shiftblock",
        "sortblock", "tabblock",
        // Undo/Redo
        "redo", "undo", "undobegin", "undocursor", "undoend",
        // Search
        "find", "replace",
        // Folds
        "closefold", "createfold", "destroyfold", "fold?", "foldoptions", "getfold", "openfold",
        // Timers
        "destroytimer", "setalarm", "setrepeat", "settimer", "timer?",
        // Windows & Video
        "createwindow", "destroywindow", "display", "eotstring", "frame?", "getborder",
        "getbotwin", "getchild", "getcolor", "getcoord", "getcurrwin", "getnextwin", "getparent",
        "getprevwin", "getregion", "gettitle", "getviewbot", "getviewcols", "getviewleft",
        "getviewright", "getviewrows", "getviewtop", "getwinbuf", "getwincount", "getwinctrl",
        "getwincurs", "getwinobj", "getwinscr", "gotowindow", "hidecursor", "hidewindow", "hilite",
        "movewindow", "setborder", "setcolor", "setframe", "setnextwin", "setparent", "setprevwin",
        "setshadow", "setshadow2", "settitle", "setwinctrl", "setwincurs", "setwinobj",
        "showcursor", "showwindow", "sizewindow", "tilewindow", "virtocol", "virtorow", "window?",
        "windowflag", "wintype?", "fillrect", "getattr", "getstr", "getx", "gety", "gotoscreen",
        "gotoxy", "writeline", "writestr",
        // Scrolling
        "adjustcol", "adjustrow", "pagedown", "pageup", "rollcol", "rollrow", "scrollcol",
        "scrollrow",
        // Video
        "getpalette", "getvidbot", "getvidcols", "getvidleft", "getvidright", "getvidrows",
        "getvidtop", "mono?", "pan", "panto", "setdisplay", "setpalette", "setvideo", "showentry",
        "videoborder",
        // Syntax
        "getsyntax", "setsyntax", "syntax",
        // File handling
        "bootpath", "closefile", "copyfile", "createdir", "currpath", "deletefile", "directory?",
        "file?", "fileattr?", "filepos", "getbootpath", "getcurrpath", "getdisk", "locatefile",
        "openfile", "qualify", "readfile", "renamefile", "scanfile", "setbootpath", "setfileattr",
        "touchfile", "writefile",
        // System
        "cursorsize", "international", "kbdoptions", "memoptions", "printformat", "speaker",
        "swapfiles", "getdate", "getenv", "getexe", "getfileinfo", "getos", "getrawtime",
        "gettime", "getversion",
        // Keyboard / Mouse / Menu / Prompt
        "break?", "breakoff", "geteventcode", "geteventname", "getkey", "keyhit?", "queuekey",
        "sendkey", "shiftkey?", "button?", "getmousex", "getmousey", "getmenu", "getmenubar",
        "hilitebar", "say", "playing?",
        // Library (`LIB.X`) & Extension (`EXT.AML`)
        "about", "addhistory", "ask", "askbox", "askbox1", "askhistory", "askline", "assignkey",
        "begdesk", "button", "cascade", "close", "copywin", "currdesk", "currwin", "deletewin",
        "dialog", "dir?", "enddesk", "erasekey", "errormsg", "fbreak", "fcommand", "fgetfile",
        "fgetopt", "fgetsort", "field", "filelist", "finddlg", "fmark", "fmark?", "fsort",
        "fstatus", "fup", "fupdate", "getdialog", "gethistname", "gethiststr", "getsettings",
        "gotobar", "gotobar2", "gotoerror", "gotomatch", "gotomenu", "groupbox", "listbox",
        "max?", "maximize", "min?", "minimize", "msgbox", "nextfile", "nexthist", "nextwindow",
        "okbox", "open", "openbuf", "opendesk", "openhistory", "openkey", "opennew", "pankey",
        "pickfile", "playkey", "pophistory", "popup", "prevfile", "prevhist", "prevwindow",
        "reopen", "restore", "restoredesk", "save", "savedesk", "savehistory", "savekey",
        "search", "setdraw", "setgroupbox", "setname", "setting", "setting?", "shortbox",
        "showdialog", "sizekey", "sizewin", "splitwin", "submenu", "tile", "toolbar",
        "trackmouse", "videomode", "whenenter", "whenselect", "winlist", "yncbox",
        // Extensions comuni
        "askopen", "askopenb", "asksaveas", "askfind", "askrepl", "askrow", "askscan", "askbook",
        "askclip", "askcmacro", "askeval", "askrmacro", "askrun", "askruncap", "askrepkey",
        "askname", "askinsert", "askasave", "askprthdr", "askrac", "askx", "askc",
        "backsp", "caseword", "centerline", "clear", "closeall", "commentline", "compilemacro2",
        "copy", "copyblock2", "cut", "cyclebook", "defext", "delchar2", "deleteblock2", "delword",
        "enter", "fattr", "fcopy", "fdelete", "fillblock2", "findlast", "findlasto", "findo",
        "flopen", "flsave", "fmkdir", "fmove", "foldall", "foldblock2", "foldline", "fopen",
        "forceext", "formatblock2", "fprint", "fremove", "frename", "frun", "fstat", "ftouch",
        "getext", "getmarktext", "getname", "getpath", "getword", "gotobook2", "gotomark",
        "gotomatch2", "helpmacro", "hiliteword", "insline2", "isearch", "justblock2", "literal",
        "livewrap", "markeol", "markpara", "markword", "moveblock2", "moveblockover", "nextword",
        "opencfg", "openlast", "openword", "os", "paste", "pickfile2", "placebook", "play",
        "prefix", "prevword", "print", "printfile", "printstr", "quickbook", "quickref", "quote",
        "recompile", "record", "repldlg", "row2", "run", "runcap", "runcfg", "runmacro2",
        "saveblock2", "savecfg", "search2", "shell", "smark", "sortblock2", "splitline2",
        "swapline", "tabfile", "tableft", "tabright", "timestamp", "togglemode", "write",
        "writebak", "destroyfold2", "SetConsoleTitle", "ShellExecute",
        // Aurora-RS built-in extensions (clipboard, bracket matching, AML Dialog Builder bridge)
        "setclip", "getclip", "matchbracket",
        "__dlg_new", "__dlg_field", "__dlg_check", "__dlg_button", "__dlg_listbox", "__dlg_show",
        "__dlg_get", "__dlg_run",
        "__ui_has_modal", "__ui_ask", "__ui_msgbox", "__ui_popup", "__ui_pickfile",
        "__win_maximize", "__win_minimize", "__win_restore", "__win_is_max", "__win_is_min",
        "__win_toolbar", "__ui_winlist", "__ui_gotomenu", "__ui_gotobar",
        "__fmgr_up", "__fmgr_update", "__fmgr_mark", "__fmgr_is_marked", "__fmgr_sort",
        "__fmgr_getsort", "__fmgr_getopt", "__fmgr_getfile", "__fmgr_break",
        "__key_assign", "__key_erase", "__key_play", "__key_save", "__key_open",
        "__win_sizekey", "__win_pankey", "__win_setdraw", "__ui_submenu", "__ui_list_popup",
        "__desk_save", "__desk_open",
    ];
    NAMES.iter().map(|s| s.to_string()).collect()
}
