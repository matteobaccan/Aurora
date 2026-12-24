# 14 — Complete `EXT.AML` Commands, Custom Extensions, Live Syntax Switcher, FMGR Formatting & Live Alarms (Milestone M16 / v0.7.0)

**Target Release**: `v0.7.0` (Milestone M16)  
**Sources Audited**: `D:\a\EXT.AML` (lines 91–112, 1129–1148, 1437–1454, 1654–1670, 2318–2323, 3055–3554), `D:\a\FEATURES.DOC`, `D:\a\CFG\CFGFMGR.AML`, `D:\a\MACRO\ALARM.AML`.

---

## 1. Objectives

Close the remaining interactive command gaps from `D:\a\EXT.AML` (including Matteo Baccan's custom 1998 extensions), wire File Manager display formatting options configured in the M15 Configuration Hub (`fmgr_name_case`, `fmgr_var_format`, column toggles), add a live Syntax Highlighting Language Switcher popup + Clipper/xBase built-in syntax, and activate real-time Alarm notifications.

---

## 2. Functional Specification

### 2.1 Classic `EXT.AML` Editing & Automation Commands

| Command | Source (`EXT.AML`) | Shortcut / Menu / Macro | Behavior |
|---|---|---|---|
| **Repeat Keys (`askrepkey`)** | L91–112 | `<alt f5>`, `Edit -> Repeat Keys..`, Macro `Repkey` | Enters key-capture mode (`"Enter keys to repeat, then <esc>:"`), records pressed key names until `<esc>`, prompts `"Number of repetitions"` (`1..=10000`), then replays the captured sequence `N` times. |
| **Open Word at Cursor (`openword`)** | L1665–1670 | `<ctrl shift o>`, `File -> Open Word at Cursor`, Macro `Openword` | Extracts filename/path token under cursor (stripping surrounding quotes/`<>`, supporting `file:line` and `file(line)`), resolves relative to active file directory or CWD, opens in new Edit window, and jumps to line if specified. |
| **Change Word Case (`caseword`)** | L1654–1662 | `<ctrl k><w>`, `Edit -> Toggle Word Case`, Macro `Caseword` | Cycles/transforms the word under the cursor (`lowercase -> UPPERCASE -> Capitalize -> lowercase`) as a single atomic undo step without modifying the active mark. |
| **Quote Block / Paragraph (`quote`)** | L1437–1454 | `Block -> Quote`, Macro `Quote` | Prepends `>` to every line in the active mark; if no mark exists in the current buffer, automatically locates the current paragraph (delimited by blank lines) and quotes it. Single atomic undo step. |
| **Join Fixed (`joinfixed`)** | L3090–3103 | `Edit -> Join Fixed`, Macro `Joinfixed` | Joins the next line onto the current line with exactly one separating space, stripping surplus leading whitespace from the joined line. Single atomic undo step. |
| **Buffer Word Auto-Completion (`askcomplete`)** | L1129–1148 (extended to Edit windows) | `<ctrl space>`, `Edit -> Complete Word` | Extracts the identifier prefix immediately before the cursor, collects matching identifiers from the active buffer (and open buffers), and cycles through completions on repeated `<ctrl space>` presses. |
| **AutoSave Interval (`askasave`)** | L2318–2323 | `Set -> AutoSave Interval..`, Macro `Autosave` | Prompts `"Autosave interval in minutes (0=disable)"` and updates `EditorConfig::auto_save_mins` immediately. |
| **Clear Prompt History (`killhist`)** | L3106–3112 | `Macro -> Clear History`, Macro `Killhist` | Safely clears all in-memory prompt history buckets without terminating the editor (modernized from 1998's `halt`). |

### 2.2 Custom `EXT.AML` Text Processors (`BeautyCode` & `Slang`)

1. **`BeautyCode` (`beauty1` + `beauty2` + `beautycode`, L3115–3554)**:
   - Embeds the exact **368 Clipper/xBase keywords and built-in functions** from `D:\a\EXT.AML`.
   - Scans each target line (marked block if marked, otherwise entire buffer), skipping string literals (`"..."`, `'...'`) and comments (`//`, `/*...*/`), and uppercases any whole-word match found in the 368-keyword table.
   - Wrapped in a single atomic undo group; reports total replacements in the status bar.
2. **`Slang` (`TWT-Slang`, L3055–3087)**:
   - Applies the exact 31-character transformation table from `D:\a\EXT.AML` (`aABcCdeEfFHiIJlLnNoOrRPqQStuVYx` → `αÆßç<δεΣƒ╒╫¡│⌡ £π∩σΘΓ₧⌠ φ$τµ√¥%`) across the marked block (if marked) or entire buffer, wrapped in a single undo group.

### 2.3 Live Syntax Highlighting Switcher & Clipper/xBase Syntax

1. Add **Clipper/xBase** (`prg`, `ch`, `ppo`) to `aurora_syntax::builtins` (case-insensitive, `//` and `/*..*/` comments, Clipper keywords), bringing built-in profiles to **16 languages**.
2. Add `aurora_syntax::builtins::for_name(name: &str) -> Option<SyntaxDef>` to resolve any built-in language by display name.
3. Add `Set -> Syntax Language..` (`MenuAction::SyntaxLanguagePicker`, `PopupAction::SyntaxPicker`), presenting:
   - `None (Plain Text)` (clears syntax & turns `syntax_highlight = false`)
   - All 16 built-in language profiles
   - Any additional dynamically loaded `SYN/*.AML` profiles in `self.syntax_defs`.
4. Selecting an item updates `win.syntax` and `win.settings.syntax_highlight` immediately on the active Edit window.

### 2.4 File Manager Formatting Options (`fmgr.rs`)

Add `FmgrFormatOptions` (derived from `EditorConfig`):
- `name_case: char` (`'o'` = Original, `'l'` = lowercase, `'u'` = UPPERCASE, `'c'` = Capitalize).
- `var_format: bool` (`true` = variable-width modern column layout; `false` = fixed-width 8.3/aligned classic column layout with filename first, matching `FEATURES.DOC`).
- `show_size`, `show_date`, `show_time`, `show_attr` column visibility flags.
- Saving `CFG_SEC_FMGR` in the Configuration Hub immediately refreshes every open `WindowKind::FileManager` buffer with the new formatting options.

### 2.5 Real-Time Alarm Firing (`check_alarms`)

- Add `AuroraApp::check_alarms_at(&mut self, hhmm: &str) -> Vec<String>`.
- Every event-loop tick in `run_interactive()`, invoke `self.check_alarms_at(&current_hhmm())`.
- Any alarm whose `HH:MM` matches `hhmm` is removed from `self.alarms`, triggers a prominent status bar notification (`"ALARM [HH:MM]: <message>"`), and emits a bell signal (`\x07`) on interactive terminals.

### 2.6 Documentation & Quick-Install One-Liners

- Add copyable quick-install snippets (PowerShell & Bash/curl) to `docs/index.html` pointing to the latest GitHub Release assets.
- Keep `Cargo.toml`, `crates/aurora-cli/aurora.rc`, `CHANGELOG.md`, `README.md`, `docs/index.html`, and `docs/specs/00-INDEX-AND-ROADMAP.md` synchronized at `v0.7.0`.

---

## 3. Acceptance Criteria

1. `cargo clippy --workspace --all-targets -- -D warnings` passes with **0 warnings**.
2. `cargo test --workspace` passes all existing 49 tests + new comprehensive E2E test `m16_ext_commands_beautifier_slang_autocomplete_and_alarms` covering:
   - `askrepkey` key recording + N-times replay
   - `openword` opening a relative `file:line` token under cursor
   - `caseword` cycling case of word under cursor + atomic undo
   - `quote` quoting a paragraph (when unmarked) and marked block
   - `joinfixed` joining two lines with single space normalization
   - `askcomplete` (`<ctrl space>`) cycling buffer word completions
   - `BeautyCode` uppercasing Clipper keywords while preserving strings & comments
   - `Slang` transforming marked block + undo
   - Live `SyntaxPicker` switching active window syntax to `Rust`, `Clipper/xBase`, and `None`
   - `askasave` & `killhist`
   - FMGR `fmgr_name_case` (`'u'`/`'l'`/`'c'`) and `fmgr_var_format` toggling
   - `check_alarms_at("14:30")` firing & clearing due alarms
3. Both `target/release/aurora.exe` and `target/debug/aurora.exe` compile cleanly and report `Aurora-RS 0.7.0`.
