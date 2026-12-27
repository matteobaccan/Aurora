# 28 — Nested AML `popup`/`pickfile` & Mouse-Draggable Modal Dialogs (M30 / v1.7.0)

**Version**: `1.7.0` (folded into current `v1.7.0` release)  
**Milestone**: **M30** — Final Aurora/32 v3.3 Interactive Parity Pass

## Scope

1. **Nested Interactive AML `popup` & `pickfile`**
   - `crates/aurora-aml/src/parser.rs`: registered `__ui_popup` and `__ui_pickfile` in `builtin_and_lib_function_names()`.
   - `crates/aurora-lib/aml/lib.aml`:
     - `pickfile (mask title)` delegates to `__ui_pickfile` when `__ui_has_modal` is truthy.
     - `popup (name x y)` delegates to `__ui_popup` when `__ui_has_modal` is truthy.
   - `crates/aurora-cli/src/app/host.rs`:
     - Added `TuiHost::run_modal_popup(title, entries, footer)` handling `<esc>`, `<up>`, `<down>`, `<pgup>`, `<pgdn>`, and `<enter>`.
     - Wired `__ui_popup` (case-insensitive lookup in `self.wm.menus`, non-separator items).
     - Wired `__ui_pickfile` (directory/mask split, case-insensitive `*`/`?` wildcard matching, `*.*` matching all entries, sorted list).

2. **Mouse-Draggable Modal Dialogs (`Prompt`, `FormDialog`, `PopupList`)**
   - `crates/aurora-tui/src/dialog.rs` & `lib.rs`:
     - Added `render_popup_list_at`, `render_prompt_dialog_styled_at`, and `render_form_dialog_at` with clamped screen-bounds `(x1, y1)` positioning; kept existing `render_*` functions as `(0, 0)` wrappers.
     - Added `is_on_popup_titlebar`, `is_on_prompt_titlebar`, and `is_on_form_titlebar` sharing the exact same clamping helpers (`popup_rect`, `prompt_rect`, `form_rect`).
   - `crates/aurora-cli/src/app/mod.rs`:
     - Added `modal_offset: (i32, i32)` and `modal_drag_grab: Option<(i32, i32)>`, resetting them automatically in `render()` when no prompt/popup/form dialog is active.
     - Switched `render()` to call the `*_at` renderers with `self.modal_offset`.
   - `crates/aurora-cli/src/app/mouse.rs`:
     - Tracks active title-bar drag on `<lmouse>`/`<mmouse>` and releases on `<lrelease>`/`<lbuttonup>`.
     - Initiates title-bar drag on `<lbutton>` for `FormDialog`, `PopupList`, and centered `Prompt` (`prompt_style == 'd'`).
     - Shifts hit-test coordinates by `(x - self.modal_offset.0, y - self.modal_offset.1)` for all three modal dialogs.

## Verification

- End-to-end test `m30_nested_aml_popup_pickfile_and_draggable_modal_dialogs` in `crates/aurora-cli/src/main.rs` verifying:
  - Interactive AML `pickfile` (`a.txt`/`b.txt`, `<down>`+`<enter>` -> `b.txt`).
  - Interactive AML `popup "editFile"` (`<down>`+`<enter>` -> 2nd non-separator item).
  - Dragging `Find` dialog title bar `(+4, +2)` and clicking the shifted `Cancel` button, plus automatic reset on close.
  - Dragging `PopupList` title bar `(-3, +1)` and verifying shifted border position.
- Full workspace checks across all 8 crates including all 8 original 1998 `D:\a` Aurora/32 integration tests (`147/147` compilable `.AML` files, `MAIN.AML`, `m13`).
