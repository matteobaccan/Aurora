# 17 — Final Aurora/32 v3.3 Parity: All 7 Keyboard Styles, 22 Built-In Syntax Languages, Complete `CONFIG.AML` Behavior Flags & Custom Line Delimiters (Milestone M19 / v1.0.0)

**Target Release**: `v1.0.0` (Milestone M19)  
**Sources Audited**: `D:\a\STYLE\*.AML`, `D:\a\SYN\*.AML`, `D:\a\SYNTAX.AML`, `D:\a\CONFIG.AML`, `D:\a\FEATURES.DOC`.

---

## 1. Objectives

Complete the remaining classic Aurora/32 v3.3 parity items to reach **`v1.0.0`**:
1. **All 7/7 `STYLE/*.AML` Keyboard Emulation Profiles** (adding **MultiEdit** `MEKBD.AML` and **WordPerfect** `WPKBD.AML` alongside Aurora, CUA, Brief, WordStar, QEdit).
2. **22 Built-In Standalone Syntax Languages** (adding **Assembly**, **Pascal/Delphi**, **COBOL**, **Fortran**, **Lisp/Scheme**, and **Makefile** alongside the existing 16, plus all `SYNTAX.AML` extension mappings `php`, `jsp`, `cxx`, `hxx`, `src`, `yac`, `lex`, `ch`, `inc`, `tpl`, `properties`).
3. **Complete Live `CONFIG.AML` Editing Behavior Flags**:
   - `MultCopy`: when `false`, opening an already-open file focuses its existing window instead of creating a duplicate buffer.
   - `CurHigh`: controls whether the cursor line is highlighted (`win.highlight_cursor_line`).
   - `CopyLine` / `DelLine` / `ClipLine`: when no mark exists, `<alt c>` duplicates current line (`CopyLine`), `<alt d>` deletes current line (`DelLine`), and `<grey+>`/`<grey->` copy/cut current line (`ClipLine`).
   - `BakOvl`: in Overstrike mode (`!insert_mode`), `<backspace>` replaces the preceding character with a space without shifting text left.
   - `EOTLine`: customizable End-Of-Text marker string (`win.eot_string`).
   - `ExitOpen`: when `true`, closing the last window opens the `Alt+E` Open Prompt instead of exiting immediately.
   - `ConTch`: when `true`, FMGR `Touch` (`Shift+T`) prompts for confirmation before updating timestamps.
   - `LineDlm`: hex default line delimiter (`0D0A`, `0A`, `0D`, or custom 1–2 byte delimiter) applied to new buffers.
   - `NameStyle`: display case (`' '`/`'l'`/`'u'`/`'c'`) applied to Edit window titles.

---

## 2. Functional Specification

### 2.1 All 7 `STYLE/*.AML` Keyboard Emulation Profiles (`macros.rs`)
Add two variants to `EditorKeyStyle`:
- `MultiEdit` (`MEKBD.AML`): `<f2>` → Save (`<f3>`), `<ctrl y>` → Delete Line (`<ctrl backspace>`), `<f7>` → Find (`<ctrl f>`), `<shift f7>` → Replace (`<ctrl g>`), `<alt backspace>` → Undo (`<ctrl u>`).
- `WordPerfect` (`WPKBD.AML`): `<f10>` → Save (`<f3>`), `<f7>` → Close (`<alt q>`), `<f2>` → Find (`<ctrl f>`), `<alt f2>` → Replace (`<ctrl g>`), `<alt f4>` → Mark Line (`<alt l>`), `<ctrl f4>` → Cut (`<grey->`).

### 2.2 22 Built-In Standalone Syntax Languages (`aurora-syntax/src/builtins.rs`)
Add built-in profiles and extension mappings:
- **Assembly** (`asm`, `inc`, `s`): `;` line comments, x86/64 instructions & directives (`mov`, `push`, `pop`, `call`, `ret`, `jmp`, `proc`, `endp`, `segment`, `ends`, `assume`, `public`, `extern`, `include`, `db`, `dw`, `dd`, `equ`, `macro`, `endm`).
- **Pascal/Delphi** (`pas`, `dpr`, `pp`): `//`, `{...}`, `(*...*)`, case-insensitive Pascal keywords (`program`, `unit`, `interface`, `implementation`, `uses`, `begin`, `end`, `procedure`, `function`, `var`, `const`, `type`, `record`, `array`, `if`, `then`, `else`, `for`, `while`, `repeat`, `until`, `case`, `of`).
- **COBOL** (`cbl`, `cob`): `*` column-7 comments, case-insensitive COBOL divisions & verbs (`identification`, `environment`, `data`, `procedure`, `division`, `section`, `working-storage`, `perform`, `move`, `display`, `compute`, `if`, `else`, `end-if`, `evaluate`, `stop`, `run`).
- **Fortran** (`for`, `f`, `f90`, `f95`): `!` comments, case-insensitive Fortran keywords (`program`, `subroutine`, `function`, `module`, `implicit`, `integer`, `real`, `character`, `logical`, `do`, `enddo`, `if`, `then`, `else`, `endif`, `call`, `return`, `end`).
- **Lisp/Scheme** (`lsp`, `el`, `scm`, `clj`): `;` comments, Lisp special forms (`defun`, `define`, `lambda`, `let`, `let*`, `if`, `cond`, `when`, `unless`, `car`, `cdr`, `cons`, `list`, `setq`, `quote`, `progn`, `loop`, `mapcar`).
- **Makefile** (`mak`, `rmk`, `mk`, `makefile`): `#` comments, build directives (`ifdef`, `ifndef`, `ifeq`, `ifneq`, `else`, `endif`, `include`, `define`, `endef`, `export`, `phony`, `all`, `clean`, `install`).
- Also map `php` → C/C++, `jsp` → Java/Go/C#, `tpl` → HTML/XML, `properties` → TOML/INI, `cxx`/`hxx`/`src`/`yac`/`lex` → C/C++ matching `D:\a\SYNTAX.AML`.

### 2.3 Complete `CONFIG.AML` Behavior Flags (`settings.rs`, `window.rs`, `app.rs`)
- Add `pub eot_line: String`, `pub line_dlm: String`, `pub name_style: char` to `EditorConfig` (all persisted in `aurora.cfg` & hydrated from `CONFIG.AML`).
- Add `EditorConfig::default_line_ending(&self) -> LineEnding` decoding `line_dlm` hex (`"0D0A"` → `CrLf`, `"0A"` → `Lf`, `"0D"` → `Cr`, arbitrary 1–2 byte hex → `Custom`).
- Add `pub highlight_cursor_line: bool` to `aurora_tui::Window` (default `true`, synced from `config.cur_high`).
- Wire `mult_copy` in `open_edit_file_with_options`: if `!self.config.mult_copy`, check if any open Edit window already holds the canonical path; if so, bring it to front and return its `WinId`!
- Wire `copy_line` (`<alt c>`), `del_line` (`<alt d>`), and `clip_line` (`<grey+>`/`<grey->`) when no mark is active.
- Wire `bak_ovl` on `<backspace>` when `!insert_mode && pos.col > 1`: overlay `' '` at `pos.col - 1` and move left!
- Wire `exit_open` in `close_active_window`: when the last window closes and `self.config.exit_open` is `true`, open a new File Manager + `Alt+E` Open Prompt instead of quitting!
- Wire `con_tch` in FMGR `Shift+T` (`Touch`): when `self.config.con_tch` is `true`, open a `Yes / No` confirmation (`ConfirmAction::FmgrTouch`) before touching files!

---

## 3. Acceptance Criteria

1. `cargo clippy --workspace --all-targets -- -D warnings` passes with **0 warnings**.
2. `cargo test --workspace` passes all existing 52 tests + new comprehensive E2E test `m19_v100_seven_styles_22_syntaxes_and_config_aml_behaviors` verifying every feature above.
3. Both `target/release/aurora.exe` and `target/debug/aurora.exe` build cleanly and report `Aurora-RS 1.0.0`.
