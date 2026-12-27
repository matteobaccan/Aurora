# 21 — Modular `app/` Architecture, Live AML `KBD` Dispatch, Complete `CONFIG.AML` Parity & Full `STYLE/*.AML` Chords (Milestone M23 / v1.4.0)

**Target Release**: `v1.4.0` (Milestone M23)  
**Sources Audited**: `D:\a\CONFIG.AML`, `D:\a\EXT.AML` (`begabove` L1347), `D:\a\STYLE\WSKBD.AML`, `D:\a\STYLE\BRKBD.AML`, `D:\a\STYLE\MEKBD.AML`.

---

## 1. Objectives

1. **Modular `crates/aurora-cli/src/app/` Refactoring**:
   - Split monolithic `app.rs` (~10,969 lines) into 8 cohesive submodules: `mod.rs`, `host.rs`, `prompts.rs`, `menus.rs`, `fmgr_ui.rs`, `edit.rs`, `mouse.rs`, and `dialogs.rs`.
2. **Live AML `KBD.AML` Key Dispatch (`aurora-aml`, `app/`)**:
   - Track `(object, key)` runtime overrides installed after boot (`runtime_key_overrides` / `track_runtime_key_overrides`).
   - Dispatch dynamic `key <...>` overrides ahead of hardcoded Rust bindings in `handle_normal_key`, and dispatch unmatched boot-time `KBD.AML` handlers at the fallback arms of `handle_edit_key` and `handle_fmgr_key`.
3. **Complete Remaining `CONFIG.AML` Options & Semantics**:
   - Added & persisted `SearchOpt`, `ReplaceOpt`, `SortOpt`, `LineStyle`, `VidStr`, `SaveDialog`, `EditStyle`, `FmgrStyle`, `AutoSaveSecs`, and `PrtDev`/`PrtPag`/`PrtSpace`/`PrtCop`/`PrtIni`/`PrtTop`/`PrtBot`/`PrtLeft`/`PrtRight`/`PrtOpt`.
   - Hydrated `search_opts`, `line_draw`, `host.print_cfg`, and desktop `bg_char` (`VidStr`) directly at boot.
   - Honored `AutoSaveSecs` (seconds) in `run_interactive`, `SortOpt` defaults in Sort dialog, and `InsAbove` (`begabove`) on `<alt c>`, `<alt m>`, and `clip_paste` for `MarkType::Line`.
4. **Full `STYLE/*.AML` Multi-Key Chords (`app/menus.rs`)**:
   - Full WordStar `<ctrl k>` (`b`/`k`/`c`/`v`/`y`/`h`/`d`/`s`/`x`/`r`/`w`/`e`/`q`) and `<ctrl q>` (`f`/`a`/`e`/`x`/`r`/`c`/`s`/`d`/`y`/`p`/`b`/`k`/`w`) chords.
   - Added Brief `<ctrl o><w>` (`copywin`) and MultiEdit `<ctrl q><c>` (`copywin`).

---

## 2. Acceptance Criteria

1. `cargo clippy --workspace --all-targets -- -D warnings` passes with **0 warnings**.
2. All standalone workspace unit and E2E tests pass, including `m23_live_aml_kbd_config_search_sort_prt_insabove_and_wordstar_chords`.
3. `target/release/aurora.exe --version` outputs `Aurora-RS 1.4.0`.
