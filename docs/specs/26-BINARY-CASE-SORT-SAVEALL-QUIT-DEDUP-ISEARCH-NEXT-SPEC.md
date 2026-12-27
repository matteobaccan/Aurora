# 26 — Binary `case`/`sort` Sync, `save_all` Backup, Shared-Buffer Quit Dedup, `Save As` Syntax & I-Search Next (Milestone M28 / v1.7.0)

**Target Release**: `v1.7.0` (Milestone M28, folded into the current `1.7.0` release)  
**Sources Audited**: `crates/aurora-buffer/src/buffer.rs`, `crates/aurora-cli/src/app/edit.rs`, `crates/aurora-cli/src/app/prompts.rs`.

---

## 1. Objectives

1. **Binary `sync_raw_bytes()` on `case_block` & `sort_block` (`buffer.rs`)**:
   - Fixed `Buffer::case_block` and `Buffer::sort_block` to call `sync_raw_bytes()` after updating `line.text`, keeping binary `/b<N>` buffers faithful on save and `to_bytes()`.
2. **`save_all_modified_buffers` Backup & `request_quit` Deduplication (`app/edit.rs`)**:
   - `save_all_modified_buffers` now derives `do_backup` from any open Edit window holding the buffer (falling back to `DefaultSet` `'b'`).
   - `request_quit` deduplicates `BufId`s so a modified buffer visible in multiple copied/split views is reported once.
3. **`Save As` / `Save Block` Line Endings & Live Syntax (`app/edit.rs`)**:
   - `perform_save_as` (append) and `perform_save_block` serialize lines using `b.line_ending.as_bytes()`.
   - `perform_save_as` (non-append) applies `NameStyle` to `w.title` and re-resolves `w.syntax_obj` immediately for the new extension.
4. **Incremental Search Next Match & Option Parity (`app/edit.rs`, `app/prompts.rs`)**:
   - `run_incremental_search` respects `self.search_opts` and `self.search_block_only`.
   - Pressing `<ctrl i>` or `<ctrl l>` inside Incremental Search advances to the next match without closing the prompt.

---

## 2. Acceptance Criteria

1. `cargo clippy --workspace --all-targets -- -D warnings` passes with **0 warnings**.
2. All standalone workspace tests pass, including `m28_binary_case_sort_sync_save_all_backup_quit_dedup_save_as_syntax_and_isearch_next`.
3. `target/release/aurora.exe --version` outputs `Aurora-RS 1.7.0 (Aurora/32 v3.3 compatible rewrite)`.
