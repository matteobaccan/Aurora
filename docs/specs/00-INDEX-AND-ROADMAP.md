# Aurora-RS — Specification Index and Rewrite Roadmap

**Project**: Cross-platform Rust rewrite of **The Aurora Editor/32 v3.3** (*nText Research*, 1993–1998).  
**Official Repository**: [https://github.com/matteobaccan/Aurora](https://github.com/matteobaccan/Aurora)  
**Strategy**: Native Rust engine + full **AML (Aurora Macro Language)** compatibility + open reconstruction of `LIB.X`, enabling execution of all **148 existing `.AML` files (27,903 lines)** including all local customizations, with modern **UTF-8 / CP437 / Windows-1252 / Binary-Hex** support and a **cross-platform terminal TUI** (Windows, Linux, macOS).

---

## Specification Documentation Index

| # | Document | Contents |
|---|---|---|
| 00 | [00-INDEX-AND-ROADMAP.md](./00-INDEX-AND-ROADMAP.md) | Vision, quantitative inventory, incremental roadmap (M0–M9), and acceptance criteria |
| 01 | [01-ARCHITECTURE.md](./01-ARCHITECTURE.md) | Cargo workspace architecture, dependencies, memory/encoding model, cross-platform strategy |
| 02 | [02-AML-LANGUAGE.md](./02-AML-LANGUAGE.md) | Formal specification of the AML language (lexicon, grammar, precedence, OOP, events, preprocessor, `library`) |
| 03 | [03-BUILTIN-FUNCTIONS.md](./03-BUILTIN-FUNCTIONS.md) | Complete catalog of all ~351 built-in engine functions (`A.EXE`) mapped to Rust crates |
| 04 | [04-LIBX-RECONSTRUCTION.md](./04-LIBX-RECONSTRUCTION.md) | Specification of all ~114 library functions and object hierarchy from `LIB.X` to be reconstructed in open source (`LIB.AML` / Rust) |
| 05 | [05-BUFFER-EDITING-REGEX.md](./05-BUFFER-EDITING-REGEX.md) | Text engine: buffers, cursors, bookmarks, marks, blocks, undo/redo, folding, encoding/hex, full RegExp dialect |
| 06 | [06-TUI-WINDOWS-EVENTS.md](./06-TUI-WINDOWS-EVENTS.md) | Virtual screen, MDI windows, menus/menubars, syntax highlighting engine, event queue, and `crossterm` ↔ AML keycodes |
| 07 | [07-FEATURES-CHECKLIST.md](./07-FEATURES-CHECKLIST.md) | Complete traceability matrix of all Aurora/32 features (from `FEATURES.DOC` and `USER.DOX`) |

---

## Actual Inventory of Aurora/32 v3.3 (sources in `D:\a`)

- **Binary engine**: `A.EXE` (PE32 x86, Visual C++ 1998, 315 KB, ~582 functions decompiled in `a.asm`).
- **Existing AML source code**: **148 `.AML` files** totaling **27,903 lines** (`MAIN.AML`, `EXT.AML`, `KBD.AML`, `MENU.AML`, `MOUSE.AML`, `SYNTAX.AML`, `CONFIG.AML`, `COLOR.AML`, `SYSTEM.AML`, `DEFINE.AML`, `TRAN.AML`, `CFG/`, `MACRO/`, `SYN/`, `STYLE/`, `PALETTE/`).
- **API surface to reimplement**:
  - **26 AML statements / directives** (including `#if`, `#exec`, `include`, `databuf`, `menu`, `menubar`, `keyword`, `library`).
  - **~351 built-in functions** (native engine).
  - **~114 library functions** + **8 base objects** (`prf`, `a`, `mon`, `win`, `prompt`, `edit_fmgr`, `popup`, `fmgr`, `edit`) originally in `LIB.X` (without `.AML` source).
  - **8 internal built-in events** (`<compiling>`, `<destroy>`, `<display>`, `<loading>`, `<paint>`, `<printing>`, `<saving>`, `<status>`) + **15 library `on*` hooks** + keyboard and mouse events.
  - **OS dependencies in `.AML` files**: almost none! Only 2 `library` blocks in `EXT.AML` (`SetConsoleTitleA` and `ShellExecuteA`, already guarded by `#if getos == "Win32Console"`) and no actual usage of `machine`/`peek`/`poke`/`addr`.

---

## Incremental Roadmap (Piece by Piece)

Each milestone produces **compilable, tested, and independently verifiable** software, building bottom-up toward full `MAIN.AML` loading.

### Milestone M0 — Foundations and Specifications *(completed)*
- **Goal**: Complete specifications in `docs/specs/` and Cargo workspace skeleton (`aurora-rs`).
- **Acceptance criteria**: `cargo check --workspace` and `cargo test --workspace` pass across all crates.

### Milestone M1 — Aurora RegExp Engine (`aurora-regex`)
- **Goal**: 100% implementation of Aurora's RegExp dialect (`^`, `$`, `.`, `[...]`, `[~...]`, `?`, `|`, lazy `*`/`+`, greedy `@`/`#`, `{...}` groups/tags, `\0`..`\9`, `\xHH`, options `i`/`r`/`w`/`b`).
- **Why first**: Fully self-contained module, critical for `find`, `replace`, `pos`, `parse`, `scanfile`, and easy to verify with hundreds of unit tests.
- **Acceptance criteria**: Complete test suite covering all examples from `REGEXP.DOX` + edge-case tests (Unicode, binary, reverse search, mark bounds).

### Milestone M2 — Buffer, Editing, Mark, Undo, and Fold Engine (`aurora-buffer`)
- **Goal**: Multi-buffer management (UTF-8 / CP437 / Win1252 / Binary-Hex), cursors with stack (`pushcursor`/`popcursor`), bookmarks, marks (`line`/`column`/`char`/`stream`), block operations (copy/move/delete/overlay/fill/shift/sort/format/justify/entab-detab/case), unlimited undo/redo with `undobegin`/`undoend`/`undocursor`, nested folding.
- **Acceptance criteria**: Automated tests for every editing operation, CRLF/LF/CR/CP437/UTF-8/binary file round-trips, and stress tests on files > 100 MB.

### Milestone M3 — AML Language: Preprocessor, Lexer, Parser, and AST (`aurora-aml`)
- **Goal**: Parse **all 148 real `.AML` files** in `D:\a` without errors!
  - Directives `#if`/`#elseif`/`#else`/`#end`, `#exec`/`#endexec`, `include`.
  - Statements `object`, `function`, `event`, `key`, `menu`, `menubar`, `databuf`, `keyword`, `constant`, `variable`, `forward`, `library`.
  - Expressions with optional parentheses for function calls, string operators (`[]`, `::`, `length`), exact 13-level precedence hierarchy.
- **Acceptance criteria**: An integration test (`parse_all_aurora_aml`) successfully parses all 148 `.AML` files in `D:\a`.

### Milestone M4 — AML Runtime and VM (`aurora-aml`)
- **Goal**: AST → internal bytecode compiler (or optimized tree-walk/IR) + VM featuring:
  - Dynamic values (`Int(i32)` / `Str(Bytes/String)` / `Array` / `Ref`), implicit conversions identical to Aurora.
  - Object system with dynamic multiple inheritance (`settype`, `setobjtype`, `pass`, `passprev`, `lookup`, `set`, `send`, `sendobject`, `call`, `queue`).
  - Dynamic evaluation (`eval`), module loading (`loadobject`, `runmacro`, `compilemacro`), error handling (`geterror`, `seterror`).
  - All non-UI built-ins (strings, arrays, objects, events, file I/O, system, timers, buffers, cursors, marks, blocks, undo, fold, find/replace).
- **Acceptance criteria**: Headless execution of real pure-AML macros (e.g., `MACRO/SIEVE.AML`, `MACRO/SORTSTR.AML`, `MACRO/COUNTWRD.AML`, `MACRO/DELDUP.AML`, `MACRO/COMPRESS.AML`) producing results identical to Aurora/32.

### Milestone M5 — Syntax Highlighting Engine (`aurora-syntax`)
- **Goal**: Support the `keyword` statement and `syntax` built-in (single/multi-line comments, strings, escapes, numbers, operators, symbols, case sensitivity, per-category colors).
- **Acceptance criteria**: Loading and executing all 26 files in `D:\a\SYN\*.AML` (C, C#, Java, HTML, ASM, AML, SQL, Pascal, etc.) with verification of generated color spans.

### Milestone M6 — Virtual Screen, MDI Windows, and TUI Event Loop (`aurora-tui`)
- **Goal**: Cross-platform terminal backend (`crossterm`) with:
  - Pannable virtual screen (larger than the physical terminal), double buffering with cell-by-cell diffing.
  - Overlapping MDI windows (z-order, parent/child, configurable borders, shadows, titles, title bar controls, scrollbars, buffer/video client area, `hilite`).
  - Full translation of `crossterm` events (keyboard, modifiers, mouse click/drag/double/triple/chord, resize) into AML keycodes/events.
  - Cross-platform clipboard and timers (`settimer`, `setrepeat`, `setalarm`).
- **Acceptance criteria**: Interactive TUI demo with multi-buffer windows movable/resizable via mouse and keyboard, syntax highlighting, and smooth scrolling.

### Milestone M7 — `LIB.X` Reconstruction (`aurora-lib` / `lib.aml`)
- **Goal**: Implement all ~114 library functions and base objects (`prf`, `a`, `mon`, `win`, `prompt`, `edit_fmgr`, `popup`, `fmgr`, `edit`):
  - Window management (`maximize`, `minimize`, `restore`, `tile`, `cascade`, `splitwin`, `winlist`, `sizewin`, `toolbar`).
  - Menus and menubars (`gotomenu`, `gotobar`, `popup`, `submenu`).
  - Prompts and dialog boxes (`askbox`, `askbox1`, `askline`, `msgbox`, `okbox`, `yncbox`, `dialog`, `field`, `button`, `groupbox`, `listbox`, `getdialog`, `showdialog`, history).
  - Primary editing (`open`, `openbuf`, `opennew`, `save`, `close`, `filelist`, `search`, `gotomatch`, `gotoerror`).
  - File Manager (`fmark`, `fcommand`, `fsort`, `fup`, `fupdate`, `fgetfile`), Desktop/History (`savedesk`, `opendesk`, `savehistory`, `openhistory`), Key Macros (`record`, `playkey`, `savekey`, `openkey`).
- **Acceptance criteria**: `aurora-rs` boots and interactively renders its full `MAIN.AML` (menus, toolbar, multi-window editor, prompts, dialogs, file manager).

### Milestone M8 — Full Compatibility with Existing `.AML` Files and Customizations
- **Goal**: Run the entire `D:\a` suite directly: `MAIN.AML`, `EXT.AML`, `KBD.AML`, `MENU.AML`, `MOUSE.AML`, `CONFIG.AML`, `COLOR.AML`, `SYNTAX.AML`, `TRAN.AML`, all `CFG/*.AML`, all `MACRO/*.AML`, `STYLE/*.AML`, `PALETTE/*.AML`.
- **Acceptance criteria**: End-to-end tests covering file opening, multi-file search/replace (`SCAN`/`SCAN3`), folding, hex mode, file manager, `TRAN.AML` macros, desktop save/restore, and `default.prj`.

### Milestone M9 — Polish, Performance, Packaging, and Optional Modernizations *(completed in v0.2.0)*
- **Goal**: Authentic borderless Aurora/32 graphics & VGA RGB palette, single-binary zero-dependency packaging for Windows / Linux / macOS, full CLI alignment (`--aml-dir`, `--run`/`-x`, `--eval`/`-c`, `--boot`, `--parse`, `--parse-dir`, `--palette`, `--render`/`--preview`, `--desk`, `file:line`, `file/bN`), `KBD.AML` + `a.asm` keybindings, two-press marking, unsaved-changes confirmation dialog, floating 7-row `Alt+E` Prompt with history, and Macro List dialog.
