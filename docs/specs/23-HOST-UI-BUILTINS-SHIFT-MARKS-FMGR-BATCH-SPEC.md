# 23 — Real Host UI Built-Ins, Extended Shift Stream Marks, Goto Column & FMGR Batch Open (Milestone M25 / v1.6.0)

**Target Release**: `v1.6.0` (Milestone M25)  
**Sources Audited**: `D:\a\DOC\FUNCTION.DOX`, `D:\a\KBD.AML`, `D:\a\MENU.AML`, `D:\a\STYLE\CUKBD.AML`.

---

## 1. Objectives

1. **Real `TuiHost::call_ui_builtin` Implementations (`app/host.rs`)**:
   - `createwindow x1 y1 x2 y2` creates bordered non-maximized windows with exact coordinates and resized video surfaces.
   - `setcolor slot attr` updates the live `WindowManager` palette and propagates immediately across windows.
   - `setdisplay 0/1` toggles `VirtualScreen::display_enabled`.
   - `setborder` / `getborder` distinguish borderless (`""`/`"0"`), single (`"1"`), and double (`"2"`).
   - `setframe` applies window style flags (`m`/`t`/`r`/`0`/`1`/`2`/`v`/`h`/`s`).
   - `hilite len col row attr` highlights screen cells while preserving existing characters.
   - `mono?` dynamically reports whether the active palette uses monochrome foreground/background.
2. **Extended Shift / Ctrl+Shift Stream Marks, Reverse Search & CUA Redo (`app/edit.rs`, `app/prompts.rs`, `macros.rs`)**:
   - Extended stream-mark navigation with `<shift pgup>`, `<shift pgdn>`, `<ctrl shift left>`, `<ctrl shift right>`, `<ctrl shift home>`, `<ctrl shift end>`, `<ctrl shift pgup>`, and `<ctrl shift pgdn>`.
   - Added `<ctrl shift l>` to repeat the last search in the opposite direction.
   - Added CUA `<ctrl shift z>` (Redo) and `<ctrl f4>` (Close Window).
   - Extended `GotoLine` (`<ctrl j>`) to accept `row:col`, `row,col`, and `row col` (including relative `+N`/`-N`).
3. **File Manager Batch Open & Missing `fmgrCommand` Keys (`app/fmgr_ui.rs`)**:
   - `Enter` / `<ctrl enter>` / `Shift+O` open all marked files in batch when files are marked.
   - `<ctrl enter>` on a subdirectory opens a new File Manager window instead of replacing the current one.
   - Added `Shift+E` (Sort by Extension) and `Shift+G` (File Manager Statistics).

---

## 2. Acceptance Criteria

1. `cargo clippy --workspace --all-targets -- -D warnings` passes with **0 warnings**.
2. All standalone workspace tests pass, including `m25_host_ui_builtins_extended_shift_marks_goto_col_and_fmgr_batch_open`.
3. `target/release/aurora.exe --version` outputs `Aurora-RS 1.6.0 (Aurora/32 v3.3 compatible rewrite)`.
