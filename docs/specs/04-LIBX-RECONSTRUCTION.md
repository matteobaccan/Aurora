# 04 — `LIB.X` Reconstruction Specification (`aurora-lib`)

## 1. Why `LIB.X` Is Critical

In the original Aurora/32 distribution, [MAIN.AML](file:///D:/a/MAIN.AML) executes:
```aml
include amlfile "lib"
```
which loads the compiled file `LIB.X` (31,574 bytes) — **the only AML module distributed without its corresponding `LIB.AML` source**.

Fortunately:
1. **All ~114 library functions and 15 `on*` hooks** are thoroughly documented in `DOC/FUNCTION.DOX` and `DOC/LANGUAGE.DOX`.
2. **The complete object hierarchy of `LIB.X`** is documented in `DOC/LANGUAGE.DOX` (Appendix B).
3. `EXT.AML`, `KBD.AML`, `MENU.AML`, `MOUSE.AML`, `CFG/*.AML`, and `MACRO/*.AML` show exactly how every object and function in `LIB.X` is called and extended.
4. We can author our own open-source `lib.aml` (in `crates/aurora-lib/aml/lib.aml`, embedded in the binary via `include_str!` and overridable on disk), preserving an architecture identical to Aurora/32!

---

## 2. Library Object Hierarchy (Appendix B)

```text
prf
 └── a                     // root object for all windows/extensions
      ├── mon              // monitor / global event base
      └── win (a mon)      // movable and resizable windows
           ├── prompt      // input fields / prompts / edit controls
           ├── edit_fmgr (a win) // shared by edit windows and file manager
           │    ├── fmgr (a edit_fmgr)         // File Manager
           │    └── edit (a prompt edit_fmgr)  // Text editing windows
           └── popup       // pull-down menus, popups, and lists
```

Typical dependencies from `EXT.AML`, `KBD.AML`, `MENU.AML`, `MOUSE.AML`:
- `KBD.AML` defines keybindings on objects `a`, `mon`, `win`, `prompt`, `edit_fmgr`, `edit`, `fmgr`, `popup`, `dialog`.
- `MENU.AML` defines menus and menubars on objects `edit`, `fmgr`, `prompt`.
- `MOUSE.AML` defines mouse handlers on `mon`, `win`, `edit_fmgr`, `edit`, `fmgr`, `prompt`, `popup`.
- `EXT.AML` uses `pass` to extend functions defined in `LIB.X` (e.g., `close`, `open`, `save`, `onopen`, `onclose`).

---

## 3. Complete Inventory of the ~114 `LIB.X` Functions to Reconstruct

### 3.1 Window Management (22)
`cascade`, `copywin`, `currwin`, `deletewin`, `getsettings`, `max?`, `maximize`, `min?`, `minimize`, `nextwindow`, `pankey`, `prevwindow`, `restore`, `setdraw`, `setting`, `setting?`, `sizekey`, `sizewin`, `splitwin`, `tile`, `toolbar`, `winlist`.

### 3.2 Video & Mouse (2)
`videomode`, `trackmouse`.

### 3.3 Menus and Menubars (5)
`gotobar`, `gotobar2`, `gotomenu`, `popup`, `submenu`.

### 3.4 Desktop and Persistence (8)
`begdesk`, `currdesk`, `enddesk`, `opendesk`, `openhistory`, `restoredesk`, `savedesk`, `savehistory`.

### 3.5 Prompts and Dialog Boxes (19)
- **Ready-made prompts/boxes (9)**: `about`, `askbox`, `askbox1`, `askline`, `msgbox`, `okbox`, `pickfile`, `shortbox`, `yncbox`.
- **Custom dialog builder (10)**: `button`, `dialog`, `field`, `getdialog`, `groupbox`, `listbox`, `setgroupbox`, `showdialog`, `whenenter`, `whenselect`.
  *(Critical: all configuration dialogs in `CFG/*.AML` as well as `finddlg`/`repldlg` in `EXT.AML` build their UI out of these 10 building blocks!)*

### 3.6 Prompt History (9)
`addhistory`, `askhistory`, `gethistname`, `gethiststr`, `nexthist`, `openhistory`, `pophistory`, `prevhist`, `savehistory`.

### 3.7 Primary Editing (10)
`close`, `filelist`, `nextfile`, `open`, `openbuf`, `opennew`, `prevfile`, `reopen`, `save`, `setname`.

### 3.8 Search and Navigation (3)
`gotoerror`, `gotomatch`, `search`.

### 3.9 Key Macros (6)
`assignkey`, `erasekey`, `openkey`, `playkey`, `savekey`, `setting` (record mode).

### 3.10 File Manager (11) + FS (1)
`dir?`, `fbreak`, `fcommand`, `fgetfile`, `fgetopt`, `fgetsort`, `fmark`, `fmark?`, `fsort`, `fstatus`, `fup`, `fupdate`.

### 3.11 Windows Clipboard in `LIB.X`
Inspecting the `LIB.X` header revealed a reference to `user32.dll` (likely used for Windows clipboard/window integration). In `aurora-lib`, system clipboard support (`_ClipName` / Win32 clipboard) will be implemented through cross-platform Rust engine primitives (`arboard` crate / OSC 52 fallback), working natively on Windows, Linux, and macOS without `user32.dll`.

### 3.12 `on*` Event Hooks (15)
`onalarm`, `onclose`, `onclosedlg`, `oncomment`, `ondesk`, `ondialog`, `onentry`, `onexit`, `onfocus`, `onfound`, `onhotkey`, `onkillfocus`, `onname`, `onopen`, `onsyntax`.

---

## 4. Incremental Strategy for Milestone M7

To avoid a monolithic implementation, `lib.aml` will be built in 5 verifiable micro-phases:
1. **Object skeleton & lifecycle**: `prf`, `a`, `mon`, `win`, `edit_fmgr`, `edit`, `fmgr`, `prompt`, `popup`, `onentry`/`onexit`, `opennew`/`open`/`save`/`close`.
2. **Windows & Menus**: `currwin`, `nextwindow`, `prevwindow`, `maximize`/`minimize`/`restore`, `tile`/`cascade`/`splitwin`, `gotobar`/`gotomenu`/`popup`/`submenu`.
3. **Prompts, History & Dialogs**: `askline`/`askbox`/`askbox1`, `msgbox`/`okbox`/`yncbox`, `addhistory`/`pophistory`, `dialog`/`field`/`button`/`groupbox`/`listbox`/`getdialog` framework.
4. **Search, Filelist, Key Macros & Desktop**: `search`, `gotomatch`, `gotoerror`, `filelist`, `winlist`, `playkey`/`assignkey`, `savedesk`/`opendesk`.
5. **File Manager**: `fmgr`, `fmark`, `fcommand`, `fsort`, `fup`, `fupdate`, `fgetfile`, `pickfile`.
