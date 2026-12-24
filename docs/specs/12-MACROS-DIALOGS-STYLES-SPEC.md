# Aurora-RS — Specification 12: Complete Macro Suite, AML Dialog Builder & Keyboard Styles (Milestone M14 / v0.5.0)

**Scope**: Bring **100% of the 62 classic Aurora/32 `MACRO\MACLIST.DAT` entries (plus `Sweep`)** to full standalone native execution (zero external files required, while preserving user-customized `.AML` macro overrides), wire the interactive **AML Dialog Builder (`LIB.X` -> `aurora-tui`)**, and add live **Keyboard Emulation Styles** (`Aurora`, `CUA`, `Brief`, `WordStar`, `QEdit`).

---

## 1. Standalone Built-in Macro Suite (`crates/aurora-cli/src/macros.rs`)

When the user launches a macro from `Ctrl+F12` (`Macro List`) or `Macro -> Run Macro..`, Aurora-RS resolves it as follows:
1. If a custom `.AML` file exists in `<bootpath>\MACRO\<Name>.AML` AND is **pure headless text/AML** or explicitly invoked via file path, run it if requested; **however**, for all interactive UI macros (`Palette`, `Ascii2`, `Calcpad`, `Calendar`, `Calen4`, `Clock`, `Clrchart`, `Stopwtch`, `Alarm`, `Keycodes`, `ZapEm`, `Style`, `Compare`, `Booklist`, `Clipview`, `Tree`, `Dlgdemo`) and whenever running standalone without external `MACRO\*.AML`, dispatch directly to the native Rust implementation so **every single one of the 62+ entries works out-of-the-box on Windows, macOS, and Linux**.

### 1.1 Group A — Text, Block & Buffer Processing (18 macros)
| Macro | Behavior |
|---|---|
| `Capital` | Capitalizes the first letter of every word in the marked block (or entire buffer if unmarked); undoable. |
| `Compress` | Prompts for a search string/regex and folds (hides) every line that does **not** match, leaving only matching lines visible (undoable fold snapshot). |
| `Countchr` | Counts characters, non-blank characters, lines, and UTF-8 bytes in the marked block or full buffer; reports in status + info scratch if desired. |
| `Countwrd` | Counts words and lines in the marked block or full buffer. |
| `Countlin` | Recursively counts files and total lines across all text files under the current directory and displays a formatted breakdown window. |
| `Delblank` | Deletes all blank/whitespace-only lines in the marked block or entire buffer (single undo group). |
| `Deldup` | Deletes consecutive or global duplicate lines in the marked block or entire buffer (single undo group), reporting removed count. |
| `Drawbox` | Draws a CP437 box (`┌─┐│└─┘` or `╔═╗║╚═╝` depending on active `LineDrawStyle`) around the active column/line mark (single undo group). |
| `Fillnum` | Prompts for `start [step [width]]` (default `1 1 0`) and fills every line of the active mark (column or line) with the ascending/descending numeric sequence (undoable). |
| `Hilitewd` | Toggles dynamic syntax highlighting on the word at cursor (`<ctrl \>`). |
| `Longline` | Jumps cursor to the longest line in the active buffer and reports line number + column length. |
| `Paragrph` | Jumps to the next paragraph boundary (first non-blank line after a blank line; wraps to top if at end). |
| `Ruler` | Inserts a classic Aurora/32 column ruler line (`----+----1----+----2...`) above the cursor line (undoable) AND toggles ruler option when invoked with `r`. |
| `Sieve` | Runs the classic Sieve of Eratosthenes benchmark (primes up to 8191, matching `SIEVE.AML`) and reports prime count & elapsed milliseconds. |
| `Sortstr` | Prompts for a string (or uses marked text / current line) and sorts its characters or space-separated tokens alphabetically. |
| `Sumblock` | Extracts all signed integers/decimals in the marked block (or current buffer) and reports Count, Sum, Average, Min, and Max. |
| `Tabs` / `Tabs e` | `Tabs` detabs (`\t` -> spaces using `TabWidth`) and `Tabs e` entabs (leading/aligned spaces -> `\t`) across the marked block or entire buffer (undoable). |
| `Trimline` | Strips trailing spaces and tabs on every line of the marked block or entire buffer (undoable), reporting how many lines were trimmed. |

### 1.2 Group B — Multi-File Search, File Ops & Automation (14 macros)
| Macro | Behavior |
|---|---|
| `Bookauto` | Toggles automatic bookmark save/restore (`bookmarks.dat` in working directory) and immediately saves/loads current bookmarks. |
| `Booklist` | Opens interactive `Bookmarks` popup with jump-to-bookmark across windows. |
| `Clipview` | Opens interactive `Clipboard Viewer` popup listing all named clipboards and previewing contents. |
| `Compare` | Prompts for second file and opens synchronized Side-by-Side Diff viewer. |
| `Deskopen` / `Projopen` | Restores full `default.prj` session (windows, geometry, settings, history, cursor positions). |
| `Desksave` / `Projsave` | Saves full `default.prj` session. |
| `Fattr` | Opens File Manager Attributes form (`Read-Only`, `Hidden`, `System`, `Archive`) for current file. |
| `Fcopy` | Opens File Copy prompt for current FMGR selection or active file. |
| `Filestat` | Opens `[Directory Statistics]` report (or single-file size/lines/words/encoding stats in Edit mode). |
| `Findo` | Opens `Find Occurrences` popup for last/prompted search pattern. |
| `Globrepl` | Prompts for `pattern => replacement` and executes recursive multi-file search-and-replace across text files under current directory, opening a detailed change report. |
| `Saveall` | Saves all modified Edit buffers at once and reports count. |
| `Scan` / `Scan2` | Prompts for Aurora RegExp pattern and opens recursive multi-file `SCAN` hit list popup. |
| `Sweep` | Prompts for a shell command and runs it across every immediate subdirectory of the current folder, capturing consolidated output into a scratch window. |
| `Tabauto` | Toggles automatic detabbing (`TabAuto`) when opening files. |
| `Tree` | Opens interactive `Directory Tree` popup. |
| `Where` | Prompts for filename mask (e.g. `*.rs`) and recursively locates matching files under current directory in a clickable popup that opens the selected file. |

### 1.3 Group C — Interactive Visual Widgets, Utilities & Toggles (24 macros)
All interactive widgets render directly on `VirtualScreen` using authentic Aurora/32 VGA colors (`DIALOG_BG`, `DIALOG_BORDER`, `EDIT_MENU_HILITE`, drop shadow):
- **`Calcpad`** (`InteractiveTool::CalcPad`): Expression evaluator (`+`, `-`, `*`, `/`, `%`, `^`, parentheses, `0x` hex, `0b` binary) with live DEC / HEX / BIN output, calculation history, and `F2`/`Ctrl+Enter` to insert the result directly into the active Edit buffer!
- **`Calendar`** & **`Calen4`** (`InteractiveTool::Calendar { four_month }`): Interactive 1-month or 2×2 4-month Gregorian calendar highlighting today, with `Left`/`Right` (±1 month), `Up`/`Down` (±1 year), `Home` (today), and `Enter` (inserts selected month/date stamp).
- **`Clock`** (`InteractiveTool::BigClock`): Full large ASCII-art digital `HH:MM:SS` clock + long date using CP437 block characters (`█▀▄`).
- **`Clrchart`** (`InteractiveTool::ColorChart`): Interactive 16×16 VGA Color Attribute Matrix (`0x00..0xFF`, fg 0..15 × bg 0..15) showing live `"Aa"` preview in every cell, decimal/hex attribute code, AML `color fg on bg` syntax, and `Enter` to insert `color ... on ...` into the editor!
- **`Stopwtch`** (`InteractiveTool::Stopwatch`): Live stopwatch with `Space` (Start/Pause), `L` (Lap), `R` (Reset), `Enter` (insert elapsed time).
- **`Alarm`**: Prompts for `HH:MM message` (or `+Nm message`, up to 4 alarms) checked in the live loop with status notification + beep.
- **`Keycodes`** (`InteractiveTool::KeyCodes`): Live keycode inspector displaying AML key name (`<ctrl a>`, `<f10>`, etc.), Unicode char, hex code, and history of recent keys (`Esc` twice to exit).
- **`Keydef`**: Generates a complete `[Key Assignments]` reference window listing every active shortcut for the current keyboard style + custom user key macros.
- **`Logevent`**: Toggles live event logging into an internal ring buffer and opens `[Event Log]` scratch window.
- **`Longdate`**: Inserts/displays formatted long date & time (e.g., `Thursday, December 24, 2026  20:32:00`).
- **`Palette`**: Live 6-palette switcher (`BLUGREEN`, `FLUORESC`, `GREENCH`, `REDBLUE`, `WIMBLEDN`, `MONO`).
- **`Ascii2`**: 16×16 256-character CP437 ASCII chart.
- **`Scrsaver`** (`InteractiveTool::ScreenSaver`): Classic animated VGA starfield/matrix terminal screensaver (any key exits).
- **`Status`**: Toggles compact/extended custom status bar format in Row 0.
- **`Style`**: Opens interactive Keyboard Style picker (`Aurora`, `CUA`, `Brief`, `WordStar`, `QEdit`).
- **`Synch`**: Toggles synchronized scrolling across Edit windows.
- **`Template`**: Toggles code-template expansion on `<enter>` / `<tab>` (expands `if`, `for`, `while`, `fn`/`function`, `match`/`case`, `struct` when enabled).
- **`Vcursor`**: Toggles vertical cursor column highlight across the active Edit window (`Window::vcursor_highlight`).
- **`Winclock`**: Toggles live `HH:MM` clock inside Row 0 of maximized Edit windows.
- **`ZapEm`** (`InteractiveTool::ZapEm`): Classic Aurora/32 VGA text-mode shoot'em-up mini-game (ship `▲`, bullets `│`, descending invaders `▼`, score & lives, `Left`/`Right`/`Space`/`Esc`)!
- **`Dlgdemo`**: Launches a real multi-control **AML Dialog Builder** demonstration (`dialog` + `field` + `groupbox` + `button` + `listbox` + `showdialog`).
- **`Install` / `Installs`**: Displays standalone Aurora-RS setup & portable configuration summary (no legacy DOS install needed).

---

## 2. Interactive AML Dialog Builder Bridge (`LIB.X` -> `aurora-tui`)

To support custom AML scripts using `LIB.X` dialogs (`dialog`, `field`, `button`, `groupbox`, `listbox`, `showdialog`, `getdialog`, `msgbox`, `okbox`, `yncbox`, `askbox`), `TuiHost` exposes a live `AmlDialogSpec` builder queue:
- `dialog title w h` creates a pending dialog spec (`title`, `fields`, `checks`, `list_items`, `buttons`).
- `field label init` appends a `FormField`.
- `groupbox`/`checkbox` appends a `FormCheck`.
- `button label` registers a button.
- `listbox` registers selectable items.
- `showdialog` / `getdialog` converts the spec into a real `FormDialog` (with `FormKind::AmlCustom`) rendered by `aurora-tui` and returns the submitted values back to AML variables / `TuiHost::last_dialog_result` (and works seamlessly both interactively and in headless tests!).

---

## 3. Live Keyboard Emulation Styles (`STYLE/*.AML`)

`EditorKeyStyle` enum (`Aurora`, `Cua`, `Brief`, `WordStar`, `QEdit`) stored on `AuroraApp` and switchable live via `Macro -> Macro List -> Style` or `Set -> Keyboard Style..`:
- **`Aurora`** (default): 100% classic `KBD.AML` (`Ctrl+Left/Right` = ±5 chars, `Alt+L/B/A`, `F3` Save, `Ctrl+U/Y` Undo/Redo, `Alt+Q/X`).
- **`Cua`** (Modern Windows/VS Code style): `Ctrl+S` Save, `Ctrl+O` Open, `Ctrl+Z` Undo, `Ctrl+Y` Redo, `Ctrl+C/X/V` Copy/Cut/Paste, `Ctrl+F` Find, `Ctrl+H` Replace, `Ctrl+A` Select All, `Ctrl+W` Close Window.
- **`Brief`**: `Alt+W` Save, `Alt+E` Open, `Alt+M` Line Mark, `Alt+C` Column Mark, `Alt+D` Delete Line, `Grey+`/`Grey-`/`Ins` Copy/Cut/Paste, `F5` Search, `F6` Replace, `Alt+U` Undo.
- **`WordStar`**: `Ctrl+K S` Save, `Ctrl+K D` Save & Close, `Ctrl+K Q` Quit, `Ctrl+Y` Delete Line, `Ctrl+Q F` Find, `Ctrl+Q A` Replace, `Ctrl+K B/K/C/V/Y` Block ops.
- **`QEdit`**: `F2` Save, `Alt+E` Open, `Ctrl+Y` Delete Line, `Alt+L/K/C/M/G` Block ops, `Ctrl+Q F` Find, `Ctrl+L` Repeat Search.

---

## 4. Verification Plan

1. **Automated Unit & E2E Tests (`m14_all_macros_tools_aml_dialog_and_key_styles`)**:
   - Execute EVERY text/block macro (`Capital`, `Compress`, `Countchr`, `Countwrd`, `Countlin`, `Delblank`, `Deldup`, `Drawbox`, `Fillnum`, `Longline`, `Paragrph`, `Ruler`, `Sieve`, `Sortstr`, `Sumblock`, `Tabs`, `Tabs e`, `Trimline`, `Longdate`).
   - Execute multi-file macros (`Globrepl`, `Where`, `Saveall`, `Filestat`, `Sweep`, `Bookauto`, `Tabauto`, `Template`).
   - Render & interact with visual tools (`Calcpad` math + hex + insert, `Calendar`, `Calen4`, `Clock`, `Clrchart`, `Stopwtch`, `Keycodes`, `Scrsaver`, `ZapEm`, `Vcursor`, `Winclock`).
   - Exercise `Dlgdemo` / AML Dialog Builder (`dialog`/`field`/`button`/`showdialog`).
   - Switch live between all 5 `EditorKeyStyle` profiles (`Aurora`, `Cua`, `Brief`, `WordStar`, `QEdit`) and verify key translation (`Cua` `Ctrl+S` saves, `Ctrl+Z` undoes, `Ctrl+A` selects all; `Brief` `Alt+D` deletes line; etc.).
2. **Strict Gate**: `cargo clippy --workspace --all-targets -- -D warnings` (0 warnings), `cargo test --workspace` (100% pass), `cargo build --release` + `cargo build`.
