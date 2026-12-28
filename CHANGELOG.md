# Changelog

All notable changes to **Aurora-RS** ([https://github.com/matteobaccan/Aurora](https://github.com/matteobaccan/Aurora)) are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [1.8.0] - 2026-12-29

### Added & Fixed
- **Aurora/32 Clipboard Parity (`^:` / `^:c` Virtual Device & Interactive `Clipview`)**:
  - Added `Buffer::reload_from_bytes`, `Buffer::to_clipboard_text`, and `BufferManager::load_bytes` (`aurora-buffer`), plus clean empty-clear handling on Win32 `set_clipboard_text("")` (`aurora-tui/src/clipboard.rs`).
  - Added `^:` / `^:c` virtual OS clipboard support in the AML VM (`loadbuf`, `savebuf`, `insertbuf`, `saveblock`, `qualify`).
  - Added `^:` / `^:c` virtual OS clipboard file support across Open (`Alt+E`), CLI (`a64 ^:` / `a64 ^:c`), Save (`F3` / `Save All`), Open & Insert (`Alt+I` / `^:/i`), Save As, Save Block (`<ctrl k><s>`), Export without Folds, Rename, and Compare Files.
  - Isolated `Copy to Windows` (`<ctrl k><grey+>`) from internal named clipboards, promoted append targets to `MarkType::Line`, prevented cleared/unpopulated named clipboards from leaking OS clipboard text (`"Nothing to paste"`), synced prompt `<grey+>`/`<grey*>`/`<ctrl v>` with named clipboards, and mapped CUA `<ctrl del>` to Clear clipboard.
  - Replaced the static clipboard popup with the authentic scrollable **`InteractiveTool::ClipView`** (`Ctrl+C`=Clear, `Ctrl+P`=Paste, `Ctrl+O`=Paste Over, `Ctrl+V`=Switch/`^:c`, `Ctrl+E`=Edit, `Esc`=Exit), guarded global `<ctrl r>`/`<ctrl e>`/key-macro interception when an interactive tool is open, and added **`Clip -> Clipboard Viewer..`**.
- **Clean Binary-as-Text Rendering (`aurora-tui`)**:
  - Added `sanitize_display_char` in `screen.rs` (mapping `0x00..=0x1F` & `0x7F` to 1-column CP437 glyphs, C1 controls to `'·'`, and zero-width chars to `' '`), applied across `VirtualScreen::set_cell` / `clear`, reused by `cp437_display_glyph`, and enforced as defense-in-depth in `format_present_ansi` along with wide-character cursor resync so opening binary files without `/b` never corrupts the window background or emits stray ANSI escape sequences.
- **CLI & Prompt Parity (`aurora-cli`)**:
  - CLI wildcards (e.g. `a64 *.rs`) now open the File Manager filtered to that pattern instead of creating a literal filename buffer.
  - `-r<macro>` now falls back to all 74 standalone built-in macros when no external `.AML` file is present, and `-e"<key>"` simulates key events (and drains `AmlAppAction`s for AML expressions).
  - Prompts now support `<alt q>` to cancel and `<ctrl [>` to insert literal characters (including `<shift f1>` = `NUL`, `<tab>`, `<enter>`, `<esc>`, `<backspace>`, `<ctrl a..z>`).
- **Help → Info Dialog (`aurora-tui`, `aurora-cli`)**:
  - Replaced `Help -> Ordering Information` with `Help -> Info`, opening a centered multi-line confirmation popup identifying Aurora-RS as the Rust rewrite of The Aurora Editor/32 v3.3 by Matteo Baccan with the repository URL (`https://github.com/matteobaccan/Aurora`). Also preserved `Clip -> Clipboard Viewer..` when loading external `MENU.AML`.

## [1.7.0] - 2026-12-27

### Added & Fixed (Milestone M26 — Reverse Search at Col 1, Undoable Cut Marks, Search-Options-Aware Occurrences/Scan, Complete `copywin` & Live `tab_width` Sync)
- **Reverse Search Fix (`buffer.rs`, `app/dialogs.rs`)**: fixed `fast_find_literal` case-insensitive reverse bounds check (`limit < n_len`) and `run_search_with_opts` column-1 rollover to previous line end (no longer sticks on current match at col 1; reports `"Not found"` at `(1, 1)`).
- **Undoable Cut Mark Snapshot (`app/edit.rs`)**: cutting a marked block (`<grey->` / `<shift del>` / CUA `<ctrl x>`) now records `UndoOp::MarkSnapshot` so `<ctrl u>` restores both text and mark.
- **Search-Options-Aware `Find Occurrences` & `Scan Files` (`app/edit.rs`)**: `open_find_occurrences_popup` honors `search_opts` and `search_block_only`, and `open_scan_results_popup` builds flags dynamically from `search_opts`.
- **Complete `copy_active_window` & `InsAbove` Insert (`app/edit.rs`)**: `copy_active_window` now copies full chrome/visual state and cursor position/insert mode; `insert_file_at_cursor` honors `InsAbove`; `request_close_active_window` skips the save prompt when another window still holds the same shared buffer.
- **Live `tab_width` Sync & International File List (`app/mod.rs`, `app/dialogs.rs`, `app/fmgr_ui.rs`)**: applied `config.tab_width` on file open and live across all buffers from `MarginsTabs`; `fmgr_open_file_list` now uses `FmgrFormatOptions::from_config`.

### Added & Fixed (Milestone M27 — Included in `v1.7.0`)
- **Empty-Replacement Adjacent Fix & Fold-Aware Search/Replace (`buffer.rs`, `app/dialogs.rs`, `app/edit.rs`)**: added `replace_with_folds` and `find_all_with_folds`; fixed `next_col` so replacing with `""` no longer skips adjacent matches (while keeping zero-width patterns terminating); wired `search_skip_folds` into Replace, `Find Occurrences`, and `Count Occurrences`.
- **Live `RenameBuffer` Syntax & Title Style (`app/prompts.rs`)**: renaming a buffer now applies `NameStyle` and re-resolves syntax highlighting automatically for the new extension.
- **Key Macro `<space>` Reload & Viewport Sync (`app/prompts.rs`)**: `MacroOpenFile` now restores `<space>` -> `Some(' ')`; `MacroExpression` and `RepeatCount` call `ensure_cursor_visible()`.

### Added & Fixed (Milestone M28 — Included in `v1.7.0`)
- **Binary `case_block` & `sort_block` Sync (`buffer.rs`)**: added `sync_raw_bytes()` so binary `/b<N>` edits via Case/Sort stay synchronized with `to_bytes()` and disk saves.
- **`save_all` Backup & Shared-Buffer Quit Dedup (`app/edit.rs`)**: `save_all_modified_buffers` honors per-window `backup` (or `DefaultSet` `'b'`); `request_quit` deduplicates shared `BufId`s across copied/split views.
- **`Save As` / `Save Block` Line Endings & Live Syntax (`app/edit.rs`)**: append and block saves preserve `b.line_ending`; non-append `Save As` applies `NameStyle` and re-resolves syntax highlighting live.
- **Incremental Search Next Match & Options (`app/edit.rs`, `app/prompts.rs`)**: `run_incremental_search` respects `search_opts`/`search_block_only`, and `<ctrl i>`/`<ctrl l>` advance to the next match inside I-Search without closing the prompt.

### Added & Fixed (Milestone M29 — Included in `v1.7.0`)
- **Nested AML Modal Loops (`lib.aml`, `app/host.rs`, `app/mod.rs`)**: added `__ui_has_modal`, `__ui_ask`, `__ui_msgbox`, `__dlg_run`, live `modal_driver` in `run_interactive`, and `run_modal_prompt`/`run_modal_confirm`/`run_modal_form` so external `.AML` scripts calling `askbox`/`msgbox`/`okbox`/`yncbox`/`getdialog` suspend interactively and write back `ref` fields cleanly.
- **Full `<alt f2>` Live Hot-Reload (`app/mod.rs`, `app/menus.rs`)**: `reload_editor_configuration` reloads `MAIN.AML`, `aurora.cfg`, `TRAN.AML`, palette, menus, key/mouse overrides, and refreshes all open Edit & File Manager windows live.
- **Live `MOUSE.AML` Override Dispatch (`app/mouse.rs`)**: dynamic AML mouse overrides intercept mouse events immediately and unhandled mouse events fall back to AML handlers.
- **South Status Bar & `<paint>`/`<status>` Events (`window.rs`, `app/mouse.rs`, `app/mod.rs`)**: added `Window::south_status` (`EditStyle`/`FmgrStyle` `'s'` without `'n'`) with aligned rendering/hit-testing/bars, and dispatched `<paint>`/`<status>` AML callbacks during `render()` for windows with `windowflag "+p/+s"`.

### Added & Fixed (Milestone M30 — Included in `v1.7.0`)
- **Nested Interactive AML `popup` & `pickfile` (`parser.rs`, `lib.aml`, `app/host.rs`)**: added `__ui_popup`, `__ui_pickfile`, and `TuiHost::run_modal_popup` so AML scripts calling `popup` (menu lookup) or `pickfile` (case-insensitive `*`/`?` glob directory listing) open interactive modal popups.
- **Mouse-Draggable Modal Dialogs (`dialog.rs`, `app/mod.rs`, `app/mouse.rs`)**: added clamped `render_popup_list_at`, `render_prompt_dialog_styled_at`, `render_form_dialog_at`, titlebar hit-testers (`is_on_*_titlebar`), `modal_offset`/`modal_drag_grab`, and offset-shifted hit-testing so `Prompt`, `FormDialog`, and `PopupList` drag smoothly by their title bar.

### Added & Fixed (Milestone M31 — Included in `v1.7.0`)
- **Complete AML Dialog Builder (`dialog.rs`, `lib.aml`, `app/host.rs`, `app/dialogs.rs`, `app/mouse.rs`)**: added `FormListbox`, `FormFocus::Listbox`, `FormFocus::Button(usize)`, custom `button` rendering/hit-testing, buffer-backed `listbox`, and `whenselect`/`whenenter` callback dispatch on `getdialog` completion.
- **AML Window & Menu Bridge (`lib.aml`, `app/host.rs`, `parser.rs`)**: wired `maximize`, `minimize`, `restore`, `max?`, `min?`, `toolbar`, `winlist` (interactive modal switcher), `gotomenu`, `gotobar`, and `gotobar2` directly to `WindowManager`.
- **AML File Manager & Key Macro Bridge (`lib.aml`, `app/host.rs`, `app/mod.rs`)**: added `FmgrMirror`, `AmlAppAction`, `sync_fmgr_mirror()`, and `drain_aml_app_actions()` bridging `fgetfile`/`fmark`/`fmark?`/`fsort`/`fgetsort`/`fgetopt`/`fup`/`fupdate`/`fbreak` and `assignkey`/`erasekey`/`playkey`/`savekey`/`openkey` (with disk persistence and recursion-guarded replay).

### Added & Fixed (Milestone M32 — Included in `v1.7.0`)
- **Final `LIB.X` Micro-Tail Closure (`parser.rs`, `lib.aml`, `app/host.rs`, `app/mod.rs`)**: wired AML `nexthist`/`prevhist`/`pophistory`/`askhistory` (interactive modal list picker), multi-window `savedesk`/`opendesk`/`restoredesk`, `sizekey`, `pankey`, `setdraw`, and `submenu`, and documented intentional 1998 DOS/hardware exclusions in spec `30`.
- **Binary Rename (`aurora` → `a64`)**: renamed the 64-bit CLI executable to `a64` (`a64.exe` on Windows, `a64` on Linux/macOS) across Cargo, `build.rs`, `aurora.rc`, workflows, release scripts, and documentation (mirroring the classic 32-bit `a.exe`).

## [1.6.0] - 2026-12-27

### Added & Fixed (Milestone M25 — Real Host UI Built-Ins, Extended Shift Stream Marks, Goto Column & FMGR Batch Open)
- **Real `TuiHost::call_ui_builtin` Implementations (`app/host.rs`)**: wired `createwindow x1 y1 x2 y2`, `setcolor`, `setdisplay`, `setborder`/`getborder` (`""`/`"1"`/`"2"`), `setframe`, `hilite`, and dynamic `mono?`.
- **Extended Stream Marks, Reverse Search & CUA Redo (`app/edit.rs`, `macros.rs`)**: added `<shift pgup/pgdn>`, `<ctrl shift left/right/home/end/pgup/pgdn>` stream marking, `<ctrl shift l>` reverse search repeat, and CUA `<ctrl shift z>` Redo + `<ctrl f4>` Close Window.
- **Go to Line + Column (`app/prompts.rs`)**: `GotoLine` (`<ctrl j>`) now accepts `row:col`, `row,col`, and `row col` (including relative `+N`/`-N`).
- **File Manager Batch Open & Keys (`app/fmgr_ui.rs`)**: `Enter`/`<ctrl enter>`/`Shift+O` batch-open all marked files, `<ctrl enter>` on a subdirectory opens a new FMGR window, plus `Shift+E` (Sort by Extension) and `Shift+G` (Statistics).

## [1.5.0] - 2026-12-27

### Added & Fixed (Milestone M24 — Live AML Prefix Chords, Window Chrome Styles, `ReplaceOpt`/`SaveDialog`, Open `/n`/`/r`, Prompt Word-Editing & Config Hub Expansion)
- **Live AML Multi-Key Prefix Chords (`vm.rs`, `app/mod.rs`, `app/menus.rs`)**: added `has_runtime_prefix_chord`, automatic prefix capture in `handle_normal_key`, runtime chord priority in `handle_prefix_chord`, and boot-time AML chord fallback on all unknown chord arms.
- **Window Chrome Styles (`window.rs`, `app/mod.rs`)**: added `Window::apply_style_flags` (`m`/`t`/`r`/`0`/`1`/`2`/`v`/`h`) wired to `EditStyle` and `FmgrStyle` in Edit, File Manager, and live Config Hub updates.
- **`ReplaceOpt` & `SaveDialog` Full Wiring (`app/mod.rs`, `app/dialogs.rs`)**: hydrated `search_block_only`/`search_skip_folds` from `SearchOpt`, cleared previous Find/Replace fields when `SaveDialog=false`, and wired `ReplaceOpt` (`i`/`x`/`w`/`b`/`a`) into `open_replace_dialog`.
- **Open Prompt `/n` & `/r` Flags & Prompt Word-Editing (`app/mod.rs`, `app/prompts.rs`)**: added `open_edit_file_with_full_options` (`/r` reload in place, `/n` force new empty buffer) and `<ctrl left>`, `<ctrl right>`, `<ctrl backspace>`, `<ctrl del>`, `<ctrl u>`/`<alt u>` in Prompts (with `IncrementalSearch` sync).
- **Config Hub Expansion (`config_hub.rs`, `app/dialogs.rs`)**: added `8b. Search, Sort & Styles` (`CFG_SEC_SEARCH_STYLE`), plus `AutoSec:` in Saving and `VidStr:` in Delimiters with live `bg_char` and window style refresh.

## [1.4.0] - 2026-12-27

### Changed & Added (Milestone M23 — Modular `app/`, Live AML `KBD` Dispatch, Complete `CONFIG.AML` Parity & Full `STYLE/*.AML` Chords)
- **Modular `crates/aurora-cli/src/app/` Architecture**: split monolithic `app.rs` (~10,969 lines) into 8 cohesive submodules (`mod.rs`, `host.rs`, `prompts.rs`, `menus.rs`, `fmgr_ui.rs`, `edit.rs`, `mouse.rs`, `dialogs.rs`) with zero behavioral regressions.
- **Live AML `KBD.AML` Key Dispatch (`vm.rs`, `app/`)**: added `runtime_key_overrides`, `has_runtime_key_override`, and `dispatch_aml_key` so dynamic `key <...>` bindings evaluated after boot override native dispatch immediately, and unmatched boot-time AML key bindings execute automatically via fallback.
- **Complete Remaining `CONFIG.AML` Variables & Semantics (`settings.rs`, `app/`)**:
  - Added persistence & VM hydration for `SearchOpt`, `ReplaceOpt`, `SortOpt`, `LineStyle`, `VidStr`, `SaveDialog`, `EditStyle`, `FmgrStyle`, `AutoSaveSecs`, and all `Prt*` printer options (`PrtDev`/`PrtPag`/`PrtSpace`/`PrtCop`/`PrtIni`/`PrtTop`/`PrtBot`/`PrtLeft`/`PrtRight`/`PrtOpt`).
  - Wired `SearchOpt`, `LineStyle`, `VidStr` (desktop background fill char), `Prt*` defaults, `AutoSaveSecs` (seconds), and `SortOpt` (Sort dialog checkboxes) live.
  - Wired `InsAbove` (`begabove` from `EXT.AML` L1347) on `<alt c>`, `<alt m>`, and `clip_paste` for `MarkType::Line` blocks.
- **Full `STYLE/*.AML` Multi-Key Chords (`app/menus.rs`)**:
  - Added complete WordStar `<ctrl k>` (`b/k/c/v/y/h/d/s/x/r/w/e/q`) and `<ctrl q>` (`f/a/e/x/r/c/s/d/y/p/b/k/w`) chords.
  - Added Brief `<ctrl o><w>` (`copywin`) and MultiEdit `<ctrl q><c>` (`copywin`).

## [1.3.0] - 2026-12-27

### Added & Fixed (Milestone M22 — Win32/Unix Multi-Modifier Keys, `KBD.AML` & `STYLE/*.AML` Parity, Binary Literal `NUL`, Mouse-Mark Undo & Cursor Undo Restoration)
- **Full Win32 & Unix Multi-Modifier Key Mapping (`terminal.rs`)**:
  - Distinguished European **AltGr** (`ctrl && alt && unicode_char >= 0x20`) from true `Ctrl+Alt` shortcuts (`<ctrl alt up/down/f/c>`).
  - Added `<ctrl space>` (`VK_SPACE` with Ctrl on Win32, `0x00` on Unix), `<ctrl shift ...>` (e.g. `<ctrl shift o>`), and full xterm CSI modifier codes `2..=8`.
- **Missing Classic `KBD.AML` Bindings (`app.rs`)**:
  - `<alt f10>` reopens the last active menubar column (`gotomenu`).
  - `<alt t>` focuses the File Manager drive bar or activates the Edit toolbar (`gotobar2`).
  - `<ctrl v>` in Aurora style now opens `Macro Expression:` (`askeval`, `KBD.AML` L78), while CUA style keeps `<ctrl v>` as Paste.
  - `<ctrl tab>` triggers filename completion in Prompts (`USER.DOX` L581).
- **Expanded `STYLE/*.AML` Emulation Profiles (`macros.rs`, `app.rs`)**:
  - Expanded **WordStar** (full diamond `Ctrl+E/X/S/D`, `Ctrl+A/F` words, `Ctrl+R/C` page scroll with Edit-mode macro guard), **Brief**, **QEdit**, **MultiEdit**, and **WordPerfect**, plus routing for global style-translated keys (`<alt ->`, `<alt w>`, `<alt x>`, `<ctrl a>`, `<ctrl z>`).
- **Binary Literal `NUL` (`0x00`) & `BinaryLength` Prefill**:
  - `<ctrl [>` + `<shift f1>` inserts binary zero (`0x00`, `USER.DOX` L1482); `<ctrl [>` now supports `<tab>`, `<enter>`, `<esc>`, `<backspace>`, and `<ctrl a..z>`.
  - `insert_literal_char` and `ASCII Chart` now honor Insert/Overstrike mode.
  - `Open Binary..` and FMGR `Shift+B` prefill `/b<BinaryLength>` from `EditorConfig`.
- **Undoable Mouse Marks & Automatic Cursor Undo Restoration (`undo.rs`, `buffer.rs`, `app.rs`)**:
  - Mouse drag and double-click marks now record `UndoOp::MarkSnapshot`.
  - Every edit undo group now attaches `UndoOp::CursorPos { before, after }` so `<ctrl u>` / `<ctrl y>` restore the exact cursor position (`USER.DOX` L1531).

## [1.2.0] - 2026-12-27

### Added (Milestone M21 — International FMGR Formatting, Reverse Sort, `InsAbove`, Multi-Paragraph `FormatOpt`, `TabOpt` (`o`/`h`), Complete Config Hub & `CONFIG.AML` Hydration Parity)
- **Full `EditorConfig` Persistence & `CONFIG.AML` Hydration**: persisted `InsAbove` and `ThousandSep` in `aurora.cfg` (preserving space separators) and hydrated all remaining 14 `CONFIG.AML` variables (`InsAbove`, `BakOvl`, `CopyLine`, `DelLine`, `ClipLine`, `CurHigh`, `MultCopy`, `ExitOpen`, `ConTch`, `FmgrOpt`, `FmgrQuit`, `ThousandSep`, `MouMark`, `WinBorder`) from the AML VM.
- **International File Manager Formatting, `FmgrOpt` (`h`/`d`) & Reverse Sort (`fmgr.rs`, `app.rs`)**:
  - Live `DateOpt` (`dmy`/`mdy`/`ymd`), `DateSep`, `TimeOpt` (`24`/`12` with `a`/`p`), `TimeSep`, and `ThousandSep` formatting across entries, status bar totals, and statistics reports.
  - Honored `FmgrOpt` `'h'` (show/hide hidden & system entries) and `'d'` (directories first vs mixed sort).
  - Pressing the same sort key twice now toggles ascending/descending order (`Sort:Name↓`), reflected in Row 0 status and `Statistics`.
- **Classic `InsAbove` & Multi-Paragraph `FormatOpt` (`k`/`r`/`j`)**:
  - `<ctrl enter>` now inserts a blank line above the current line when `InsAbove` is enabled.
  - `format_block_with_opts` preserves blank separator lines between paragraphs and honors `'k'` (keep paragraph first-line and continuation indents), `'r'` (retain first-line indent), and `'j'` (justify non-final lines).
- **`TabOpt` Overstrike (`'o'`) & Tab-Stop Backspace Outdent (`'h'`)**:
  - In overstrike mode, `<tab>` moves without modifying text when `'o'` is set and overwrites with spaces/tab when omitted.
  - In insert mode, `<backspace>` inside leading spaces outdents a full tab stop when `'h'` is set.
- **Complete Interactive Configuration Hub (`CFG/*.AML`) & Expanded Margins/Tabs Dialog**:
  - Added `TabOpt` and `FormatOpt` fields to Margins & Tabs (`MarginsTabs`) with live `show_tab_glyph` sync.
  - Added `3b. Advanced Editing & Windows (CFGEDIT2)` (`EnterIns`, `EnterOvl`, `OpenOpt`, `TruncLen`, `CurHigh`, `MultCopy`, `CopyLine`, `DelLine`, `ClipLine`, `ExitOpen`) and `5. Line Delimiters & Titles (CFGDELIM)` (`LineDlm`, `NameStyle`, `EOTLine`, optional apply-to-current-buffer).
  - Expanded `Editing`, `Saving`, `File Manager`, `Mouse & Prompts`, and `International` dialogs so every `EditorConfig` setting is editable live and updates open windows & FMGR immediately.

### Fixed (Aurora/32 Parity Fixes — Verified Against `USER.DOX` & `KBD.AML`)
- **`<ctrl c>` Copy Window (`copywin`) & CUA Clipboard**: restored `<ctrl c>` in Aurora keyboard style to `Window -> Copy` (`KBD.AML` L261, `USER.DOX` L368); clipboard copy remains `<grey+>`/`<ctrl ins>` in Aurora style and `<ctrl c>`/`<ctrl v>` in CUA style.
- **Empty Open Prompt & Wildcards (`Alt+E` → `Enter`)**: pressing `<enter>` on an empty Open Prompt now opens a File Manager window on the current directory (`USER.DOX` L800–806), and wildcard patterns (e.g. `*.txt`) open File Manager with that filter applied.
- **Binary File Undo/Redo (`raw_bytes` Sync)**: `Buffer::undo_with_mark` (`ModifyLine`/`DeleteLine`), `redo_with_mark` (`InsertLine`), `add_line`, `insert_line_*`, `join_line`, and `replace` now keep `Line::raw_bytes` synchronized on `TextEncoding::Binary` buffers so Undo/Redo visually and structurally restores binary/hex edits.
- **Copy/Move Block Moves Selection to Destination**: `copy_block`, `move_block`, and `move_block_over` now move the active mark onto the newly copied or moved block (`USER.DOX` L1712–1742) instead of leaving it on the source or destroying it (also fixing middle-line insertion order for multi-line char/stream blocks).
- **Undoable Block Marking (`UndoOp::MarkSnapshot`)**: mark open/close/adjust/unmark/word/EOL/paragraph/select-all/delete-block and copy/move block operations now record `MarkSnapshot` undo entries (`USER.DOX` L1513–1517), eliminating stale "ghost" selections when undoing and continuing to type.
- **Shared-Buffer Window Close Safety**: closing a copied or split Edit window (`<ctrl c>` / `Split`) no longer destroys the underlying buffer while another window still references it.

## [1.1.0] - 2026-12-25

### Added (Milestone M20 — Paired `oncomment`, `EnterIns`/`EnterOvl`, `<>` Match, Auto-Paragraph Reformat, `OpenOpt` & Real/Visible Tabs)
- **Paired Comment Delimiters (`EXT.AML` `oncomment` / `commentline`, `<alt f1>`)**: supports paired prefix+suffix comments (`<!-- ... -->` for HTML/XML/SVG, `{...}` for Pascal, `/* ... */` for CSS) as well as single-prefix (`//`, `#`, `;`, `::`, `--`), operates on marked blocks or single lines (advancing the cursor down 1 row on single-line toggle) in an atomic undo group.
- **Exact `EnterIns` / `EnterOvl` Modes & EOL Translation (`EXT.AML` `enter`)**: supports `'s'` (Split), `'i'` (Insert blank line without splitting trailing text), and `'n'` (Move to next line without editing), plus `*`-delimited `TRAN.AML` flush on `<enter>` at end-of-line.
- **Unmarked Auto-Paragraph Reformat (`EXT.AML` `formatblock2`, `<alt r>` / `<alt y>`)**: when no block is marked, automatically locates and reformats the enclosing paragraph to `LMargin..RMargin` (left- or right-justified).
- **`OpenOpt` Window Placement (`CONFIG.AML`)**: honors `'h'` (horizontal tile), `'v'` (vertical tile), `'c'` (cascade), and `'z'`/`'e'` (maximized) when opening additional Edit windows.
- **`TabOpt` Real Tabs (`'r'`) & Visible Tab Glyph (`'a'`)**: inserts genuine `\t` characters when `'r'` is set and renders ASCII 9 tabs with the classic CP437 `'○'` glyph when `'a'` is set.
- **Angle-Bracket `gotomatch` (`(){}[]<>`)**: verified matching for HTML/XML tags and Rust/C++ generics alongside `()`, `[]`, `{}`.

## [1.0.0] - 2026-12-25

### Added (Milestone M19 — Complete Aurora/32 v3.3 Parity Release)
- **All 7/7 Classic `STYLE/*.AML` Keyboard Emulation Profiles**: added **MultiEdit** (`MEKBD.AML`) and **WordPerfect** (`WPKBD.AML`) alongside Aurora, CUA, Brief, WordStar, and QEdit.
- **22 Built-In Standalone Syntax Languages (`aurora-syntax`)**: added **Assembly** (`.asm`/`.inc`/`.s`), **Pascal/Delphi** (`.pas`/`.dpr`), **COBOL** (`.cbl`/`.cob`), **Fortran** (`.for`/`.f90`), **Lisp/Scheme** (`.lsp`/`.el`/`.scm`), and **Makefile** (`Makefile`/`.mak`/`.rmk`), plus all custom `SYNTAX.AML` extension mappings (`php`, `jsp`, `cxx`, `hxx`, `src`, `yac`, `lex`, `ch`, `tpl`, `properties`), exceeding `FEATURES.DOC`'s 20+ languages even standalone.
- **Complete Live `CONFIG.AML` Editing Behavior Flags**:
  - `MultCopy`: when disabled, opening an already-open file switches to its existing window instead of creating a duplicate buffer.
  - `CurHigh`: toggles active cursor-line highlighting (`win.highlight_cursor_line`).
  - `CopyLine` / `DelLine` / `ClipLine`: when unmarked, `<alt c>` duplicates, `<alt d>` deletes, and `<grey+>`/`<grey->` copy/cut the current line.
  - `BakOvl`: overstrike-mode backspace replaces the preceding character with a space without shifting text left.
  - `EOTLine`: customizable End-Of-Text banner string.
  - `ExitOpen`: closing the last window opens the `Alt+E` Open Prompt instead of exiting immediately.
  - `ConTch`: optional confirmation prompt before FMGR `Shift+T` (`Touch`).
  - `LineDlm`: custom 1-or-2-byte hex line delimiter (`0D0A`, `0A`, `0D`, or arbitrary `Custom1`/`Custom2`) applied to new buffers.
  - `NameStyle`: configurable filename case (`' '`/`'l'`/`'u'`/`'c'`) in Edit window titles.

## [0.9.0] - 2026-12-25

### Added (Milestone M18 — Full `TRAN.AML` Engine, Complete `MOUSE.AML`, `Replace/Append/Cancel`, `SaveMac` & `TruncLength`)
- **Complete `TRAN.AML` Translation Engine (`extras.rs`, `app.rs`)**:
  - Parses real classic `TRAN.AML` `set "abbr" "expansion"` and `function <name>` directives with CP437 decoding, plus built-in standalone defaults (`adn`, `asap`, `aurora`, `btw`, `don;t`, `etc`, `imho`, `incl`, `occurence`, `recieve`, `teh`).
  - Faithfully distinguishes **immediate** translations (expanded as soon as the final letter is typed) from **`*`-delimited** translations (expanded only on a word delimiter like space/punctuation), plus built-in `dt` (timestamp) and `bip*` macro translations.
  - Added `Set -> Edit Translations..` (`TranEdit`) with automatic live hot-reload whenever `TRAN.AML` is saved (`F3`).
- **Complete `MOUSE.AML` Parity**:
  - Edit `<ldouble>` now respects `MouMarkD` (`'l'` Line, `'k'` Column, `'s'` Stream) and `<ltriple>` marks the word under the cursor (`markword`).
  - Desktop background `<ldouble>` opens `Window List`, File Manager `<ldouble>` opens/enters, and `<ctrl lbutton>` toggles file marks.
- **Classic `Replace / Append / Cancel` (`rac`) Save Conflict Dialog**: `Save As..` and `Block -> Save..` onto an existing file now prompt with **Replace**, **Append** (appending buffer/block to disk), or **Cancel** when `ConRpl` is enabled.
- **Key Macro Persistence (`SaveMac` / `aurora.mac`)**: auto-saves and reloads scrap and key-assigned macros across sessions (configurable in Config Hub & `aurora.cfg`).
- **`TruncLength` Maximum Line Length at Load (`CONFIG.AML`)**: splits overly long lines automatically on file load when `TruncLength > 0`.
- **Classic `KBD.AML` `<shift f12>` (`pickmacro`) & `<ctrl f1>` (`togglemode`)**: quick macro picklist and compact/extended UI (Toolbar + Ruler) toggle.

## [0.8.0] - 2026-12-24

### Added (Milestone M17 — Classic `CONFIG.AML`, `KBD.AML`, Prompt Clipboard, Modified-Line Highlighting, 11-Language Dates & History Persistence)
- **`DefExt` Default File Extension Probing (`CONFIG.AML`)**: opening an extensionless filename (e.g., `demo`) automatically probes `DefExt` extensions (`prg`, `c`, `h`, `cpp`, `aml`, `rs`, `py`, `md`, ...) and opens the first matching file.
- **Modified-Line Highlighting (`LineFlags::modified` + `ModLineHigh`)**: tracks edited lines per buffer, highlights modified lines in Edit windows when enabled (toggleable in Config Hub `Editing Behavior`), and clears modified markers on save.
- **Full `KBD.AML` Prompt Editing & Clipboard**: inside any floating Prompt, `<alt c>` inserts marked block text from the active buffer, `<grey+>` / `<ctrl ins>` / `<ctrl c>` copies prompt text to clipboard, and `<alt .>` opens the CP437 ASCII Chart for direct character insertion.
- **Classic `KBD.AML` Scroll, Window & AML Keys**: `<ctrl f9>` / `<ctrl f10>` / `<center>` (`<ctrl alt c>`) align the cursor line to viewport top/bottom/center, `<ctrl q><q>` triggers `askrepkey`, `<shift f10>` compiles/syntax-checks the active AML buffer (jumping to errors), and `<shift f11>` runs the active AML buffer live.
- **Classic `BootOpt` (`f`/`n`/`d`/`o`/`t`) & Persistent Prompt History (`aurora.hst`)**: launching without file arguments now honors `BootOpt` (File Manager, New Edit, Last Desktop, Open Prompt, or Directory Tree), and prompt histories persist automatically across sessions in `aurora.hst` when `SaveHistory` is enabled.
- **11-Language International `Longdate` (`CONFIG.AML` `Language = 1..11`)**: authentic localized weekday and month names for Norwegian, Danish, German, English, Spanish, French, Italian (`7`), Dutch, Portuguese, Finnish, and Swedish (configurable in Config Hub `International Date & Time`).
- **File Manager `<ctrl enter>` (`fopen 'q'`)**: opens the selected file and automatically closes the File Manager window (also honored on `<enter>` when `FmgrQuit` is enabled).

## [0.7.0] - 2026-12-24

### Added (Milestone M16 — Complete `EXT.AML` Commands, Custom Extensions, Live Syntax Switcher, FMGR Formatting & Live Alarms)
- **Classic `EXT.AML` Editing & Automation Commands**:
  - **Repeat Keys (`askrepkey`, `<alt f5>` / `<ctrl k><r>`)**: records any key sequence until `<esc>`, prompts for repetition count (`1..=10000`), and replays it automatically.
  - **Open Word at Cursor (`openword`, `<ctrl shift o>`)**: opens the filename/path under the cursor (relative to active file or CWD, stripping quotes/`<>`, with `:line` and `(line)` jump support).
  - **Toggle Word Case (`caseword`, `<ctrl k><w>`)**: cycles the word at the cursor through `lowercase -> UPPERCASE -> Capitalized` in a single atomic undo step without modifying active marks.
  - **Quote Block or Paragraph (`quote`, `<ctrl k><q>`)**: prefixes `>` to every line in the active mark or automatically quotes the current paragraph when unmarked.
  - **Join Fixed (`joinfixed`)**: joins the next line onto the current line with a single normalized space (atomic undo).
  - **Buffer Word Auto-Completion (`<ctrl space>`)**: completes the identifier prefix before the cursor from open buffers and cycles matches on repeated presses.
  - **AutoSave Interval (`askasave`) & Clear Prompt History (`killhist`)**: interactive live AutoSave interval configuration and safe in-memory history clearing.
- **Custom `EXT.AML` Processors (`BeautyCode` & `Slang`)**:
  - **`BeautyCode`**: embeds all 368 Clipper/xBase keywords & functions from `EXT.AML` (`beauty1`/`beauty2`), uppercasing whole-word matches while skipping strings and `//`/`&&`/`/*...*/` comments.
  - **`Slang`**: authentic 31-character `TWT-Slang` CP437/leet transformer over marked block or buffer.
- **Live Syntax Highlighting Language Switcher & Clipper/xBase Profile**:
  - `Set -> Syntax Language..` (`SyntaxLang`) lets users switch the active Edit window live between `None (Plain Text)`, 16 built-in profiles (including new **Clipper/xBase** `.prg`/`.ch`), and any loaded `SYN/*.AML` profile.
- **File Manager Display Formatting Parity (`fmgr.rs`)**:
  - Wired `FmgrNameCase` (`o`/`l`/`u`/`c`), Fixed vs Variable layout (`fmgr_var_format`), and column toggles (`Size`/`Date`/`Time`/`Attr`) live from the Configuration Hub to all open File Manager windows.
- **Real-Time Alarm Notifications**: `run_interactive` checks scheduled `Alarm` entries every second and fires status + bell alerts when due.
- **Website Quick-Install One-Liners**: added PowerShell & Bash/curl quick-install commands on the GitHub Pages site.

## [0.6.0] - 2026-12-24

### Added (Milestone M15 — Configuration Hub `CFG/*.AML`, Full `MOUSE.AML`, Auto Fold Loading & Context Help)
- **Interactive Configuration & Setup Hub (`aurora-cli/src/config_hub.rs`) & `aurora.cfg` Persistence**: `Set -> Configuration and Setup..` now opens the 12-category Aurora/32 setup menu (`DefaultSet`, Margins & Tabs, Editing Behavior, Saving & Backups, Line Delimiters, File Manager, Mouse/Borders/Prompts, International Date/Time, Printer Settings, Color Palette, Keyboard Style, Save Configuration). `Set -> Save Configuration` writes portable `aurora.cfg` (auto-loaded at boot) plus `default.prj`.
- **Automatic Fold Saving & Loading (`FEATURES.DOC`)**: `Buffer::save_file_with_opts` emits lossless `FoldSign` open/closed/end markers (when `'x'` is omitted from `SaveOpt`) and `Buffer::load_folds_from_markers` automatically reconstructs nested open/closed folds when reopening files.
- **Full `MOUSE.AML` Support**:
  - Click-and-drag marking in Edit windows respecting `MouMark` (`Stream`, `Column`, or `Line`), automatically finalizing on `<lbuttonup>`/`<lrelease>`.
  - Double-click word marking (`<ldouble>`) in Edit windows.
  - Split Hex View click-to-pane (`<lbutton>` left of `│` focuses text pane; right of `│` focuses hex nibble pane at the exact clicked byte column).
  - Right-click (`<rbutton>`) in client area opens the menubar; right-click on title bar opens File Manager.
- **Count Occurrences, Previous/Next Paragraph & Context-Sensitive Word Help**:
  - `Search -> Count Occurrences` (`Ctrl+Alt+F`) counts all matches and distinct matching lines.
  - `<ctrl alt up>` / `<ctrl alt down>` jump between paragraphs.
  - `Shift+F1` / `Shift+F2` inspects the AML identifier under the cursor and opens its direct function reference (`[Help: <word>]`).

## [0.5.0] - 2026-12-24

### Added (Milestone M14 — Complete Macro Suite, AML Dialog Builder & Keyboard Styles)
- **All 63 Classic `MACRO\MACLIST.DAT` Macros Implemented Natively Standalone (`aurora-cli/src/macros.rs`)**:
  - **Text & Block Processing (18 macros)**: `Capital`, `Compress` (fold non-matching lines), `Countchr`, `Countwrd`, `Countlin` (recursive line count report), `Delblank`, `Deldup`, `Drawbox` (CP437 box around column/line mark), `Fillnum` (numeric sequences), `Hilitewd`, `Longdate`, `Longline`, `Paragrph`, `Ruler`, `Sieve` (8191 Sieve of Eratosthenes benchmark), `Sortstr`, `Sumblock` (count/sum/avg/min/max), `Tabs` & `Tabs e` (detab/entab), and `Trimline`.
  - **Multi-File & Automation Macros (14 macros)**: `Globrepl` (recursive multi-file search-and-replace with report), `Where` (recursive wildcard file finder popup), `Sweep` (run OS command across subdirectories), `Findo`, `Scan`/`Scan2`, `Saveall`, `Fattr`, `Fcopy`, `Filestat`, `Bookauto` (`bookmarks.dat` auto-save/load), `Tabauto`, `Booklist`, `Clipview`, `Tree`, `Compare`, `Desksave`/`Deskopen`, `Projsave`/`Projopen`.
  - **Interactive VGA Visual Tools & Toggles (24 macros)**: `Calcpad` (full expression calculator `+ - * / % ^ () 0xHex 0bBin` with live DEC/HEX/BIN and `F2` insert), `Calendar` (1-month) & `Calen4` (4-month) interactive Gregorian calendars, `Clock` (5-row ASCII-art digital clock), `Clrchart` (interactive 256-color 16×16 VGA attribute chart with `color fg on bg` insert), `Stopwtch` (live stopwatch with laps), `Alarm` (up to 4 alarms), `Keycodes` (live AML keycode inspector), `Keydef` (complete active keymap reference), `Logevent` (live event logger), `Vcursor` (vertical cursor column guide), `Winclock` (live `HH:MM` titlebar clock), `Status` (custom status badge), `Template` (code-block expansion on `Tab`), `Scrsaver` (animated VGA starfield), `ZapEm` (classic Aurora arcade shoot'em-up), and `Install`/`Installs`.
- **Interactive AML Dialog Builder Bridge (`LIB.X` → `aurora-tui`)**: `dialog`, `field`, `groupbox`, `button`, `listbox`, `showdialog`, and `getdialog` in [lib.aml](crates/aurora-lib/aml/lib.aml) now drive real interactive `FormDialog` (`FormKind::AmlCustom`) dialogs in `aurora-tui` (verified with `Dlgdemo`).
- **5 Live Keyboard Emulation Styles (`STYLE/*.AML`)**: switchable live via `Macro List -> Style` between **Aurora** (default `KBD.AML`), **CUA** (modern `Ctrl+S/O/Z/A/W`), **Brief**, **WordStar**, and **QEdit**.
- **Release Pipeline Hardening**: single `macos-15` runner builds both `macos-arm64` and `macos-x64` targets and creates tags only after all 4 platform builds succeed.

## [0.4.0] - 2026-12-24

### Fixed (P0 Data-Integrity & Parity Fixes — Milestone M10)
- **Binary `/b<N>` Save Data Loss**: `Line::sync_raw_bytes()` now keeps `raw_bytes` synchronized on every insert, overlay, delete, and split operation so edits made in fixed-record binary mode persist accurately on disk.
- **Exact Collision-Free 20-Menu Router (`aurora-cli/src/menu_router.rs`)**: replaced substring matching with an exact `(menu_name, normalized_label)` dispatch table covering every item across all 20 pulldown menus (eliminating collisions such as `editFold -> Close All Folds`, `editBlock -> Save..`, `editFile -> List..`, and `editWindow -> List..`), and preserved Aurora-RS extended menu entries when external `MENU.AML` overrides built-in menus.
- **Syntax Highlighting Parity (`aurora-syntax`)**: fixed EOL-before-block comment precedence (`XDOX.AML`), word-boundary & case-insensitive matching for alphabetic EOL comments (`rem`/`REM`), `numeric_symbol` independent of `'n'`, `'f'` alternate-foreground fallback, `'c'`/`'d'` cursor/closed-fold flags, `scan_back_lines` multiline comment state reconstruction above `view_top`, and `onsyntax` VM dispatch (unlocking all 26 `SYN/*.AML` files).
- **Mouse Drag Release & Undoable `Swap Lines`**: mouse drag release now handles both `<lrelease>` and `<lbuttonup>`; `Swap Lines` (`Alt+5`) and `Join Line` (`Alt+J`) are now fully atomic and undoable.
- **AML Source-First Resolution & 0-Arg UI Built-ins**: `loadobject`/`runmacro` prefer `.AML` source over 1998 binary `.X` bytecode, and `Expr::Ident` dispatches 0-arg UI built-ins (`createwindow`, `getvidleft`, `getvidtop`, `getcurrwin`, etc.) cleanly to `HostUi`.

### Added (Milestones M10–M13 — Full Aurora/32 v3.3 Parity)
- **Per-Window Settings & `CONFIG.AML` Engine (`aurora-core/src/settings.rs`)**: full `WindowSettings` (all 13 `DefaultSet`/`editSet` flags + live Row 0 flags), `EditorConfig` hydrated from `CONFIG.AML`, AutoIndent on Enter/Split/Insert Line, Word Wrap & Live Word Wrap (`Ctrl+W`), Fixed/Variable/Smart Tabs (`Shift+Tab`, `Ctrl+K X`), `.bak` Backup + `SaveOpt` (`t/e/x/z`) + AutoSave, Match Character (`M`), two-key prefix chords (`<ctrl k>`, `<ctrl o>`, `<ctrl q>`), and missing `KBD.AML` commands (`Alt+1/2/3/6/F1/I/N/Y/Z`, `Ctrl+T/[/\/M/B/Del/Ins`, relative `+/-N` Go to Line).
- **Complete 16-Command Undoable Folding**: all 16 `editFold` actions + 8 keys (`Alt+8/9/\/G/F/[/]/0/7`), closed fold `(N)` hidden-line badge, open fold top/bottom highlights, fold-aware cursor navigation, `FoldSign` save persistence, `Export without Folds..`, and `[ ] Skip folds` search option.
- **Bookmarks, Named Multi-Clipboard, Split Hex View & Print Engine**:
  - Quick Bookmark (`Ctrl+2`), cross-window Cycle Bookmarks (`Ctrl+6`), Place/Go to Bookmark, and `Booklist` popup.
  - Named Multi-Clipboards preserving `MarkType` (`Line`/`Column`/`Stream`), Copy/Cut Append (`Ctrl+Grey+/-`), Paste Over (`Ctrl+Grey*`), Clear (`Ctrl+Grey/`), Windows Clipboard copy/paste (`Ctrl+K Grey+/*`), and `Clipview`.
  - Window-level Split Hex View (`Alt+H` / `Set -> Hex View`: `text │ XX XX ...` with cross-highlight, `Tab` pane focus toggle, and live `0-9A-F` nibble byte editing).
  - Zero-dependency paginated Print Engine (`aurora-buffer/src/print.rs`: `Ctrl+P`, `Alt+P`, Formfeed, Header/Footer, `Printer Settings..` form with `h/f/p/l/s/e` flags, margins, spacing, and copies).
- **Full Editable Prompt, Complete File Manager, Advanced MDI & Session Persistence**:
  - Free Prompt cursor (`Left/Right/Home/End/Ins/Del/F6/Alt+F6`), `<tab>` filename completion, `<pgup>`/`<pgdn>`/`▲` History Popup, clipboard & ASCII chart insertion inside prompts, 4 `PromptStyle` modes (`d/c/1/2`), full `/ibcenzlhrvp` open flags, and mouse clicks in all pulldown menus and modal dialogs.
  - Complete File Manager: `Shift+M` Move, recursive directory Copy/Move with 4-button Replace/All/Skip/Cancel conflict dialog, `Shift+R` Run, `Shift+P` Print, `Shift+L` Remove Line, `Statistics..`, `Shift+T` Touch, `Shift+A` real Win32 Attributes dialog, File Lists (Open/Replace/Edit/Save), Directory `Tree..`, `Default Order` (`Alt+O`), Row 0 totals (`status_right`), multi-char incremental hotkey, `<tab>` drive bar focus, `Ctrl+Click`/`Shift+Click` marking, and `ConfirmDialog` for Delete.
  - Virtual Desktop Pan (`Ctrl+F6`), Window Minimize, Keyboard Move/Size (`Ctrl+F5` + `Alt+Ins/Del/Home/End`), 4-edge/4-corner mouse resize, rendered Horizontal Scrollbar (`◄ ░ █ ░ ►`), Column Ruler, Synchronized Scrolling (`Synch`), Copy Window, full `Default.prj` + `SavePosition` session persistence, Macro List CRUD (`Ins`/`Del`/`Ctrl+C`/`F1` + trailing args like `Tabs e`), Key Macro management, Context-Sensitive Help (`Shift+F1`/`F2`), and classic CLI flags (`-e`, `-r`, `-k`, `-m`).
- **AML VM & `LIB.X` Parity**: `databuf` append, `this` keyword, 33 UI/window/scroll/video/print built-ins, 21 semantic fixes (`sub`, `delline`, `writetext`, `tabblock`, `foldblock`, `usemark` slots, `getcursbuf`, `setting` 3rd arg, dynamic `HILITEWD` keywords), lifecycle events (`onentry`/`onexit`/`onopen`/`onclose`/`onsave`/`onfocus`/`onkillfocus`/`onfound`/`<destroy>`), and live timer/queue polling — verified with 47/47 tests including real 1998 macros (`SIEVE`, `TRIMLINE`, `COUNTWRD`, `COUNTCHR`, `DELBLANK`, `DELDUP`, `RULER`, `LONGLINE`).

## [0.3.0] - 2026-12-24

### Added
- **Built-in Standalone Syntax Highlighting (`aurora-syntax/src/builtins.rs`)**: out-of-the-box VGA syntax profiles for **15 language families** (Rust, C/C++, Java/Go/C#, Python, JavaScript/TypeScript, HTML/XML, CSS/SCSS, JSON, YAML, TOML/INI, SQL, Markdown, Shell/PowerShell/Batch, AML, Diff/Patch) used automatically whenever external `SYN/*.AML` files are absent.
- **Live Color Palette Switcher (`Set -> Color Palette..`)**: embedded all **5 classic Aurora/32 palettes** (`BLUGREEN`, `FLUORESC`, `GREENCH`, `REDBLUE`, `WIMBLEDN`, exact 74 VGA bytes each) plus `Monochrome`, with live preview on `Up`/`Down` and `Esc` rollback.
- **Full Interactive Form Dialogs (`aurora-tui/src/dialog.rs`)**: centered Aurora/32 dialogs with text inputs, toggleable checkboxes (`[x]`/`[ ]`), and shadowed `Ok`/`Cancel` buttons for **Find** (`Ctrl+F`), **Find & Replace** (`Ctrl+G`), and **Sort Block Options** (`Block -> Sort`).
- **Line Drawing Mode (`Ctrl+D`, `Set -> Line Style`) & 256-Char ASCII/CP437 Chart (`Ctrl+F11` / `Alt+=`)**: neighbor-aware automatic single/double CP437 box-drawing intersections (`┌ ┐ └ ┘ ├ ┤ ┬ ┴ ┼ ╔ ╗ ╚ ╝ ╠ ╣ ╦ ╩ ╬`) plus interactive 16×16 CP437 character picker.
- **Split Windows, Interactive Toolbar & Mouse MDI Controls**: `Window -> Split Horz` / `Split Vert` (including synchronized second view on the same buffer), clickable Toolbar (`Ctrl+F8` / `Window -> Tool Bar`), clickable vertical/horizontal scrollbars, and mouse title-bar drag & bottom-right corner resize on restored MDI windows.
- **Integrated `F1` Help Browser (`aurora-cli/src/help.rs`)**: built-in multi-topic manual covering Quick Reference, `KBD.AML` shortcuts, Aurora RegExp, Binary/LineDraw/Diff/Git, and AML, plus automatic loading of `DOC/*.DOX` files when present.
- **Synchronized Side-by-Side Diff (`aurora-buffer/src/diff.rs` + `--diff`)**: zero-dependency LCS diff engine with full-screen VGA side-by-side viewer (`n`/`p` next/prev hunk), available via `aurora --diff a b`, `File -> Compare Files..`, and File Manager `Command -> Compare Marked Files`.
- **File Watcher & Auto-Reload**: periodic on-disk timestamp/size check for open buffers with a `Yes`/`No`/`Cancel` reload confirmation dialog when files change externally.
- **Optional Lightweight Git Integration (`aurora-cli/src/git.rs`)**: displays `[git:<branch>]` and compact status badges (`[M]`, `[A]`, `[?]`, `[D]`) in File Manager when inside a Git repository, plus `File -> Git Diff` (with Diff syntax highlighting) and `File -> Git Blame`.
- **Large-File Fast Path (100k+ lines / 10 MB+)**: zero-copy `Cow` UTF-8 loading, pre-sized line vector, automatic `large_file_mode` (`LG` indicator, syntax paused), and byte-level `fast_find_literal` search (110k-line search in milliseconds).

## [0.2.0] - 2026-12-24

### Added
- **Authentic Aurora/32 Visual Clone** (1-to-1 with real Aurora/32 v3.3 screenshots):
  - Exact Win32 Console / Aurora 16-color VGA RGB palette (`#000080` deep navy blue, `#008000` File Manager green, `#008080` block mark cyan, `#800000` menu hotkey red, `#C0C0C0` silver chrome, `#0000FF` Edit title bar, `#00FF00` cursor/menu highlight, `#00FFFF` bright cyan, `#FFFF00` yellow).
  - Full-screen maximized Edit & File Manager windows with Row 0 live Title & Status Bar (`T A U   I   [XX]  C ..  L ..  of ..  ▼`), `------ End of Text ------`, and yellow-on-cyan cursor line highlight inside active marks.
  - Classic File Manager listing format (`DD-MM-YY HH:MM:SS ATTR SIZE name\`) and clickable `<♦> <C> <D> ...` drive bar.
  - Floating 7-row centered Aurora Prompt Dialog Box (`Prompt`, `[file/ibcenz] Open:`, blue input field, yellow cursor, green `▲` history tab, shadowed green `Ok`/`Cancel` buttons) with automatic file/directory history and `Up`/`Down` circular scrolling.
  - Centered `Yes` / `No` / `Cancel` unsaved-changes confirmation dialog when closing a modified buffer (`Alt+Q`) or exiting (`Alt+X`).
  - Authentic Aurora/32 two-press marking (`Alt+L` Line, `Alt+B` Column, `Alt+A` Char — 1st press opens, 2nd press closes) and full `KBD.AML` + `a.asm` keybindings (including `Ctrl+Left`/`Ctrl+Right` ±5 chars, `Esc`/`F10` menubar, and numpad `<grey+>`/`<grey->`/`<grey*>` clipboard keys).
  - Updated GitHub Social Preview banner (`assets/social-preview.png`) matching the actual borderless v0.2.0 layout.
  - Fixed-record Binary Edit mode via `/b<N>` suffix (e.g. `README.md/b16`) rendering raw bytes with visible DOS CP437 control glyphs (`♪`, `◙`, `○`).
  - Scrollable Macro List dialog (`Ctrl+F12` / `Macro -> Macro List..`) loading `MACRO\MACLIST.DAT` (with embedded 62-macro fallback) and executing `.AML` macros directly.
- **Complete Reconstructed Built-in Menus (`aurora-tui/src/default_menus.rs`)**:
  - Embedded `EditMen`, `FmgrMen`, and all 22 pulldown menus (`fmgrFile`, `fmgrWindow`, `fmgrMark`, `fmgrCommand`, `fmgrSort`, `fmgrPrint`, `fmgrSet`, `editFile`, `editWindow`, `editMark`, `editBlock`, `editSearch`, `editFold`, `editEdit`, `editClip`, `editPrint`, `editSet`, `LineStyle`, `editMacro`, `editHelp`, `ync`, `ok`, `rac`) with solid black drop shadows, seamlessly merged with external `MENU.AML` when present.
- **Expanded AML Engine Built-ins & Full `LIB.X` Reconstruction**:
  - Added file I/O (`openfile`, `readfile`, `writefile`, `closefile`, `filepos`, `copyfile`, `deletefile`, `renamefile`, `createdir`, `scanfile`, `qualify`, `locatefile`, `touchfile`, `getfileinfo`, `fileattr?`, `setfileattr`), strings (`splitstr`, `joinstr`, `parse`), system/date/time/timers/shell (`getdate`, `gettime`, `getrawtime`, `rand`, `system`, `runcap`, `settimer`/`setrepeat`/`setalarm`), clipboard (`getclip`/`setclip`), bracket matching (`matchbracket`), and full buffer/cursor/mark/block/fold/bookmark built-ins.
  - Reconstructed the complete clean-room `lib.aml` (~114 library functions + all 15 `on*` hooks across the 10-object hierarchy).
  - Fixed `ControlFlow::Return` and `ControlFlow::Break` propagation inside nested `if`/`case` blocks in the AML VM.
- **Advanced Interactive Editor & File Manager Features**:
  - Zero-dependency cross-platform OS system clipboard (`Win32 CF_UNICODETEXT` FFI, macOS `pbcopy`/`pbpaste`, Linux `wl-copy`/`xclip`/`xsel`, OSC 52) + internal clipboards (`Ctrl+C`/`Ctrl+X`/`Ctrl+V`).
  - Incremental Search (`Ctrl+I`), Find & Replace All (`Ctrl+H`), Find Occurrences (`Alt+O`), Multi-file recursive `SCAN`, Bracket Matching (`Ctrl+]`), Jump to Compiler Error (`Alt+G`), Go to Line (`Ctrl+G`), and Word Navigation (`Ctrl+Left`/`Ctrl+Right`).
  - Key Macro Recorder & Playback (`F7` record/stop, `F8` play), `TRAN.AML` as-you-type translations (`Alt+T`), OS command output capture (`Alt+R`), Window List / File List popups (`Alt+W`), MDI `nextwindow`/`prevwindow`/`cascade`/`tile`/`maximize`, and Desktop/Project (`default.dsk`/`default.prj`) persistence.
  - File Manager batch operations: Mark All (`Alt+M`/`Alt+A`), Unmark All (`Alt+U`), Invert Marks (`Alt+I`), Copy (`c`), Rename/Move (`r`), Delete (`d`/`Del`), Make Dir (`m`), Sort cycle (`s`), and Wildcard Filter (`f`).
- **Complete CLI Alignment**:
  - Added `--aml-dir` (alias `--bootpath`), `--run` (alias `-x`), `--eval`/`-c`, `--boot`, `--parse`, `--parse-dir`, `--palette`, `--render`/`--preview`, `--desk`/`-p`, and `file:line` / `file/bN` startup arguments.
- **Website & Automated CI/Release Pipelines**:
  - Added GitHub Pages website in [`docs/index.html`](docs/index.html) (`https://matteobaccan.github.io/Aurora/`) deployed automatically by [`.github/workflows/pages.yml`](.github/workflows/pages.yml).
  - Replaced `ci.yml` with [`.github/workflows/build.yml`](.github/workflows/build.yml) (cross-platform CI + Clippy `-D warnings` + artifact uploads) and upgraded [`.github/workflows/release.yml`](.github/workflows/release.yml) to a 3-stage `prepare` → `build` → `publish` pipeline with automatic `Cargo.toml` tag creation via `workflow_dispatch`, 4-platform archives, and `SHA256SUMS.txt`.

## [0.1.0] - 2026-12-24

### Added
- **8-crate Rust 2024 workspace** with zero external dependencies (`aurora-core`, `aurora-regex`, `aurora-buffer`, `aurora-syntax`, `aurora-aml`, `aurora-lib`, `aurora-tui`, `aurora-cli`).
- **Complete technical specifications** in [`docs/specs/`](docs/specs/00-INDEX-AND-ROADMAP.md).
- **Application branding & cross-platform release packaging** (`assets/aurora-icon.png`, `assets/aurora.ico`, `assets/social-preview.png`, Windows/macOS/Linux release scripts, and GitHub Actions workflows).
