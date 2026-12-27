# 20 — Win32/Unix Multi-Modifier Keys, `KBD.AML` & `STYLE/*.AML` Parity, Binary Literal `NUL`, Mouse-Mark Undo & Cursor Undo Restoration (Milestone M22 / v1.3.0)

**Target Release**: `v1.3.0` (Milestone M22)  
**Sources Audited**: `D:\a\KBD.AML`, `D:\a\STYLE\*KBD.AML`, `D:\a\DOC\USER.DOX` (L581, L1482, L1531).

---

## 1. Objectives

1. **Multi-Modifier Win32 & Unix Terminal Key Mapping (`aurora-tui/src/terminal.rs`)**:
   - Distinguish true `Ctrl+Alt` shortcuts (`unicode_char < 0x20`) from European **AltGr** (`unicode_char >= 0x20`).
   - Emit `<ctrl space>`, `<ctrl shift o>`, `<ctrl alt up>`, `<ctrl alt down>`, `<ctrl alt f>`, `<ctrl alt c>`, and all xterm CSI modifier codes `2..8` (plus `0x00` -> `<ctrl space>`).
2. **Missing Classic `KBD.AML` Keys (`aurora-cli/src/app.rs`)**:
   - `<alt f10>`: reopen last active menubar column (`last_menu_bar_index`).
   - `<alt t>`: focus File Manager drive bar / show Edit toolbar (`gotobar2`).
   - `<ctrl v>`: open AML `Macro Expression:` (`askeval`) in Aurora style (still Paste in CUA style).
   - `<ctrl tab>`: filename completion in Prompts (`USER.DOX` L581).
3. **Expanded `STYLE/*.AML` Profiles (`aurora-cli/src/macros.rs`)**:
   - Expanded `Brief`, `WordStar` (full navigation diamond + `<ctrl r>`/`<ctrl e>` guard), `QEdit`, `MultiEdit`, and `WordPerfect` mappings, plus global shortcut routing (`<alt ->`, `<alt w>`, `<alt x>`, `<ctrl a>`, `<ctrl z>`).
4. **Binary Literal `NUL` (`0x00`) & `BinaryLength` Prefill**:
   - `<ctrl [>` + `<shift f1>` inserts `0x00` (`NUL`, `USER.DOX` L1482); `<ctrl [>` also supports `<tab>`, `<enter>`, `<esc>`, `<backspace>`, and `<ctrl a..z>`.
   - Both `insert_literal_char` and `ASCII Chart` respect Insert/Overstrike mode.
   - `Open Binary..` and FMGR `Shift+B` prefill `/b<BinaryLength>` from config instead of hardcoded `/b16`.
5. **Undoable Mouse Marks & Automatic Cursor Restoration**:
   - Mouse drag marks and double-click marks record `UndoOp::MarkSnapshot`.
   - `UndoStack::attach_cursor_to_last` attaches `UndoOp::CursorPos { before, after }` to every edit undo group so `<ctrl u>` / `<ctrl y>` restore the exact pre-edit/post-edit cursor position (`USER.DOX` L1531).

---

## 2. Acceptance Criteria

1. `cargo clippy --workspace --all-targets -- -D warnings` passes with **0 warnings**.
2. All standalone workspace unit and E2E tests pass, including new tests in `terminal.rs` and `m22_win32_multimod_kbd_styles_literal_nul_mouse_undo_and_cursor_undo`.
3. `target/release/aurora.exe --version` prints `Aurora-RS 1.3.0`.
