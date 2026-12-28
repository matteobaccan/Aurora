# Aurora-RS User Guide

Complete reference for using **Aurora-RS v1.8.0** (64-bit executable **`a64`** / **`a64.exe`**, [https://github.com/matteobaccan/Aurora](https://github.com/matteobaccan/Aurora)), the cross-platform Rust rewrite of **The Aurora Editor/32 v3.3**.

---

## 1. Command-Line Usage

```text
a64 [OPTIONS] [PATH...]
```

### Interactive Startup Modes

| Command | Behavior |
|---|---|
| `a64` | Launches the borderless **interactive File Manager** in the current working directory. |
| `a64 <directory>` | Launches the interactive File Manager in `<directory>`. |
| `a64 <file> [file2 ...]` | Opens one or more files directly in maximized **Edit windows**. |
| `a64 <file>:<line>` | Opens `<file>` and jumps directly to `<line>`. |
| `a64 <file>/b<N>` | Opens `<file>` in **Fixed-Record Binary Edit mode** (e.g. `README.md/b16` for 16 bytes/row with CP437 glyphs). |
| `a64 --aml-dir <dir> [path]` | Loads `MAIN.AML`, `MENU.AML`, `COLOR.AML`, `SYNTAX.AML`, and `TRAN.AML` from `<dir>` (alias: `--bootpath`). |
| `a64 --desk <file.dsk\|prj>` | Restores open windows and cursor positions from a desktop/project file (alias: `-p`). |
| `a64 --diff <file1> <file2>` | Launches the synchronized side-by-side Diff view (`n`/`p` jump hunks, `Esc` closes). |

### Non-Interactive / Utility Flags

| Option | Description |
|---|---|
| `--run <script.aml>` / `-x <script.aml>` | Compiles and executes an AML script and prints its return value. |
| `--eval <expr>` / `-c <expr>` | Evaluates an AML expression and prints the result. |
| `--boot <dir>` | Boots an Aurora/32 configuration directory (`MAIN.AML` + includes) and prints a boot summary. |
| `--parse <file.aml>` | Parses a single `.AML` file and reports statement count or syntax diagnostics. |
| `--parse-dir <dir>` | Recursively parses all `.AML` files in `<dir>` and reports pass/fail totals. |
| `--palette <color.aml>` | Loads a classic `COLOR.AML` file and prints all 74 VGA palette slots. |
| `--render [file]` | Renders a single ANSI TrueColor TUI frame to stdout and exits. |
| `--preview [file]` | Dumps a plain-text TUI snapshot to stdout and exits. |
| `-h`, `--help` | Prints CLI usage information. |
| `-v`, `--version` | Prints the Aurora-RS version. |

---

## 2. Authentic Borderless Screen Layout

Aurora-RS replicates Aurora/32's exact full-screen maximized layout (**no outer borders** and **no separate bottom status bar**):

### Edit Window (`#000080` Navy Blue)
```text
 ─ D:\a\LICENSE                                 T A U   I   [20]  C 1    L 1     of 674    ▼
   (line 1 in bright yellow #FFFF00 on #000080 — text begins immediately on Row 1!)
   (remaining lines in white #FFFFFF on #000080; marked blocks in teal cyan #008080)
------ End of Text ------   (in bright cyan #00FFFF)
```
- **Row 0** is the combined **Title & Live Status Bar** (`brightcyan on brightblue`):
  - Left: close control `─` + active file path (smart left-truncated with `...` on narrow terminals).
  - Right: active mode flags (`T` Translate, `A` AutoIndent, `U` Undo, `R` Macro Record), `I`/`O` Insert/Overwrite, `[XX]` hex byte under cursor (or `[EL]` at end-of-line), `C <col>`, `L <row>`, `of <total lines>`, and yellow `▼` window control.
- The **Edit Menubar** (`EditMen`) stays hidden by default for maximum editing area and appears on Row 1 whenever you press `F10` or `Esc`.

### File Manager Window (`#008000` Green)
```text
 ─ D:\a\*.*                                                                                ▼
  File  Window  Mark  Command  Sort  Print  Set  Macro  Help
 <♦>  <C>  <D>  <F>
24-11-24 12:06:14 ────            ..\
27-03-25 09:48:50 ────            esercizi\
10-01-22 19:52:02 A───     35.823 LICENSE
```
- **Row 0**: `white on green` title bar showing `<dir>\*.*` and yellow `▼`.
- **Row 1**: `FmgrMen` menubar on `#C0C0C0` silver gray with dark red (`#800000`) hotkeys.
- **Row 2**: Clickable drive bar (`<♦>` refresh + mounted drives `<C>`, `<D>`, ...).
- **Row 3+**: Classic `DD-MM-YY HH:MM:SS ATTR SIZE name\` listing with `#00FF00` bright-green cursor highlight bar.

---

## 3. File Manager Controls (`fmgr`)

| Key | Action |
|---|---|
| `Up` / `Down` / `PgUp` / `PgDn` / `Home` / `End` | Navigate directory entries |
| `a`–`z` / `0`–`9` (lowercase) | Quick-jump to next entry starting with that letter (`onhotkey`) |
| `Enter` | Enter highlighted directory (or `..\`) or open highlighted file (or all marked files) in Edit windows |
| `Ctrl+Enter` | Batch-open marked files (closing FMGR), or open highlighted subdirectory in a new FMGR window |
| `Backspace` / `Ctrl+Backspace` | Navigate to parent directory (`..`) |
| `Space` / `Ins` | Toggle mark on highlighted entry and advance |
| `Shift+Up` / `Shift+Down` | Mark entry and move up/down |
| `Alt+M` / `Alt+A` | Mark all files |
| `Alt+U` | Unmark all files |
| `Alt+I` | Invert marks |
| `Shift+B` | Open highlighted file in Binary mode (`/b16` pre-filled in `Prompt` box) |
| `Shift+C` | Copy marked (or highlighted) file(s) |
| `Shift+N` / `Shift+M` | Rename / Move highlighted entry |
| `Shift+D` / `Del` | Delete marked (or highlighted) item(s) (with confirmation) |
| `Shift+K` | Create new subdirectory |
| `Shift+E` | Sort by extension |
| `Shift+G` | Show directory statistics |
| `Shift+I` | Multi-file `SCAN` search in current directory |
| `Alt+N` / `Alt+S` / `Alt+D` / `Alt+O` | Sort by Name / Size / Date-Time / Extension |
| `Shift+F` | Filter files by wildcard mask (e.g. `*.rs`) |
| `F5` | Refresh directory listing |
| `Tab` / `Ctrl+A` | Switch to next open MDI window |
| `F10` / `Esc` | Activate `FmgrMen` menubar |
| `Alt+Q` / `Alt+X` | Close window / Exit Aurora-RS (confirms if unsaved files exist) |

---

## 4. Edit Window Keybindings (`KBD.AML`)

### Cursor Movement & Scrolling
| Key | Action |
|---|---|
| `Left` / `Right` / `Up` / `Down` | Move cursor by one character or line |
| `Ctrl+Left` / `Ctrl+Right` | Jump **5 characters** left or right |
| `Home` / `End` | Move to column 1 / end of current line |
| `PageUp` / `PageDown` | Scroll up or down one page |
| `Ctrl+Home` / `Ctrl+End` | Jump to top / bottom of visible page |
| `Ctrl+PgUp` / `Ctrl+PgDn` | Jump to top / bottom of file |
| `Ctrl+Up` / `Ctrl+Down` | Scroll viewport up or down 1 line |
| `F7` / `F8` | Scroll viewport left or right one page |
| `Ctrl+-` | Jump to previous cursor position (`lastpos`) |

### Editing, Undo & Clipboard
| Key | Action |
|---|---|
| `Insert` | Toggle Insert (`I`) / Overwrite (`O`) mode |
| `Enter` / `Ctrl+Enter` | Split line / Insert blank line below |
| `F2` | Insert blank line above cursor |
| `Backspace` / `Delete` | Delete character before / at cursor |
| `F6` | Erase from cursor to end of line |
| `Ctrl+Backspace` | Delete current line |
| `Alt+S` / `Alt+J` | Split line / Join with next line |
| `Alt+4` / `Alt+5` | Duplicate line / Swap line with next line |
| `Ctrl+U` / `Ctrl+Y` | Undo / Redo |
| `Grey+` / `Ctrl+Ins` / `Ctrl+C` | Copy mark (or current line) to internal + OS system clipboard |
| `Grey-` / `Shift+Del` | Cut mark (or current line) to clipboard |
| `Grey*` / `Shift+Ins` / `Ctrl+V` | Paste from OS system / internal clipboard |
| `Ctrl+K` then `Grey+` / `Grey*` | Copy to / Paste from OS system clipboard without overwriting internal named clipboard |
| `Ctrl+Grey/` | Clear active clipboard |
| `Alt+E` → `^:` or `^:c` (or `a64 ^:`) | Open the OS system clipboard directly as an editable Edit buffer (`F3` saves back, `Alt+I` → `^:` inserts, `Save As` / `Save Block` → `^:` writes) |
| `F10` → `Clip` → `Clipboard Viewer..` (or `Ctrl+F12` → `Clipview`) | Open interactive scrollable Clipboard Viewer (`Ctrl+C`=Clear, `Ctrl+P`=Paste, `Ctrl+O`=Paste Over, `Ctrl+V`=Switch Clipboard / `^:c`, `Ctrl+E`=Edit, `Esc`=Exit) |
| `F3` | Save current buffer |
| `Ctrl+X` | Save and close active window |
| `Alt+Q` | Close active window (**prompts `Yes`/`No`/`Cancel` if modified**) |
| `Alt+X` | Close all and exit (**prompts `Yes`/`No`/`Cancel` if any buffer is modified**) |

### Two-Press Marks & Block Operations
Classic Aurora/32 **two-press marking**:
1. **1st press** of `Alt+L` (Line), `Alt+B` (Column), or `Alt+A` (Char) **opens** a mark at the cursor (moving the cursor resizes the block live).
2. **2nd press** of the same key **closes** the mark at the cursor so you can move freely to a destination for copy/move/delete.
3. Pressing `Shift+Arrows`/`Home`/`End` performs CUA stream marking.

| Key | Action |
|---|---|
| `Alt+L` | Open / close **Line mark** |
| `Alt+B` | Open / close **Column mark** |
| `Alt+A` | Open / close **Character mark** |
| `Alt+U` | Unmark (`destroymark`) |
| `Alt+C` / `Alt+O` | Copy block / Copy block overlay |
| `Alt+M` / `Alt+D` | Move block / Delete block |
| `Shift+F8` / `Shift+F7` | Indent / Unindent block |
| `Alt+R` | Reformat (word-wrap) marked block |

### Search, Navigation, Macros & Windows
| Key | Action |
|---|---|
| `Alt+E` | Open floating **`Prompt`** dialog (`[file/ibcenz] Open:`) with `Up`/`Down` history scrolling and `/bN` binary support |
| `F5` / `Ctrl+F` | Find (Aurora RegExp) |
| `Ctrl+L` / `Ctrl+Shift+L` | Repeat last search forward / reverse |
| `Ctrl+G` | Search & Replace All (Aurora RegExp) |
| `Ctrl+I` | Incremental Search (`isearch`; `Ctrl+I`/`Ctrl+L` advance to next match) |
| `Ctrl+H` | Find Occurrences popup (`findo`) |
| `Ctrl+S` | Multi-file recursive `SCAN` search |
| `Ctrl+J` | Go to Line (supports `row:col`, `row,col`, `row col`, and relative `+N`/`-N`) |
| `Alt+F2` | Live hot-reload of `MAIN.AML`, `aurora.cfg`, `TRAN.AML`, palette, menus & key overrides |
| `Alt+F3` / `Ctrl+]` | Jump to matching bracket (`() [] {} <>`) |
| `Alt+F7` | Jump to compiler error (`file:line` on current line) |
| `Alt+H` | Toggle Hexadecimal dump view |
| `Alt+F4` | Toggle `TRAN.AML` as-you-type translations (`T` flag) |
| `Ctrl+R` / `Ctrl+E` | Toggle Key Macro Recording / Play recorded macro |
| `Ctrl+F12` | Open **Macro List** (`MACRO\MACLIST.DAT`) |
| `Alt+F8` | Run OS command and capture output into a new buffer |
| `F4` / `Ctrl+N` | Open File Manager / New Edit window |
| `Ctrl+A` / `F12` | Next / Previous window |
| `Alt+W` / `Alt+-` | Window List / Open Files popup |
| `Shift+F3` / `Shift+F4` / `Shift+F5` | Tile Vertical / Tile Horizontal / Cascade |
| `Ctrl+Z` | Toggle Maximize / Restore |
| `F10` / `Esc` | Activate `EditMen` menubar |

---

## 5. Floating Dialogs: Prompt, Confirm & Macro List

- **Prompt Dialog (`Alt+E`)**: 7-row centered silver-gray box (`#C0C0C0`) with white single-line border, solid black drop shadow, deep blue input field, green `▲` history tab, and shadowed `Ok`/`Cancel` buttons. Use **`Up` / `Down`** to scroll through previously opened files, directories, and search terms. Append `/b16` (or `/b<N>`) to open any file in fixed-record binary mode. All modal dialogs (`Prompt`, `FormDialog`, `PopupList`) can be **dragged by their title bar with the mouse**.
- **Unsaved Changes Confirmation (`Alt+Q` / `Alt+X`)**: When closing a modified buffer or exiting with unsaved edits, Aurora-RS displays a centered `Yes` / `No` / `Cancel` dialog (`Y` saves and proceeds, `N` discards and proceeds, `C` or `Esc` cancels, `Left`/`Right`/`Tab` switches focus).
- **Macro List (`Ctrl+F12`)**: Scrollable catalog of **74 built-in Aurora macros** with bright-green selection highlight and blue footer bar (`Enter=Run ... Esc=Exit`).

---

## 6. Aurora Regular Expressions (`aurora-regex`)

| Token | Meaning |
|---|---|
| `^` / `$` | Beginning / end of line |
| `.` | Any single character |
| `[abc]` / `[a-z]` | Character class / range |
| `[~abc]` | Negated character class (Aurora uses `~`, not `^`) |
| `?` | Zero or one occurrence |
| `*` / `+` | **Lazy** (shortest-match) zero-or-more / one-or-more |
| `@` / `#` | **Greedy** (longest-match) zero-or-more / one-or-more |
| `\|` | Alternation |
| `{...}` | Grouping and capture tag |
| `\0` – `\9` | Capture group back-references |
| `\xHH` | Hexadecimal byte escape |

Search flags: `i` (ignore case), `r` (reverse), `w` (whole word), `b` (within mark), `x` (regexp), `a` (replace all).

---

## 7. Further Reading

- [Build & Release Guide](BUILD-AND-RELEASE.md)
- [Technical Specifications & Roadmap](specs/00-INDEX-AND-ROADMAP.md)
- [Feature Checklist](specs/07-FEATURES-CHECKLIST.md)
- [Final `LIB.X` Tail & Intentional 1998 Exclusions](specs/30-FINAL-LIBX-TAIL-AND-INTENTIONAL-EXCLUSIONS-SPEC.md)
- [Project Repository](https://github.com/matteobaccan/Aurora)
