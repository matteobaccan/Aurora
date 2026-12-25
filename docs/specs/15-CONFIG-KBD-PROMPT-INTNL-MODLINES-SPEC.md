# 15 — Classic `CONFIG.AML`, `KBD.AML`, Prompt Clipboard, Modified Line Highlighting, 11-Language International Dates & History Persistence (Milestone M17 / v0.8.0)

**Target Release**: `v0.8.0` (Milestone M17)  
**Sources Audited**: `D:\a\CONFIG.AML`, `D:\a\KBD.AML`, `D:\a\FEATURES.DOC`.

---

## 1. Objectives

Deliver the next layer of authentic Aurora/32 v3.3 parity from `CONFIG.AML`, `KBD.AML`, and `FEATURES.DOC`:
1. **`DefExt` Default File Extension Probing** when opening extensionless filenames.
2. **Optional Modified-Line Highlighting** (`LineFlags::modified` + `EditorConfig::mod_line_high`).
3. **Full `KBD.AML` Prompt Editing & Clipboard Suite** (`<f6>`, `<alt f6>`, `<alt c>`, `<grey+>`/`<ctrl ins>`, `<grey*>`/`<shift ins>`/`<ctrl v>`, `<alt .>`).
4. **Classic `KBD.AML` Scroll, Line, Window & AML Run/Compile Keys** (`<f2>` Insert Line Above, `<ctrl f9>`/`<ctrl f10>`/`<center>` viewport alignment, `<ctrl q><q>` repeat keys, `<shift f10>`/`<shift f11>` compile/run current AML buffer, `<alt ins/del/home/end>` diagonal MDI window move).
5. **Classic `BootOpt` (`f`/`n`/`d`/`o`/`t`) & Automatic Prompt History Persistence (`aurora.hst`)**.
6. **11-Language International `Longdate` (`CONFIG.AML` `Language = 1..11`, including Italian `7`)**.
7. **File Manager `<ctrl enter>` (`fopen 'q'`) & `<shift up>`/`<shift down>` Sweep Marking**.

---

## 2. Functional Specification

### 2.1 Default File Extensions (`DefExt`)
- Add `pub def_ext: String` to `EditorConfig` (default: `"prg c h cpp doc aml dox txt asm pas inc bat hpp htm html java rs py js ts md toml json"`), persisted in `aurora.cfg` and hydrated from `CONFIG.AML` `DefExt`.
- When opening a file path without an extension that does not exist verbatim on disk, probe `<path>.<ext>` for each whitespace-separated extension in `config.def_ext` and open the first existing match (falling back to creating a new file with the original name if none matches).

### 2.2 Modified-Line Highlighting (`LineFlags::modified`)
- Add `pub modified: bool` to `aurora_buffer::LineFlags` (default `false`).
- Mark lines `flags.modified = true` whenever text is inserted, deleted, overlaid, split, or joined; reset `flags.modified = false` across all lines when the buffer is saved (`save_file_with_opts`).
- Add `pub mod_line_high: bool` to `EditorConfig` (default `false`, persisted in `aurora.cfg`, configurable in Config Hub `Editing Behavior` & `Set -> Highlight Modified Lines`).
- When `win.show_modified_lines` is enabled and a non-cursor, non-marked line has `flags.modified == true`, `aurora-tui` renders that line with a distinct modified-line VGA accent (`ColorAttr::from_fg_bg(14, base_bg)` bright yellow on window background, or palette-harmonized high-contrast tint).

### 2.3 Full `KBD.AML` Prompt Editing & Clipboard (`app.rs`)
Inside any active floating `Prompt` (`handle_prompt_key`):
- `<f6>`: erase from cursor to end of prompt input (`input[..cursor]`).
- `<alt f6>`: erase from start of prompt input to cursor (`input[cursor..]`, cursor → `0`).
- `<alt c>`: insert active buffer's marked block first line (or text) into the prompt at cursor.
- `<grey+>` / `<ctrl ins>` / `<ctrl c>`: copy current prompt text to clipboard (OS + internal).
- `<grey*>` / `<shift ins>` / `<ctrl v>`: paste clipboard text (single-line sanitized) into prompt at cursor.
- `<alt .>` / `<alt =>`: open the ASCII/CP437 Chart overlay while keeping the prompt open; picking a char inserts it into the prompt!

### 2.4 Classic `KBD.AML` Edit, Window & AML Keys
- `<f2>`: **Insert Line Above** (`insabove`) — inserts a new line above `pos.row`, moves cursor onto it (respecting AutoIndent if enabled), single atomic undo step.
- `<ctrl f9>`: **Scroll Cursor Line to Top of Viewport** (`view_top = pos.row`).
- `<ctrl f10>`: **Scroll Cursor Line to Bottom of Viewport** (`view_top = pos.row.saturating_sub(vis_rows - 1).max(1)`).
- `<center>` / `<ctrl alt c>`: **Center Cursor Line in Viewport** (`view_top = pos.row.saturating_sub(vis_rows / 2).max(1)`).
- `<ctrl q><q>`: alias for `askrepkey` (`start_repkey_capture`), matching `KBD.AML` line 354.
- `<shift f10>`: compile / syntax-check current buffer file (`compilemacro2 (getbufname)`), reporting OK or jumping directly to error line!
- `<shift f11>`: run current buffer file as an AML macro (`runmacro2 (getbufname)`).
- `<alt ins>` / `<alt del>` / `<alt home>` / `<alt end>`: diagonal move (`(-1,-1)`, `(-1,+1)`, `(+1,-1)`, `(+1,+1)`) of the active non-maximized MDI window (`object win` `sizewin`).

### 2.5 `BootOpt` (`f`/`n`/`d`/`o`/`t`) & Persistent Prompt History (`aurora.hst`)
- `AuroraApp::boot` with empty `initial_files` honors `config.boot_opt`:
  - `'f'` (default): opens File Manager in `start_dir`.
  - `'n'`: opens a new untitled Edit window.
  - `'d'`: loads `start_dir/default.prj` if present (falling back to File Manager).
  - `'o'`: opens File Manager and immediately opens the `Alt+E` Open Prompt.
  - `'t'`: opens File Manager and immediately opens the Directory Tree popup.
- Add `save_prompt_history_file` / `load_prompt_history_file` (`aurora.hst`, line-based `[section]\nentry\n`):
  - Auto-loaded at `AuroraApp::boot` when `config.save_history` is `true`.
  - Saved automatically on clean exit (`should_quit`) and on `Set -> Save Configuration` when `config.save_history` is `true`.

### 2.6 11-Language International `Longdate` (`CONFIG.AML` `Language = 1..11`)
- Add `pub language: u8` (`1..=11`, default `4` English; `7` = Italiano matching `D:\a\CONFIG.AML`!) and `pub ldate_opt: String` (`"$D $d $M $y"`) to `EditorConfig` (persisted in `aurora.cfg` & configurable in Config Hub `International Date/Time`).
- Implement `format_long_date_i18n(language: u8, ldate_opt: &str)` supporting all 11 classic Aurora/32 languages:
  1=Norsk (bokmål), 2=Dansk, 3=Deutsch, 4=English, 5=Español, 6=Français, 7=Italiano, 8=Nederlands, 9=Português, 10=Suomi, 11=Svenska.

### 2.7 File Manager `<ctrl enter>` & `<shift up>`/`<shift down>` Sweep Marking
- `<ctrl enter>` in File Manager opens the selected file and closes the File Manager window (`fopen 'q'`, `KBD.AML` L380).
- `<shift up>` and `<shift down>` in File Manager toggle the mark on the current file entry and move the cursor one row up or down (`KBD.AML` L371–372).

---

## 3. Acceptance Criteria

1. `cargo clippy --workspace --all-targets -- -D warnings` passes with **0 warnings**.
2. `cargo test --workspace` passes all existing 50 tests + new comprehensive E2E test `m17_defext_modlines_prompt_clip_i18n_history_and_fmgr_keys` verifying every feature above.
3. Both `target/release/aurora.exe` and `target/debug/aurora.exe` build cleanly and report `Aurora-RS 0.8.0`.
