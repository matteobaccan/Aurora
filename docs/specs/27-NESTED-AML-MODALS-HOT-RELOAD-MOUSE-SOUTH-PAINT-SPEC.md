# 27 — Nested AML Modal Loops, `<alt f2>` Live Hot-Reload, Live `MOUSE.AML`, South Status Bar & `<paint>`/`<status>` Events (Milestone M29 / v1.7.0)

**Target Release**: `v1.7.0` (Milestone M29, folded into the current `1.7.0` release)  
**Sources Audited**: `D:\a\MOUSE.AML`, `D:\a\KBD.AML`, `D:\a\CONFIG.AML`, `crates/aurora-lib/aml/lib.aml`, `crates/aurora-cli/src/app/`, `crates/aurora-tui/src/window.rs`.

---

## 1. Objectives

1. **Nested Interactive Modal Loops for External AML Scripts (`lib.aml`, `app/host.rs`, `app/mod.rs`)**:
   - Added `__ui_has_modal`, `__ui_ask`, `__ui_msgbox`, and `__dlg_run` host built-ins plus `TuiHost::run_modal_prompt`, `run_modal_confirm`, and `run_modal_form`.
   - Installed a live `modal_driver` callback inside `run_interactive` (and `modal_scripted_events` for headless testing) so external `.AML` scripts calling `askbox`, `askline`, `msgbox`, `okbox`, `yncbox`, or `getdialog` mid-function suspend interactively and resume with the user's input.
   - Updated `getdialog` in `lib.aml` to write back up to 5 edited field values via `ref` parameters while preserving full headless fallback compatibility.
2. **Full `<alt f2>` Live Hot-Reload (`app/mod.rs`, `app/menus.rs`)**:
   - Added `AuroraApp::reload_editor_configuration` bound to both `<alt f2>` and `MenuAction::RecompileEditor`: reloads `MAIN.AML` (when present, refreshing `runtime_key_overrides`, menus, and palette), `aurora.cfg`, `TRAN.AML`, `search_opts`, `line_draw`, `print_cfg`, desktop `bg_char`, all open windows' styles/borders/tabs, and File Manager formatting live.
3. **Live `MOUSE.AML` Runtime Override Dispatch (`app/mouse.rs`)**:
   - Dispatches dynamic runtime mouse overrides via `has_runtime_key_override` / `dispatch_aml_key` ahead of native mouse handlers (when no modal dialog/menu is active), and falls back to AML handlers for unhandled mouse events (`<mbutton>`, etc.).
4. **`EditStyle` / `FmgrStyle` South Status Bar (`aurora-tui/src/window.rs`, `app/mouse.rs`)**:
   - Added `Window::south_status` (`s` without `n` in style flags), placing the maximized Title & Live Status Bar, hit-testing, client rect, menubar, toolbar, and drive bar accurately when south-aligned.
5. **Live `<paint>` / `<status>` Window Event Dispatch (`app/mod.rs`)**:
   - `AuroraApp::render()` dispatches `<paint>` and `<status>` AML callbacks on visible windows opted in via `windowflag "+p/+s"`.

---

## 2. Acceptance Criteria

1. `cargo clippy --workspace --all-targets -- -D warnings` passes with **0 warnings**.
2. All standalone workspace tests pass, including `m29_nested_aml_modal_dialogs_hot_reload_live_mouse_south_bar_and_paint_event`.
3. `target/release/aurora.exe --version` outputs `Aurora-RS 1.7.0 (Aurora/32 v3.3 compatible rewrite)`.
