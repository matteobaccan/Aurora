# 08 — Aurora/32 v3.3 Exhaustive Parity Gap Analysis

**Date**: 2026-12-24  
**Baseline audited**: Aurora-RS `v0.3.0` (`D:\a\aurora-rs`) vs original **The Aurora Editor/32 v3.3** (`D:\a\`: `DOC/USER.DOX`, `DOC/FUNCTION.DOX`, `DOC/LANGUAGE.DOX`, `DOC/QUICKFUN.DOX`, `DOC/REGEXP.DOX`, `DOC/TIPS.DOX`, `FEATURES.DOC`, `WHATSNEW.DOC`, `CONFIG.AML`, `KBD.AML`, `MENU.AML`, `SYNTAX.AML`, `SYN/*.AML`, `MACRO/*.AML`, `a.asm` Hex-Rays decompilation, and 11 reference screenshots in `D:\a\img\`).

This document catalogs **every single missing, partial, or divergent feature** found between original Aurora/32 v3.3 and `aurora-rs v0.3.0`. Detailed technical designs are split into three companion specifications:
- [09-EDITOR-SETTINGS-FOLD-HEX-PRINT-SPEC.md](./09-EDITOR-SETTINGS-FOLD-HEX-PRINT-SPEC.md) (Milestones **M10 & M11**)
- [10-FMGR-PROMPT-WINDOWS-SESSION-SPEC.md](./10-FMGR-PROMPT-WINDOWS-SESSION-SPEC.md) (Milestone **M12**)
- [11-AML-VM-LIBX-EVENTS-PARITY-SPEC.md](./11-AML-VM-LIBX-EVENTS-PARITY-SPEC.md) (Milestone **M13**)

---

## Executive Scorecard

| Domain | Original Aurora/32 v3.3 | `aurora-rs v0.3.0` Status | Key Gaps |
|---|---|---|---|
| **Critical Bugs (P0)** | Data-safe binary edit, exact menu routing, exact syntax lexing | **6 concrete P0 bugs** | Binary edit save data loss, `editFold` menu collisions quitting/closing window, `<lbuttonup>` vs `<lrelease>`, non-undoable `Swap Lines`, `.X` binary parsed as `.AML`, 6 syntax highlighting bugs |
| **Window Settings & Editing** | 13 per-window toggles (`DefaultSet`), AutoIndent, Word Wrap / Live Word Wrap, Fixed/Variable/Smart Tabs, Backup + `SaveOpt` + `AutoSave`, Match Char | Mostly hardcoded / missing | Settings disconnected from `app.rs`/`buffer.rs`; no Word Wrap/Live Wrap; no AutoIndent; no `.bak`/`SaveOpt`; `<tab>` hardcoded to 4 spaces |
| **Two-Key Chords & `KBD.AML`** | 3 prefix keys (`<ctrl k>`, `<ctrl o>`, `<ctrl q>`), 12 chords, ~140 bindings across 6 objects | No chord state machine; ~55 missing/mismatched keys | 12/12 chords missing; 6/6 `win` keys missing; 18/24 `prompt` keys missing; 8/8 `fold` keys missing |
| **Menus (22 menus)** | Every item wired to AML/built-in | Substring routing in `app.rs` + standalone no-ops | Collisions in `editFold`/`editBlock`/`editMacro`/`fmgrFile`/`fmgrCommand`; `editClip`/`editPrint`/`editFold`/`fmgrCommand` mostly unimplemented in menus |
| **Folding & Bookmarks** | 16 fold ops, `(N)` count, open-fold markers, `FoldSign` persistence, undoable; quick/cycle/named bookmarks | Engine partially in `aurora-buffer`; no UI/keys | Cursor enters hidden folds; no `(N)` count or open-fold markers; no fold save/load/undo; 0 bookmark UI/keys |
| **Multi-Clipboard** | Named clipboards (`ClipName`), Append, Paste Over, Clear, Line/Col/Stream preservation, OS clip decoupled | Single unnamed clipboard tied to OS | No named clipboards, no append/paste-over/clear, block mark type lost on paste |
| **Binary & Hex View** | Window-flag split Hex View + interactive Hex Nibble Entry (`Tab`), `BinaryLength` | Read-only single-pane dump + save bug | Save discards edits (`raw_bytes` stale); no split text+hex pane or nibble entry |
| **Print & Export** | Full pagination (`PrtDev`, `PrtPag`, `PrtSpace`, `PrtCop`, margins, headers/footers, line numbers) | Absent (no-op stubs) | No print engine or export-without-folds |
| **File Manager (`fmgr`)** | Move marked, recursive dir copy/move, replace conflict dialog, Run/Print/Remove/Stats/Touch/Attrs, File Lists, Tree, `FmgrOpt`, status totals | Basic nav/mark/copy/ren/del/mkdir/sort/filter | Missing 12 `fmgrCommand` actions, File Lists, Tree, real OS attrs, replace prompt, multi-char hotkey, status totals |
| **Prompts, Windows & Session** | Editable prompt + Tab completion + popup history + 4 styles + mouse everywhere; Virtual Pan, Minimize, Kbd Move/Size, HScroll, Ruler, Synch, `Default.prj` | Minimal append-only prompt; no mouse in dialogs/menus; no pan/minimize/hscroll/ruler | Prompt lacks cursor/Tab-complete/mouse; HScroll never drawn; no Minimize/Pan/Ruler/Synch; no auto `Default.prj`/`SavePosition` |
| **AML VM, `LIB.X` & Events** | 354 built-ins, 101 `LIB.X` funcs, 8 `<...>` events, 16 `on*` hooks, 13 mouse events, 62 macros | 277+52 built-in arms; 0/16 `on*` hooks dispatched by `app.rs` | 33 built-ins missing; 32 no-op stubs; 21 semantic bugs; 34 parser zero-arg bugs; missing `this`/`obj[expr]`/arrays-by-ref; interactive `dialog`/`getdialog` stubs break ~45/62 classic macros |

---

## Priority Classification

### P0 — Critical Correctness & Data-Safety Bugs (Fix First — M10)
1. **Binary Edit Save Data Loss** (`crates/aurora-buffer/src/line.rs`, `buffer.rs:253-262`):
   - `Line::insert_text`, `overlay_text`, `delete_chars`, `split_at_col` edit `line.text` only and never update `line.raw_bytes`. `Buffer::to_bytes` writes `line.raw_bytes` when `Some`, silently discarding all edits to `/b<N>` files.
2. **Menu Substring Routing Collisions** (`crates/aurora-cli/src/app.rs:1263-1539`):
   - `editFold -> Close All Folds` triggers `request_quit()` (exits editor!).
   - `editFold -> Close Fold` / `Close Block Folds` trigger `request_close_active_window()`.
   - `editBlock -> Save..`, `editMacro -> Save..`, `editSet -> Save Configuration`, `fmgrFile -> Save List As..` trigger `save_current_buffer()`.
   - `editMacro -> Open..` / `Run Macro..`, `fmgrFile -> Replace List..`, `fmgrCommand -> Open File List` / `Run` trigger wrong actions.
   - `editFile -> List..` and `editWindow`/`fmgrWindow -> List..` fail to match and no-op.
   - `sync_vm_to_tui` overwrites `default_menus()` with `MENU.AML`, hiding Aurora-RS v0.3.0 entries (`Compare Files..`, `Git Diff`, `Git Blame`, `Color Palette..`).
3. **Mouse Release Event Name Mismatch** (`crates/aurora-tui/src/terminal.rs:552` vs `crates/aurora-cli/src/app.rs:2883`):
   - `terminal.rs` emits `"<lbuttonup>"` while `app.rs` checks `"<lrelease>"`, leaving MDI mouse drag stuck on real terminals.
4. **Non-Undoable `Swap Lines` (`<alt 5>`)** (`crates/aurora-cli/src/app.rs:2368-2375`):
   - Directly swaps `b.lines[...].text` without recording `UndoOp::ModifyLine`.
5. **`.X` Compiled Bytecode Parsed as `.AML` Text** (`crates/aurora-aml/src/vm.rs:1394-1403`):
   - `loadobject`/`runmacro` check `if path.exists()` first, feeding original 1998 binary `.X` files (`SYN\XHTM.X`, `CFG\CFGINTNL.X`, `MACRO\SWEEP.X`, `MACRO\CLRCHART.X`) to the text parser.
6. **Syntax Highlighting Engine Bugs** (`crates/aurora-syntax/src/lib.rs`, `crates/aurora-tui/src/window.rs`):
   - `scan_back_lines` ignored (`window.rs:1100` always begins `view_top` with `LineLexState::Normal`).
   - Block comments checked before EOL comments (breaks `XDOX.AML` `\xff\xff` headings).
   - Option `'f'` (`foreground_only`) missing alternate-fg fallback (`token.bg` when `token.fg == win.fg`).
   - Options `'c'` (`show_on_cursor_line`) and `'d'` (`show_in_closed_folds`) ignored in `window.rs`.
   - `numeric_symbol` wrongly gated on `'n'`; word-based EOL comments (`rem`/`REM`) lack word-boundary/case checks.
   - `resolve_syntax_for_path` hardcodes 12 extensions instead of dispatching `onsyntax`, leaving 14 of 26 `SYN/*.AML` files unreachable.

### P1 — Core Editor Parity (M10 & M11)
- Per-window `WindowSettings` initialized from `CONFIG.AML` (`DefaultSet`, `LMargin`, `RMargin`, `TabWidth`, `VarTabs`, `TabOpt`, `FormatOpt`, `EnterIns`/`EnterOvl`/`DelJoin`/`BakJoin`/`BakOvl`/`InsAbove`/`CopyLine`/`DelLine`/`MultCopy`/`CurHigh`/`UndoSize`/`SaveOpt`/`BackupDir`/`BackupExt`/`AutoSave`/`TruncLength`).
- AutoIndent, Word Wrap & Live Word Wrap (`<ctrl w>`), Fixed/Variable/Smart Tabs (`<shift tab>`, `Expand Tabs`), Match Character, Backup + `SaveOpt` + `AutoSave`.
- Two-key prefix dispatcher (`<ctrl k>`, `<ctrl o>`, `<ctrl q>`) and all 12 classic chords + missing `editEdit`/`editMark`/`editBlock`/`editFile`/`editSearch` commands.
- Complete Folding (16 menu commands + 8 keys + cursor skip + `(N)` count + open-fold markers + `FoldSign` save/load + undoable + search skip-closed-folds).
- Complete Bookmarks (`<ctrl 2>`, `<ctrl 6>`, Place/Go/List) & Named Multi-Clipboard (Append, Paste Over, Clear, OS clip decoupled, MarkType preservation, Clipview).
- True Window-Level Split Hex View (`windowflag "+h1/+h2"`) + interactive Hex Nibble Entry.
- Page-Formatted Print & Export Engine (`Print`, `Print Block`, `Formfeed`, `Header/Footer`, `Printer Settings`, `Export without Folds`).

### P2 — Prompt, File Manager, Windowing & Session Parity (M12)
- Full editable Prompt line (cursor movement, `<tab>` filename completion, `<pgup>`/`<pgdn>` popup history, clipboard/ASCII/literal inside prompts, 4 prompt styles, all `/l/i/c/e/h/v/n/z/r/p` open options, mouse clicks in dialogs/popups/pulldowns).
- Complete File Manager (`Move` marked, recursive dir copy/move, Replace conflict dialog, `Run`/`Print`/`Remove Line`/`Statistics`/`Touch`/`Attributes` with Win32 attrs, File Lists, Directory Tree, `Default Order`, `FmgrOpt`, status bar totals, multi-char incremental hotkey, horizontal scroll, `<tab>` drive bar, `Ctrl+Click`/`Shift+Drag`).
- Virtual Desktop Panning (`<ctrl f6>`), Window Minimize, Keyboard Move/Size (`<ctrl f5>` + `<alt ins/del/home/end>`), 4-edge/4-corner mouse resize & title double-click, rendered Horizontal Scrollbar, non-maximized window status line, Ruler, Synchronized Scrolling, Copy Window (`<ctrl c>`), `MENU.AML` bar 2 Toolbar.
- Automatic Session/Project persistence (`Default.prj`, `SavePosition`, `SaveHistory`, `SaveMac`, `BootOpt`, `ExitOpen`), Macro List CRUD (`Ins`/`Del`/`Ctrl+C`/`F1`), Named/Key-Assigned Macros, International formatting (`DateOpt`/`TimeOpt`/`ThousandSep`), Context-sensitive Help (`Shift+F1`/`Shift+F2`), Classic CLI flags (`-e`, `-r`, `-k`, `-m`).

### P3 — Deep AML VM, `LIB.X` & Event Engine Parity (M13)
- Parser & VM correctness: fix 34 wrongly zero-arg built-ins in `parser.rs`, `this` keyword + `obj[expr]`, arrays by reference, `ref` writeback for built-ins (`parse`, `splitstr`), `public`/`private` visibility, `#if` inside `case`, `databuf` append.
- Implement all 33 missing official built-ins and fix all 21 semantically mismatched built-ins (`find 'a/g/b/l/*'`, `replace 'b/g'`, `markline`/`markcolumn`/`markchar` coords, `usemark` slots, `delline` return, `writetext` advance, `tabblock` signed width, `sub` all, `getfileinfo`, `getdisk`, `geterror`, `bufferflag`, `setsyntax`/`getsyntax`, `scrollrow`/`col`, `gotowindow`, `setalarm`, `geteventcode`/`name`, `undosize`, `sizequeue`, target IDs).
- Wire interactive AML dialog builder (`dialog`/`field`/`button`/`groupbox`/`listbox`/`showdialog`/`getdialog`/`msgbox`/`okbox`/`yncbox`/`askbox`/`popup`) into TUI so `CFG/*.AML` and all 62 `MACRO/*.AML` run natively.
- Wire runtime event dispatch: 8 `<...>` built-in events, 16 `on*` hooks, 13 mouse events, timers & event queue, dynamic `hiliteword` via syntax object variables, and optional `KBD.AML` / `STYLE/*.AML` keybinding dispatch.
