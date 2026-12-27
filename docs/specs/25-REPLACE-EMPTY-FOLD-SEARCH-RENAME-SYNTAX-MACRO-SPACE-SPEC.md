# 25 — Empty-Replacement Adjacent Fix, Fold-Aware Search/Replace, Live Rename Syntax & Macro `<space>` Reload (Milestone M27 / v1.7.0)

**Target Release**: `v1.7.0` (Milestone M27, folded into the current `1.7.0` release)  
**Sources Audited**: `crates/aurora-buffer/src/buffer.rs`, `crates/aurora-cli/src/app/dialogs.rs`, `crates/aurora-cli/src/app/edit.rs`, `crates/aurora-cli/src/app/prompts.rs`.

---

## 1. Objectives

1. **Empty-Replacement Adjacent Advance & Fold-Aware Search/Replace (`buffer.rs`, `app/dialogs.rs`, `app/edit.rs`)**:
   - Added `Buffer::replace_with_folds` and `Buffer::find_all_with_folds` honoring `skip_hidden_folds` while preserving `Buffer::replace` and `Buffer::find_all`.
   - Fixed `next_col` after replacement so empty replacements (`replacement == ""`) remove adjacent occurrences (e.g. `"foofoo"` -> `""`) instead of skipping every other match; zero-width matches (`found.len_chars == 0`) still advance `found.col + new_len + 1`.
   - Wired `self.search_skip_folds` into `run_replace_with_opts`, `open_find_occurrences_popup`, and `run_count_occurrences`.
2. **Live `RenameBuffer` Syntax & Title Formatting (`app/prompts.rs`)**:
   - `PromptKind::RenameBuffer` now formats the window title with `NameStyle` and re-resolves `syntax_obj` immediately for the new filename extension.
3. **Key Macro `<space>` Reload Parity & Viewport Sync (`app/prompts.rs`)**:
   - `PromptKind::MacroOpenFile` now maps `<space>` (case-insensitive) back to `Some(' ')` so saved macros containing spaces replay verbatim.
   - `PromptKind::MacroExpression` and `PromptKind::RepeatCount` call `ensure_cursor_visible()` after execution.

---

## 2. Acceptance Criteria

1. `cargo clippy --workspace --all-targets -- -D warnings` passes with **0 warnings**.
2. All standalone workspace tests pass, including `m27_replace_empty_adjacent_fold_aware_search_rename_syntax_and_macro_space_reload`.
3. `target/release/aurora.exe --version` outputs `Aurora-RS 1.7.0 (Aurora/32 v3.3 compatible rewrite)`.
