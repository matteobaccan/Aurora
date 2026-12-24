# Build & Release Guide

Instructions for building, testing, embedding the Windows icon, and creating release packages for **Aurora-RS** ([https://github.com/matteobaccan/Aurora](https://github.com/matteobaccan/Aurora)) on **Windows, macOS, and Linux**.

---

## 1. Prerequisites

- **Rust toolchain** (Edition 2024, `rustc` >= 1.85 and `cargo`) — install via [rustup.rs](https://rustup.rs/).
- **Zero external crate dependencies**: `Cargo.toml` requires no crates from crates.io, so offline builds work out of the box.

### Platform-Specific Build Tools

- **Windows**: Visual Studio 2022 (Desktop development with C++ / MSVC Build Tools) and Windows 10/11 SDK (provides `link.exe` and `rc.exe` for embedding `assets/aurora.ico` and `VERSIONINFO`).
- **macOS**: Xcode Command Line Tools (`xcode-select --install`). For universal binaries, add both Rust targets:
  ```bash
  rustup target add aarch64-apple-darwin x86_64-apple-darwin
  ```
- **Linux**: Standard C linker (`cc` / `gcc` or `clang`) and `tar`/`gzip`.

---

## 2. Building & Testing Locally

```bash
# Run the full workspace test suite across all 8 crates (40 tests)
cargo test --workspace

# Build debug binary
cargo build -p aurora-cli

# Build optimized release binary
cargo build --release -p aurora-cli
```

The resulting executable is:
- Windows: `target/release/aurora.exe`
- macOS / Linux: `target/release/aurora`

### Note on Windows `link.exe` Collision

If GNU Coreutils (`C:\Program Files\coreutils\bin\link.exe`) appears before MSVC `link.exe` in your `PATH`, Cargo may fail with `Usage: link FILE1 FILE2`. Either run from a **Developer PowerShell for VS 2022**, use `.\scripts\release-windows.ps1` (which detects MSVC & Windows SDK automatically), or prepend the MSVC bin directory to `PATH`:

```powershell
$msvc = "C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Tools\MSVC\14.44.35207"
$sdkLib = "C:\Program Files (x86)\Windows Kits\10\Lib\10.0.26100.0"
$sdkBin = "C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64"
$env:PATH = "$msvc\bin\Hostx64\x64;$sdkBin;" + $env:PATH
$env:LIB  = "$msvc\lib\x64;$sdkLib\um\x64;$sdkLib\ucrt\x64"
```

---

## 3. Application Icon & Windows Resource Embedding

Application icons live in [`assets/`](../assets/):
- [`assets/aurora-icon.png`](../assets/aurora-icon.png) — 512×512 PNG application icon (used on Linux `.desktop` packages and docs).
- [`assets/aurora.ico`](../assets/aurora.ico) — Multi-resolution Windows icon (`16×16`, `32×32`, `48×48`, `64×64`, `256×256`).
- [`assets/social-preview.png`](../assets/social-preview.png) — 1280×640 GitHub Social Preview banner.

On Windows targets, [`crates/aurora-cli/build.rs`](../crates/aurora-cli/build.rs) automatically:
1. Locates `rc.exe` via `$RC_EXE`, `PATH`, or `C:\Program Files (x86)\Windows Kits\10\bin\*\x64\rc.exe`.
2. Compiles [`crates/aurora-cli/aurora.rc`](../crates/aurora-cli/aurora.rc) into `aurora.res`.
3. Links `aurora.res` directly into `aurora.exe` via `cargo:rustc-link-arg-bin=aurora=...`, embedding both the icon (ID `1`) and `VERSIONINFO` metadata (`ProductName`, `CompanyName`, `FileVersion`, `LegalCopyright`, repository URL).

On macOS and Linux, `build.rs` exits cleanly as a no-op with zero extra dependencies.

---

## 4. Cross-Platform Release Scripts

All release scripts run the test suite (unless skipped), build a stripped/optimized release binary, bundle documentation and license files, output archives into `dist/`, and generate `SHA256SUMS.txt`.

### Windows (`scripts/release-windows.ps1`)
```powershell
# Default x64 Windows release
.\scripts\release-windows.ps1

# Optional custom version / target / skip tests
.\scripts\release-windows.ps1 -Version "0.2.0" -Target "x86_64-pc-windows-msvc"
.\scripts\release-windows.ps1 -Target "aarch64-pc-windows-msvc"
```
Produces:
- `dist/aurora-rs-v<version>-windows-x64.zip`
- `dist/SHA256SUMS.txt`
- Also synchronizes `target/release/aurora.exe` with the freshly built release binary.

### macOS (`scripts/release-macos.sh`)
```bash
chmod +x scripts/release-macos.sh

# Native architecture (arm64 on Apple Silicon, x64 on Intel)
./scripts/release-macos.sh

# Universal macOS binary (arm64 + x86_64 combined via lipo)
./scripts/release-macos.sh --universal
```
Produces:
- `dist/aurora-rs-v<version>-macos-<arch|universal>.tar.gz`
- `dist/SHA256SUMS.txt`

### Linux (`scripts/release-linux.sh`)
```bash
chmod +x scripts/release-linux.sh

# Native Linux release (x86_64 or aarch64)
./scripts/release-linux.sh

# Explicit target
./scripts/release-linux.sh --target x86_64-unknown-linux-gnu
```
Produces:
- `dist/aurora-rs-v<version>-linux-<arch>.tar.gz` (includes stripped `aurora` binary, `aurora.png`, `aurora-rs.desktop` FreeDesktop entry, docs, and `LICENSE`)
- `dist/SHA256SUMS.txt`

---

## 5. GitHub Actions CI, Automated Releases & Website

Three workflows (modeled after [matteobaccan/SocialCount](https://github.com/matteobaccan/SocialCount)) are pre-configured in `.github/workflows/`:

1. **[`.github/workflows/build.yml`](../.github/workflows/build.yml)** — Continuous Integration on every push to `main`, pull request, and manual `workflow_dispatch`:
   - Runs across **Windows (`windows-latest`)**, **Linux (`ubuntu-22.04`)**, and **macOS (`macos-15`)** with `Swatinem/rust-cache@v2`.
   - Enforces `cargo clippy --workspace --all-targets -- -D warnings` on Windows.
   - Runs `cargo test --workspace` and builds `cargo build --release -p aurora-cli`.
   - Uploads compiled release binaries as GitHub Actions artifacts (14-day retention).
2. **[`.github/workflows/release.yml`](../.github/workflows/release.yml)** — Three-stage (`prepare` → `build` → `publish`) cross-platform release pipeline:
   - **Fully automatic on `main`**: whenever `version` in `Cargo.toml` is bumped to a new version (e.g., `0.2.0` → `0.3.0`) and pushed to `main`, `prepare` automatically creates and pushes tag `vX.Y.Z` and triggers `build` + `publish` (if the tag already exists, `build` and `publish` are skipped cleanly).
   - Also supports manual **Actions → Release → Run workflow** (rebuilds/republishes an existing tag or creates one from `Cargo.toml`) and direct tag pushes (`git tag -a v0.2.0 -m "Release v0.2.0" && git push origin v0.2.0`).
   - Builds and packages release archives for **Windows x64** (`.zip`), **Linux x64** (`.tar.gz`), **macOS Apple Silicon arm64** (`.tar.gz`), and **macOS Intel x64** (`.tar.gz`).
   - Generates a consolidated `SHA256SUMS.txt` and publishes a GitHub Release on [https://github.com/matteobaccan/Aurora/releases](https://github.com/matteobaccan/Aurora/releases) with a formatted Downloads table.
3. **[`.github/workflows/pages.yml`](../.github/workflows/pages.yml)** — Publishes the project website ([`docs/index.html`](index.html) and `docs/assets/`) to **GitHub Pages** at [https://matteobaccan.github.io/Aurora/](https://matteobaccan.github.io/Aurora/) on pushes touching `docs/**` (or manually via `workflow_dispatch`).
   - One-time repository setup: open **Settings → Pages → Build and deployment → Source** and select **GitHub Actions**.

---

## 6. Uploading the GitHub Social Preview

To activate the social preview banner on GitHub:
1. Open **Settings → General → Social preview** in [https://github.com/matteobaccan/Aurora](https://github.com/matteobaccan/Aurora).
2. Click **Edit → Upload an image...** and select [`assets/social-preview.png`](../assets/social-preview.png) (`1280×640` PNG).
