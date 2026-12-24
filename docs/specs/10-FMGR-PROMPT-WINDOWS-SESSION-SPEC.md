# 10 — Prompt Editor, File Manager, Windowing, Session & CLI Parity Specification

**Target Milestone**: **M12** (Prompt UX + Complete File Manager + MDI Windowing/Pan/Scrollbar/Ruler + Session/Help/CLI).  
**Crates affected**: `aurora-tui`, `aurora-cli`.

---

## 1. Full Prompt Editor, Styles & Mouse Interaction Everywhere

### 1.1 Prompt Editing & Tab Completion (`aurora-cli` & `aurora-tui`)
Replace the append-only `PromptState` with a true single-line editor:
- **Cursor state**: `cursor: usize` (0..=chars.len()), `insert_mode: bool`, `scroll_x: usize`, optional selection `(mark_start, mark_end)`.
- **Full `KBD.AML` `object prompt` keybindings**:
  - `<left>`, `<right>`, `<home>`, `<end>`, `<ctrl left>`/`<ctrl right>`
  - `<shift left/right/home/end>` (inline selection)
  - `<ins>` (insert/overstrike), `<del>`, `<backspace>`, `<f6>` (erase to EOL), `<alt f6>` (erase to BOL)
  - `<grey+>` / `<ctrl ins>` / `<ctrl c>` (copy from prompt), `<grey*>` / `<shift ins>` / `<ctrl v>` (paste into prompt)
  - `<ctrl [>` (enter literal char), `<alt =>` / `<alt .>` / `<ctrl f11>` (ASCII/CP437 chart into prompt)
  - **`<tab>` / `<ctrl tab>` filename completion**: expands partial paths against the filesystem (cycling matches or opening a picklist popup when ambiguous).
  - **`<pgup>` / `<pgdn>` (or clicking the green `▲` history tab)**: opens a scrollable **History Popup** for `prompt.history_key`, inserting the chosen entry directly into the prompt.
  - `<alt q>` / `<esc>` closes prompt.

### 1.2 Open Prompt Option Suffixes (`/ibcenzlhrvp`)
Extend `extras::parse_open_spec` to parse Aurora/32's full `[file/ibcenz]` option grammar after the last `/` (when not a Unix path component — disambiguated by checking whether the full string exists as a path first):
- `/b[N]` binary fixed-record mode (default `CONFIG.AML` `BinaryLength`)
- `/l<row>` jump to line `<row>` (in addition to `file:line`)
- `/i` open and insert into current buffer
- `/c` cascade new window, `/z` maximize, `/n` minimize, `/h` split horizontal, `/v` split vertical
- `/e` open in existing window, `/r` replace current buffer in window
- `/p` ignore saved cursor/window position
- Default extension fallback from `CONFIG.AML` `DefExt` when the exact file does not exist.

### 1.3 Four Prompt Styles & Mouse Inside Dialogs/Menus
- Support `CONFIG.AML` `PromptStyle`: `d` (7-row centered dialog box, current default), `c` (command-line bar at top/bottom), `1` (one-line box), `2` (two-line box) — selectable via `Window -> Prompt Style..`.
- **Full Mouse Click Support in Overlays (`aurora-tui/src/dialog.rs`, `menu.rs`, `app.rs`)**:
  - **Pulldown Menus**: click on any menu item executes it; click on menubar switches pulldown; click outside dismisses menu; drag pulldown header detaches/moves menu.
  - **Prompt Dialog**: click inside blue input field moves cursor; click green `▲` opens history popup; click `Ok` submits; click `Cancel` cancels.
  - **Confirm Dialog**: click `Yes`, `No`, or `Cancel` buttons directly.
  - **Form Dialog (`Find`, `Replace`, `Sort`, `Print`)**: click text fields to focus, click checkboxes `[ ]`/`[x]` to toggle, click `Ok`/`Cancel`.
  - **Popup Lists (`Macro List`, `Window List`, `Help`, `Palette`, `SCAN`)**: click selects item, double-click activates item, mouse wheel scrolls, scrollbar click jumps.
  - **ASCII Chart**: click cell selects glyph, double-click inserts glyph.

---

## 2. Complete File Manager (`fmgr`) Parity (`crates/aurora-cli/src/fmgr.rs`, `app.rs`)

### 2.1 All Missing `fmgrCommand` Actions (Keyboard + Menu)
1. **Move Marked Files (`Shift+M`, `fmove`)**: Move all marked entries (or entry under cursor) to destination directory/name, supporting cross-device fallback (copy + delete).
2. **Recursive Directory Copy & Move**: Remove the `if e.is_dir { continue; }` limitation in `fmgr.rs::copy_targets`; implement recursive directory copy/move with cycle guard (refuse copying a directory into itself).
3. **Replace Conflict Dialog (`ConRpl`)**: Before overwriting an existing target during Copy/Move, display Aurora's conflict dialog: **`Replace` / `Replace All` / `No Replace` / `Cancel`**.
4. **Run (`Shift+R`, `frun`)**: Launch selected executable/script/file (with optional arguments prompt) via OS shell/capture.
5. **Print (`Shift+P`, `fprint`)**: Print marked files or the current directory listing through the M11 Print Engine.
6. **Remove Line (`Shift+L`, `fremove`)**: Remove highlighted/marked rows from the File Manager buffer view **without** deleting files on disk.
7. **Statistics (`fstat`)**: Show modal Statistics dialog for marked files / directory (total files, subdirs, bytes, disk free space, timestamps, attributes).
8. **Touch (`Shift+T`, `ftouch`, `ConTch`)**: Update mtime of marked/highlighted files to current time (with optional confirmation).
9. **Attributes (`Shift+A`, `fattr`)**:
   - On Windows, read and write genuine Win32 `FILE_ATTRIBUTE_READONLY | HIDDEN | SYSTEM | ARCHIVE` flags via `kernel32.dll` (`GetFileAttributesW` / `SetFileAttributesW`) — zero external crates!
   - On Unix/macOS, read/write POSIX readonly/executable permissions.
   - Show interactive Attributes checkbox dialog (`[x] Read-only`, `[ ] Hidden`, `[ ] System`, `[x] Archive`).
10. **Open Variants**:
    - `Shift+O` (`fopen 'o'`): open marked files in separate windows.
    - `Shift+E` (`fopen 'e'`): open marked files replacing current window.
    - `Shift+Z` (`fopen "ze"`): open maximized.
    - `Shift+Y` (`fopen "be"`): open binary in one window.
    - `Shift+K`: open key macro file.
    - `<ctrl enter>` (`fopen 'q'`): open file and close File Manager (also obey `FmgrQuit`).
11. **Delete Confirmation**: Replace raw text `(y/n):` prompt with Aurora's `ConfirmDialog` (`Yes`/`No`/`Cancel`), honoring `ConDel`.

### 2.2 File Lists & Directory Tree (`Tree..`)
- **File Lists (`fmgrFile`)**:
  - `Save List As..` (`flsave`): save current FMGR file paths to a `.fls` list file.
  - `Open List..` (`Shift+F`, `flopen`) / `Replace List..`: load arbitrary file paths from a list file into a File Manager window.
  - `Edit List` (`flsave 'e'`): open the list as an editable text buffer.
- **Directory Tree (`Tree..`, `MACRO/TREE.AML` native equivalent)**:
  - Interactive tree window showing collapsible subdirectories (`├─`, `└─`, `│`), `Enter` opens selected directory in File Manager, `+/-` expands/collapses nodes.

### 2.3 Sorting, `FmgrOpt`, Navigation, Mouse & Status Bar
- **Sorting**: Add `FmgrSort::DefaultOrder` (`<alt o>` = OS filesystem order); initialize default sort from `CONFIG.AML` `FmgrSort`.
- **Display Options (`FmgrOpt = "vdfh1"`)**: Configurable toggles for `d` (subdirs), `f` (files), `h` (hidden/system), `k` (1K sizes), `v` (variable format), `1` (dirs first), `NameStyle` (`l`/`c`/`u`), accessible via `Set -> File Manager Options..`.
- **Navigation & Key Fixes**:
  - `<ctrl backspace>` = parent directory (`fup`); lowercase typing builds an incremental multi-char prefix (`onhotkey`) with `<backspace>` deleting the last prefix char (when prefix is empty, `<backspace>` still goes to parent dir for convenience).
  - `<left>` / `<right>` = horizontal scroll (`view_left ± 1`).
  - `<home>` = column 1; `<ctrl home/end/pgup/pgdn>` + `<ctrl up/down>` work identically in FMGR and Edit.
  - `<tab>` focuses/cycles the drive bar (`<♦> <C> <D>...`) with `<left>`/`<right>`/`<enter>` selection (while `<ctrl a>` cycles windows).
  - Fix `<shift up>` on the last row so it never skips a row.
  - Mouse `Ctrl+Click` toggles mark without opening; `Shift+Click` marks range from cursor to clicked row.
- **FMGR Row 0 Status Totals**: Show marked count & marked bytes (e.g. `3 marked (42.5 KB)`) + total entries on Row 0 right side.

---

## 3. Windowing, Virtual Panning, Scrollbars, Ruler & Toolbar (`aurora-tui`, `aurora-cli`)

1. **Virtual Desktop Panning (`<ctrl f6>` / `pan` / `panto`)**:
   - Allow `VirtualScreen` dimensions to exceed physical terminal viewport (`view_width × view_height`) when configured (`VidStr` / `pan`), with `<ctrl f6>` keyboard pan mode (arrows shift `view_x`/`view_y`), auto-pan following active window cursor, and desktop-background mouse drag panning.
2. **Window Minimize (`Window -> Minimize`)**:
   - Add `Window::minimized: bool` and `saved_min_rect: Option<Rect>`; minimized windows collapse to a compact 1-row title strip at the bottom of the desktop and restore on click / `Window -> Restore` / `Window List`.
3. **Keyboard Move/Resize (`<ctrl f5>` `sizekey`) & Diagonal Moves (`<alt ins/del/home/end>`)**:
   - `<ctrl f5>` enters interactive move/resize mode: Arrows move window, `Shift+Arrows` resize window, `Enter`/`Esc` exits mode.
   - `<alt ins/del/home/end>` nudge non-maximized window diagonally by 1 cell.
4. **Full Mouse MDI Controls**:
   - Dragging any of the 4 borders (`BorderTop/Bottom/Left/Right`) or 4 corners (`CornerTopLeft/TopRight/BottomLeft/BottomRight`) resizes the window smoothly.
   - Double-clicking a window's title bar toggles Maximize/Restore.
   - Clicking `▼`/`▲` on Row 0 right toggles Maximize/Restore (`WindowRegion::MaximizeButton`).
   - Double-clicking desktop background opens `Window List`.
5. **Rendered Horizontal Scrollbar & Restored Window Status Line**:
   - Actually draw the horizontal scrollbar (`◄ ░ █ ░ ►`) on `rect.y2` when `!maximized && has_hscroll`.
   - Draw `▲`/`▼` end-caps on vertical scrollbars (and optional scrollbars on maximized windows when configured).
   - Render compact live status (`C.. L.. of .. [XX]`) on the bottom/top frame of non-maximized Edit windows so restored/split windows never lose cursor coordinates.
6. **Ruler (`Ruler`) & Synchronized Scrolling (`Synch`)**:
   - Toggleable column ruler row (`····5····1····5····2...`) inside Edit windows marking `LMargin`, `RMargin`, and tab stops.
   - Synchronized scrolling toggle (`Synch`): scrolling one split/tiled window proportionally scrolls peer synchronized windows.
7. **Copy Window (`<ctrl c>` in `KBD.AML` / `Window -> Copy`)**:
   - Clones the active Edit window sharing the same `BufId` with an independent `CursId` (preserving `<grey+>` / `<ctrl k><grey+>` for clipboard, with configurable CUA mode option).
8. **Authentic `MENU.AML` Toolbar (`menubar "" 2`) & `<alt t>`**:
   - When `MENU.AML` defines `menubar "" 2`, render its real items; otherwise use the built-in toolbar. `<alt t>` activates keyboard focus on toolbar / FMGR drive bar.

---

## 4. Session Persistence, Macro List CRUD, Key Macros, International, Help & CLI

1. **Automatic Session & Project Persistence (`Default.prj`)**:
   - Honor `CONFIG.AML`: `SaveHistory`, `SavePosition`, `SaveDialog`, `SaveMac`, `BootOpt` (`d`/`f`/`n`/`o`/`t`), `ExitOpen`.
   - Persist open Edit + FMGR windows, window rects/maximized/minimized state, `view_top`/`view_left`, cursor `(row, col)`, per-window `WindowSettings`, and all named prompt histories (capped to `HistSize`).
   - Remember per-file cursor & scroll position (`SavePosition`) when closing and reopening files.
   - Wire `Deskopen`/`Desksave`/`Projopen`/`Projsave` in Macro List directly to the full session format.
2. **Macro List CRUD (`macro.png` footer)**:
   - Implement `Ins=Add`, `Del=Remove`, `Ctrl-C=Change`, `F1=Help` inside the `Ctrl+F12` Macro List popup, persisting changes to `MACRO/MACLIST.DAT` (or user config dir).
   - Pass trailing macro arguments cleanly (e.g. `Tabs e` passes `'e'` as `arg 3`).
3. **Full Key Macro Management (`editMacro`)**:
   - Support `Erase`, `Erase All`, `Assign to Key..`, `Key Assignments..`, `Show Available Keys..`, and `Open..`/`Save..` key macro files (`A.MAC`), plus `Macro Expression.. (<ctrl v>)`, `Run Macro..`, `Compile Macro..`, `OS Command.. (<alt f9>)`, `OS Shell (<f9>)`, `Pick Macro (<shift f12>)`, and modal `About..`.
4. **International Formatting (`CONFIG.AML` §International)**:
   - Honor `DateOpt`, `DateSep`, `LDateOpt`, `TimeOpt`, `TimeSep`, `ThousandSep` in File Manager listings and `Date/Time Stamp (<ctrl k><t>)`.
5. **Context-Sensitive Help (`editHelp`, `<shift f1>`, `<shift f2>`)**:
   - Route each of the 9 `editHelp` menu items directly to its corresponding topic/manual (`USER.DOX`, `TIPS.DOX`, `LANGUAGE.DOX`, `FUNCTION.DOX`, `QUICKFUN.DOX`, or built-in equivalent).
   - `<shift f1>` (Function Quick Ref) and `<shift f2>` (Function Ref) read the identifier under the cursor and jump straight to its entry in `QUICKFUN.DOX` / `FUNCTION.DOX`.
6. **Classic Aurora/32 CLI Flags**:
   - Add `-e<cmd>` (execute AML expression/key after opening files), `-r<macro>` (run macro after opening), `-k` / `-m` (force color / monochrome palette), and `/<open-opts>` suffixes on positional file args (e.g. `myfile.txt/l350z`).
