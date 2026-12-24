# 11 — AML VM, Parser, Built-Ins, `LIB.X` Dialogs & Event Loop Parity Specification

**Target Milestone**: **M13** (Full AML Language Parity + 33 Missing Built-Ins + 21 Semantic Fixes + Interactive AML Dialog Bridge + Complete Event Loop).  
**Crates affected**: `aurora-aml`, `aurora-lib`, `aurora-syntax`, `aurora-tui`, `aurora-cli`.

---

## 1. AML Parser & VM Core Fixes (`crates/aurora-aml`)

### 1.1 Fix 34 Wrongly Zero-Arg Built-Ins (`parser.rs:1491-1546`)
Remove the following 34 functions from `is_zero_arg_builtin` so unparenthesized calls with optional arguments (e.g., `getlines bufid`, `bufchanged? bufid`, `getmarktop mid`, `getviewtop win`, `rand 100`, `inmark? c r b`) parse accurately:
> `getrow`, `getcol`, `getlines`, `getcurrwin`, `getcurrcurs`, `getviewtop`, `getviewbot`, `getviewleft`, `getviewright`, `getviewcols`, `getviewrows`, `getos`, `getcurrpath`, `getdate`, `gettime`, `getmousex`, `getmousey`, `inmark?`, `insert?`, `bufchanged?`, `playing?`, `max?`, `min?`, `rand`, `getmarktop`, `getmarkbot`, `getmarkleft`, `getmarkright`, `getmarkrows`, `getmarkcols`, `getmarkbuf`, `getmarktype`, `getcurrmark`.

Also add `getcursbuf` to `builtin_and_lib_function_names()`.

### 1.2 Language Semantics (`LANGUAGE.DOX` & `a.asm`)
1. **`this` Keyword & Dynamic Object Indexing**:
   - Treat `this` as a dynamic reference to `self.current_obj`.
   - Support `obj[expr]` / `this[expr]` read and `obj[expr] = val` / `this[expr] = val` write on `AmlObject::vars`.
2. **Arrays Passed by Reference**:
   - Wrap array storage in `Rc<RefCell<Vec<AmlValue>>>` (or VM heap handle `ArrayId(usize)` keeping `AmlValue: Clone`) so mutations inside callees propagate to callers, matching `LANGUAGE.DOX` L1400.
3. **`ref` Parameter Writeback for Built-Ins & Lvalues**:
   - Extend `try_call_builtin` to receive `CallArg` descriptors (`ByVal(AmlValue)` or `ByRef(LValueTarget)`) so built-ins like `parse` and `splitstr` write directly into caller `ref` variables, object properties (`obj.var`), and array elements (`arr[i]`).
4. **Visibility (`public` / `private`)**:
   - Variables default to object-private unless declared `public`; functions default to `public` unless declared `private`. Enforce visibility during `lookup` / `resolve_var` / `resolve_func`.
5. **Preprocessor `#if` Inside `case` Arms**:
   - Evaluate `#if`/`#elseif`/`#else` during preprocessing or represent conditional `case` arms in the AST rather than merging both branches unconditionally.
6. **`databuf` Append Semantics**:
   - Per `FUNCTION.DOX` L138, if a buffer with the given name already exists, `databuf` appends lines to it instead of replacing/clearing it.
7. **`.X` vs `.AML` Source Resolution in `loadobject` & `runmacro`**:
   - When given a path ending in `.x` (e.g., `SYN\XHTM.X`, `CFG\CFGINTNL.X`, `MACRO\SWEEP.X`), **always** check for the sibling `.AML` source file FIRST (case-insensitive) instead of attempting to parse compiled 1998 binary `.X` bytecode as UTF-8 text.
   - Honor `objname` (arg 1) and pass trailing arguments (`arg 2..N`) into the loaded/executed macro's `arg 1..N` scope!
   - `loadobject` returns the loaded object name (`SYNTAX.AML` relies on this).
   - `runmacro` creates a temporary child object inheriting from `event_obj` and destroys it on exit unless `resident ON` was called.

---

## 2. All 33 Missing Official Built-Ins to Implement

### 2.1 Window Hierarchy, Coordinates, Flags & Inspection (15)
| Built-in | Official Signature (`FUNCTION.DOX`) | Implementation |
|---|---|---|
| `frame?` | `frame? components window` | Test active window frame flags (`bwneshvm2345z><`) on `Window` |
| `getborder` | `getborder opt= window` | Return border style/thickness chars or integer |
| `getchild` | `getchild window opt=` | Return first/next child `WinId` from parent/child window tree |
| `getcolor` | `getcolor component window` | Return `ColorAttr` byte for window component slot `1..N` |
| `getcoord` | `getcoord opt=[ltrb1xyd] window` | Return virtual/client `x1/y1/x2/y2/width/height` |
| `getparent` | `getparent window` | Return `win.parent` (`WinId` or `0`) |
| `getwinbuf` | `getwinbuf window` | Return `win.buf_id` (`BufId` or `0`) |
| `getwinctrl` | `getwinctrl window` | Return window title bar controls string |
| `getwincurs` | `getwincurs window` | Return `win.cursor_id` (`CursId` or `0`) |
| `getwinobj` | `getwinobj window` | Return `win.event_obj` string |
| `getwinscr` | `getwinscr virtualX virtualY window` | Map scrollbar coordinate to buffer row/col |
| `setnextwin` | `setnextwin nextwin window` | Reorder `z_order` sibling chain |
| `setparent` | `setparent parent window` | Attach/detach child window under `parent` |
| `setprevwin` | `setprevwin prevwin window` | Reorder `z_order` sibling chain |
| `windowflag` | `windowflag opt=[h12psz+-?] window` | Query/toggle hex (`h`/`1`/`2`), `<paint>` (`p`), `<status>` (`s`), resizeable (`z`) |

### 2.2 Window Scrolling (6)
- `adjustcol col window` / `adjustrow row window` — shift `view_left` / `view_top` so cursor sits at given client column/row without moving cursor.
- `pagedown (+/-)lines window` / `pageup (+/-)lines window` — scroll viewport and cursor by page (or N lines).
- `rollcol (+/-)cols window` / `rollrow (+/-)rows window` — relative horizontal/vertical viewport scroll without moving cursor.

### 2.3 Mouse, Hit-Testing, Keyboard & Cursor (8)
- `button? mask` — query live mouse button bitmask (1=left, 2=right, 4=center).
- `getkey opt=` — wait for next key event and return 16-bit Aurora keycode (`a.asm::sub_404C5A`).
- `getmousex opt=` / `getmousey opt=` — return last mouse virtual/screen X and Y.
- `getregion virtualX virtualY window` — return exact Aurora region codes (`0` outside, `1` client, `2..9` borders/corners, `11..14` title bars, `19` scroll corner, `21..25` vscroll, `31..35` hscroll, `51..100` title controls, `101..499` menubars 1–4).
- `virtocol virtualX window` / `virtorow virtualY window` — convert virtual coordinates to 1-based buffer col/row.
- `getcursbuf cursor` — return `BufId` owning `cursor`.

### 2.4 Direct Video / Screen I/O (4)
- `fillrect len height char col row` — fill rectangle in target video window (or physical screen when `gotoscreen` active).
- `getattr x y` — read `ColorAttr` byte at `(x, y)`.
- `getstr len x y` — read characters at `(x, y)`.
- `gotoscreen` — direct video writes (`writestr`, `writeline`, `fillrect`, `hilite`, `getattr`, `getstr`, `gotoxy`, `getx`, `gety`) to physical `VirtualScreen`.

---

## 3. Fixing All 21 Semantically Broken Built-Ins (`vm.rs` & `app.rs`)

| # | Built-in(s) | Required Fix (Exact `FUNCTION.DOX` Semantics) |
|---|---|---|
| 1 | `find` | Implement `'a'` (return total match count — fixes `COUNTWRD`!), `'g'` (global from row 1), `'b'` (bound to active mark — fixes `TRIMLINE`/`DELBLANK`/`SUMBLOCK`/`CAPITAL`), `'l'` (current line only), `'*'` (do not advance), `'f'` (search folds) |
| 2 | `replace` | Implement `'b'` (mark bound) and `'g'` (global from row 1) |
| 3 | `markline` / `markcolumn` / `markchar` | Accept coordinate arguments (`row1 row2`, `col1 col2 row1 row2`) — fixes `COUNTCHR`, `DRAWBOX`, `TABS`, `COMPRESS`, `editMark` |
| 4 | `usemark` | Maintain named mark slots (`HashMap<String, MarkId>`) so `'T'` temporary marks never destroy the user's active mark |
| 5 | `delline` | Return deleted `row` (1-based) instead of `line_count()` — fixes `DELDUP` infinite loop |
| 6 | `writetext` | Advance cursor column by inserted length (unlike `instext`) — fixes `RULER` |
| 7 | `tabblock` | Parse signed integer width (`+N` = detab, `-N` = entab, default 8), skipping quoted strings on entab — fixes `TABS`/`Tabs e` |
| 8 | `sub` | Replace **all** occurrences (not only the first) |
| 9 | `parse` | Write capture groups (or match positions) into `ref1..refN` args and return match count |
| 10 | `splitstr` / `joinstr` | Support default delimiter `'/'` + quote `` '`' ``, quote escaping/unescaping, and `ref1..refN` writeback for `splitstr` |
| 11 | `setsyntax` / `getsyntax` | Attach syntax object to **window** with enable flag `0`/`1`; `getsyntax` returns syntax object name string |
| 12 | `scrollrow` / `scrollcol` | Absolute row/col scrolling + move cursor by delta (separate from relative `rollrow`/`rollcol`) |
| 13 | `gotowindow` / `gotobuf` | Change default target window/buffer for subsequent built-ins **without** mutating Z-order |
| 14 | `setalarm` | Calendar wall-clock matching `(year, mon, day, dow, hour, min, sec)` with `-1` wildcards |
| 15 | `geteventcode` / `geteventname` | Real 16-bit Aurora keycode bijective table matching `a.asm::sub_404C5A` |
| 16 | `getfileinfo` | Implement all `opt` flags: `a` (attrs), `d` (date), `t` (time), `r` (raw timestamp), `s` (size), `e` (exists) — fixes `FATTR`, `FILESTAT`, `WHERE` |
| 17 | `getdisk` | Implement `c` (capacity), `f` (free bytes), `m`/`n` (drives), `v` (volume label) — fixes `FILESTAT` |
| 18 | `geterror` | Implement `opt`: `c` (code), `f` (filename), `k` (col), `l` (line), `s` (message string) |
| 19 | `bufferflag` | Implement full flags `c/d/h/m/p/r/t` with `+`/`-`/`?`/replace modes |
| 20 | `loadbuf` / `insertbuf` / `savebuf` / `saveblock` | Support `'x'` (OS clipboard I/O + fold-comment toggle), directory listing mode (`d/f/h/k/q/s/v/c/l/u` — unlocks `WHERE`/`TREE`/`GLOBREPL`), `'a'` append, `'b'` binary, `'e'` entab, `'t'` trim, `'z'` EOF |
| 21 | Optional trailing target IDs + `sizequeue` + `undosize` + `getmenu`/`getmenubar` + `settitle`/`sizewindow`/`movewindow` | Honor trailing `buffer`/`window`/`mark`/`cursor` IDs across built-ins, implement `sizequeue`/`undosize`, real menu metrics, and 5-slot `settitle` |

---

## 4. Interactive AML Dialog Bridge & `LIB.X` Alignment (`aurora-lib`, `aurora-tui`, `aurora-cli`)

### 4.1 Parent/Child Dialog Controls (`a.asm:30274-30560`)
Replace the stubbed dialog builders in `lib.aml` with a real HostUI dialog engine:
- `dialog(title, w, h, opt, obj)` creates a modal `AmlDialog` window in `TuiHost`.
- Child control built-ins attach live controls to the active dialog:
  - `field(label, x, y, w, init, hist)` -> editable `FormField`
  - `button(label, x, y, w, h)` -> clickable `DialogButton`
  - `groupbox(title, x, y, buf, w, init, map)` -> radio/checkbox group
  - `listbox(title, x, y, buf, w, h)` -> scrollable list backed by `BufId`
  - `whenenter` / `whenselect` -> callback bindings
- `showdialog` / `getdialog(ref1, ref2, ...)` run a nested modal TUI input loop (shared with `AuroraApp::handle_event`), populate `ref` outputs on `Ok`, and return the pressed button string (`"Ok"`, `"Cancel"`, etc.).
- Wire `msgbox`, `okbox`, `yncbox`, `shortbox`, `askbox`, `askbox1`, `askline`, `popup`, `pickfile` to real TUI dialogs instead of auto-returning `"Ok"`.
- Fix `fmgr::fcommand(fn, args...)` to iterate marked files in `FileManagerState` and invoke the AML callback `fn(path, args...)` (instead of `system cmd`).
- Fix `setting(flags, mode, obj)` to honor the `obj` argument (unblocking `HILITEWD.AML`!) and synchronize with `WindowSettings`.

### 4.2 Dynamic `hiliteword` & Object-Variable Keywords
- Synchronize `SyntaxDef` keyword lookup with `AmlObject::vars` (walking parent inheritance chains), so `set word color sobj` and `destroyvar word sobj` (used by `MACRO/HILITEWD.AML`) take effect immediately on screen.

---

## 5. Complete Runtime Event Loop & `KBD.AML` / `STYLE/*.AML` Dispatch

### 5.1 Built-In `<...>` Events & 16 `on*` Hooks
Wire `AuroraApp` and `AmlVm` to dispatch all official lifecycle events:
- **Built-in `<...>` events**: `<destroy>` (on window/object destroy), `<display>` (after `render()`, unlocking `SYNCH.AML`), `<paint>` (when `windowflag "+p"`, unlocking `VCURSOR.AML`), `<status>` (when `windowflag "+s"`, unlocking `STATUS.AML`), `<loading>` / `<saving>` / `<printing>` / `<compiling>` (periodic progress).
- **16 `on*` hooks**: `onentry` (after boot with CLI args), `onexit` (before quit), `onopen`, `onclose` (return `0` vetoes close), `onsave`, `onfocus` / `onkillfocus`, `onsyntax`, `onfound`, `onname`, `oncomment`, `onhotkey`, `ondesk`, `ondialog` / `onclosedlg`, `onalarm`.

### 5.2 Timers, Event Queue & `KBD.AML` / Emulation Styles Dispatch
- Poll `vm.timers` (`settimer`, `setrepeat`, `setalarm`) and drain `vm.event_queue` (`queue`, `queueobject`, `queuekey`) on every tick of `AuroraApp::run_interactive` (unlocking `ALARM.AML`, `CLOCK.AML`, `WINCLOCK.AML`, `STOPWTCH.AML`, `SCRSAVER.AML`).
- Add AML-first keybinding dispatch mode (when `KBD.AML` or a `STYLE/*.AML` emulation profile — **CUA, Brief, MultiEdit, QEdit/TSE, WordStar, WordPerfect** — is active):
  1. Look up key/chord handler on `vm.event_obj` (respecting `inheritkeys` and resident macro overrides like `PARAGRPH.AML` / `KEYCODES.AML`).
  2. Fall back to native Rust key handlers when running standalone without external `KBD.AML` (preserving user-approved overrides such as `Ctrl+Left`/`Ctrl+Right` ±5 chars).

---

## 6. Verification & Acceptance Criteria (M10–M13)

- **M10**: 0 P0 bugs; binary `/b16` edit+save round-trip test passes; every menu item in all 20 menus has a dedicated test verifying no collisions; all 6 syntax bugs covered by unit tests including `XDOX.AML`, `XHTM.AML`, `XPAS.AML`, `XBAS.AML`.
- **M11**: Automated tests for AutoIndent, Word Wrap, Live Word Wrap, Fixed/Variable/Smart Tabs, Backup `.bak` + `SaveOpt`, all 12 two-key chords, undoable folds + `(N)` count + `FoldSign` round-trip, Bookmarks, Named Multi-Clipboard (Line/Col/Stream), Split Hex nibble editing, and Print pagination.
- **M12**: Automated tests for Prompt cursor/Tab-completion/history popup, mouse clicks in menus/dialogs, FMGR recursive copy/move + conflict dialog + File Lists + Tree + Win32 attributes, Virtual Pan + Minimize + Kbd Move/Size + HScroll + Ruler + Synch, and `Default.prj` session round-trip.
- **M13**: Headless/E2E execution tests for **real 1998 Aurora macros** (`SIEVE`, `TRIMLINE`, `COUNTWRD`, `COUNTCHR`, `DELBLANK`, `DELDUP`, `CAPITAL`, `RULER`, `DRAWBOX`, `SUMBLOCK`, `TABS`, `Tabs e`, `COMPRESS`, `LONGLINE`, `SAVEALL`, `SORTSTR`, `SYNCH`, `VCURSOR`, `PARAGRPH`, `HILITEWD`) passing with 0 `clippy -D warnings` across Windows, Linux, and macOS.
