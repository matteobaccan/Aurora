# 18 — Exact `EXT.AML` Comment Pairs, `EnterIns`/`EnterOvl`, Angle-Bracket `gotomatch`, Auto-Paragraph Reformat, `OpenOpt` & Real/Visible Tabs (Milestone M20 / v1.1.0)

**Target Release**: `v1.1.0` (Milestone M20)  
**Sources Audited**: `D:\a\EXT.AML` (lines 1392–1426, 1606–1626, 1765–1799, 2203–2209, 2896–2913), `D:\a\CONFIG.AML` (lines 55–69).

---

## 1. Objectives

Implement six authentic fine-grained editing and layout behaviors directly from `D:\a\EXT.AML` and `D:\a\CONFIG.AML`:
1. **Paired Comment Delimiters (`oncomment` / `commentline`, `<alt f1>`)**: supports both single-prefix (`//`, `#`, `;`, `::`, `--`) and paired prefix+suffix (`<!-- ... -->`, `{...}`, `/* ... */`), works on marked blocks or current line, and advances cursor down one line on single-line toggle.
2. **Exact `enter` (`EnterIns` / `EnterOvl` = `'s'` / `'i'` / `'n'` + `TRAN.AML` EOL flush)**: honors all 3 classic Enter behaviors in Insert & Overstrike modes and triggers `*`-delimited translations at EOL on `<enter>`.
3. **Angle-Bracket `gotomatch2` (`(){}[]<>`)**: extends `<alt f3>` / `<ctrl ]>` bracket matching to `<>` alongside `()`, `{}`, `[]`.
4. **Unmarked Paragraph Auto-Reformat (`formatblock2`, `<alt r>` / `<alt y>`)**: when no mark exists, automatically detects the enclosing paragraph and reformats it to `LMargin..RMargin` (left- or right-justified).
5. **`OpenOpt` Window Placement (`z`/`c`/`h`/`v`/`e`)**: applies configured window placement (cascade, horizontal split, vertical split, maximize) when opening additional Edit windows.
6. **`TabOpt` Real Tabs (`'r'`) & Visible Tab Glyph (`'a'`)**: inserts genuine `\t` characters when `TabOpt` contains `'r'` and renders `\t` as the classic CP437 ASCII-9 indicator glyph `○` when `TabOpt` contains `'a'`.

---

## 2. Functional Specification

### 2.1 Paired `oncomment` / `commentline` (`<alt f1>`)
- Map extension → `(c1, c2)` matching `D:\a\EXT.AML` L2896–2913:
  - `.htm`/`.html`/`.xml`/`.svg` → `("<!-- ", " -->")`
  - `.pas`/`.dpr` → `("{", "}")`
  - `.css`/`.scss` → `("/* ", " */")`
  - `.asm`/`.inc`/`.sys`/`.ini`/`.lsp`/`.el`/`.scm` → `(";", "")`
  - `.bat`/`.btm`/`.cmd` → `("::", "")`
  - `.sh`/`.py`/`.yml`/`.yaml`/`.toml`/`.mak`/`.rmk`/`.properties` → `("#", "")`
  - `.sql` → `("--", "")`
  - default / C / Rust / AML / Clipper / Java / JS / TS / PHP → `("//", "")`
- Toggle logic inside an atomic undo group:
  - If a mark exists in the active buffer, toggle comments across every line in the mark's line range.
  - Otherwise toggle the current line and move cursor down 1 row (`down`, matching `EXT.AML` L1624).
  - When stripping paired comments `(c1, c2)`, remove both leading `c1` (trimmed or exact) and trailing `c2`.

### 2.2 Exact `enter` (`EnterIns` / `EnterOvl` + EOL Translation)
- Persist `EnterIns` and `EnterOvl` in `aurora.cfg` and hydrate from `CONFIG.AML`.
- On `<enter>` in Edit window:
  1. If `settings.translate` is ON and cursor is at EOL (`pos.col > line_len && line_len > 0`), call `try_expand_translation(bid, cid, pos, true)`.
  2. Resolve mode = `if insert_mode { config.enter_ins } else { config.enter_ovl }`:
     - `'i'`: insert a blank line below `pos.row` without splitting trailing text on `pos.row`; move cursor to `pos.row + 1` (indented if AutoIndent).
     - `'n'`: move cursor to `pos.row + 1` (first non-blank column or `LMargin`) without modifying text (creating a blank line only if at EOF).
     - `'s'` (default): split line at cursor with AutoIndent / `LMargin`.

### 2.3 Angle-Bracket `gotomatch2` (`(){}[]<>`)
- Extend `find_matching_delimiter` to include `('<', '>')` in addition to `('(', ')')`, `('[', ']')`, `('{', '}')`.

### 2.4 Auto-Paragraph Reformat (`<alt r>` / `<alt y>`)
- In `reformat_block(right_justify: bool)`: if no active mark exists in the current buffer, automatically determine the enclosing non-blank paragraph `[top..=bot]` around the cursor and reformat it to `config.lmargin..=config.rmargin` as a single atomic undo step!

### 2.5 `OpenOpt` Window Placement Policy
- Add `pub open_opt: char` (default `'e'`; `'z'` maximize, `'c'` cascade, `'h'` horz split, `'v'` vert split, `'e'` same/maximized) to `EditorConfig` (persisted in `aurora.cfg` & hydrated from `CONFIG.AML`).
- When opening a new Edit window while at least one Edit window is already open:
  - `'h'` → tile horizontally (`wm.tile(desk, true)`)
  - `'v'` → tile vertically (`wm.tile(desk, false)`)
  - `'c'` → cascade (`wm.cascade(desk)`)
  - `'z'` / `'e'` → maximized (default).

### 2.6 `TabOpt` Real Tabs (`'r'`) & Visible Tab Glyph (`'a'`)
- On `<tab>` in Edit window: if `config.tab_opt` contains `'r'`, insert `"\t"` (real ASCII 9 tab) instead of spaces!
- Add `pub show_tab_glyph: bool` to `aurora_tui::Window` (synced from `config.tab_opt.contains('a')`); when true, render `'\t'` cells starting with the classic CP437 ASCII-9 symbol `'○'`!

---

## 3. Acceptance Criteria

1. `cargo clippy --workspace --all-targets -- -D warnings` passes with **0 warnings**.
2. `cargo test --workspace` passes all existing 53 tests + new comprehensive E2E test `m20_paired_comments_enter_modes_angle_match_auto_reformat_openopt_and_tabs` verifying every feature above.
3. Both `target/release/aurora.exe` and `target/debug/aurora.exe` build cleanly and report `Aurora-RS 1.1.0`.
