# 22 — Live AML Prefix Chords, Window Chrome Styles, `ReplaceOpt`/`SaveDialog`, Open `/n`/`/r`, Prompt Word-Editing & Config Hub Expansion (Milestone M24 / v1.5.0)

**Target Release**: `v1.5.0` (Milestone M24)  
**Sources Audited**: `D:\a\CONFIG.AML`, `D:\a\KBD.AML`, `D:\a\DOC\USER.DOX`, `D:\a\CFG\*.AML`.

---

## 1. Objectives

1. **Live AML Multi-Key Prefix Chords (`aurora-aml`, `app/mod.rs`, `app/menus.rs`)**:
   - Added `AmlVm::has_runtime_prefix_chord` to detect dynamically registered multi-key AML chords (e.g., `key <ctrl j><z>`).
   - `handle_normal_key` enters `pending_prefix` automatically when a live chord starts with the pressed key.
   - `handle_prefix_chord` prioritizes runtime AML chord overrides before hardcoded WordStar/Aurora chords, and falls back to boot-time AML chord bindings on unknown chords instead of rejecting them.
2. **Window Chrome Styles (`EditStyle` / `FmgrStyle`, `aurora-tui/src/window.rs`, `app/`)**:
   - Added `Window::apply_style_flags` supporting `m` (menubar), `t` (toolbar), `r` (ruler on Edit windows), `0`/`1`/`2` (borderless/single/double border), `v` (vertical scrollbar), and `h` (horizontal scrollbar).
   - Applied automatically in `open_file_manager`, `open_edit_file_with_full_options`, and live from Config Hub.
3. **`ReplaceOpt` & `SaveDialog` Full Wiring (`app/mod.rs`, `app/dialogs.rs`)**:
   - Boot-time hydration of `search_block_only` (`'b'`) and `search_skip_folds` (`'f'`) from `SearchOpt`.
   - `open_find_dialog` and `open_replace_dialog` now clear previous query/replacement text when `SaveDialog == false`, and `open_replace_dialog` honors `ReplaceOpt` flags (`i`, `x`, `w`, `b`, `a`).
4. **Open Prompt `/n` & `/r` Flags + Prompt Word-Editing (`app/mod.rs`, `app/prompts.rs`)**:
   - Added `open_edit_file_with_full_options` handling `/r` (reload matching open file in place) and `/n` (force fresh empty buffer bypassing `MultCopy` reuse and disk load).
   - Added `<ctrl left>`, `<ctrl right>`, `<ctrl backspace>`, `<ctrl del>`, and `<ctrl u>`/`<alt u>` in `handle_prompt_key` (with live `IncrementalSearch` sync).
5. **Config Hub Expansion (`config_hub.rs`, `app/dialogs.rs`)**:
   - Added section `CFG_SEC_SEARCH_STYLE` (`8b. Search, Sort & Styles`: `SearchOpt`, `ReplOpt`, `SortOpt`, `LineSty`, `EditSty`, `FmgrSty`, `Save Dlg`) with live updates to search options, line draw style, and open window chrome.
   - Added `AutoSec:` to `CFG_SEC_SAVING` and `VidStr:` to `CFG_SEC_DELIM` (with live `bg_char` update).

---

## 2. Acceptance Criteria

1. `cargo clippy --workspace --all-targets -- -D warnings` passes with **0 warnings**.
2. All standalone workspace tests pass, including `m24_live_aml_prefix_chords_window_styles_replace_opt_save_dialog_open_flags_and_prompt_words`.
3. `target/release/aurora.exe --version` outputs `Aurora-RS 1.5.0 (Aurora/32 v3.3 compatible rewrite)`.
