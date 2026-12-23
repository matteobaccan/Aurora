# Changelog

All notable changes to **Aurora-RS** ([https://github.com/matteobaccan/Aurora](https://github.com/matteobaccan/Aurora)) are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-24

### Added
- **8-crate Rust 2024 workspace** with zero external dependencies (`aurora-core`, `aurora-regex`, `aurora-buffer`, `aurora-syntax`, `aurora-aml`, `aurora-lib`, `aurora-tui`, `aurora-cli`).
- **Complete technical specifications** in [`docs/specs/`](docs/specs/00-INDEX-AND-ROADMAP.md) covering architecture, AML grammar, ~351 built-ins, `LIB.X` reconstruction, buffer/regex engine, TUI/events, and feature checklist.
- **Interactive File Manager startup (`fmgr`)** with directory browsing, file opening, parent navigation, marking, and MDI window switching.
- **Cross-platform raw-mode terminal driver** using native Win32 Console API on Windows and `stty` on macOS/Linux.
- **100% VGA Color Fidelity**: 74-slot `AuroraPalette`, lossless 256-byte CP437 bijection, and exact 24-bit ANSI TrueColor `VGA_RGB` rendering.
- **100% Menu Fidelity**: `MENU.AML` parser and dropdown menu engine supporting both `EditMen` and `FmgrMen` menubars.
- **AML Compiler & VM**: verified parsing against all 147 original Aurora/32 `.AML` files, booting `MAIN.AML` and executing live macros (`SIEVE.AML`, `TRIMLINE.AML`).
- **Aurora RegExp Engine**: complete classic dialect (`*`/`+` lazy, `@`/`#` greedy, `[~...]` negated class, `{...}` capture tags, reverse search, word & mark bounds).
- **Multi-Buffer Editing Engine**: UTF-8 / CP437 / Windows-1252 / Binary-Hex buffers, cursor stacks, bookmarks, line/column/char/stream marks, block operations, unlimited undo/redo, and nested folding.
- **Application Branding & Packaging**:
  - High-resolution application icon (`assets/aurora-icon.png` and multi-size `assets/aurora.ico`) embedded directly into `aurora.exe` via `build.rs` + `aurora.rc`.
  - GitHub Social Preview banner (`assets/social-preview.png`, `1280×640`).
  - Release packaging scripts for Windows (`scripts/release-windows.ps1`), macOS (`scripts/release-macos.sh`), and Linux (`scripts/release-linux.sh`), plus GitHub Actions CI and Release workflows.
  - MIT License and complete English documentation (`README.md`, `docs/USER-GUIDE.md`, `docs/BUILD-AND-RELEASE.md`, `CONTRIBUTING.md`).
