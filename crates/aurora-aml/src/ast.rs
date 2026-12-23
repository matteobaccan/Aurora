// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Abstract Syntax Tree (AST) completo di Aurora Macro Language (AML).

use crate::token::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    Default,
    Public,
    Private,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Plus,
    Neg,
    BitNot,
    LogNot,
    Length,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Mul,
    Div,
    Mod,
    Add,
    Sub,
    Shl,
    Shr,
    Lt,
    Gt,
    Le,
    Ge,
    Eq,
    NotEq,
    BitAnd,
    BitXor,
    BitOr,
    LogAnd,
    LogOr,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub stmts: Vec<Stmt>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    Expr(Expr),
    Object {
        name: String,
        parents: Vec<String>,
        span: Span,
    },
    VarDecl {
        vis: Visibility,
        decls: Vec<(String, Option<Expr>)>,
        span: Span,
    },
    ConstDecl {
        vis: Visibility,
        decls: Vec<(String, Expr)>,
        span: Span,
    },
    Forward {
        vis: Visibility,
        is_object: bool,
        names: Vec<String>,
        span: Span,
    },
    Function {
        vis: Visibility,
        is_const: bool,
        name: String,
        params: Vec<String>,
        body: Vec<Stmt>,
        span: Span,
    },
    Event {
        vis: Visibility,
        name: String,
        params: Vec<String>,
        body: Vec<Stmt>,
        span: Span,
    },
    Key {
        vis: Visibility,
        key_name: String,
        params: Vec<String>,
        body: Vec<Stmt>,
        span: Span,
    },
    Include {
        path_expr: Expr,
        span: Span,
    },
    HashIf {
        branches: Vec<(Expr, Vec<Stmt>)>,
        else_branch: Vec<Stmt>,
        span: Span,
    },
    HashExec {
        body: Vec<Stmt>,
        span: Span,
    },
    Menu {
        name: Expr,
        items: Vec<MenuItem>,
        span: Span,
    },
    MenuBar {
        name: Expr,
        kind: Option<Expr>,
        items: Vec<MenuItem>,
        span: Span,
    },
    Databuf {
        name: Expr,
        lines: Vec<Expr>,
        span: Span,
    },
    KeywordList {
        words: Vec<String>,
        span: Span,
    },
    Library {
        optional: bool,
        dll_name: Expr,
        entries: Vec<LibraryEntry>,
        span: Span,
    },
    While {
        cond: Expr,
        body: Vec<Stmt>,
        span: Span,
    },
    Repeat {
        body: Vec<Stmt>,
        until: Expr,
        span: Span,
    },
    For {
        var: String,
        start: Expr,
        stop: Expr,
        downto: bool,
        step: Option<Expr>,
        body: Vec<Stmt>,
        span: Span,
    },
    Loop {
        times: Option<Expr>,
        body: Vec<Stmt>,
        span: Span,
    },
    Break(Span),
    Return(Option<Expr>, Span),
}

#[derive(Debug, Clone, PartialEq)]
pub struct MenuItem {
    pub label: Expr,
    pub action: Option<Expr>,
    pub raw_stmts: Vec<Stmt>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LibraryEntry {
    pub name: String,
    pub aliases: Vec<String>,
    pub arg_types: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Subscript {
    Index(Box<Expr>),
    Range(Box<Expr>, Box<Expr>),
    SliceLen(Box<Expr>, Box<Expr>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Int(i32),
    Str(String),
    EventName(String),
    Ident(String),
    Paren(Box<Expr>),
    ArrayLit(Vec<Expr>),
    MenuExpr {
        name: Box<Expr>,
        items: Vec<MenuItem>,
    },
    MenuBarExpr {
        name: Box<Expr>,
        kind: Option<Box<Expr>>,
        items: Vec<MenuItem>,
    },
    DatabufExpr {
        name: Box<Expr>,
        lines: Vec<Expr>,
    },
    Ref(Box<Expr>),
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
    },
    Binary {
        op: BinOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Assign {
        target: Box<Expr>,
        value: Box<Expr>,
    },
    Member {
        object: Box<Expr>,
        member: String,
    },
    Subscript {
        target: Box<Expr>,
        sub: Subscript,
    },
    Format {
        value: Box<Expr>,
        width: Box<Expr>,
        pad: Option<Box<Expr>>,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
    If {
        branches: Vec<(Expr, Vec<Stmt>)>,
        else_branch: Vec<Stmt>,
    },
    IfQ {
        cond: Box<Expr>,
        then_expr: Box<Expr>,
        else_expr: Option<Box<Expr>>,
    },
    Case {
        scrutinee: Box<Expr>,
        arms: Vec<(Vec<Expr>, Vec<Stmt>)>,
        otherwise: Vec<Stmt>,
    },
}
