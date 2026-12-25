// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Built-in out-of-the-box syntax highlighting profiles for modern and classic languages.
//!
//! Used automatically by Aurora-RS whenever external `SYN/*.AML` files are not loaded or
//! do not cover the opened file's extension.

use crate::{SyntaxColors, SyntaxDef, SyntaxOptions};
use aurora_core::ColorAttr;

fn default_vga_colors() -> SyntaxColors {
    SyntaxColors {
        keyword: ColorAttr::from_fg_bg(11, 1),        // brightcyan on blue
        symbol1: ColorAttr::from_fg_bg(14, 1),        // yellow on blue
        symbol2: ColorAttr::from_fg_bg(11, 1),        // brightcyan on blue
        string: ColorAttr::from_fg_bg(10, 1),         // brightgreen on blue
        numeric: ColorAttr::from_fg_bg(13, 1),        // brightmagenta on blue
        eol_comment1: ColorAttr::from_fg_bg(7, 1),    // silver gray on blue
        eol_comment2: ColorAttr::from_fg_bg(7, 1),    // silver gray on blue
        block_comment1: ColorAttr::from_fg_bg(7, 1),  // silver gray on blue
        block_comment2: ColorAttr::from_fg_bg(7, 1),  // silver gray on blue
    }
}

fn base_def(name: &str, ignore_case: bool) -> SyntaxDef {
    let mut def = SyntaxDef::new(name);
    def.options = SyntaxOptions {
        show_in_block: true,
        show_on_cursor_line: false,
        show_in_closed_folds: false,
        foreground_only: true,
        ignore_case,
        highlight_numbers: true,
    };
    def.colors = default_vga_colors();
    def
}

/// Returns a built-in `SyntaxDef` for the given file extension (with or without leading `.`).
pub fn for_extension(ext: &str) -> Option<SyntaxDef> {
    let e = ext.trim().trim_start_matches('.').to_ascii_lowercase();
    match e.as_str() {
        "rs" => Some(rust_syntax()),
        "c" | "h" | "cpp" | "hpp" | "cc" | "cxx" | "hh" | "hxx" | "php" | "src" | "yac" | "lex" => {
            Some(c_cpp_syntax())
        }
        "java" | "jsp" | "kt" | "cs" | "go" => Some(java_like_syntax()),
        "py" | "pyw" => Some(python_syntax()),
        "js" | "jsx" | "mjs" | "cjs" | "ts" | "tsx" => Some(js_ts_syntax()),
        "html" | "htm" | "xml" | "svg" | "tpl" => Some(html_xml_syntax()),
        "css" | "scss" | "less" => Some(css_syntax()),
        "json" | "jsonc" => Some(json_syntax()),
        "yml" | "yaml" => Some(yaml_syntax()),
        "toml" | "ini" | "cfg" | "conf" | "properties" => Some(toml_ini_syntax()),
        "sql" => Some(sql_syntax()),
        "md" | "markdown" | "dox" => Some(markdown_syntax()),
        "sh" | "bash" | "zsh" | "ps1" | "bat" | "cmd" | "btm" => Some(shell_syntax()),
        "aml" => Some(aml_syntax()),
        "diff" | "patch" => Some(diff_syntax()),
        "prg" | "ch" | "ppo" => Some(clipper_syntax()),
        "asm" | "inc" | "s" => Some(asm_syntax()),
        "pas" | "dpr" | "pp" => Some(pascal_syntax()),
        "cbl" | "cob" => Some(cobol_syntax()),
        "for" | "f" | "f90" | "f95" => Some(fortran_syntax()),
        "lsp" | "el" | "scm" | "clj" => Some(lisp_syntax()),
        "mak" | "rmk" | "mk" | "makefile" => Some(makefile_syntax()),
        _ => None,
    }
}

/// Returns a built-in `SyntaxDef` by its display name (case-insensitive).
pub fn for_name(name: &str) -> Option<SyntaxDef> {
    match name.trim().to_ascii_lowercase().as_str() {
        "rust" => Some(rust_syntax()),
        "c/c++" | "c" | "cpp" => Some(c_cpp_syntax()),
        "java/go/c#" | "java" | "go" | "c#" => Some(java_like_syntax()),
        "python" | "py" => Some(python_syntax()),
        "javascript/typescript" | "javascript" | "typescript" | "js" | "ts" => Some(js_ts_syntax()),
        "html/xml" | "html" | "xml" => Some(html_xml_syntax()),
        "css/scss" | "css" | "scss" => Some(css_syntax()),
        "json" => Some(json_syntax()),
        "yaml" | "yml" => Some(yaml_syntax()),
        "toml/ini" | "toml" | "ini" => Some(toml_ini_syntax()),
        "sql" => Some(sql_syntax()),
        "markdown" | "md" => Some(markdown_syntax()),
        "shell/powershell/batch" | "shell" | "bash" | "powershell" => Some(shell_syntax()),
        "aml" => Some(aml_syntax()),
        "diff/patch" | "diff" | "patch" => Some(diff_syntax()),
        "clipper/xbase" | "clipper" | "xbase" | "prg" => Some(clipper_syntax()),
        "assembly" | "asm" => Some(asm_syntax()),
        "pascal/delphi" | "pascal" | "delphi" => Some(pascal_syntax()),
        "cobol" | "cbl" => Some(cobol_syntax()),
        "fortran" | "for" => Some(fortran_syntax()),
        "lisp/scheme" | "lisp" | "scheme" => Some(lisp_syntax()),
        "makefile" | "make" => Some(makefile_syntax()),
        _ => None,
    }
}

/// Returns the list of built-in language names (22 languages, exceeding `FEATURES.DOC`'s 20+).
pub fn supported_languages() -> &'static [&'static str] {
    &[
        "Rust",
        "C/C++",
        "Java/Go/C#",
        "Python",
        "JavaScript/TypeScript",
        "HTML/XML",
        "CSS/SCSS",
        "JSON",
        "YAML",
        "TOML/INI",
        "SQL",
        "Markdown",
        "Shell/PowerShell/Batch",
        "AML",
        "Diff/Patch",
        "Clipper/xBase",
        "Assembly",
        "Pascal/Delphi",
        "COBOL",
        "Fortran",
        "Lisp/Scheme",
        "Makefile",
    ]
}

fn rust_syntax() -> SyntaxDef {
    let mut s = base_def("Rust", false);
    s.symbol_set_1 = "(){}[]+-*/%=!<>&|^~?:;.,#@".into();
    s.string_chars = "\"".into();
    s.escape_char = Some('\\');
    s.eol_comment_1 = "//".into();
    s.block_comment_1_start = "/*".into();
    s.block_comment_1_end = "*/".into();
    s.add_keywords([
        "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum",
        "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod",
        "move", "mut", "pub", "ref", "return", "self", "Self", "static", "struct", "super",
        "trait", "true", "type", "unsafe", "use", "where", "while", "bool", "char", "str",
        "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize",
        "f32", "f64", "Option", "Some", "None", "Result", "Ok", "Err", "Vec", "String", "Box",
    ]);
    s
}

fn c_cpp_syntax() -> SyntaxDef {
    let mut s = base_def("C/C++", false);
    s.symbol_set_1 = "(){}[]+-*/%=!<>&|^~?:;.,#".into();
    s.string_chars = "\"'".into();
    s.escape_char = Some('\\');
    s.eol_comment_1 = "//".into();
    s.block_comment_1_start = "/*".into();
    s.block_comment_1_end = "*/".into();
    s.add_keywords([
        "auto", "break", "case", "char", "class", "const", "constexpr", "continue", "default",
        "delete", "do", "double", "else", "enum", "extern", "false", "float", "for", "goto",
        "if", "inline", "int", "long", "namespace", "new", "nullptr", "operator", "private",
        "protected", "public", "return", "short", "signed", "sizeof", "static", "struct",
        "switch", "template", "this", "throw", "true", "try", "typedef", "typename", "union",
        "unsigned", "using", "virtual", "void", "volatile", "while", "include", "define",
        "ifdef", "ifndef", "endif", "pragma", "NULL", "size_t", "uint8_t", "uint32_t", "int32_t",
    ]);
    s
}

fn java_like_syntax() -> SyntaxDef {
    let mut s = base_def("Java/Go/C#", false);
    s.symbol_set_1 = "(){}[]+-*/%=!<>&|^~?:;.,@".into();
    s.string_chars = "\"'".into();
    s.escape_char = Some('\\');
    s.eol_comment_1 = "//".into();
    s.block_comment_1_start = "/*".into();
    s.block_comment_1_end = "*/".into();
    s.add_keywords([
        "abstract", "boolean", "break", "byte", "case", "catch", "chan", "char", "class",
        "const", "continue", "default", "defer", "do", "double", "else", "enum", "extends",
        "false", "final", "finally", "float", "for", "func", "go", "if", "implements",
        "import", "int", "interface", "long", "map", "namespace", "new", "nil", "null",
        "override", "package", "private", "protected", "public", "range", "return", "select",
        "short", "static", "string", "struct", "super", "switch", "this", "throw", "throws",
        "true", "try", "type", "using", "var", "void", "while", "String", "Object",
    ]);
    s
}

fn python_syntax() -> SyntaxDef {
    let mut s = base_def("Python", false);
    s.symbol_set_1 = "(){}[]+-*/%=!<>&|^~:,@.".into();
    s.string_chars = "\"'".into();
    s.escape_char = Some('\\');
    s.eol_comment_1 = "#".into();
    s.block_comment_1_start = "\"\"\"".into();
    s.block_comment_1_end = "\"\"\"".into();
    s.add_keywords([
        "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class",
        "continue", "def", "del", "elif", "else", "except", "finally", "for", "from", "global",
        "if", "import", "in", "is", "lambda", "match", "nonlocal", "not", "or", "pass",
        "raise", "return", "try", "while", "with", "yield", "self", "print", "len", "range",
        "dict", "list", "set", "tuple", "str", "int", "float", "bool",
    ]);
    s
}

fn js_ts_syntax() -> SyntaxDef {
    let mut s = base_def("JavaScript/TypeScript", false);
    s.symbol_set_1 = "(){}[]+-*/%=!<>&|^~?:;.,".into();
    s.string_chars = "\"'`".into();
    s.escape_char = Some('\\');
    s.eol_comment_1 = "//".into();
    s.block_comment_1_start = "/*".into();
    s.block_comment_1_end = "*/".into();
    s.add_keywords([
        "any", "as", "async", "await", "boolean", "break", "case", "catch", "class", "const",
        "continue", "debugger", "default", "delete", "do", "else", "enum", "export", "extends",
        "false", "finally", "for", "from", "function", "if", "implements", "import", "in",
        "instanceof", "interface", "let", "new", "null", "number", "of", "private",
        "protected", "public", "readonly", "return", "static", "string", "super", "switch",
        "this", "throw", "true", "try", "type", "typeof", "undefined", "var", "void", "while",
        "yield", "console", "window", "document", "Promise", "Array", "Object",
    ]);
    s
}

fn html_xml_syntax() -> SyntaxDef {
    let mut s = base_def("HTML/XML", true);
    s.symbol_set_1 = "<>/=?!".into();
    s.string_chars = "\"'".into();
    s.block_comment_1_start = "<!--".into();
    s.block_comment_1_end = "-->".into();
    s.add_keywords([
        "html", "head", "body", "title", "meta", "link", "style", "script", "div", "span",
        "p", "a", "img", "ul", "ol", "li", "table", "thead", "tbody", "tr", "th", "td",
        "header", "footer", "main", "section", "nav", "article", "h1", "h2", "h3", "h4",
        "pre", "code", "form", "input", "button", "label", "svg", "path", "class", "id",
        "href", "src", "alt", "rel", "type", "content", "name", "charset", "lang", "doctype",
    ]);
    s
}

fn css_syntax() -> SyntaxDef {
    let mut s = base_def("CSS/SCSS", true);
    s.symbol_set_1 = "{}()[]:;.,#+-*/%>~".into();
    s.string_chars = "\"'".into();
    s.eol_comment_1 = "//".into();
    s.block_comment_1_start = "/*".into();
    s.block_comment_1_end = "*/".into();
    s.add_keywords([
        "display", "position", "flex", "grid", "color", "background", "border", "margin",
        "padding", "width", "height", "font", "text", "align", "justify", "overflow",
        "opacity", "transform", "transition", "z-index", "box-shadow", "border-radius",
        "media", "import", "keyframes", "root", "hover", "focus", "important", "none",
        "block", "inline", "relative", "absolute", "fixed", "sticky", "auto", "solid",
    ]);
    s
}

fn json_syntax() -> SyntaxDef {
    let mut s = base_def("JSON", false);
    s.symbol_set_1 = "{}[]:,".into();
    s.string_chars = "\"".into();
    s.escape_char = Some('\\');
    s.eol_comment_1 = "//".into();
    s.add_keywords(["true", "false", "null"]);
    s
}

fn yaml_syntax() -> SyntaxDef {
    let mut s = base_def("YAML", true);
    s.symbol_set_1 = ":[]{}|-".into();
    s.string_chars = "\"'".into();
    s.escape_char = Some('\\');
    s.eol_comment_1 = "#".into();
    s.add_keywords([
        "true", "false", "null", "yes", "no", "on", "off", "name", "jobs", "steps", "uses",
        "run", "with", "env", "if", "needs", "runs-on", "permissions", "strategy", "matrix",
    ]);
    s
}

fn toml_ini_syntax() -> SyntaxDef {
    let mut s = base_def("TOML/INI", false);
    s.symbol_set_1 = "[]{}.,=".into();
    s.string_chars = "\"'".into();
    s.escape_char = Some('\\');
    s.eol_comment_1 = "#".into();
    s.eol_comment_2 = ";".into();
    s.add_keywords(["true", "false"]);
    s
}

fn sql_syntax() -> SyntaxDef {
    let mut s = base_def("SQL", true);
    s.symbol_set_1 = "(),.;=<>!+-*/".into();
    s.string_chars = "'".into();
    s.eol_comment_1 = "--".into();
    s.block_comment_1_start = "/*".into();
    s.block_comment_1_end = "*/".into();
    s.add_keywords([
        "select", "from", "where", "insert", "into", "values", "update", "set", "delete",
        "create", "table", "index", "view", "drop", "alter", "add", "join", "inner", "left",
        "right", "outer", "on", "as", "and", "or", "not", "in", "is", "null", "like", "order",
        "by", "group", "having", "limit", "offset", "distinct", "union", "all", "case", "when",
        "then", "else", "end", "primary", "key", "foreign", "references", "count", "sum",
        "avg", "min", "max", "begin", "commit", "rollback",
    ]);
    s
}

fn markdown_syntax() -> SyntaxDef {
    let mut s = base_def("Markdown", true);
    s.symbol_set_1 = "#*`_[]()>-|".into();
    s.string_chars = "`".into();
    s.eol_comment_1 = "> ".into();
    s.block_comment_1_start = "<!--".into();
    s.block_comment_1_end = "-->".into();
    s.options.highlight_numbers = false;
    s
}

fn shell_syntax() -> SyntaxDef {
    let mut s = base_def("Shell/PowerShell/Batch", true);
    s.symbol_set_1 = "(){}[]+-*/%=!<>&|$;:,".into();
    s.string_chars = "\"'".into();
    s.escape_char = Some('\\');
    s.eol_comment_1 = "#".into();
    s.eol_comment_2 = "::".into();
    s.add_keywords([
        "if", "then", "else", "elif", "fi", "for", "foreach", "in", "do", "done", "while",
        "case", "esac", "function", "return", "exit", "export", "local", "echo", "set",
        "unset", "shift", "true", "false", "param", "try", "catch", "finally", "throw",
        "switch", "break", "continue", "rem", "call", "goto", "errorlevel",
    ]);
    s
}

fn aml_syntax() -> SyntaxDef {
    let mut s = base_def("AML", true);
    s.symbol_set_1 = "(){}[]+-*/%=!<>&|^~?:;.,".into();
    s.string_chars = "\"'".into();
    s.escape_char = Some('\\');
    s.eol_comment_1 = "//".into();
    s.block_comment_1_start = "/*".into();
    s.block_comment_1_end = "*/".into();
    s.add_keywords([
        "object", "function", "event", "key", "variable", "constant", "var", "if", "then",
        "elseif", "else", "end", "while", "loop", "repeat", "until", "case", "when",
        "otherwise", "return", "break", "continue", "include", "forward", "private",
        "public", "pass", "passprev", "ref", "and", "or", "not", "in", "mod", "shl", "shr",
        "menu", "menubar", "item", "databuf", "syntax", "keyword", "library", "color", "on",
        "true", "false", "ON", "OFF",
    ]);
    s
}

fn diff_syntax() -> SyntaxDef {
    let mut s = base_def("Diff/Patch", false);
    s.options.highlight_numbers = false;
    s.eol_comment_1 = "+".into();
    s.eol_comment_1_col = 1;
    s.eol_comment_2 = "-".into();
    s.eol_comment_2_col = 1;
    s.colors.eol_comment1 = ColorAttr::from_fg_bg(10, 1); // brightgreen for + lines
    s.colors.eol_comment2 = ColorAttr::from_fg_bg(12, 1); // brightred for - lines
    s.colors.keyword = ColorAttr::from_fg_bg(14, 1);
    s.add_keywords(["diff", "index", "@@"]);
    s
}

fn clipper_syntax() -> SyntaxDef {
    let mut s = base_def("Clipper/xBase", true);
    s.symbol_set_1 = "(){}[]+-*/%=!<>&|^~?:;.,#@$".into();
    s.string_chars = "\"'".into();
    s.eol_comment_1 = "//".into();
    s.eol_comment_2 = "&&".into();
    s.block_comment_1_start = "/*".into();
    s.block_comment_1_end = "*/".into();
    s.add_keywords([
        "announce", "begin", "break", "case", "declare", "do", "else", "elseif", "endcase",
        "enddo", "endif", "exit", "external", "field", "for", "function", "if", "init", "local",
        "loop", "memvar", "next", "otherwise", "parameters", "private", "procedure", "public",
        "recover", "request", "return", "sequence", "static", "step", "to", "using", "while",
        "nil", "set", "use", "index", "select", "replace", "append", "delete", "commit",
        "aadd", "ascan", "asort", "alltrim", "chr", "ctod", "dtoc", "empty", "len", "substr",
        "str", "val", "upper", "lower", "say", "get", "read", "clear", "alert",
    ]);
    s
}

fn asm_syntax() -> SyntaxDef {
    let mut s = base_def("Assembly", true);
    s.symbol_set_1 = "[]+-*/:,@.".into();
    s.string_chars = "\"'".into();
    s.eol_comment_1 = ";".into();
    s.add_keywords([
        "mov", "push", "pop", "call", "ret", "retf", "jmp", "je", "jne", "jz", "jnz", "jg", "jl",
        "cmp", "test", "add", "sub", "inc", "dec", "mul", "div", "and", "or", "xor", "not", "shl",
        "shr", "lea", "nop", "int", "loop", "proc", "endp", "segment", "ends", "assume", "public",
        "extern", "extrn", "include", "db", "dw", "dd", "dq", "equ", "macro", "endm", "end",
        "model", "near", "far", "byte", "word", "dword", "ptr", "offset",
    ]);
    s
}

fn pascal_syntax() -> SyntaxDef {
    let mut s = base_def("Pascal/Delphi", true);
    s.symbol_set_1 = "()[]+-*/=<>:;,^@.".into();
    s.string_chars = "'".into();
    s.eol_comment_1 = "//".into();
    s.block_comment_1_start = "{".into();
    s.block_comment_1_end = "}".into();
    s.block_comment_2_start = "(*".into();
    s.block_comment_2_end = "*)".into();
    s.add_keywords([
        "program", "unit", "interface", "implementation", "uses", "begin", "end", "procedure",
        "function", "var", "const", "type", "record", "object", "class", "array", "of", "set",
        "string", "integer", "real", "boolean", "char", "if", "then", "else", "for", "to",
        "downto", "do", "while", "repeat", "until", "case", "with", "and", "or", "not", "div",
        "mod", "in", "nil", "true", "false", "try", "except", "finally", "raise", "result",
    ]);
    s
}

fn cobol_syntax() -> SyntaxDef {
    let mut s = base_def("COBOL", true);
    s.symbol_set_1 = "()+-*/=<>.,".into();
    s.string_chars = "\"'".into();
    s.eol_comment_1 = "*".into();
    s.eol_comment_1_col = 7;
    s.add_keywords([
        "identification", "environment", "data", "procedure", "division", "section",
        "working-storage", "linkage", "file", "select", "assign", "fd", "pic", "picture", "value",
        "perform", "until", "varying", "move", "to", "display", "accept", "compute", "add",
        "subtract", "multiply", "divide", "if", "else", "end-if", "evaluate", "when", "end-evaluate",
        "open", "close", "read", "write", "call", "goback", "stop", "run", "exit", "not", "and", "or",
    ]);
    s
}

fn fortran_syntax() -> SyntaxDef {
    let mut s = base_def("Fortran", true);
    s.symbol_set_1 = "()+-*/=<>.,:".into();
    s.string_chars = "\"'".into();
    s.eol_comment_1 = "!".into();
    s.add_keywords([
        "program", "subroutine", "function", "module", "use", "implicit", "none", "integer",
        "real", "double", "precision", "character", "logical", "dimension", "parameter", "common",
        "do", "enddo", "if", "then", "else", "elseif", "endif", "select", "case", "call",
        "return", "stop", "end", "read", "write", "print", "open", "close", "format", "continue",
    ]);
    s
}

fn lisp_syntax() -> SyntaxDef {
    let mut s = base_def("Lisp/Scheme", true);
    s.symbol_set_1 = "()'`,".into();
    s.string_chars = "\"".into();
    s.escape_char = Some('\\');
    s.eol_comment_1 = ";".into();
    s.add_keywords([
        "defun", "defmacro", "defvar", "defparameter", "define", "lambda", "let", "let*", "if",
        "cond", "when", "unless", "case", "car", "cdr", "cons", "list", "append", "setq", "setf",
        "quote", "progn", "begin", "loop", "do", "mapcar", "apply", "funcall", "and", "or", "not",
        "eq", "eql", "equal", "null", "nil", "t",
    ]);
    s
}

fn makefile_syntax() -> SyntaxDef {
    let mut s = base_def("Makefile", false);
    s.symbol_set_1 = ":=?$()@{}[]/\\+-*".into();
    s.string_chars = "\"'".into();
    s.eol_comment_1 = "#".into();
    s.add_keywords([
        "ifdef", "ifndef", "ifeq", "ifneq", "else", "endif", "include", "define", "endef",
        "export", "unexport", "override", "vpath", "PHONY", "all", "clean", "install", "test",
    ]);
    s
}
