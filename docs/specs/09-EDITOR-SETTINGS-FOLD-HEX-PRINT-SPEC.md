# 09 — Editor Settings, Chords, Folding, Multi-Clipboard, Split Hex & Print Specification

**Target Milestones**: **M10** (P0 Fixes + Core Editor Settings + Chords/Menus) and **M11** (Folding + Bookmarks + Multi-Clipboard + Split Hex + Print).  
**Crates affected**: `aurora-core`, `aurora-syntax`, `aurora-buffer`, `aurora-tui`, `aurora-cli`.

---

## 1. P0 Bug Fixes (Mandatory Prerequisite)

### 1.1 Binary Buffer Edit Persistence (`aurora-buffer`)
- **Problem**: `Line::raw_bytes` stays stale when `Line::insert_text`, `overlay_text`, `delete_chars`, `split_at_col`, or `join_line` modifies `line.text`. `Buffer::to_bytes` writes stale `raw_bytes`, causing silent data loss on save.
- **Specification**:
  1. Add helper `Line::sync_raw_bytes_from_text(&mut self)` (or keep `raw_bytes` synchronized on every mutating method of `Line` whenever `raw_bytes.is_some()`):
     - Each `char` in `line.text` maps back to its exact byte via `aurora_core::char_to_cp437(ch)` (which is a proven 256-byte bijection tested in `aurora-core`!).
  2. When a line in a binary buffer is edited in hex nibble mode (`set_raw_byte(col_0, byte)`), update both `raw_bytes[col_0] = byte` and the corresponding character in `line.text = cp437_to_char(byte)`.
  3. **Acceptance test**: Load a binary buffer `/b16` containing `0x00..=0xFF`, overlay bytes in both text mode and hex nibble mode, save to disk, reload bytes, and verify byte-for-byte equality with edited bytes.

### 1.2 Exact Menu Routing Table (`aurora-cli` & `aurora-tui`)
- **Problem**: `app.rs::execute_menu_action` uses loose `label.contains(...)` substring checks across all menus, causing `editFold -> Close All Folds` to quit the editor, `editFold -> Close Fold` to close the window, `editBlock -> Save..` to overwrite the file, etc.
- **Specification**:
  1. Route by `(menu_name, normalized_item_key)` explicitly using `match (menu_name, key)` — **never** by unscoped global substring matching.
  2. Every single item of all 20 pulldown menus (`editFile`, `editWindow`, `editMark`, `editBlock`, `editSearch`, `editFold`, `editEdit`, `editClip`, `editPrint`, `editSet`, `LineStyle`, `editMacro`, `editHelp`, `fmgrFile`, `fmgrWindow`, `fmgrMark`, `fmgrCommand`, `fmgrSort`, `fmgrPrint`, `fmgrSet`) MUST have an explicit handler or intentional AML delegation.
  3. In `sync_vm_to_tui`, when merging `MENU.AML` from `D:\a\`, append Aurora-RS modern extensions (`Compare Files..`, `Git Diff`, `Git Blame`, `Color Palette..`, `Compare Marked Files`) if not already present in the loaded menu rather than discarding them.
  4. **Acceptance test**: Programmatically invoke every item in `editFold`, `editBlock`, `editMacro`, `fmgrFile`, `fmgrCommand` and assert no unintended window close, editor quit, or buffer save occurs.

### 1.3 Mouse Release & Undoable `Swap Lines`
- **`terminal.rs` / `app.rs`**: Standardize mouse left-button release event name to `"<lbuttonup>"` everywhere (matching `LANGUAGE.DOX` Appendix D) and support `<rbuttonup>`, `<cbutton>`, `<cbuttonup>`, `<ldouble>`, `<rdouble>`, `<cdouble>`, `<ltriple>`, `<chord>`.
- **`Swap Lines` (`<alt 5>`)**: Record both `UndoOp::ModifyLine` entries inside `undo.begin_group()` / `undo.end_group()` (or add `Buffer::swap_lines(row_1)` method in `aurora-buffer`) so `<ctrl u>` cleanly reverts the swap.

### 1.4 Syntax Highlighting Engine Parity (`aurora-syntax` & `aurora-tui`)
1. **`scan_back_lines` state reconstruction (`window.rs`)**:
   - Before rendering `view_top`, compute `start_row = view_top.saturating_sub(def.scan_back_lines.clamp(0, 500)).max(1)` and fast-scan `start_row..view_top` with `def.advance_lex_state(line, state)` to establish the true `LineLexState` at `view_top`.
2. **EOL-before-Block precedence (`aurora-syntax/src/lib.rs`)**:
   - In `Normal` state, check `eol_comment_1` and `eol_comment_2` **before** `block_comment_1_start` and `block_comment_2_start` (matching `a.asm:34525-34565`, fixing `XDOX.AML` `\xff\xff` headings).
3. **Option `'f'` (`foreground_only`) alternate-fg fallback**:
   - When `options.foreground_only` is true:
     ```rust
     let fg = if tok.fg() == base_attr.fg() { tok.bg() } else { tok.fg() };
     ColorAttr::from_fg_bg(fg, base_attr.bg())
     ```
4. **Options `'c'` (`show_on_cursor_line`) and `'d'` (`show_in_closed_folds`)**:
   - In `window.rs::render_buffer_client`: skip applying syntax spans on the cursor line when `!def.options.show_on_cursor_line`, and skip on closed fold headers when `!def.options.show_in_closed_folds`.
5. **`numeric_symbol` independence & word-based EOL comments**:
   - Match `numeric_symbol` independently of `options.highlight_numbers` (`a.asm:34704`).
   - If an `eol_comment` starts with an ASCII alphabetic char (e.g. `rem`), require a non-identifier boundary before and after it and respect `options.ignore_case`.
6. **Dynamic `onsyntax` dispatch**:
   - Invoke `onsyntax(filename)` in the AML VM when `SYNTAX.AML` is loaded (unlocking all 26 `SYN/*.AML` profiles), falling back to `aurora_syntax::builtins::for_extension`.

---

## 2. Per-Window Settings & `CONFIG.AML` Behavior

### 2.1 `WindowSettings` Struct (`aurora-core` / `aurora-tui`)
Each Edit window owns a `WindowSettings` initialized from `CONFIG.AML` (`DefaultSet`, `LMargin`, `RMargin`, `TabWidth`, `VarTabs`, `TabOpt`, `FormatOpt`, `SaveOpt`, `EnterIns`, `EnterOvl`, `DelJoin`, `BakJoin`, `BakOvl`, `InsAbove`, `CopyLine`, `DelLine`, `ClipLine`, `CurHigh`, `MultCopy`, `UndoSize`, `BackupDir`, `BackupExt`, `AutoSave`, `TruncLength`, `BinaryLength`):

| Flag Char | Setting | Status Bar Char | Menu Item (`editSet`) |
|---|---|---|---|
| `A` | `autoindent` | `A` | `&AutoIndent` |
| `B` | `backup` | `B` | `&Backup` |
| `D` | `draw_mode` | `D` / `L1`..`Le` | `Line &Draw <ctrl d>` |
| `H` | `hex_view` | `H` | `&Hex View` |
| `I` | `insert_mode` | `I` / `O` | (`<ins>`) |
| `L` | `live_word_wrap` | `L` | `&Live Word Wrap <ctrl w>` |
| `M` | `match_char` | `M` | `&Match Character` |
| `S` | `smart_tabs` | `S` | `&Smart Tabs` |
| `T` | `translate` | `T` | `&Translate <alt f4>` |
| `U` | `undo_enabled` | `U` | `&Undo` |
| `V` | `variable_tabs` | `V` | `&Variable Tabs` |
| `W` | `word_wrap` | `W` | `&Word Wrap` |
| `X` | `syntax_highlight` | `X` | `Synta&x Highlighting` |

- Toggling any item in `editSet` updates both `WindowSettings` on the active window AND synchronizes `prf._settings` in the VM.
- **Row 0 Status Bar** displays active flags dynamically (matching Aurora/32 `USER.DOX` L725–766) rather than hardcoded `"A U"`.

### 2.2 AutoIndent, Word Wrap & Live Word Wrap
- **AutoIndent (`A`)**: On `<enter>` / `<ctrl enter>` / `<alt s>`, find the first non-blank column `indent` of the current line (or previous non-blank line if current is blank) and place the new line's leading whitespace + cursor at `indent`.
- **Word Wrap (`W`)**: When typing past `RMargin`, split at the last whitespace ≤ `RMargin`, move the wrapped word to a new line indented to `LMargin` (or autoindent column), and advance cursor into the wrapped word.
- **Live Word Wrap (`L`, `<ctrl w>`)**: After inserting/deleting characters in a paragraph (contiguous non-blank lines), continuously reflow lines within `LMargin..=RMargin` preserving cursor offset in the paragraph.
- **Reformat (`<alt r>`) & Reformat Right (`<alt y>`)**: Respect `LMargin`, `RMargin`, and `FormatOpt` (`j` justify, `k` keep spaces, `r` retain first-line indent, `c` advance cursor, `e` auto-select to end of paragraph when unmarked).

### 2.3 Fixed, Variable & Smart Tabs
- **`<tab>`**:
  - If `variable_tabs`: jump to next stop in `VarTabs` (e.g. `4, 8, 16, 24, 50, 72`).
  - Else if `smart_tabs`: scan previous non-blank line for the next word start column > `col`; fallback to `tab_width`.
  - Else: next multiple of `tab_width`.
  - Honor `TabOpt`: `'r'` inserts real `\t`; `'s'` inserts spaces; `'o'` inserts spaces unless the file contained real `\t` on open; `'h'` shifts text in insert mode vs moves cursor in overstrike mode.
- **`<shift tab>` (`tableft`)**: Move backward to previous tab stop (respecting fixed/variable/smart mode).
- **`Expand Tabs` (`<ctrl k><x>`)**: Detabs entire buffer (or marked block) via `tab_block`.

### 2.4 Backup, `SaveOpt`, `AutoSave`, `Match Character` & Editing Flags
- **Backup (`B`)**: Before overwriting an existing file on save, copy existing file to `BackupDir/<name>.<BackupExt>` (or same directory if `BackupDir` is empty).
- **`SaveOpt`**:
  - `t`: trim trailing blanks on non-binary lines before writing.
  - `e`: entab leading/inline spaces using `tab_width`.
  - `x`: omit fold comment markers on save.
  - `z`: append `0x1A` Ctrl-Z EOF marker.
- **`AutoSave`**: If `AutoSave > 0` (minutes), automatically save modified buffers periodically in `run_interactive` and show status notification.
- **`Match Character` (`M`)**: Typing `(`, `[`, `{` auto-inserts matching closing delimiter and keeps cursor between them.
- **Core Editing Flags**: Honor `EnterIns`/`EnterOvl` (`s`/`i`/`n`), `DelJoin`, `BakJoin`, `BakOvl` (backspace overwrites with space in overstrike mode), `InsAbove`, `CopyLine`/`DelLine` (fallback to current line when unmarked), `MultCopy` (focus existing window instead of duplicating when `"n"`), `UndoSize` (configure `UndoStack::max_depth`), `CurHigh` (toggle cursor-line highlight).

---

## 3. Two-Key Chords (`<ctrl k>`, `<ctrl o>`, `<ctrl q>`) & Complete Edit/Mark/Block Commands

### 3.1 Prefix State Machine (`app.rs`)
- Add `pending_prefix: Option<String>` to `AuroraApp`.
- When `<ctrl k>`, `<ctrl o>`, or `<ctrl q>` is pressed, store `pending_prefix` and show the prefix indicator (e.g. `^K`) on Row 0 until the next key arrives, forming `"<ctrl k><q>"`, `"<ctrl k><f>"`, etc.
- All **12 classic chords** wired:
  - `<ctrl k><q>` Close window
  - `<ctrl k><f>` Fill Block (opens prompt for fill string)
  - `<ctrl k><s>` Save Block As.. (opens prompt for path)
  - `<ctrl k><o>` Sort Block Options dialog
  - `<ctrl k><l>` Lowercase Block
  - `<ctrl k><u>` Uppercase Block
  - `<ctrl k><c>` Center Block
  - `<ctrl k><t>` Insert formatted Date/Time Stamp
  - `<ctrl k><x>` Expand Tabs in file
  - `<ctrl k><grey+>` Copy marked block directly to OS clipboard
  - `<ctrl k><grey*>` Paste directly from OS clipboard
  - `<ctrl q><q>` Repeat next key N times (`askrepkey`)

### 3.2 Missing Edit, Mark, Block, File & Search Commands
- **Edit**: `Center Line (<alt 6>)`, `Comment Line (<alt f1>)` (per-extension delimiter from `EXT.AML`/built-in table), `Delete Right Word (<ctrl t>)`, `Erase to Beginning (<alt f6>)`, `Enter Literal (<ctrl [>)` (accepts decimal/hex or next raw key including NUL), `Highlight Word (<ctrl \>)`, `Join Line` at cursor column when past EOL, `Quote (<shift f9>)`.
- **Mark & Block**: `Mark Word (<alt 1>)`, `Mark to EOL (<alt 2>)`, `Mark Paragraph (<alt 3>)`, `Move Over (<ctrl m>)`, `Left/Right Justify Block`, `Go to Block Start (<ctrl b>)`, `Go to Block End`.
- **File**: `Open and Insert.. (<alt i>)`, `Rename Buffer (<alt n>)`, `Open Last Closed (<alt z>)` (maintain `closed_files_stack: Vec<PathBuf>`), `Open Word at Cursor`, `Next File (<ctrl del>)` / `Prev File (<ctrl ins>)`, real `File List (<alt ->)` showing all buffers with `*` dirty markers and switching buffer inside current window, `Save and Close All` saving **all** modified buffers.
- **Search / Replace**:
  - Interactive per-match **Replace confirmation loop** when `Replace All` is unchecked (`[R]eplace  [S]kip  [A]ll  [Q]uit`).
  - `Repeat Last Find/Replace (<ctrl l>)` using saved `search_opts` (not hardcoded `"ix"`).
  - `Go to Line (<ctrl j>)` supporting relative `+N` / `-N` offsets.
  - `Count Occurrences` & `Global Multi-File Search and Replace` (`Globrepl`).

---

## 4. Complete Folding & Outlining (`aurora-buffer`, `aurora-tui`, `aurora-cli`)

1. **All 16 `editFold` commands & 8 keybindings wired**:
   - `<alt 8>` Fold Next Line, `<alt 9>` Unfold Next Line, `Create Fold`, `<alt \>` Open/Close Fold toggle, `<alt g>` Remove Fold, `<alt f>` Fold Block (or current paragraph if unmarked), `Fold Block Flat`, `Open/Close/Remove Block Folds`, `<alt [>` Open All Folds, `<alt ]>` Close All Folds, `<alt 0>` Remove All Folds, `<alt 7>` Go to Next Fold, `Export without Folds..`, `Export Block without Folds..`.
2. **Fold-aware navigation**: `<up>`, `<down>`, `<pgup>`, `<pgdn>` move through visible rows via `Buffer::actual_row_from` so cursor never enters hidden folded lines.
3. **Authentic visual rendering (`window.rs`)**:
   - Closed fold header renders right-aligned or trailing `(N)` folded-line count (thousands-formatted for `N > 999`) with fill character (`closed_fold_attr`).
   - Open fold top and bottom lines render with `open_fold_top_attr` and `open_fold_bot_attr` indicators in the left gutter/line.
4. **Undoable folding**: Add `UndoOp::FoldChange { ... }` in `aurora-buffer/src/undo.rs` so create/open/close/destroy fold are all undoable via `<ctrl u>`.
5. **Persistence (`FoldSign`)**: On save (unless `SaveOpt` contains `'x'`), emit language comment markers with `FoldSign`; on load, reconstruct fold tree automatically.
6. **Search integration**: Add `[ ] Skip closed folds` checkbox to `FormDialog::find`/`replace` and pass `skip_hidden_folds` to `Buffer::find`.

---

## 5. Complete Bookmarks & Named Multi-Clipboard

### 5.1 Bookmarks
- `<ctrl 2>` (`quickbook`): place/toggle auto-named bookmark (`1`, `2`, ...) at current `(buf_id, row, col)`.
- `<ctrl 6>` (`cyclebook`): cycle through all bookmarks across open windows, switching window automatically.
- `Place Bookmark..` prompt, `Go to Bookmark..` prompt/popup, and **Bookmark List (`Booklist`)** popup with delete (`Del`) & jump (`Enter`).

### 5.2 Named Multi-Clipboard
- Store structured `ClipboardEntry { kind: MarkType, lines: Vec<String> }` keyed by name (`CONFIG.AML` `ClipName`, default `"clip"`).
- **Commands**:
  - `Copy (<grey+>)`, `Cut (<grey->)`, `Paste (<grey*>)` — preserve `MarkType` (Line pastes whole lines obeying `InsAbove`, Column pastes/overlays rectangle, Char/Stream pastes inline).
  - `Copy Append (<ctrl grey+>)`, `Cut Append (<ctrl grey->)`, `Paste Over (<ctrl grey*>)`, `Clear (<ctrl grey/>)`.
  - `Current Clipboard..` prompt/selector + **Clipboard Viewer (`Clipview`)** read-only window.
  - `Copy to Windows (<ctrl k><grey+>)` and `Paste from Windows (<ctrl k><grey*>)` explicitly bridge OS clipboard independently of internal named clipboards (optionally synced when `ClipName == "win"`).
  - Respect `ClipLine` (`y`/`n`) when nothing is marked.

---

## 6. True Window-Level Split Hex View & Hex Nibble Entry (`a.asm:32790-32930`)

- Replace the single-pane read-only hex dump with Aurora/32's authentic **split Hex View**:
  - Controlled by per-window `hex_view` (`windowflag "+h"` / `Set -> Hex View`), displaying `H` on Row 0.
  - Splits client width `W` into `N = ((W - 3) / 4).max(1)` text columns on the left, a vertical divider `│`, and `3 * N` uppercase hex bytes (`XX `) on the right.
  - Both panes render the same buffer rows synchronized; the byte corresponding to the active cursor is cross-highlighted in the opposite pane.
  - **`<tab>` / `<shift tab>`** toggles **Hex Entry Mode** (`nibble 0` / `nibble 1`, matching `windowflag "+h1/+h2"`): typing `0-9`/`a-f`/`A-F` modifies the high/low nibble directly in `raw_bytes` + `line.text` and advances to the next nibble/byte; `<tab>` returns to text pane.
  - Respect `CONFIG.AML` `BinaryLength` (default `80`) when `/b` is given without an explicit length.

---

## 7. Page-Formatted Print & Export Engine (`aurora-buffer` / `aurora-cli`)

- Add `PrintConfig` initialized from `CONFIG.AML`:
  - `device: String` (`PrtDev`, default OS printer or output `.txt`/`.prn` file), `page_lines: usize` (`PrtPag`, default 60), `line_spacing: usize` (`PrtSpace`, default 1), `copies: usize` (`PrtCop`, default 1), `init_seq: String` (`PrtIni`), margins `top/bottom/left/right`, `header: String`, `footer: String`, flags `PrtOpt` (`h` header, `f` footer, `p` page numbers `"Page N"`, `l` line numbers, `e` eject `\x0C`, `s` separator `─`).
- Implement `format_print_pages(lines, config) -> String` (pure Rust, zero dependencies, unit-tested).
- Wire:
  - `Print (<ctrl p>)`, `Print Block (<alt p>)`, `Print Formfeed`, `Header/Footer..` dialog, `Printer Settings..` form dialog, `fmgrPrint`, and `Export without Folds..` / `Export Block without Folds..`.
- Output destination: if `PrtDev` is a file path, write directly; if `"PRN"`/`"LPT1"`/system default, pipe to OS print spooler (`lp`/`lpr` on Unix/macOS, `print` / temp file fallback on Windows) or allow choosing an export file cleanly without erroring on headless systems.
