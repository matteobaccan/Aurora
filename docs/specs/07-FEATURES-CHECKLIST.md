# 07 — Complete Aurora/32 Feature Checklist

Traceability matrix of all Aurora/32 v3.3 features (sources: `FEATURES.DOC`, `WHATSNEW.DOC`, `USER.DOX`, and real Aurora/32 reference screenshots) to track progress piece by piece.

Legend: `[ ]` To do · `[~]` In progress · `[x]` Completed and tested

---

## 1. Core Engine & Architecture
- [x] Complete specifications and 8-crate zero-dependency Cargo workspace (`M0`)
- [x] File load/save for UTF-8, UTF-8 BOM + fallback CP437, Windows-1252, ISO-8859-1 (`M2`)
- [x] Unlimited line length (`M2`)
- [x] Arbitrary 1–2 byte line delimiters (`CRLF`, `LF`, `CR`, `Custom1`/`Custom2`) (`M2`)
- [x] Binary fixed-record mode (`/b<N>` e.g. `/b16` with authentic CP437 glyphs `♪`/`◙`) and hexadecimal view (`Alt+H`) (`M2`, `M6`)
- [x] Full CLI alignment: `a64 [dir|file[:line]|file/bN]`, `--aml-dir`/`--bootpath`, `--run`/`-x`, `--eval`/`-c`, `--boot`, `--parse`, `--parse-dir`, `--palette`, `--render`/`--preview`, `--desk`/`-p` (`M8`, renamed `a64` in `M32`)

## 2. AML Macro Language & Runtime
- [x] Preprocessor/directives `#if`/`#elseif`/`#else`/`#end`, `#exec`/`#endexec`, `include` (`M3`, `M4`)
- [x] Complete Lexer and Parser for all 26 statements and 13 precedence levels (`M3`)
- [x] Error-free parsing of all **147/147 real compilable `.AML` files** in `D:\a` (27,903 lines) (`M3`)
- [x] Execution VM with dynamic types, 1-based arrays, `ref`, `arg`, `format :`, `[]` slicing, and proper `return`/`break` propagation across nested `if`/`case` (`M4`)
- [x] Object system with dynamic multiple inheritance (`object`, `settype`, `setobjtype`, `pass`, `passprev`) (`M4`)
- [x] Dynamic evaluation `eval`, loading via `loadobject`/`runmacro`/`compilemacro` (`M4`)
- [x] Statements `databuf`, `menu`, `menubar`, `keyword`, `library` (with cross-platform shims) (`M4`, `M5`)
- [x] Comprehensive Engine built-ins (`aurora-aml`): strings (`splitstr`/`joinstr`/`parse`/`pos`/`sub`), file I/O (`openfile`/`readfile`/`writefile`/`filepos`/`closefile`/`copyfile`/`deletefile`/`renamefile`/`createdir`/`scanfile`/`qualify`/`locatefile`/`touchfile`), buffers, cursors, bookmarks, marks, blocks, undo/redo, folds, timers, system/date/time/shell (`system`/`runcap`), clipboard (`getclip`/`setclip`), and UI host built-ins (`M4`, `M6`)
- [x] Full clean-room `LIB.X` reconstruction (`aurora-lib/aml/lib.aml`): 10-object hierarchy (`prf`, `a`, `mon`, `win`, `prompt`, `popup`, `dialog`, `edit_fmgr`, `fmgr`, `edit`), all 15 `on*` hooks, settings, prompt history, desktop persistence, dialog builder framework, key macros, file manager, and editing library functions (`M7`)

## 3. Editing, Cursors, Blocks, Undo & Folding
- [x] Multi-file, multi-buffer, multi-cursor editing with virtual space, word jump (`Ctrl+Left`/`Ctrl+Right`), and cursor stack (`M2`)
- [x] Insert / overstrike modes (`M2`)
- [x] Margins, centering/justification (`justblock`), and paragraph reformatting (`formatblock`) (`M2`)
- [x] Tabs and `actualcol`/`apparentcol` conversion, `entab`/`detab` (`M2`)
- [x] `line`, `column`, `char`, `stream` marks + multiple marks + yellow-on-cyan active cursor highlight inside mark (`M2`, `M6`)
- [x] Block operations: `copyblock`, `copyblockover`, `moveblock`, `deleteblock`, `fillblock`, `shiftblock`, `caseblock`, `sortblock`, `justblock`, `formatblock`, `tabblock`, `saveblock` (`M2`)
- [x] Unlimited multi-level Undo/Redo with grouping (`undobegin`/`undoend`/`undocursor`) (`M2`)
- [x] Folding and outlining: open/closed, nested folds, `actualrow`/`apparentrow`, `foldblock`, `fold?`, `getfold` (`M2`)
- [x] Bookmarks (`setbook`, `getbook`, `gotobook`, `currbook`, `destroybook`) (`M2`)
- [x] Multiple internal clipboards + zero-dependency cross-platform OS system clipboard (`Win32 CF_UNICODETEXT` / macOS `pbcopy` / Linux `wl-copy`/`xclip`/`xsel` + OSC 52) (`M6`, `M8`)

## 4. Search, Replace & RegExp
- [x] Full Aurora RegExp dialect (`^`, `$`, `.`, `[]`, `[~]`, `?`, local-precedence `|`, lazy `*`/`+`, greedy `@`/`#`, `{}` tags, `\0..\9`, `\xHH`) (`M1`)
- [x] Integrated buffer `find` and `replace` with `i`, `r`, `w`, `x`, `b`, `a` options and mark bounds (`M2`)
- [x] Incremental search (`isearch`, `Ctrl+I`), find occurrences (`findo`, `Alt+O`), bracket matching (`gotomatch`, `Ctrl+]`), jump to compiler errors (`gotoerror`, `Alt+G`) (`M7`, `M8`)
- [x] Multi-file recursive Aurora RegExp search (`SCAN`, `scan_directory` + interactive results popup) (`M8`)

## 5. Syntax Highlighting
- [x] `syntax` + `keyword` engine with single/multi-line comments, strings, escapes, numbers, operators, and persistent cross-line state (`M5`)
- [x] Loading and execution of `SYN/*.AML` on demand by file extension (`M5`)
- [x] Support for cursor line, modified lines, and syntax-in-block highlighting (`M5`, `M6`)

## 6. TUI User Interface, Windows, Menus & Mouse
- [x] Exact Win32 Console / Aurora/32 16-color VGA RGB palette (`#000080` blue, `#008000` green, `#008080` cyan, `#800000` red, `#C0C0C0` silver gray, `#0000FF` bright blue, `#00FF00` bright green, `#00FFFF` bright cyan, `#FFFF00` yellow) (`M6`)
- [x] Double-buffered pannable virtual screen with diff renderer (`VirtualScreen`) (`M6`)
- [x] Authentic maximized edge-to-edge Aurora windows with Row 0 live Title & Status Bar (`T A U   I   [XX]  C ..  L ..  of ..  ▼`) plus overlapping bordered MDI windows (`tile`, `cascade`, `nextwindow`, `prevwindow`, `maximize`/`restore`, `winlist`) (`M6`, `M7`)
- [x] Cross-platform raw-mode terminal driver (native Win32 Console API + Unix/macOS `stty`) with keyboard, modifiers, mouse click/double-click/wheel, and resize (`M6`)
- [x] Complete reconstructed built-in menus (`EditMen`, `FmgrMen`, and all 22 pulldown menus with red hotkeys and solid black shadows) + full `MENU.AML` override support (`M7`)
- [x] Authentic floating centered Prompt Dialog Box (`Prompt`, `[file/ibcenz] Open:`, blue field, green `▲` history tab, shadowed green `Ok`/`Cancel` buttons) and scrollable Macro List / Popup Dialogs (`M7`)

## 7. File Manager, Macros, Projects & Utilities
- [x] Authentic File Manager (`fmgr`): `DD-MM-YY HH:MM:SS ATTR SIZE name\` format, `<♦> <C> <D> ...` drive bar, sorting (Name/Ext/Size/Date), wildcard filter, mark/mark-all/unmark-all/invert, and batch copy/rename/delete/mkdir (`M7`, `M8`)
- [x] Macro List dialog (`Ctrl+F12`) loading `MACRO\MACLIST.DAT` with 62 built-in entries and direct `.AML` execution (`M8`)
- [x] Desktop, prompt history, and project (`default.dsk` / `default.prj`) save/restore (`M7`, `M8`)
- [x] Interactive Key Macro recorder & playback (`F7` record/stop, `F8` play) + `assignkey`/`playkey` (`M7`, `M8`)
- [x] As-you-type translations (`TRAN.AML`, `Alt+F4` toggle) (`M8`)
- [x] OS shell execution and captured-output buffers (`Alt+F8`, `system`, `runcap`) (`M8`)

## 8. v0.3.0 Standalone & Modern Enhancements
- [x] Built-in out-of-the-box syntax highlighting for 15 language families (`aurora-syntax/src/builtins.rs`: Rust, C/C++, Java/Go/C#, Python, JS/TS, HTML/XML, CSS, JSON, YAML, TOML, SQL, Markdown, Shell/PowerShell/Batch, AML, Diff)
- [x] All 5 classic Aurora/32 palettes (`BLUGREEN`, `FLUORESC`, `GREENCH`, `REDBLUE`, `WIMBLEDN`) + `Monochrome` with live preview switcher (`Set -> Color Palette..`)
- [x] Full interactive Aurora form dialogs (`FormDialog`) with checkboxes for **Find** (`Ctrl+F`), **Find & Replace** (`Ctrl+G`), and **Sort Block** (`Block -> Sort`)
- [x] Neighbor-aware CP437 **Line Drawing Mode** (`Ctrl+D` / `Set -> Line Style`) and 16×16 **ASCII/CP437 Chart** (`Ctrl+F11` / `Alt+=`)
- [x] **Split Window** (`Window -> Split Horz/Vert`), interactive **Toolbar** (`Ctrl+F8`), clickable **Scrollbars**, and mouse **MDI drag & resize**
- [x] Integrated **`F1` Help** multi-topic browser (built-in manual + `DOC/*.DOX` auto-loader)
- [x] Synchronized **Side-by-Side Diff** engine and full-screen VGA viewer (`aurora --diff a b`, `File -> Compare Files..`, File Manager `Compare Marked Files`)
- [x] **File Watcher & Auto-Reload** confirmation dialog for externally modified files
- [x] Optional zero-dependency **Git Integration** (`[git:<branch>]`, File Manager status badges `[M]`/`[A]`/`[?]`/`[D]`, `File -> Git Diff`, `File -> Git Blame`)
- [x] **Large-File Fast Path** (100k+ lines / 10 MB+): zero-copy UTF-8 load, `large_file_mode` (`LG`), and byte-level `fast_find_literal` search

## 9. v0.4.0–v1.0.0 Complete Aurora/32 v3.3 Parity (`M10`–`M19`)
- [x] P0 fixes: binary `/b<N>` save sync, exact 20-menu collision-free router, syntax engine fixes, mouse `<lbuttonup>` release, undoable `Swap Lines`, `.AML`-before-`.X` resolution (`M10`)
- [x] Complete 16-command undoable Folding + automatic `FoldSign` save/reload (`M11`, `M15`)
- [x] Bookmarks, Named Multi-Clipboard, Split Hex View with nibble editing (`Alt+H` + `Tab`), paginated Print Engine (`M11`)
- [x] Full editable Prompt (`<tab>` completion, clipboard `<alt c>`/`<grey+>`/`<grey*>`, History Popup), `Default.prj` session, `aurora.hst` & `aurora.mac` (`SaveMac`) persistence (`M12`, `M17`, `M18`)
- [x] Complete 74-macro suite (`Calcpad`, `Calendar`, `Calen4`, `Clock`, `Clrchart`, `Stopwtch`, `Alarm`, `Globrepl`, `Where`, `Sweep`, `Compress`, `Drawbox`, `Sumblock`, `BeautyCode`, `Slang`, `ZapEm`, `Dlgdemo`, ...) + AML Dialog Builder bridge (`M14`, `M16`)
- [x] Complete `TRAN.AML` immediate & `*`-delimited translation engine with hot-reload + `Replace/Append/Cancel` save dialog (`M18`)
- [x] All **7/7 classic `STYLE/*.AML` keyboard styles** (`Aurora`, `CUA`, `Brief`, `WordStar`, `QEdit`, `MultiEdit`, `WordPerfect`) (`M14`, `M19`)
- [x] **22 built-in standalone syntax languages** + live Syntax Switcher + all 26 `SYN/*.AML` (`M16`, `M19`)
- [x] 11-language international `Longdate` (`Language = 1..11`), `DefExt` probing, `BootOpt`, `TruncLength`, modified-line highlighting (`M17`, `M18`)

## 10. v1.1.0–v1.2.0 Fine-Grained Editing, International FMGR & Complete Config Hub (`M20`–`M21`)
- [x] Paired `oncomment` delimiters (`<!-- -->`, `{}`, `/* */`, `//`, `#`, `;`, `::`, `--`) + auto-advance (`M20`)
- [x] Exact `EnterIns`/`EnterOvl` (`s`/`i`/`n`) + EOL `TRAN.AML` flush, angle-bracket `<>` `gotomatch`, unmarked auto-paragraph reformat (`M20`)
- [x] `OpenOpt` (`h`/`v`/`c`/`z`/`e`) window layout + `TabOpt` real `\t` (`'r'`) and visible CP437 `'○'` glyph (`'a'`) (`M20`)
- [x] Full `EditorConfig` persistence (`aurora.cfg`) and complete `CONFIG.AML` VM hydration (`M21`)
- [x] International FMGR formatting (`DateOpt`/`DateSep`/`TimeOpt`/`TimeSep`/`ThousandSep`), `FmgrOpt` (`h`/`d`), and toggleable reverse sort (`M21`)
- [x] `InsAbove` on `<ctrl enter>`, multi-paragraph `FormatOpt` (`k`/`r`/`j`), and `TabOpt` overstrike (`'o'`) / leading-space outdent backspace (`'h'`) (`M21`)
- [x] 100% interactive Configuration Hub (`CFGEDIT1`, `CFGEDIT2`, `CFGSAVE`, `CFGDELIM`, `CFGFMGR`, `CFGMOUSE/PROM`, `CFGINTNL`, expanded `MarginsTabs`) (`M21`)
- [x] Full Win32/Unix multi-modifier key mapping (`<ctrl space>`, `<ctrl shift ...>`, `<ctrl alt ...>`, AltGr preserved) (`M22`)
- [x] `<alt f10>`, `<alt t>`, `<ctrl v>` Aurora `askeval`, `<ctrl tab>` prompt completion, expanded `STYLE/*.AML` profiles (`M22`)
- [x] Binary `NUL` literal (`<ctrl [>` + `<shift f1>`), `/b<BinaryLength>` prefill, undoable mouse marks, and cursor Undo/Redo restoration (`M22`)
- [x] Modular `app/` architecture (8 submodules), live AML `KBD` key override dispatch, remaining `CONFIG.AML` options (`SearchOpt`/`SortOpt`/`LineStyle`/`VidStr`/`AutoSaveSecs`/`Prt*`), `InsAbove` `begabove`, and full WordStar/Brief/MultiEdit chords (`M23`)
- [x] Live AML multi-key prefix chords (`has_runtime_prefix_chord` + fallback), window chrome styles (`EditStyle`/`FmgrStyle`), `ReplaceOpt`/`SaveDialog`, Open `/n`/`/r` flags, prompt word-editing (`Ctrl+Left/Right/BkSp/Del/U`), and expanded Config Hub (`8b. Search, Sort & Styles`, `AutoSec`, `VidStr`) (`M24`)
- [x] Real host UI built-ins (`createwindow`/`setcolor`/`setdisplay`/`setborder`/`setframe`/`hilite`/`mono?`), extended Shift/Ctrl+Shift stream marks, `<ctrl shift l>` reverse search repeat, CUA `<ctrl shift z>` Redo & `<ctrl f4>`, Goto `row:col`, and FMGR batch open / `<ctrl enter>` new subdir window / `Shift+E` / `Shift+G` (`M25`)
- [x] Reverse search col-1 & `fast_find_literal` fix, undoable Cut mark snapshot, search-options-aware `Find Occurrences`/`Scan Files`, full `copy_active_window` state copy, `InsAbove` on `<alt i>`, live `tab_width` sync & international `fmgr_open_file_list` (`M26`)
- [x] Empty-replacement adjacent fix, fold-aware `replace_with_folds` / `find_all_with_folds` (`Count`/`Find Occurrences`/`Replace`), live `RenameBuffer` `NameStyle` + syntax re-resolution, key macro `<space>` reload, and `MacroExpression`/`RepeatCount` viewport sync (`M27`, included in `v1.7.0`)
- [x] Binary `case_block`/`sort_block` `sync_raw_bytes`, `save_all_modified_buffers` backup parity, `request_quit` shared-buffer dedup, `Save As`/`Save Block` EOL preservation + live `Save As` syntax, and I-Search `<ctrl i>`/`<ctrl l>` next match + option parity (`M28`, included in `v1.7.0`)
- [x] Nested AML interactive modal loops (`askbox`/`msgbox`/`okbox`/`yncbox`/`getdialog`), full `<alt f2>` live hot-reload, live `MOUSE.AML` override dispatch, `EditStyle`/`FmgrStyle` south status bar, and `<paint>`/`<status>` event callbacks (`M29`, included in `v1.7.0`)
- [x] Nested interactive AML `popup`/`pickfile` (`__ui_popup`, `__ui_pickfile`, `run_modal_popup`) and mouse-draggable modal dialogs (`Prompt`, `FormDialog`, `PopupList`) with clamped rendering and shifted hit-testing (`M30`, included in `v1.7.0`)
- [x] Complete `LIB.X` → `TuiHost`/`AuroraApp` bridge: dialog `listbox`, custom `button`s, `whenselect`/`whenenter` callbacks, `maximize`/`minimize`/`restore`/`max?`/`min?`/`toolbar`/`winlist`/`gotomenu`/`gotobar`, `fmgr` (`fgetfile`/`fmark`/`fmark?`/`fsort`/`fgetsort`/`fgetopt`/`fup`/`fupdate`/`fbreak`), and key macros (`assignkey`/`erasekey`/`playkey`/`savekey`/`openkey`) (`M31`, included in `v1.7.0`)
- [x] Final `LIB.X` micro-tail closure: `nexthist`/`prevhist`/`pophistory`/`askhistory`, multi-window `savedesk`/`opendesk`/`restoredesk`, `sizekey`, `pankey`, `setdraw`, and `submenu` (`M32`, included in `v1.7.0`)
