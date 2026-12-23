# Aurora-RS

<p align="center">
  <img src="./assets/social-preview.png" alt="Aurora-RS — Cross-platform Rust rewrite of The Aurora Editor/32" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/matteobaccan/Aurora/blob/main/LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-blue.svg" /></a>
  <img alt="Language: Rust 2024" src="https://img.shields.io/badge/rust-2024%20edition-orange.svg" />
  <img alt="Platforms: Windows | macOS | Linux" src="https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-brightgreen.svg" />
  <img alt="Zero External Dependencies" src="https://img.shields.io/badge/dependencies-0%20external%20crates-blueviolet.svg" />
</p>

**Aurora-RS** is a portable, cross-platform Rust rewrite of **The Aurora Editor/32 v3.3** (*nText Research*, 1993–1998).

Its goal is to preserve 100% of Aurora's classic workflow, feel, and extensibility on modern **Windows, macOS, and Linux** systems:
- **Interactive File Manager startup** (`aurora` with no arguments opens the classic directory browser so you can navigate folders and open files right away).
- **Full AML (Aurora Macro Language) compatibility**: parses all **147 real `.AML` files** from Aurora/32 v3.3 and runs classic macros (`MAIN.AML`, `SIEVE.AML`, `TRIMLINE.AML`, etc.).
- **100% Menu fidelity (`MENU.AML`)**: complete `EditMen` / `FmgrMen` menubars, dropdowns, submenus, shortcuts, and separators.
- **100% Color fidelity (`COLOR.AML`)**: all 74 classic VGA palette slots mapped with lossless CP437 bijection and ANSI TrueColor RGB rendering.
- **Zero external crate dependencies**: built strictly on the Rust standard library (`std`) plus minimal native terminal FFI (`kernel32.dll` on Windows, `stty` on Unix/macOS) for fast, offline-reproducible builds.

---

## Quick Start

### Launch Interactive File Manager
```bash
# Open the interactive File Manager in the current directory
aurora

# Open the File Manager in a specific directory
aurora /path/to/folder
```

### Open Files Directly for Editing
```bash
aurora README.md
aurora file1.rs file2.rs
```

### Run & Inspect AML Scripts
```bash
# Run an AML macro and print its return value
aurora --run SIEVE.AML

# Boot an Aurora/32 installation directory (loads MAIN.AML, MENU.AML, COLOR.AML, ...)
aurora --boot /path/to/aurora-aml-dir

# Parse-check a single .AML file or every .AML file in a directory tree
aurora --parse MENU.AML
aurora --parse-dir /path/to/aurora-aml-dir

# Inspect a classic COLOR.AML palette (all 74 VGA slots)
aurora --palette /path/to/COLOR.AML

# Dump a rendered ANSI TUI snapshot without entering interactive mode
aurora --render README.md
```

---

## Key Features

| Subsystem | Crate | Highlights |
|---|---|---|
| Core, Palette & CP437 | `aurora-core` | 74-slot `AuroraPalette`, lossless 256-byte CP437 table, exact VGA 16-color RGB (`VGA_RGB`), keycode mapping |
| Aurora RegExp Engine | `aurora-regex` | Full classic Aurora regex dialect (`*`/`+` lazy, `@`/`#` greedy, `[~...]` negated classes, `{...}` capture groups, `\0..\9`, reverse search, word & mark bounds) |
| Multi-Buffer Editor | `aurora-buffer` | UTF-8 / CP437 / Windows-1252 / Binary-Hex buffers, cursor stack, bookmarks, line/column/char/stream marks, block ops, unlimited undo/redo, nested folding |
| Syntax Highlighting | `aurora-syntax` | Full `SYNTAX.AML` multi-language rules, keywords, delimiters, line/block comments, numbers, symbols |
| AML Compiler & VM | `aurora-aml` | Preprocessor (`#if`, `#exec`, `include`), lexer, AST parser, object-oriented runtime VM (`object`, `event`, `key`, `menu`, `menubar`, `databuf`), verified against all 147 original `.AML` files |
| `LIB.X` Open Replacement | `aurora-lib` | Clean-room open-source reconstruction of Aurora's base object hierarchy (`prf`, `a`, `mon`, `win`, `prompt`, `edit_fmgr`, `popup`, `fmgr`, `edit`) |
| Cross-Platform TUI | `aurora-tui` | Double-buffered virtual screen, MDI window manager, authentic `MENU.AML` dropdown engine, native raw-mode terminal driver (Windows Console API + Unix/macOS `stty`) |
| CLI & Interactive App | `aurora-cli` | `aurora` executable with embedded icon & `VERSIONINFO` on Windows, interactive File Manager, editor loop, and AML runner |

---

## Documentation

- **[User Guide](docs/USER-GUIDE.md)** — CLI options, File Manager controls, Editor keybindings, marks & blocks, `MENU.AML` navigation, Aurora RegExp syntax, and color palettes.
- **[Build & Release Guide](docs/BUILD-AND-RELEASE.md)** — Building from source, running the test suite, Windows icon embedding, cross-platform release scripts, and GitHub Actions CI/CD.
- **[Technical Specifications](docs/specs/00-INDEX-AND-ROADMAP.md)** — Complete architecture, AML grammar, built-in catalog, `LIB.X` reconstruction, buffer/regex engine, TUI design, and feature checklist.
- **[Contributing](CONTRIBUTING.md)** — How to contribute, code conventions, copyright headers, and test guidelines.
- **[Changelog](CHANGELOG.md)** — Version history and release notes.

---

## Building & Testing

```bash
git clone https://github.com/matteobaccan/Aurora.git
cd Aurora

# Run the entire workspace test suite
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
│   ├── aurora-buffer/       # Multi-buffer text model, marks, block ops, undo/redo, folding
│   ├── aurora-syntax/       # Syntax highlighting engine
│   ├── aurora-aml/          # AML preprocessor, lexer, AST parser, and VM
│   ├── aurora-lib/          # Clean-room open-source LIB.X reconstruction
│   ├── aurora-tui/          # Virtual screen, MDI windows, MENU.AML engine, raw terminal I/O
│   └── aurora-cli/          # `aurora` binary, File Manager, interactive app, Windows .rc/build.rs
├── docs/
│   ├── USER-GUIDE.md        # End-user guide
│   ├── BUILD-AND-RELEASE.md # Build, packaging, and CI/CD guide
│   └── specs/               # Full technical specifications (00–07)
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
