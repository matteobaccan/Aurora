# 01 — Aurora-RS Architecture

## 1. Design Principles

1. **Architectural fidelity to Aurora/32**: the Rust core exposes the same conceptual model as `A.EXE` (buffers, cursors, marks, bookmarks, folds, windows, AML objects, event queue) so that the extensive existing `.AML` codebase can run directly.
2. **Strict modularity (Cargo workspace)**: each subsystem is an independent crate, testable without a terminal (headless) and with well-defined boundaries.
3. **Native cross-platform support (Windows, Linux, macOS)**:
   - No direct Win32 calls in the core.
   - Paths handled via `std::path`, with an AML-compatible normalization layer (e.g., both `/` and `\` separators accepted in AML paths; consistent `getpath`/`getname`/`getext`/`qualify`).
   - Terminal abstracted via `crossterm` behind a `TerminalBackend` trait (which also enables a `MockBackend` for automated TUI testing!).
4. **Controlled modernization**:
   - **UTF-8 internal text**, with a transparent decode/re-encode layer for **CP437**, **CP850**, **Windows-1252**, **ISO-8859-1**, **UTF-16**, and byte-exact **binary/hex mode** (no corruption of arbitrary bytes).
   - **Removal of 1998 limits**: no 32,000-column limit, no DOS swap files (`aurora@1.swp`, kept as compatible no-ops for `swapfiles`/`memoptions`), no 64 KB string limit or 8,000-element array limit (while preserving semantic compatibility with AML's 32-bit types).
   - **Modern memory management**: normal files live in RAM using efficient data structures (e.g., `Vec<Line>` or rope/piece-table); optional memory-mapping / lazy loading support for very large files (> configurable threshold).

---

## 2. Cargo Workspace Layout (`D:\a\aurora-rs\`)

```text
aurora-rs/
├── Cargo.toml                  # Cargo workspace
├── docs/
│   └── specs/                  # Complete specifications (00..07)
└── crates/
    ├── aurora-core/            # Shared types: IDs (BufId, WinId, CursId, MarkId, ObjId),
    │                           # Error, Color/Attr, Encoding, LineEnding, base Config
    ├── aurora-regex/           # Aurora-dialect RegExp engine (REGEXP.DOX)
    ├── aurora-buffer/          # Multi-buffer, lines, cursors, bookmarks, marks, blocks,
    │                           # undo/redo, folding, file I/O, encoding & hex mode
    ├── aurora-syntax/          # Syntax highlighting engine (syntax/keyword)
    ├── aurora-aml/             # Preprocessor, Lexer, Parser, AST, IR/Bytecode Compiler,
    │                           # VM, Object/Inheritance system, Event Queue, Built-in Bridge
    ├── aurora-tui/             # Virtual Screen, MDI Windows, Borders, Scrollbars, Menus,
    │                           # Diff renderer, crossterm Backend, Keyboard/Mouse input
    ├── aurora-lib/             # Open reconstruction of LIB.X (pure AML + Rust hooks)
    └── aurora-cli/             # Main `aurora` binary (CLI, bootpath, runtime integration)
```

### Crate Dependency Graph

```mermaid
flowchart TD
    CLI[aurora-cli] --> AML[aurora-aml]
    CLI --> TUI[aurora-tui]
    CLI --> LIB[aurora-lib]
    LIB --> AML
    AML --> CORE[aurora-core]
    AML --> BUF[aurora-buffer]
    AML --> RE[aurora-regex]
    AML --> SYN[aurora-syntax]
    AML --> TUI
    TUI --> CORE
    TUI --> BUF
    TUI --> SYN
    BUF --> CORE
    BUF --> RE
    SYN --> CORE
    RE --> CORE
```

> Note: to avoid circular dependencies and keep `aurora-aml` headless-testable, `aurora-aml` communicates with Buffer, TUI, FS, and OS through traits (`HostEnvironment` / `EditorHost`), concretely implemented by the orchestrator in `aurora-cli` (or by mocks in unit tests).

---

## 3. Execution Model (Runtime)

In the original Aurora/32:
1. `A.EXE` initializes console and memory.
2. Loads the bytecode file `ac.x` (or the file specified via `-x`).
3. Executes the top-level code (which creates the `prf`, `a`, `mon`, `win`, `edit`, `fmgr` objects and registers menus, keys, mouse handlers, and syntax definitions).
4. Enters the event loop (`dispatch` / `process`).

In **Aurora-RS**:
- **Primary mode (direct AML + optional bytecode cache)**:
  - On startup, locates `main.aml` in `bootpath` (or the file passed via `-x`), preprocesses/parses/compiles it in memory (taking only milliseconds in Rust!), and executes it in the VM.
  - `compilemacro` can save Aurora-RS's own bytecode format (e.g., `.ax` or `.x` with its own header) for instant startups and accurate compile-error reporting (`geterror`), matching `<shift f10>` / *Recompile the Editor*.
- **`include amlfile "lib"`**:
  - In `MAIN.AML`, the line `include amlfile "lib"` loaded `LIB.X` (closed compiled binary).
  - In Aurora-RS, when `include` resolves `"lib"`, it loads our open-source implementation (`lib.aml` embedded in the binary or on disk in `aurora-lib`), defining the same objects (`a`, `mon`, `win`, `prompt`, `edit_fmgr`, `popup`, `fmgr`, `edit`) and all ~114 library functions!

---

## 4. Encoding and Character Strategy (UTF-8 + Legacy)

| Aspect | Behavior in Aurora-RS |
|---|---|
| **Internal line representation** | `LineContent`: `Utf8(String)` for text files, `Raw(Vec<u8>)` for binary/hex mode or files with non-UTF-8 bytes preserved losslessly. |
| **Auto-detection on load** | 1) If binary mode is requested (`createbbuf` / option `'b'`), loads as `Raw` with fixed record length (`binarylen`). 2) Otherwise attempts UTF-8 (with or without BOM). 3) If invalid UTF-8, falls back to the configured encoding (default **CP437** / **Windows-1252**). |
| **Legacy `.AML` / `.DOX` files** | Legacy Aurora files (`CONFIG.AML`, `TRAN.AML`, `DOC/*.DOX`) contain OEM CP437 characters (box-drawing `─`, `═`, OEM accents `Š`/`—`/`•` in `TRAN.AML`, `0xFF` markers in `.DOX`). The AML loader transparently supports both UTF-8 and CP437. |
| **TUI box-drawing** | CP437 border characters (`0xB3`..`0xDF`, shading `0xB0`..`0xB2`) are automatically mapped to the corresponding Unicode glyphs (`│`, `─`, `┌`, `┐`, `└`, `┘`, `╔`, `═`, `░`, `▒`, etc.) during TUI rendering, ensuring crisp graphics on any modern terminal! |
| **AML columns and coordinates** | In AML, rows and columns are **1-based** (`1..=N`). `actualcol`/`apparentcol` handle tab expansion and Unicode display width (`unicode-width`). |

---

## 5. Cross-Platform Compatibility (`library` and OS)

From analyzing the 148 existing `.AML` files:
- There are no calls to `machine`, `peek`, `poke`, or `addr`.
- The only `library` declarations in `EXT.AML` are:
  - `kernel32.dll :: SetConsoleTitleA` → shimmed via `crossterm::terminal::SetTitle` (works on Windows, Linux, macOS).
  - `shell32.dll :: ShellExecuteA` → shimmed via system file/URL launcher (`cmd /c start`, `xdg-open`, `open`).
- `getos` returns a consistent string (configurable or `"Linux"` / `"macOS"` / `"Win32Console"`), while the `library` statement is fully supported at the syntax level with a registry of portable shims for common APIs and optional FFI loading (`libloading`) when needed.

---

## 6. Planned Rust Dependencies (Minimal and Solid)

| External Crate | Usage |
|---|---|
| `crossterm` | Cross-platform terminal (raw mode, alternate screen, colors, keyboard, mouse, resize, window title) |
| `unicode-width` | Accurate visual width of Unicode characters in TUI cells |
| `encoding_rs` + CP437 table | UTF-8 ↔ Windows-1252 / ISO-8859 / UTF-16 / CP437 conversion |
| `arboard` *(optional, feature flag)* | System clipboard on Windows, Linux (X11/Wayland), macOS |
| `chrono` (or `time`) | Local dates/times, international formatting, timers/alarms |
| `thiserror` | Clean internal error definitions |

The core crates (`aurora-core`, `aurora-regex`, `aurora-buffer`, `aurora-syntax`, `aurora-aml`) will have **very few or zero external dependencies**, ensuring fast compile times and maximum portability.
