# Aurora-RS User Guide

Complete reference for using **Aurora-RS** ([https://github.com/matteobaccan/Aurora](https://github.com/matteobaccan/Aurora)), the cross-platform Rust rewrite of **The Aurora Editor/32 v3.3**.

---

## 1. Command-Line Usage

```text
aurora [OPTIONS] [PATH...]
```

### Interactive Startup Modes

| Command | Behavior |
|---|---|
| `aurora` | Launches the **interactive File Manager** in the current working directory. |
| `aurora <directory>` | Launches the **interactive File Manager** in the specified directory. |
| `aurora <file> [file2 ...]` | Opens one or more files directly in **Edit windows** (MDI). |
| `aurora --aml-dir <dir> [path]` | Starts interactively while loading `MAIN.AML`, `MENU.AML`, `COLOR.AML`, and `SYNTAX.AML` from `<dir>`. |

### Non-Interactive / Utility Flags

| Option | Description |
|---|---|
| `--run <script.aml>` | Compiles and executes an AML script and prints its return value. |
| `--boot <dir>` | Boots an Aurora/32 configuration directory (`MAIN.AML` + includes) and prints a boot summary. |
| `--parse <file.aml>` | Parses a single `.AML` file and reports syntax diagnostics. |
| `--parse-dir <dir>` | Recursively parses all `.AML` files in `<dir>` and reports pass/fail totals. |
| `--palette <color.aml>` | Loads a classic `COLOR.AML` file and prints all 74 VGA palette slots. |
| `--render <file>` | Renders a single ANSI TrueColor TUI frame of `<file>` to stdout and exits. |
| `-h`, `--help` | Prints CLI usage information. |
| `-v`, `--version` | Prints the Aurora-RS version. |

---

## 2. Interactive File Manager (`fmgr`)

When launched without a file argument (or with a directory path), Aurora-RS opens the classic **File Manager** window displaying directories and files with sizes, timestamps, and attributes.

### Navigation & Actions

| Key | Action |
|---|---|
| `Up` / `Down` | Move highlight bar one entry up or down |
| `PageUp` / `PageDown` | Scroll directory listing one page up or down |
| `Home` / `End` | Jump to first or last entry |
| `Enter` | Enter the highlighted directory (or `..` to go up), or **open the highlighted file** in an Edit window |
| `Backspace` | Navigate to the parent directory (`..`) |
| `Space` / `Ins` | Mark or unmark the highlighted file |
| `Tab` / `Alt+N` | Switch between open MDI windows (File Manager and Edit windows) |
| `F10` / `Alt+<letter>` | Activate the top menubar (`FmgrMen`) |
| `Alt+X` / `Ctrl+Q` | Exit Aurora-RS |

---

## 3. Edit Window (`edit`)

Once you open a file from the File Manager or from the command line, Aurora-RS displays an MDI Edit window with top menubar, window border, title bar, live line/column indicators, and classic Aurora VGA colors.

### Cursor Movement

| Key | Action |
|---|---|
| `Left` / `Right` / `Up` / `Down` | Move cursor by one character or line |
| `Home` / `End` | Move to start or end of the current line |
| `PageUp` / `PageDown` | Scroll up or down by one viewport page |
| `Ctrl+Home` / `Ctrl+End` | Jump to top or bottom of the buffer |
| `Ctrl+Left` / `Ctrl+Right` | Jump to previous or next word |

### Editing & Clipboard

| Key | Action |
|---|---|
| Printable keys | Insert character (or overwrite in Overwrite mode) |
| `Insert` | Toggle Insert / Overwrite mode |
| `Enter` | Split line / insert new line |
| `Backspace` / `Delete` | Delete character before / at cursor |
| `Tab` | Insert tab / indent |
| `Ctrl+S` / `Alt+S` | Save current buffer to disk |
| `Ctrl+Z` / `Alt+U` | Undo |
| `Ctrl+Y` | Redo |
| `Ctrl+D` | Delete current line |
| `Ctrl+W` / `Alt+Q` | Close active window (returns to File Manager if no Edit windows remain) |
| `Ctrl+O` / `Alt+O` | Open File Manager window |
| `F10` | Activate the `EditMen` menubar |
| `Alt+X` / `Ctrl+Q` | Quit Aurora-RS |

### Marks & Block Operations

Aurora-RS implements all four classic Aurora mark types inside `aurora-buffer`:
- **Line mark** (`markline`) — selects whole lines
- **Column mark** (`markcolumn`) — selects a rectangular column block
- **Character mark** (`markchar`) — selects a character span
- **Stream mark** (`markstream`) — selects a continuous text stream

Supported block operations include `copyblock`, `moveblock`, `deleteblock`, `overlayblock`, `fillblock`, `shiftblock`, `sortblock`, `formatblock`, `justify`, `entab`/`detab`, and case conversions.

---

## 4. Menubar & Dropdown Navigation (`MENU.AML`)

Aurora-RS loads and renders authentic `MENU.AML` definitions:
- **`EditMen`**: `File`, `Window`, `Block`, `Search`, `Fold`, `Edit`, `Print`, `Set`, `Macro`, `Help`
- **`FmgrMen`**: `File`, `Window`, `Mark`, `Command`, `Sort`, `Print`, `Set`, `Macro`, `Help`

### Menu Keys

| Key | Action |
|---|---|
| `F10` | Focus or close the menubar |
| `Left` / `Right` | Switch between top-level menus |
| `Up` / `Down` | Move through dropdown menu items |
| `Enter` | Execute highlighted menu item or open submenu |
| `Esc` | Close active dropdown / return focus to window |

---

## 5. Aurora Regular Expressions (`aurora-regex`)

Aurora-RS implements Aurora/32's exact regular expression dialect:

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

Search flags follow Aurora conventions: `i` (case-insensitive), `r` (reverse search), `w` (whole word), `b` (within current mark/block), `x` (regular expression).

---

## 6. Colors, Palettes & Terminal Support

Aurora-RS faithfully reproduces the **74 classic color slots** defined in `COLOR.AML` and maps all 16 classic DOS/VGA foreground/background attributes to exact 24-bit RGB values (`VGA_RGB`):
- **TrueColor (24-bit ANSI)** is used automatically on modern terminals (Windows Terminal, PowerShell 7+, iTerm2, macOS Terminal, Kitty, Alacritty, GNOME Terminal, WezTerm, xterm).
- **CP437 box-drawing characters** (`┌`, `─`, `┐`, `│`, `└`, `┘`, `═`, `║`, scrollbars, shadows) are mapped through a lossless 256-byte CP437 table so classic borders and palettes look identical on Windows, macOS, and Linux.

---

## 7. Further Reading

- [Build & Release Guide](BUILD-AND-RELEASE.md)
- [Technical Specifications & Roadmap](specs/00-INDEX-AND-ROADMAP.md)
- [Project Repository](https://github.com/matteobaccan/Aurora)
