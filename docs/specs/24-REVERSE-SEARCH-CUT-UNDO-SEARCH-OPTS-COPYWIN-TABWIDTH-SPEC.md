# 24 — Reverse Search at Col 1, Undoable Cut Marks, Search-Options-Aware Occurrences/Scan, Complete `copywin` & Live `tab_width` Sync (Milestone M26 / v1.7.0)

**Target Release**: `v1.7.0` (Milestone M26)  
**Sources Audited**: `D:\a\DOC\USER.DOX`, `D:\a\EXT.AML`, `crates/aurora-buffer/src/buffer.rs`, `crates/aurora-cli/src/app/`.

---

## 1. Objectives

1. **Reverse Search at Column 1 & Case-Insensitive `fast_find_literal` (`buffer.rs`, `app/dialogs.rs`)**:
   - Fixed `fast_find_literal` reverse case-insensitive bounds check (`limit < n_len` returns `None` instead of saturating to 0 and spuriously matching byte 0).
   - Fixed `run_search_with_opts` reverse search start position so pressing `<ctrl shift l>` at column 1 moves to the end of the previous row instead of re-matching the current row, and stops cleanly with `"Not found"` at `(1, 1)`.
2. **Undoable Cut Mark Snapshot (`app/edit.rs`)**:
   - `clip_copy_or_cut` now records `UndoOp::MarkSnapshot` inside an undo group when cutting a marked block, so `<ctrl u>` restores both the deleted text and the active mark.
3. **Search-Options-Aware `Find Occurrences` & `Scan Files` (`app/edit.rs`)**:
   - `open_find_occurrences_popup` honors `self.search_opts` and `self.search_block_only`.
   - `open_scan_results_popup` derives Aurora regex/case/whole-word flags dynamically from `self.search_opts` instead of hardcoded `"ix"`.
4. **Complete `copy_active_window` & `InsAbove` on `insert_file_at_cursor` (`app/edit.rs`)**:
   - `copy_active_window` (`<ctrl c>`) now preserves `has_menubar`, `has_toolbar`, `has_border`, `border`, `highlight_modified`, `highlight_cursor_line`, `show_tab_glyph`, `eot_string`, `mode_flags`, cursor position, and `insert_mode`.
   - `request_close_active_window` only prompts to save when closing the last window referencing that buffer.
   - `insert_file_at_cursor` (`<alt i>`) now honors `self.config.ins_above`.
5. **Live Buffer `tab_width` Sync & International `fmgr_open_file_list` (`app/mod.rs`, `app/dialogs.rs`, `app/fmgr_ui.rs`)**:
   - Hydrated `b.tab_width = self.config.tab_width.max(1)` on file open and propagated `tab_width` changes from `MarginsTabs` to all open buffers live.
   - Switched `fmgr_open_file_list` to `FileManagerState::load_with_opts` so opened file lists honor international formatting.

---

## 2. Acceptance Criteria

1. `cargo clippy --workspace --all-targets -- -D warnings` passes with **0 warnings**.
2. All standalone workspace tests pass, including `m26_reverse_search_col1_undoable_cut_search_opts_copywin_tabwidth_and_insabove_insert`.
3. `target/release/aurora.exe --version` outputs `Aurora-RS 1.7.0 (Aurora/32 v3.3 compatible rewrite)`.
