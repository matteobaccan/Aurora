#!/usr/bin/env bash
# Copyright (c) 2026 Matteo Baccan
# https://github.com/matteobaccan/Aurora
# SPDX-License-Identifier: MIT
#
# Aurora-RS release packaging script for Linux (x86_64 / aarch64).
# Includes stripped binary, PNG icon, FreeDesktop .desktop entry, docs, and SHA256SUMS.txt.
# Usage:
#   ./scripts/release-linux.sh
#   ./scripts/release-linux.sh --target x86_64-unknown-linux-gnu --version 0.1.0

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

VERSION=""
TARGET=""
SKIP_TESTS=0

while [[ $# -gt 0 ]]; do
  case "$1" in
    --version)    VERSION="$2"; shift 2 ;;
    --target)     TARGET="$2"; shift 2 ;;
    --skip-tests) SKIP_TESTS=1; shift ;;
    -h|--help)
      echo "Usage: $0 [--version X.Y.Z] [--target TRIPLE] [--skip-tests]"
      exit 0
      ;;
    *) echo "Unknown option: $1" >&2; exit 1 ;;
  esac
done

if [[ -z "$VERSION" ]]; then
  VERSION="$(grep -E '^version\s*=' Cargo.toml | head -n 1 | sed -E 's/.*"([^"]+)".*/\1/')"
  VERSION="${VERSION:-0.1.0}"
fi

if [[ -z "$TARGET" ]]; then
  HOST_ARCH="$(uname -m)"
  case "$HOST_ARCH" in
    x86_64)        TARGET="x86_64-unknown-linux-gnu"; ARCH_LABEL="x86_64" ;;
    aarch64|arm64) TARGET="aarch64-unknown-linux-gnu"; ARCH_LABEL="aarch64" ;;
    *)             TARGET="${HOST_ARCH}-unknown-linux-gnu"; ARCH_LABEL="$HOST_ARCH" ;;
  esac
else
  case "$TARGET" in
    x86_64-*)  ARCH_LABEL="x86_64" ;;
    aarch64-*) ARCH_LABEL="aarch64" ;;
    *)         ARCH_LABEL="$TARGET" ;;
  esac
fi

if [[ "$SKIP_TESTS" -eq 0 ]]; then
  echo "Running workspace test suite..."
  cargo test --workspace
fi

echo "Building Linux release binary for $TARGET..."
cargo build --release --target "$TARGET" -p aurora-cli

BIN_PATH="target/$TARGET/release/aurora"
[[ -f "$BIN_PATH" ]] || BIN_PATH="target/release/aurora"

PKG_NAME="aurora-rs-v${VERSION}-linux-${ARCH_LABEL}"
DIST_DIR="$REPO_ROOT/dist"
STAGE_DIR="$DIST_DIR/$PKG_NAME"
rm -rf "$STAGE_DIR"
mkdir -p "$STAGE_DIR/docs" "$STAGE_DIR/share/icons" "$STAGE_DIR/share/applications"

cp "$BIN_PATH" "$STAGE_DIR/aurora"
chmod +x "$STAGE_DIR/aurora"
command -v strip >/dev/null 2>&1 && strip "$STAGE_DIR/aurora" || true

cp README.md LICENSE CHANGELOG.md "$STAGE_DIR/"
cp docs/USER-GUIDE.md "$STAGE_DIR/docs/"
if [[ -f assets/aurora-icon.png ]]; then
  cp assets/aurora-icon.png "$STAGE_DIR/share/icons/aurora.png"
fi

cat > "$STAGE_DIR/share/applications/aurora-rs.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=Aurora-RS
Comment=Cross-platform Rust rewrite of The Aurora Editor/32
Exec=aurora %F
Icon=aurora
Terminal=true
Categories=Utility;TextEditor;Development;
EOF

ARCHIVE="$DIST_DIR/${PKG_NAME}.tar.gz"
tar -C "$DIST_DIR" -czf "$ARCHIVE" "$PKG_NAME"
rm -rf "$STAGE_DIR"

HASH="$(sha256sum "$ARCHIVE" | awk '{print $1}')"
echo "${HASH}  ${PKG_NAME}.tar.gz" > "$DIST_DIR/SHA256SUMS.txt"

echo ""
echo "Linux release package ready:"
echo "  Archive : $ARCHIVE"
echo "  SHA256  : $HASH"
