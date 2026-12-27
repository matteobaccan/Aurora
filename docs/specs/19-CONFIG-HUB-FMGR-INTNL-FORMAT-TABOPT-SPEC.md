# 19 — International FMGR Formatting, Reverse Sort, `InsAbove`, Multi-Paragraph `FormatOpt`, `TabOpt` (`o`/`h`), Complete Config Hub & `CONFIG.AML` Hydration Parity (Milestone M21 / v1.2.0)

**Target Release**: `v1.2.0` (Milestone M21)  
**Sources Audited**: `D:\a\CONFIG.AML`, `D:\a\CFG\*.AML`, `crates/aurora-core/src/settings.rs`, `crates/aurora-cli/src/fmgr.rs`, `crates/aurora-cli/src/config_hub.rs`.

---

## 1. Objectives

Close the remaining configuration, File Manager formatting, paragraph reformatting, tab behavior, and interactive Configuration Hub gaps:
1. **`EditorConfig` Persistence & Full `CONFIG.AML` Hydration**: persist `InsAbove` and `ThousandSep` in `aurora.cfg` and hydrate the remaining 14 `CONFIG.AML` variables (`InsAbove`, `BakOvl`, `CopyLine`, `DelLine`, `ClipLine`, `CurHigh`, `MultCopy`, `ExitOpen`, `ConTch`, `FmgrOpt`, `FmgrQuit`, `ThousandSep`, `MouMark`, `WinBorder`) from the AML VM.
2. **International File Manager Formatting, `FmgrOpt` (`h`/`d`) & Reverse Sort**: apply `DateOpt`, `DateSep`, `TimeOpt` (24h/12h), `TimeSep`, `ThousandSep`, `show_hidden` (`h`), and `dirs_first` (`d`) across FMGR entries and status bars; pressing the same sort key twice toggles ascending/descending order (`Sort:Name↓`).
3. **Classic `InsAbove` & Multi-Paragraph `FormatOpt` (`k`/`r`/`j`)**: honor `InsAbove` on `<ctrl enter>`, preserve blank separator lines between paragraphs inside `format_block_with_opts`, and honor `'k'` (keep paragraph indent), `'r'` (retain first-line indent), and `'j'` (justify).
4. **`TabOpt` Overstrike (`'o'`) & Tab-Stop Backspace Outdent (`'h'`)**: in overstrike mode, `<tab>` moves without modifying text when `'o'` is set and overwrites when omitted; in insert mode, `<backspace>` inside leading spaces outdents a full tab stop when `'h'` is set.
5. **100% Interactive Configuration Hub (`CFG/*.AML`) & Margins/Tabs Dialog**: expose `TabOpt`/`FormatOpt` in Margins & Tabs, add `CFG_SEC_EDITING2` (`EnterIns`/`EnterOvl`/`OpenOpt`/`TruncLen`/line behavior toggles) and `CFG_SEC_DELIM` (`LineDlm`/`NameStyle`/`EOTLine`/apply-to-buffer), and expand `Editing`, `Saving`, `File Manager`, `Mouse & Prompts`, and `International` dialogs to cover every `EditorConfig` field live.

---

## 2. Acceptance Criteria

1. `cargo clippy --workspace --all-targets -- -D warnings` passes with **0 warnings**.
2. All standalone workspace unit and E2E tests pass, including new tests verifying multi-paragraph `format_block_with_opts` and `m21_fmgr_intnl_reverse_sort_insabove_formatopt_tabopt_and_config_hub`.
3. `target/release/aurora.exe --version` outputs `Aurora-RS 1.2.0`.
