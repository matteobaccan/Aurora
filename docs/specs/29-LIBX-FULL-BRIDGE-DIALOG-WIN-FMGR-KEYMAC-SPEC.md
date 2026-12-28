# 29 — Complete `LIB.X` → `TuiHost` / `AuroraApp` Bridge (M31 / v1.7.0)

**Version**: `1.7.0` (folded into current `v1.7.0` release)  
**Milestone**: **M31** — Final `LIB.X` Bridge Closure

## Scope

1. **Advanced AML Dialog Builder (`listbox`, custom `button`, `whenenter`/`whenselect`)**
   - `crates/aurora-tui/src/dialog.rs` & `lib.rs`:
     - Added `FormListbox` (`items`, `selected`, `scroll_top`, `height`), `FormFocus::Listbox`, `FormFocus::Button(usize)`, `FormDialog::listbox`, and `FormDialog::custom_buttons` (100% layout-compatible when empty/`None`).
     - Updated `focus_next()`, `focus_prev()`, `form_rect()`, `render_form_dialog_at()`, and `hit_test_form_dialog()`.
   - `crates/aurora-cli/src/config_hub.rs`, `app/dialogs.rs`, `app/mouse.rs`, `app/host.rs`:
     - Initialized new fields across all `FormDialog` literals.
     - Added listbox `<up>`/`<down>` scrolling and custom button activation in both headless `run_modal_form` and interactive `handle_form_key` / `handle_mouse`.
   - `crates/aurora-lib/aml/lib.aml`:
     - `button` registers custom labels via `__dlg_button`.
     - `listbox` extracts lines `1..=getlines` from `bufid` (preserving active buffer) and sends them via `__dlg_listbox`.
     - `dialog` resets `_dlg_onenter` / `_dlg_onselect`; `getdialog` dispatches `whenselect` and `whenenter` callbacks via `send` after modal completion.

2. **Window & Menu Control from AML (`win` / UI)**
   - Bridged `maximize`, `minimize`, `restore`, `max?`, `min?`, `toolbar`, `winlist`, `gotomenu`, `gotobar`, and `gotobar2` directly to `WindowManager` via `__win_maximize`, `__win_minimize`, `__win_restore`, `__win_is_max`, `__win_is_min`, `__win_toolbar`, `__ui_winlist`, `__ui_gotomenu`, and `__ui_gotobar`.

3. **File Manager Bridge (`fmgr`)**
   - Added `FmgrMirror` (`current_file`, `marked_count`, `sort_code`, `opt_flags`), `AmlAppAction`, `sync_fmgr_mirror()`, and `drain_aml_app_actions()`.
   - Bridged `fgetfile`, `fmark`, `fmark?`, `fsort`, `fgetsort`, `fgetopt`, `fup`, `fupdate`, and `fbreak` to active File Manager windows.

4. **AML Key Macro Store & Replay**
   - Bridged `assignkey`, `erasekey`, `playkey`, `savekey`, and `openkey` to `TuiHost::aml_key_macros` with disk round-trip persistence and recursion-guarded replay via `AuroraApp::drain_aml_app_actions()`.

5. **Parser Zero-Arg Safety (`crates/aurora-aml/src/parser.rs`)**
   - Registered all 23 internal bridge builtins in `builtin_and_lib_function_names()` and all 13 zero-arg bridge builtins in `is_zero_arg_builtin()`.

## Verification

- End-to-end test `m31_libx_bridge_dialog_listbox_buttons_callbacks_win_fmgr_and_key_macros` in `crates/aurora-cli/src/main.rs`.
- Full workspace verification across all 8 crates including all 8 original 1998 `D:\a` Aurora/32 integration tests (`147/147` compilable `.AML` files, `MAIN.AML`, `m13`).
