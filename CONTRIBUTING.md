# Contributing to Aurora-RS

Thank you for your interest in contributing to **Aurora-RS** ([https://github.com/matteobaccan/Aurora](https://github.com/matteobaccan/Aurora))!

## Design Principles

1. **100% Fidelity to Aurora/32**: Classic menus (`MENU.AML`), 74-slot VGA color palettes (`COLOR.AML`), AML language semantics, and keybindings must remain faithful to The Aurora Editor/32 v3.3.
2. **Cross-Platform Portability**: Every feature must build and pass tests on Windows, macOS, and Linux.
3. **Minimal Dependencies**: The workspace currently uses **zero external crates** (pure Rust `std` + minimal OS terminal FFI). Please discuss before introducing any third-party dependency.
4. **Comprehensive Tests**: Every new feature or bug fix must include unit and/or integration tests.

## Source File Header

All new `.rs` and `.aml` source files must include the standard project copyright header:

```rust
// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT
```

## Development Workflow

1. Fork [https://github.com/matteobaccan/Aurora](https://github.com/matteobaccan/Aurora) and create a feature branch (`git checkout -b feat/my-feature`).
2. Read the relevant specification in [`docs/specs/`](docs/specs/00-INDEX-AND-ROADMAP.md).
3. Implement your changes and add thorough tests.
4. Verify everything passes locally:
   ```bash
   cargo test --workspace
   cargo build --release -p aurora-cli
   ```
5. Open a Pull Request targeting `main` with a clear description of your changes and test coverage.

## License

By contributing to Aurora-RS, you agree that your contributions will be licensed under the **MIT License** (see [LICENSE](LICENSE)).
