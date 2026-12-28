# Aurora-RS

<p align="center">
  <img src="./assets/social-preview.png" alt="Aurora-RS — Cross-platform Rust rewrite of The Aurora Editor/32" width="100%" />
</p>

<p align="center">
  <a href="https://matteobaccan.github.io/Aurora/"><img alt="Website" src="https://img.shields.io/badge/website-GitHub%20Pages-008080.svg" /></a>
  <a href="https://github.com/matteobaccan/Aurora/actions/workflows/build.yml"><img alt="Build" src="https://github.com/matteobaccan/Aurora/actions/workflows/build.yml/badge.svg" /></a>
  <a href="https://github.com/matteobaccan/Aurora/blob/main/LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-blue.svg" /></a>
  <img alt="Version: 1.7.0" src="https://img.shields.io/badge/version-1.7.0-0000FF.svg" />
  <img alt="Language: Rust 2024" src="https://img.shields.io/badge/rust-2024%20edition-orange.svg" />
  <img alt="Platforms: Windows | macOS | Linux" src="https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-brightgreen.svg" />
  <img alt="Zero External Dependencies" src="https://img.shields.io/badge/dependencies-0%20external%20crates-blueviolet.svg" />
</p>

**Aurora-RS** is a portable, cross-platform Rust rewrite of **The Aurora Editor/32 v3.3** (*nText Research*, 1993–1998).

It faithfully reproduces Aurora/32's borderless full-screen TUI, exact VGA colors, classic `KBD.AML` keybindings, interactive File Manager, floating Prompt & Macro dialogs, binary `/b<N>` editing, and AML macro engine on modern **Windows, macOS, and Linux** systems:

- **Borderless Maximized Layout (1-to-1 with Aurora/32)**:
  - **Zero outer window borders and zero bottom status bar** — Row 0 is the full-width live Title & Status Bar (`─ <path> ... T A U   I   [XX]  C ..  L ..  of ..  ▼` in Edit windows; `─ <dir>\*.* ... ▼` in File Manager).
  - **File Manager startup**: launches directly into the green File Manager with Row 1 menubar (`File  Window  Mark  Command  Sort  Print  Set  Macro  Help`), Row 2 clickable drive bar (`<♦>  <C>  <D> ...`), and classic `DD-MM-YY HH:MM:SS ATTR SIZE name\` directory listing.
  - **Authentic Floating Dialogs**: 7-row centered `Prompt` box (`Alt+E`) with blue input field, `Up`/`Down` history scrolling, green `▲` tab, and shadowed `Ok`/`Cancel` buttons; `Yes`/`No`/`Cancel` unsaved-changes confirmation dialog on close/exit; scrollable `Macro List` (`Ctrl+F12`).
- **Exact Aurora/32 VGA Palette (`COLOR.AML`)**: all 74 palette slots mapped to exact Win32 Console / Aurora 16-color RGB (`#000080` navy Edit, `#008000` green File Manager, `#008080` teal marks, `#800000` red hotkeys, `#C0C0C0` silver menus/dialogs, `#0000FF` Edit titlebar, `#00FF00` active selection, `#00FFFF` bright cyan, `#FFFF00` yellow cursor line).
- **Complete Reconstructed Menus (`MENU.AML`)**: all 22 pulldown menus (`EditMen` & `FmgrMen`) built directly into the binary (with solid black drop shadows) and seamlessly merged with any external `MENU.AML`.
- **Full AML & `LIB.X` Compatibility**: parses all **147 real compilable `.AML` files** from Aurora/32 v3.3, includes a complete clean-room open-source reconstruction of `LIB.X` (`lib.aml`), and executes real classic macros (`MAIN.AML`, `SIEVE.AML`, `TRIMLINE.AML`).
- **Zero External Crate Dependencies**: built strictly on the Rust standard library (`std`) plus minimal native OS FFI (`kernel32.dll`/`user32.dll` on Windows, `stty`/`pbcopy`/`wl-copy` on Unix/macOS) for fast, offline-reproducible builds.
- **Complete Aurora/32 v3.3 Portable Parity + 74-Macro Suite (v1.7.0, 64-bit `a64`)**: built-in syntax highlighting for **22 language families** (Rust, C/C++, Java/Go/C#, Python, JS/TS, HTML/XML, CSS, JSON, YAML, TOML/INI, SQL, Markdown, Shell, AML, Diff, Clipper/xBase, Assembly, Pascal/Delphi, COBOL, Fortran, Lisp/Scheme, Makefile) + live Syntax Switcher + all 26 `SYN/*.AML`, all 5 classic palettes + Monochrome, exact 20-menu collision-free routing, complete interactive Configuration Hub (`CFG/*.AML`, including `CFGEDIT2` & `CFGDELIM`) + full `CONFIG.AML` hydration + `aurora.cfg` + `aurora.hst` + `aurora.mac` (`SaveMac`) + `DefExt` + `TruncLength` + `BootOpt` (`f`/`n`/`d`/`o`/`t`) + all `CONFIG.AML` editing behaviors (`MultCopy`/`CurHigh`/`CopyLine`/`DelLine`/`ClipLine`/`BakOvl`/`InsAbove`/`EnterIns`/`EnterOvl`/`OpenOpt`/`TabOpt` real, visible `'○'`, overstrike `'o'`, outdent `'h'`/`FormatOpt` multi-paragraph `'k'`/`'r'`/`'j'`/`EOTLine`/`ExitOpen`/`ConTch`/`LineDlm`/`NameStyle`), paired `oncomment` (`<!-- -->`/`{}`/`/* */`), unmarked auto-paragraph `<alt r>`/`<alt y>` reformat, full `TRAN.AML` immediate & `*`-delimited translation engine with hot-reload, 11-language international `Longdate`, optional modified-line highlighting, all 13 per-window `WindowSettings` + 2-key `<ctrl k/o/q>` chords, full `MOUSE.AML` drag marking, `MouMarkD` double-click, `<ltriple>` word mark & hex click, `Replace`/`Append`/`Cancel` save conflict dialog, 16-command undoable Folding with automatic `FoldSign` save/reload, Bookmarks, Named Multi-Clipboard, Split Hex View with nibble editing (`Alt+H` + `Tab`), paginated Print Engine, full editable Prompt (`<tab>` completion, clipboard `<alt c>`/`<grey+>`/`<grey*>`, History Popup), complete international File Manager (`fmgr_name_case`, Fixed/Variable layout, `DateOpt`/`TimeOpt`/`ThousandSep`, `FmgrOpt` `h`/`d`, reverse sort toggle, `<ctrl enter>`), MDI Pan/Minimize/Ruler/Synch/HScroll/Session (`Default.prj`), **all 74 standalone built-in macros** (`Calcpad`, `Calendar`, `Calen4`, `Clock`, `Clrchart`, `Stopwtch`, `Alarm` with live alerts, `Globrepl`, `Where`, `Sweep`, `Compress`, `Drawbox`, `Sumblock`, `BeautyCode`, `Slang`, `Repkey`, `Openword`, `Caseword`, `Quote`, `Joinfixed`, `TranEdit`, `Vcursor`, `Winclock`, `ZapEm`, `Dlgdemo`, ...), `<ctrl space>` buffer word completion, `<shift f10>`/`<shift f11>` compile/run active AML buffer, full `LIB.X` → TUI bridge (nested interactive `askbox`/`msgbox`/`yncbox`/`popup`/`pickfile`/`getdialog` with `listbox`, custom `button`s, `whenselect`/`whenenter`, window/menu/FMGR/key-macro/history/desktop bridges), mouse-draggable modal dialogs, **all 7/7 live Keyboard Styles** (`Aurora`/`CUA`/`Brief`/`WordStar`/`QEdit`/`MultiEdit`/`WordPerfect`), Diff (`--diff`), File Watcher, Git integration, and Large-File fast path — verified by **70 automated tests** and **147/147 compilable `.AML` files**. See [Intentional 1998 Exclusions](docs/specs/30-FINAL-LIBX-TAIL-AND-INTENTIONAL-EXCLUSIONS-SPEC.md) for DOS/hardware items deliberately not ported.

---

## Quick Start

### Launch Interactive File Manager
```bash
# Open the interactive File Manager in the current directory
a64

# Open the File Manager in a specific directory
a64 /path/to/folder
```

### Open Files Directly (Text, Line Jump, or Binary `/b<N>`)
```bash
a64 README.md
a64 src/main.rs:42
a64 README.md/b16          # Fixed-record 16-byte binary mode with CP437 glyphs
a64 file1.rs file2.rs
```

### Run & Inspect AML Scripts
```bash
# Run an AML macro and print its return value (alias: -x)
a64 --run SIEVE.AML

# Evaluate an AML expression inline (alias: -c)
a64 --eval "upcase 'aurora'"

# Boot an Aurora/32 installation directory (loads MAIN.AML, MENU.AML, COLOR.AML, ...)
a64 --boot /path/to/aurora-aml-dir

# Parse-check a single .AML file or every .AML file in a directory tree
a64 --parse MENU.AML
a64 --parse-dir /path/to/aurora-aml-dir

# Inspect a classic COLOR.AML palette (all 74 VGA slots)
a64 --palette /path/to/COLOR.AML

# Dump a rendered ANSI TrueColor TUI frame (or plain-text --preview) and exit
a64 --render README.md
a64 --preview README.md

# Launch synchronized side-by-side Diff view
a64 --diff file1.rs file2.rs

# Restore a saved desktop or project file (alias: -p)
a64 --desk default.dsk
```

---

## Key Features

| Subsystem | Crate | Highlights |
|---|---|---|
| Core, Palette & CP437 | `aurora-core` | 74-slot `AuroraPalette`, lossless 256-byte CP437 table, exact Aurora/Win32 16-color RGB (`VGA_RGB`), keycode mapping |
| Aurora RegExp Engine | `aurora-regex` | Full classic Aurora regex dialect (`*`/`+` lazy, `@`/`#` greedy, `[~...]` negated classes, `{...}` capture groups, `\0..\9`, reverse search, word & mark bounds) |
| Multi-Buffer Editor | `aurora-buffer` | UTF-8 / CP437 / Windows-1252 / Fixed-Record Binary (`/bN`) & Hex buffers, cursor stack, bookmarks, two-press line/column/char/stream marks, block ops (`copy`/`move`/`delete`/`fill`/`shift`/`sort`/`case`/`justify`/`format`/`tab`/`save`), unlimited undo/redo, nested folding, bracket matching |
| Syntax Highlighting | `aurora-syntax` | Full `SYNTAX.AML` multi-language rules (`SYN/*.AML`), keywords, delimiters, line/block comments, numbers, symbols |
| AML Compiler & VM | `aurora-aml` | Preprocessor (`#if`, `#exec`, `include`), lexer, AST parser, object-oriented runtime VM (`object`, `event`, `key`, `menu`, `menubar`, `databuf`), file I/O, shell capture, clipboard, verified against all 147 original compilable `.AML` files |
| `LIB.X` Open Replacement | `aurora-lib` | Complete clean-room open-source reconstruction of Aurora's 10-object hierarchy (`prf`, `a`, `mon`, `win`, `prompt`, `popup`, `dialog`, `edit_fmgr`, `fmgr`, `edit`), all 15 `on*` hooks, and ~114 library functions |
| Cross-Platform TUI | `aurora-tui` | Double-buffered virtual screen, borderless maximized + MDI window manager, 22 reconstructed built-in menus (`EditMen`/`FmgrMen`), floating `Prompt`/`Confirm`/`Macro List` dialogs, zero-dependency OS clipboard, native raw-mode terminal driver (Win32 Console API + Unix/macOS `stty`) |
| CLI & Interactive App | `aurora-cli` | `a64` executable with embedded icon & `VERSIONINFO` on Windows, interactive File Manager with drive bar & batch ops, full `KBD.AML` editor (`Ctrl+Left`/`Right` ±5 chars, two-press marks, unsaved-exit confirmation, `SCAN`, `isearch`, `findo`, key macros, `TRAN.AML`, desktop persistence) |

---

## Documentation

- **[User Guide](docs/USER-GUIDE.md)** — CLI options, borderless layout reference, File Manager controls, complete `KBD.AML` keybindings, two-press marks, `Alt+E` prompt & history, binary `/bN` mode, `MENU.AML` navigation, and Aurora RegExp syntax.
- **[Build & Release Guide](docs/BUILD-AND-RELEASE.md)** — Building from source, running the workspace test suite, Windows icon embedding, cross-platform release scripts, and GitHub Actions CI/CD.
- **[Technical Specifications](docs/specs/00-INDEX-AND-ROADMAP.md)** — Complete architecture, AML grammar, built-in catalog, `LIB.X` reconstruction, buffer/regex engine, TUI design, and feature checklist.
- **[Contributing](CONTRIBUTING.md)** — How to contribute, code conventions, copyright headers, and test guidelines.
- **[Changelog](CHANGELOG.md)** — Version history and release notes.

---

## Building & Testing

```bash
git clone https://github.com/matteobaccan/Aurora.git
cd Aurora

# Run the entire workspace test suite across all 8 crates
cargo test --workspace

# Build an optimized release binary
cargo build --release -p aurora-cli
```

Pre-configured release packaging scripts are available in [`scripts/`](scripts/):
- **Windows**: `.\scripts\release-windows.ps1`
- **macOS** (Apple Silicon, Intel, or Universal): `./scripts/release-macos.sh` (or `--universal`)
- **Linux** (x86_64 / aarch64): `./scripts/release-linux.sh`

See [docs/BUILD-AND-RELEASE.md](docs/BUILD-AND-RELEASE.md) for full details.

---

## Repository Layout

```text
Aurora/
├── assets/                  # App icon (PNG + multi-size ICO) & GitHub Social Preview
├── crates/
│   ├── aurora-core/         # Types, 74-slot VGA palette, CP437 bijection, keycodes
│   ├── aurora-regex/        # Aurora classic RegExp parser & engine
│   ├── aurora-buffer/       # Multi-buffer text/binary model, marks, block ops, undo/redo, folding
│   ├── aurora-syntax/       # Syntax highlighting engine
│   ├── aurora-aml/          # AML preprocessor, lexer, AST parser, and VM
│   ├── aurora-lib/          # Clean-room open-source LIB.X reconstruction (lib.aml)
│   ├── aurora-tui/          # Virtual screen, borderless/MDI windows, 22 menus, dialogs, clipboard, raw terminal I/O
│   └── aurora-cli/          # `a64` (64-bit) binary, File Manager, interactive app, SCAN/TRAN/Desktop, Windows .rc/build.rs
├── docs/
│   ├── USER-GUIDE.md        # End-user guide
│   ├── BUILD-AND-RELEASE.md # Build, packaging, and CI/CD guide
│   └── specs/               # Full technical specifications (00–30)
├── scripts/                 # Release packaging scripts for Windows, macOS, and Linux
├── .github/workflows/       # GitHub Actions CI & automated release workflows
├── CHANGELOG.md
├── CONTRIBUTING.md
└── LICENSE                  # MIT License
```

---

## License

Copyright (c) 2026 **Matteo Baccan**

Licensed under the **MIT License** — see [LICENSE](LICENSE) for details.
Repository: [https://github.com/matteobaccan/Aurora](https://github.com/matteobaccan/Aurora)
