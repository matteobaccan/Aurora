# 07 — Complete Aurora/32 Feature Checklist

Traceability matrix of all Aurora/32 v3.3 features (sources: `FEATURES.DOC`, `WHATSNEW.DOC`, `USER.DOX`) to track progress piece by piece.

Legend: `[ ]` To do · `[~]` In progress (core implemented, refinement/integration pending) · `[x]` Completed and tested

---

## 1. Core Engine & Architecture
- [x] Complete specifications and Cargo workspace layout (`M0`)
- [x] File load/save for UTF-8, UTF-8 BOM + fallback CP437, Windows-1252, ISO-8859-1 (`M2`)
- [x] Unlimited line length (`M2`)
- [x] Arbitrary 1–2 byte line delimiters (`CRLF`, `LF`, `CR`, `Custom1`/`Custom2`) (`M2`)
- [x] Binary mode (`binarylen`) and hexadecimal rendering (Hex mode) (`M2`, `M6`)
- [~] Compatible CLI (`file`, `-x`, `--eval`, `--bootpath`, `--preview`) — interactive raw-mode loop and `-c` remaining (`M8`)

## 2. AML Macro Language & Runtime
- [x] Preprocessor/directives `#if`/`#elseif`/`#else`/`#end`, `#exec`/`#endexec`, `include` (`M3`, `M4`)
- [x] Complete Lexer and Parser for all 26 statements and 13 precedence levels (`M3`)
- [x] Error-free parsing of all **147/147 real compilable `.AML` files** in `D:\a` (27,903 lines!) (`M3`)
- [x] Execution VM with dynamic types, 1-based arrays, `ref`, `arg`, `format :`, `[]` slicing (`M4`)
- [x] Object system with dynamic multiple inheritance (`object`, `settype`, `setobjtype`, `pass`) (`M4`)
- [x] Dynamic evaluation `eval`, loading via `loadobject`/`runmacro` (`M4`)
- [x] Statements `databuf`, `menu`, `menubar`, `keyword`, `library` (with cross-platform shims) (`M4`, `M5`)
- [~] Engine built-ins (`aurora-aml`): ~120 core built-ins implemented and tested (including real execution of `SIEVE.AML` and `SYN/XC.AML`); remaining UI/file/print built-ins to be completed incrementally (`M4`, `M6`)
- [~] `LIB.X` reconstruction (`aurora-lib/aml/lib.aml`): 8-object hierarchy + ~35 core functions implemented; interactive dialog boxes, interactive pull-down menus, and full file manager remaining (`M7`)

## 3. Editing, Cursors, Blocks, Undo & Folding
- [x] Multi-file, multi-buffer, multi-cursor editing with virtual space and cursor stack (`M2`)
- [x] Insert / overstrike modes (`M2`)
- [x] Margins, centering/justification (`justblock`) (`M2`)
- [x] Tabs and `actualcol`/`apparentcol` conversion, `entab`/`detab` (`M2`)
- [x] `line`, `column`, `char`, `stream` marks + multiple marks (`M2`)
- [x] Block operations: `copyblock`, `copyblockover`, `deleteblock`, `fillblock`, `shiftblock`, `caseblock`, `sortblock`, `justblock`, `tabblock` (`M2`)
- [x] Unlimited multi-level Undo/Redo with grouping (`undobegin`/`undoend`/`undocursor`) (`M2`)
- [x] Folding and outlining: open/closed, nested folds, `actualrow`/`apparentrow` (`M2`)
- [x] Bookmarks (`setbook`, `getbook`, `destroybook`) (`M2`)
- [ ] Multiple internal clipboards + system clipboard integration (`arboard`/OSC 52) (`M6`, `M8`)

## 4. Search, Replace & RegExp
- [x] Full Aurora RegExp dialect (`^`, `$`, `.`, `[]`, `[~]`, `?`, local-precedence `|`, lazy `*`/`+`, greedy `@`/`#`, `{}` tags, `\0..\9`, `\xHH`) (`M1`)
- [x] Integrated buffer `find` and `replace` with `i`, `r`, `w`, `x`, `b`, `a` options and mark bounds (`M2`)
- [ ] Incremental search (`isearch`), find occurrences (`findo`), bracket matching (`gotomatch`), jump to errors (`gotoerror`) (`M7`, `M8`)
- [ ] Multi-file search and replace (`SCAN`, `SCAN2`, `SCAN3`, `GLOBREPL`, `WHERE`) (`M8`)

## 5. Syntax Highlighting
- [x] `syntax` + `keyword` engine with single/multi-line comments, strings, escapes, numbers, operators, and persistent cross-line state (`M5`)
- [x] Loading and execution of `SYN/XC.AML` (and parsing of all 26 `SYN/*.AML` files) (`M5`)
- [x] Support for `hiliteword` (custom per-word color), cursor line, and modified lines (`M5`, `M6`)

## 6. TUI User Interface, Windows, Menus & Mouse
- [x] Double-buffered pannable virtual screen with diff renderer (`VirtualScreen`) (`M6`)
- [x] Overlapping MDI windows with z-order, Unicode borders from CP437, shadows, titles, controls, scrollbars, `tile`, `getregion` hit-testing, buffer + hex + video windows (`M6`)
- [x] ANSI/VT100 terminal backend + `HeadlessBackend` for snapshot testing (`M6`)
- [ ] Cross-platform raw-mode input loop (`crossterm`: full keyboard + mouse click/drag/double/triple) (interactive `M6`)
- [ ] Menu bar, interactive pull-down menus, prompts (4 styles), programmable dialog boxes (`M7`)

## 7. File Manager, Macros, Projects & Utilities
- [~] File Manager (`fmgr` object + basic stub in `lib.aml`; directory listing and batch operations remaining) (`M7`, `M8`)
- [ ] Desktop, history, and project (`default.prj`) save/restore (`M7`, `M8`)
- [ ] Key macros (`record`/`playkey`/`savekey`/`openkey`) (`M7`, `M8`)
- [ ] As-you-type translations (`TRAN.AML`) and templates (`TEMPLATE.AML`) (`M8`)
- [ ] Interactive OS shell (`system`, `run`, `runcap`, `shell`) and printing (`M8`)
