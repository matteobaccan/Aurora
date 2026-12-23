# 06 — TUI Engine, MDI Windows, Syntax Highlighting, and Events (`aurora-tui`, `aurora-syntax`)

Sources: `DOC/LANGUAGE.DOX` (Windows, Video, Syntax Highlighting, Keyboard, Mouse, Menus, Appendices C–E), `DOC/USER.DOX`, `FEATURES.DOC`.

---

## 1. Virtual Screen and TUI Renderer (`aurora-tui`)

### 1.1 Cell-Based Architecture (Cell Buffer)
Aurora/32 was built as an ultra-fast text-mode editor with overlapping windows. In `aurora-tui`, we replicate this exact model:

```rust
pub struct Cell {
    pub ch: char,           // Unicode character (CP437 box-drawing auto-translated)
    pub fg: Color,          // 16 classic colors (Aurora palette) + optional 256/RGB support
    pub bg: Color,
}
```

- **Virtual Screen**: configurable size even **larger than the physical terminal**, with panning (`pan`, `panto`, `getvidtop`/`bot`/`left`/`right`).
- **Double Buffering + Diff Renderer**: `display` composites all visible windows in z-order (bottom to top) onto the virtual back-buffer, computes the diff against the front-buffer, and sends **only changed cells** to the terminal (`crossterm`) in a single buffered `flush`.
- **`setdisplay`**: enables/disables screen updates for flicker-free batch operations.
- **Color palette**: preserves Aurora's 16-color VGA/CGA palette (`setpalette`, `getpalette`, attribute byte `(bg << 4) | fg`), mapped to terminal ANSI/RGB colors.
- **`TerminalBackend` trait**:
  - `CrosstermBackend`: production implementation for Windows Terminal, conhost, Linux (xterm, kitty, alacritty, tmux, SSH), macOS Terminal/iTerm2.
  - `HeadlessBackend`: in-memory implementation for automated TUI tests and snapshots without a TTY.

---

## 2. MDI Window System

Each window (`WinId`) maintains:
- **Geometry**: virtual rectangle `(x1, y1, x2, y2)`, hidden/visible state, z-order (`getcurrwin`, `getbotwin`, `getnextwin`, `getprevwin`, `setnextwin`, `setprevwin`), `parent`/`child` relationship (for dialogs and controls!).
- **Frame (`setframe`, `setborder`, `setshadow`, `setshadow2`)**:
  - Configurable borders (single, double, mixed, none, custom characters — with automatic CP437 → Unicode translation `┌─┐│└┘╔═╗║╚╝`).
  - Titles (multiple: top/bottom, left/center/right — `settitle`, `gettitle`, `say`).
  - Title-bar controls (`setwinctrl`, `getwinctrl`, e.g., close, minimize, maximize).
  - Vertical and horizontal scrollbars with thumb position calculation (`getwinscr`).
  - 1-cell or half-cell drop shadows (`setshadow`, `setshadow2`).
  - Optional frame-integrated menu bar (`menubar`, `hilitebar`).
- **Client Area — Two Modes**:
  1. **Buffer Window** (`setwincurs`): bound to a `(CursId, BufId)` with viewport `(view_top, view_left)`, scrolling (`scrollrow`, `scrollcol`, `rollrow`, `rollcol`, `adjustrow`, `adjustcol`, `pageup`, `pagedown`), cursor-line highlighting, modified lines, marks, closed folds, `eotstring`, syntax highlighting (`setsyntax`), and temporary highlighting (`hilite`).
  2. **Video Window**: freeform cell grid for dialogs, menus, listboxes, status bars, ASCII chart (`gotoxy`, `writestr`, `writeline`, `fillrect`, `getattr`, `getstr`, `getx`, `gety`, `gotoscreen`).
- **Event Object**: each window is bound to an AML object (`setwinobj`, `getwinobj`) that receives events when the window has focus or is clicked.
- **Hit-testing (`getregion`)**: given `(vx, vy)`, determines which window and which region (client, title, N/S/E/W borders/corners, controls, scrollbars, menubar) lies under the mouse pointer.

---

## 3. Syntax Highlighting Engine (`aurora-syntax`)

Faithfully replicates Aurora/32's `syntax` + `keyword` model (compatible with all 26 files in `D:\a\SYN\*.AML`):

- **`syntax` template** (attached to an AML object, e.g., `xc`, `xaml`, `xjav`, `xhtm`, `xcs`):
  - Options (case-insensitive, numbers, hex, etc.).
  - Identifier character sets and symbols/operators.
  - **Single-line** comment delimiters (e.g., `//`, `;`, `--`, `#`, `REM`) and **multi-line** comment delimiters (start/end pairs like `/* */`, `<!-- -->`, `{ }`, `(* *)`).
  - **String and character** delimiters (`"`, `'`, escape `\`).
  - Distinct colors for: normal text, keywords (multiple groups!), symbols, numbers, strings, single-line comments, multi-line comments, dynamic words (`hiliteword`).
- **`keyword` table**: O(1) lookup via case-sensitive or case-insensitive hash map depending on template options.
- **Incremental multi-line state**: each buffer line stores the lexer exit state (e.g., `Normal`, `InBlockComment(id)`, `InString(delim)`), automatically invalidated when a line is modified.

---

## 4. Event Queue, Keyboard, and Mouse

### 4.1 Recursive Event Loop (`process` / `dispatch` / `endprocess`)
A foundational architectural trait of Aurora:
- `process` starts a loop calling `dispatch` until `endprocess` is invoked.
- Can be called **recursively** (e.g., the main editor calls `process`; opening a menu or modal dialog switches `seteventobj` and calls a second nested `process`; closing calls `endprocess`, returning control to the caller!).
- The event queue (`queue`, `queueobject`, `queuekey`, `purgequeue`, `sizequeue`, `event?`) handles:
  - Keyboard events (`KeyCode`)
  - Mouse events (`<lbutton>`, `<lbuttonup>`, `<rbutton>`, `<rbuttonup>`, `<cbutton>`, `<cbuttonup>`, `<move>`, `<ldouble>`, `<rdouble>`, `<cdouble>`, `<ltriple>`, `<rtriple>`, `<ctriple>`, `<chord>`)
  - Timer events (`settimer`, `setrepeat`, `setalarm`)
  - User / internal events (`<paint>`, `<status>`, `<display>`, `<destroy>`, `<loading>`, `<saving>`, `<compiling>`, `<printing>`, custom events).

### 4.2 `crossterm` ↔ AML Keyboard Mapping (Appendix C)
- Every `KeyCode + KeyModifiers` combination is normalized into a unique AML code bidirectionally mappable via `geteventcode` / `geteventname`:
  - Printable characters + modifiers (`<alt a>`, `<ctrl a>`, `<ctrl shift ...>`).
  - Function keys `<f1>`..`<f24>` with `alt`/`ctrl`/`shift`.
  - Navigation and special keys: `<enter>`, `<esc>`, `<tab>`, `<backspace>`, `<ins>`, `<del>`, `<home>`, `<end>`, `<pgup>`, `<pgdn>`, `<up>`, `<down>`, `<left>`, `<right>`, `<center>`.
  - Keypad (`<grey*>`, `<grey+>`, `<grey->`, `<grey/>`, `<greyenter>`).
- *Kitty keyboard protocol* support (where available in the terminal) to distinguish advanced combinations such as `<shift enter>`, `<ctrl '>`, `<ctrl />`, `<ctrl tab>` on Linux/macOS as well!
- **Mouse**: multi-click detection (double/triple click via configurable time window) and `<chord>` (simultaneous left+right button press).
