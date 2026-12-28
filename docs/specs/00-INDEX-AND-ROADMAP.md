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
| 08 | [08-PARITY-GAP-ANALYSIS.md](./08-PARITY-GAP-ANALYSIS.md) | Exhaustive P0–P3 parity gap audit comparing Aurora/32 v3.3 (`D:\a\`) vs `aurora-rs v0.3.0` |
| 09 | [09-EDITOR-SETTINGS-FOLD-HEX-PRINT-SPEC.md](./09-EDITOR-SETTINGS-FOLD-HEX-PRINT-SPEC.md) | Spec for P0 fixes, per-window settings, Word Wrap/Tabs/Backup, 2-key chords, Folding, Bookmarks, Multi-Clipboard, Split Hex & Print (**M10–M11**) |
| 10 | [10-FMGR-PROMPT-WINDOWS-SESSION-SPEC.md](./10-FMGR-PROMPT-WINDOWS-SESSION-SPEC.md) | Spec for full Prompt editor, complete File Manager, Pan/Minimize/HScroll/Ruler/Synch, Session (`Default.prj`), Macro List CRUD & CLI (**M12**) |
| 11 | [11-AML-VM-LIBX-EVENTS-PARITY-SPEC.md](./11-AML-VM-LIBX-EVENTS-PARITY-SPEC.md) | Spec for AML parser/VM fixes, 33 missing built-ins, 21 semantic fixes, interactive AML Dialog bridge (`LIB.X`), and full Event Loop (**M13**) |
| 12 | [12-MACROS-DIALOGS-STYLES-SPEC.md](./12-MACROS-DIALOGS-STYLES-SPEC.md) | Spec for all 62+ standalone built-in macros, interactive visual tools (`Calcpad`/`Calendar`/`Clock`/`Clrchart`/`Stopwtch`/`ZapEm`), AML Dialog Builder bridge & 5 Keyboard Styles (**M14 / v0.5.0**) |
| 13 | [13-CONFIG-HUB-MOUSE-FOLDS-KBD-SPEC.md](./13-CONFIG-HUB-MOUSE-FOLDS-KBD-SPEC.md) | Spec for Interactive Configuration Hub (`CFG/*.AML`) + `aurora.cfg`, Full `MOUSE.AML` Drag Marking & Hex Click, Automatic Fold Loading, Count Occurrences & Context Help (**M15 / v0.6.0**) |
| 14 | [14-EXT-COMMANDS-BEAUTIFIER-FMGR-SPEC.md](./14-EXT-COMMANDS-BEAUTIFIER-FMGR-SPEC.md) | Spec for Complete `EXT.AML` Commands (`askrepkey`/`openword`/`caseword`/`quote`/`joinfixed`/`askcomplete`/`askasave`/`killhist`), `BeautyCode` & `Slang`, Live Syntax Switcher + Clipper/xBase, FMGR Formatting & Live Alarms (**M16 / v0.7.0**) |
| 15 | [15-CONFIG-KBD-PROMPT-INTNL-MODLINES-SPEC.md](./15-CONFIG-KBD-PROMPT-INTNL-MODLINES-SPEC.md) | Spec for `DefExt` Probing, Modified-Line Highlighting, Prompt Clipboard & Erase, `KBD.AML` Scroll/Line/AML Keys, `BootOpt`, `aurora.hst` Persistence, 11-Language `Longdate` & FMGR Sweep Mark (**M17 / v0.8.0**) |
| 16 | [16-TRAN-MOUSE-RAC-SAVEMAC-TRUNC-SPEC.md](./16-TRAN-MOUSE-RAC-SAVEMAC-TRUNC-SPEC.md) | Spec for Complete `TRAN.AML` Engine (Immediate/`*`-Delimited/Hot-Reload), Full `MOUSE.AML` (`MouMarkD`/`<ltriple>`/FMGR), `Replace/Append/Cancel` Save Dialog, `SaveMac` (`aurora.mac`), `TruncLength` & `<shift f12>`/`<ctrl f1>` (**M18 / v0.9.0**) |
| 17 | [17-V100-FINAL-PARITY-SPEC.md](./17-V100-FINAL-PARITY-SPEC.md) | Spec for Final Aurora/32 v3.3 Parity: All 7 `STYLE/*.AML` Keyboard Profiles, 22 Built-In Syntax Languages, Complete `CONFIG.AML` Behavior Flags (`MultCopy`/`CurHigh`/`CopyLine`/`DelLine`/`ClipLine`/`BakOvl`/`EOTLine`/`ExitOpen`/`ConTch`/`LineDlm`/`NameStyle`) (**M19 / v1.0.0**) |
| 18 | [18-EXT-ENTER-COMMENT-FORMAT-OPENOPT-TABOPT-SPEC.md](./18-EXT-ENTER-COMMENT-FORMAT-OPENOPT-TABOPT-SPEC.md) | Spec for Paired `oncomment` (`<!-- -->`/`{}`/`/* */`), `EnterIns`/`EnterOvl` (`s`/`i`/`n`) + EOL Translation, `<>` `gotomatch`, Auto-Paragraph Reformat, `OpenOpt` Placement & Real/Visible Tabs (**M20 / v1.1.0**) |
| 19 | [19-CONFIG-HUB-FMGR-INTNL-FORMAT-TABOPT-SPEC.md](./19-CONFIG-HUB-FMGR-INTNL-FORMAT-TABOPT-SPEC.md) | Spec for International FMGR Formatting, `FmgrOpt` (`h`/`d`), Reverse Sort, `InsAbove`, Multi-Paragraph `FormatOpt` (`k`/`r`/`j`), `TabOpt` (`o`/`h`), Complete Config Hub (`CFG/*.AML`) & Full `CONFIG.AML` Hydration (**M21 / v1.2.0**) |
| 20 | [20-WIN32-KEYS-STYLES-LITERAL-CURSOR-UNDO-SPEC.md](./20-WIN32-KEYS-STYLES-LITERAL-CURSOR-UNDO-SPEC.md) | Spec for Win32/Unix Multi-Modifier Keys, `KBD.AML` (`<alt f10>`, `<alt t>`, `<ctrl v>` `askeval`, `<ctrl tab>`), Expanded `STYLE/*.AML`, Binary `NUL` Literal, `BinaryLength` Prefill, Mouse-Mark Undo & Cursor Undo Restoration (**M22 / v1.3.0**) |
| 21 | [21-MODULAR-APP-LIVE-KBD-CONFIG-STYLE-CHORDS-SPEC.md](./21-MODULAR-APP-LIVE-KBD-CONFIG-STYLE-CHORDS-SPEC.md) | Spec for Modular `app/` Refactor, Live AML `KBD` Key Dispatch, Complete Remaining `CONFIG.AML` Options (`SearchOpt`/`SortOpt`/`LineStyle`/`VidStr`/`AutoSaveSecs`/`Prt*`), `InsAbove` `begabove` & Full WordStar/Brief/MultiEdit Chords (**M23 / v1.4.0**) |
| 22 | [22-LIVE-CHORDS-WINDOW-STYLES-OPEN-FLAGS-CONFIG-HUB-SPEC.md](./22-LIVE-CHORDS-WINDOW-STYLES-OPEN-FLAGS-CONFIG-HUB-SPEC.md) | Spec for Live AML Prefix Chords, Window Chrome Styles (`EditStyle`/`FmgrStyle`), `ReplaceOpt`/`SaveDialog`, Open `/n`/`/r` Flags, Prompt Word-Editing & Config Hub Expansion (**M24 / v1.5.0**) |
| 23 | [23-HOST-UI-BUILTINS-SHIFT-MARKS-FMGR-BATCH-SPEC.md](./23-HOST-UI-BUILTINS-SHIFT-MARKS-FMGR-BATCH-SPEC.md) | Spec for Real Host UI Built-Ins (`createwindow`/`setcolor`/`setdisplay`/`setborder`/`setframe`/`hilite`/`mono?`), Extended Shift Stream Marks, Reverse Search, CUA Redo, Goto Column & FMGR Batch Open (**M25 / v1.6.0**) |
| 24 | [24-REVERSE-SEARCH-CUT-UNDO-SEARCH-OPTS-COPYWIN-TABWIDTH-SPEC.md](./24-REVERSE-SEARCH-CUT-UNDO-SEARCH-OPTS-COPYWIN-TABWIDTH-SPEC.md) | Spec for Reverse Search at Col 1, Undoable Cut Marks, Search-Options-Aware Occurrences/Scan, Complete `copywin`, `InsAbove` Insert & Live `tab_width` Sync (**M26 / v1.7.0**) |
| 25 | [25-REPLACE-EMPTY-FOLD-SEARCH-RENAME-SYNTAX-MACRO-SPACE-SPEC.md](./25-REPLACE-EMPTY-FOLD-SEARCH-RENAME-SYNTAX-MACRO-SPACE-SPEC.md) | Spec for Empty-Replacement Adjacent Fix, Fold-Aware Search/Replace, Live Rename Syntax & Key Macro `<space>` Reload (**M27 / v1.7.0**) |
| 26 | [26-BINARY-CASE-SORT-SAVEALL-QUIT-DEDUP-ISEARCH-NEXT-SPEC.md](./26-BINARY-CASE-SORT-SAVEALL-QUIT-DEDUP-ISEARCH-NEXT-SPEC.md) | Spec for Binary `case`/`sort` Sync, `save_all` Backup, Shared-Buffer Quit Dedup, `Save As` Syntax/EOL & I-Search Next Match (**M28 / v1.7.0**) |
| 27 | [27-NESTED-AML-MODALS-HOT-RELOAD-MOUSE-SOUTH-PAINT-SPEC.md](./27-NESTED-AML-MODALS-HOT-RELOAD-MOUSE-SOUTH-PAINT-SPEC.md) | Spec for Nested AML Modal Loops, `<alt f2>` Live Hot-Reload, Live `MOUSE.AML`, South Status Bar & `<paint>`/`<status>` Events (**M29 / v1.7.0**) |
| 28 | [28-NESTED-POPUP-PICKFILE-DRAGGABLE-DIALOGS-100-PARITY-SPEC.md](./28-NESTED-POPUP-PICKFILE-DRAGGABLE-DIALOGS-100-PARITY-SPEC.md) | Spec for Nested Interactive AML `popup`/`pickfile` & Mouse-Draggable Modal Dialogs (**M30 / v1.7.0**) |
| 29 | [29-LIBX-FULL-BRIDGE-DIALOG-WIN-FMGR-KEYMAC-SPEC.md](./29-LIBX-FULL-BRIDGE-DIALOG-WIN-FMGR-KEYMAC-SPEC.md) | Spec for Complete `LIB.X` Bridge: Dialog `listbox`/`button`/`when*`, Window/Menu Control, `fmgr` & Key Macros (**M31 / v1.7.0**) |
| 30 | [30-FINAL-LIBX-TAIL-AND-INTENTIONAL-EXCLUSIONS-SPEC.md](./30-FINAL-LIBX-TAIL-AND-INTENTIONAL-EXCLUSIONS-SPEC.md) | Spec for Final `LIB.X` Micro-Tail (`nexthist`/`prevhist`/`pophistory`/`askhistory`, `savedesk`/`opendesk`, `sizekey`/`pankey`/`setdraw`/`submenu`) & Intentional 1998 Exclusions (**M32 / v1.7.0**) |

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

### Milestone M9 — Polish, Performance, Packaging, and Optional Modernizations *(completed in v0.2.0–v0.3.0)*
- **Goal**: Authentic borderless Aurora/32 graphics & VGA RGB palette, single-binary zero-dependency packaging for Windows / Linux / macOS, full CLI alignment, built-in standalone syntax highlighting (15 languages), 6 live palettes, Find/Replace/Sort dialogs, CP437 Line Draw & ASCII Chart, Split/Toolbar/Mouse MDI, F1 Help, Side-by-Side Diff, File Watcher, Git integration, and Large-File fast path.

### Milestone M10 — P0 Fixes, Exact Menu Routing, Syntax Parity & Core Editor Settings *(completed in v0.4.0, spec [09](./09-EDITOR-SETTINGS-FOLD-HEX-PRINT-SPEC.md))*
- Fix binary `/bN` save data loss, exact `(menu_name, item)` routing table (eliminating `editFold`/`editBlock`/`editMacro`/`fmgr` collisions), `<lbuttonup>` mouse release, undoable `Swap Lines`, `.AML`-before-`.X` resolution, and all 6 syntax engine bugs (`scan_back_lines`, EOL-vs-block precedence, `'f'` alt-fg, `'c'`/`'d'`, `numeric_symbol`, `onsyntax`).
- Implement per-window `WindowSettings` (`CONFIG.AML` `DefaultSet`), AutoIndent, Word Wrap & Live Word Wrap (`<ctrl w>`), Fixed/Variable/Smart Tabs (`<shift tab>`), Backup + `SaveOpt` + `AutoSave`, Match Character, two-key prefix chords (`<ctrl k>`, `<ctrl o>`, `<ctrl q>`), and missing `editEdit`/`editMark`/`editBlock`/`editFile`/`editSearch` commands.

### Milestone M11 — Complete Folding, Bookmarks, Multi-Clipboard, Split Hex & Print *(completed in v0.4.0, spec [09](./09-EDITOR-SETTINGS-FOLD-HEX-PRINT-SPEC.md))*
- Full 16-command undoable folding with `(N)` counts, open-fold markers, `FoldSign` persistence, and fold-aware cursor/search.
- Quick/Cycle/Named Bookmarks (`<ctrl 2>`, `<ctrl 6>`, `Booklist`) and Named Multi-Clipboard (Append, Paste Over, Clear, MarkType preservation, OS clipboard decoupled, `Clipview`).
- True window-level Split Hex View + interactive Hex Nibble Entry (`Tab`) and Page-Formatted Print & Export Engine.

### Milestone M12 — Prompt Editor, Full File Manager, Advanced MDI & Session Persistence *(completed in v0.4.0, spec [10](./10-FMGR-PROMPT-WINDOWS-SESSION-SPEC.md))*
- Full editable Prompt line (cursor, `<tab>` filename completion, popup history, 4 prompt styles, `/ibcenzlhrvp` options, full mouse support in all menus and dialogs).
- Complete File Manager (multi-file Move, recursive dir Copy/Move, Replace conflict dialog, Run/Print/Remove/Stats/Touch/Win32 Attributes, File Lists, Directory Tree, `Default Order`, `FmgrOpt`, status bar totals, multi-char incremental hotkey).
- Virtual Desktop Panning (`<ctrl f6>`), Window Minimize, Keyboard Move/Size (`<ctrl f5>`), 4-edge mouse resize, rendered Horizontal Scrollbar, restored window status line, Ruler, Synchronized Scrolling, Copy Window, `MENU.AML` bar 2 Toolbar, `Default.prj`/`SavePosition` session persistence, Macro List CRUD, Key Macros, International formatting, Context-Sensitive Help (`Shift+F1`/`F2`), and classic CLI flags.

### Milestone M13 — Full AML VM, Built-Ins, Interactive `LIB.X` Dialogs & Event Loop *(completed in v0.4.0, spec [11](./11-AML-VM-LIBX-EVENTS-PARITY-SPEC.md))*
- Parser/VM fixes (34 zero-arg built-ins, `this`/`obj[expr]`, arrays by-ref, `ref` writeback for built-ins, `public`/`private`, `#if` inside `case`, `databuf` append).
- Implement all 33 missing official built-ins and fix all 21 semantically mismatched built-ins.
- Wire interactive AML dialog builder (`dialog`/`field`/`button`/`groupbox`/`listbox`/`showdialog`/`getdialog`/`msgbox`/`askbox`/`popup`) into TUI + full event dispatch (8 `<...>` events, 16 `on*` hooks, 13 mouse events, timers/queue, `hiliteword`, `KBD.AML` & `STYLE/*.AML` emulation profiles), enabling all 62 classic `MACRO/*.AML` and `CFG/*.AML` to run natively.

### Milestone M14 — Complete Built-in Macro Suite (62+), Visual Tools, AML Dialog Builder & Keyboard Styles *(completed in v0.5.0, spec [12](./12-MACROS-DIALOGS-STYLES-SPEC.md))*
- Implement all 62 `MACLIST.DAT` entries + `Sweep` natively in standalone Rust (`crates/aurora-cli/src/macros.rs`), covering text/block processing, multi-file tools (`Globrepl`, `Where`, `Countlin`, `Sweep`), and full interactive VGA widgets (`Calcpad`, `Calendar`, `Calen4`, `Clock`, `Clrchart`, `Stopwtch`, `Alarm`, `Keycodes`, `Scrsaver`, `ZapEm`, `Vcursor`, `Winclock`, `Template`, `Dlgdemo`).
- Bridge `LIB.X` AML Dialog Builder (`dialog`/`field`/`button`/`groupbox`/`listbox`/`showdialog`/`getdialog`) to live `FormDialog` in `aurora-tui`.
- Add 5 live Keyboard Emulation Styles (`Aurora`, `CUA`, `Brief`, `WordStar`, `QEdit`) switchable via `Style`.

### Milestone M15 — Interactive Configuration Hub (`CFG/*.AML`), Full `MOUSE.AML` Marking, Automatic Fold Loading & Context Help *(completed in v0.6.0, spec [13](./13-CONFIG-HUB-MOUSE-FOLDS-KBD-SPEC.md))*
- Full `aurora.cfg` persistence + 12-category Interactive Configuration & Setup Hub (`CFGMAIN.AML`–`CFGUPD.AML`).
- Lossless `FoldSign` automatic fold save & reload reconstruction.
- Complete `MOUSE.AML` drag marking (Stream/Column/Line), double-click word select, Split Hex pane click, and right-click context menu.
- `Count Occurrences`, Previous/Next Paragraph, and Context-Sensitive `Shift+F1`/`F2` word lookup.

### Milestone M16 — Complete `EXT.AML` Commands, Custom Extensions, Live Syntax Switcher, FMGR Formatting & Live Alarms *(completed in v0.7.0, spec [14](./14-EXT-COMMANDS-BEAUTIFIER-FMGR-SPEC.md))*
- Full interactive `EXT.AML` command set: `askrepkey` (`<alt f5>`), `openword` (`<ctrl shift o>`), `caseword` (`<ctrl k><w>`), `quote`, `joinfixed`, buffer word auto-completion (`<ctrl space>`), `askasave`, and `killhist`.
- Custom `EXT.AML` processors: `BeautyCode` (368 Clipper/xBase keywords, string/comment-aware) and `Slang` (`TWT-Slang` transform).
- Live Syntax Highlighting Language Switcher (`Set -> Syntax Language..`) + built-in Clipper/xBase profile (16 built-ins + `SYN/*.AML`).
- File Manager `fmgr_name_case` (`o`/`l`/`u`/`c`), Fixed vs Variable layout, and column visibility options wired live to the Configuration Hub.
- Real-time Alarm firing in the event loop (`check_alarms_at`).

### Milestone M17 — Classic `CONFIG.AML`, `KBD.AML`, Prompt Clipboard, Modified-Line Highlighting, 11-Language Dates & History Persistence *(completed in v0.8.0, spec [15](./15-CONFIG-KBD-PROMPT-INTNL-MODLINES-SPEC.md))*
- `DefExt` automatic extension probing when opening extensionless filenames.
- `LineFlags::modified` tracking & optional modified-line highlighting (`mod_line_high`).
- Full `KBD.AML` Prompt editing & clipboard (`<f6>`, `<alt f6>`, `<alt c>`, `<grey+>`/`<grey*>`, `<alt .>` ASCII insert).
- Classic `KBD.AML` keys: `<f2>` Insert Line Above, `<ctrl f9>`/`<ctrl f10>`/`<center>` viewport alignment, `<ctrl q><q>`, `<shift f10>`/`<shift f11>` compile/run active AML file, `<alt ins/del/home/end>` diagonal window movement.
- `BootOpt` (`f`/`n`/`d`/`o`/`t`) startup behavior + persistent `aurora.hst` prompt history across sessions.
- 11-language international `Longdate` (`Language = 1..11`, including Italian `7`) + FMGR `<ctrl enter>` (`fopen 'q'`) and `<shift up>`/`<shift down>` sweep marking.

### Milestone M18 — Full `TRAN.AML` Engine, Complete `MOUSE.AML`, `Replace/Append/Cancel`, `SaveMac` & `TruncLength` *(completed in v0.9.0, spec [16](./16-TRAN-MOUSE-RAC-SAVEMAC-TRUNC-SPEC.md))*
- Complete `TRAN.AML` engine distinguishing immediate vs `*`-delimited word translations, macro translations (`dt`/`bip*`), built-in standalone defaults, and `Set -> Edit Translations..` with hot-reload on save.
- Full `MOUSE.AML` parity: `MouMarkD` double-click marking (`l`/`k`/`s`), `<ltriple>` word marking, background double-click `Window List`, FMGR double-click open/enter, and `<ctrl lbutton>` mark toggle.
- Classic `Replace / Append / Cancel` (`rac`) confirmation dialog for `Save As..` and `Block -> Save..` on existing files.
- `SaveMac` (`aurora.mac`) key macro persistence across sessions + `TruncLength` long-line wrapping on load + `<shift f12>` (`pickmacro`) and `<ctrl f1>` (`togglemode`).

### Milestone M19 — Final Aurora/32 v3.3 Parity *(completed in v1.0.0, spec [17](./17-V100-FINAL-PARITY-SPEC.md))*
- All 7/7 classic `STYLE/*.AML` keyboard profiles (`Aurora`, `CUA`, `Brief`, `WordStar`, `QEdit`, `MultiEdit`, `WordPerfect`).
- 22 built-in standalone syntax languages (adding Assembly, Pascal/Delphi, COBOL, Fortran, Lisp/Scheme, Makefile) + complete `SYNTAX.AML` extension mapping.
- Complete live `CONFIG.AML` editing behavior flags (`MultCopy`, `CurHigh`, `CopyLine`, `DelLine`, `ClipLine`, `BakOvl`, `EOTLine`, `ExitOpen`, `ConTch`, custom `LineDlm`, `NameStyle`).

### Milestone M20 — Exact `EXT.AML` Comment Pairs, `EnterIns`/`EnterOvl`, `<>` Match, Auto-Paragraph Reformat, `OpenOpt` & Real/Visible Tabs *(v1.1.0, spec [18](./18-EXT-ENTER-COMMENT-FORMAT-OPENOPT-TABOPT-SPEC.md))*
- Paired `oncomment` / `commentline` (`<!-- -->`, `{}`, `/* */`, `//`, `#`, `;`, `::`, `--`) on single lines or marked blocks with auto-advance.
- Exact `EnterIns`/`EnterOvl` (`s` Split / `i` Insert / `n` Next) + `TRAN.AML` EOL flush on `<enter>`.
- Angle-bracket `<>` support in `gotomatch2` (`<alt f3>` / `<ctrl ]>`).
- Automatic enclosing-paragraph reformat on `<alt r>` / `<alt y>` when unmarked.
- `OpenOpt` (`z`/`c`/`h`/`v`/`e`) window layout on file open + `TabOpt` real `\t` insertion (`'r'`) and CP437 ASCII-9 visible tab glyph (`'a'`).

### Milestone M21 — International FMGR, Reverse Sort, `InsAbove`, Multi-Paragraph `FormatOpt`, `TabOpt` (`o`/`h`) & Complete Config Hub *(v1.2.0, spec [19](./19-CONFIG-HUB-FMGR-INTNL-FORMAT-TABOPT-SPEC.md))*
- Persist `InsAbove` and `ThousandSep` in `aurora.cfg` and hydrate all remaining 14 `CONFIG.AML` variables from the AML VM.
- International FMGR `DateOpt`/`DateSep`/`TimeOpt`/`TimeSep`/`ThousandSep`, `FmgrOpt` (`'h'` hidden / `'d'` dirs first), and toggleable ascending/descending sort (`Sort:Name↓`).
- Honor `InsAbove` on `<ctrl enter>`, multi-paragraph `format_block_with_opts` preserving blank separators with `'k'`/`'r'`/`'j'`, and `TabOpt` overstrike (`'o'`) & leading-space tab-stop backspace outdent (`'h'`).
- Expand interactive Configuration Hub (`CFGEDIT2`, `CFGDELIM`, full `CFGEDIT1`/`CFGSAVE`/`CFGFMGR`/`CFGMOUSE`/`CFGINTNL`, plus `TabOpt`/`FormatOpt` in Margins & Tabs).

### Milestone M22 — Win32/Unix Multi-Modifier Keys, `KBD.AML` & `STYLE/*.AML` Parity, Binary `NUL` Literal, Mouse-Mark Undo & Cursor Undo *(v1.3.0, spec [20](./20-WIN32-KEYS-STYLES-LITERAL-CURSOR-UNDO-SPEC.md))*
- Full multi-modifier Win32 & Unix terminal decoding (`<ctrl space>`, `<ctrl shift o>`, `<ctrl alt up/down/f/c>`, AltGr preserved).
- `<alt f10>` last menu bar column, `<alt t>` toolbar/drive bar focus, `<ctrl v>` `askeval` in Aurora mode, `<ctrl tab>` prompt completion, and expanded `Brief`/`WordStar`/`QEdit`/`MultiEdit`/`WordPerfect` profiles.
- `<ctrl [>` + `<shift f1>` binary `NUL` (`0x00`) literal insertion, Insert/Overstrike-aware literal & ASCII Chart insertion, `/b<BinaryLength>` prefill, undoable mouse marks, and automatic cursor restoration on Undo/Redo.

### Milestone M23 — Modular `app/`, Live AML `KBD` Dispatch, Complete `CONFIG.AML` & Full `STYLE/*.AML` Chords *(v1.4.0, spec [21](./21-MODULAR-APP-LIVE-KBD-CONFIG-STYLE-CHORDS-SPEC.md))*
- Split monolithic `app.rs` (~10,969 lines) into 8 cohesive submodules under `crates/aurora-cli/src/app/`.
- Live AML `key <...>` runtime override tracking & fallback dispatch directly from `AmlVm`.
- Complete remaining `CONFIG.AML` variables (`SearchOpt`/`ReplaceOpt`/`SortOpt`/`LineStyle`/`VidStr`/`SaveDialog`/`EditStyle`/`FmgrStyle`/`AutoSaveSecs`/`Prt*`) + `InsAbove` `begabove` on line-block copy/move/paste.
- Full WordStar `<ctrl k>`/`<ctrl q>` chords, Brief `<ctrl o><w>`, and MultiEdit `<ctrl q><c>`.
