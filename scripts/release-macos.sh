#!/usr/bin/env bash
# Copyright (c) 2026 Matteo Baccan
# https://github.com/matteobaccan/Aurora
# SPDX-License-Identifier: MIT
#
# Aurora-RS release packaging script for macOS (arm64, x64, or universal).
# Usage:
#   ./scripts/release-macos.sh
#   ./scripts/release-macos.sh --universal
#   ./scripts/release-macos.sh --target x86_64-apple-darwin --version 0.1.0 --skip-tests

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

VERSION=""
TARGET=""
UNIVERSAL=0
SKIP_TESTS=0

while [[ $# -gt 0 ]]; do
  case "$1" in
    --version)    VERSION="$2"; shift 2 ;;
    --target)     TARGET="$2"; shift 2 ;;
    --universal)  UNIVERSAL=1; shift ;;
    --skip-tests) SKIP_TESTS=1; shift ;;
    -h|--help)
      echo "Usage: $0 [--version X.Y.Z] [--target TRIPLE] [--universal] [--skip-tests]"
      exit 0
      ;;
    *) echo "Unknown option: $1" >&2; exit 1 ;;
  esac
done

if [[ -z "$VERSION" ]]; then
  VERSION="$(grep -E '^version\s*=' Cargo.toml | head -n 1 | sed -E 's/.*"([^"]+)".*/\1/')"
  VERSION="${VERSION:-0.1.0}"
fi

if [[ "$SKIP_TESTS" -eq 0 ]]; then
  echo "Running workspace test suite..."
  cargo test --workspace
fi

DIST_DIR="$REPO_ROOT/dist"
mkdir -p "$DIST_DIR"

if [[ "$UNIVERSAL" -eq 1 ]]; then
  echo "Building macOS universal binary (arm64 + x86_64)..."
  cargo build --release --target aarch64-apple-darwin -p aurora-cli
  cargo build --release --target x86_64-apple-darwin -p aurora-cli
  ARCH_LABEL="universal"
  BIN_PATH="$DIST_DIR/aurora-universal"
  lipo -create \
    "target/aarch64-apple-darwin/release/aurora" \
    "target/x86_64-apple-darwin/release/aurora" \
    -output "$BIN_PATH"
  chmod +x "$BIN_PATH"
else
  if [[ -z "$TARGET" ]]; then
    HOST_ARCH="$(uname -m)"
    if [[ "$HOST_ARCH" == "arm64" ]]; then
      TARGET="aarch64-apple-darwin"
      ARCH_LABEL="arm64"
    else
      TARGET="x86_64-apple-darwin"
      ARCH_LABEL="x64"
    fi
  else
    case "$TARGET" in
      aarch64-*) ARCH_LABEL="arm64" ;;
      x86_64-*)  ARCH_LABEL="x64" ;;
      *)         ARCH_LABEL="$TARGET" ;;
    esac
  fi
  echo "Building macOS release binary for $TARGET..."
  cargo build --release --target "$TARGET" -p aurora-cli
  BIN_PATH="target/$TARGET/release/aurora"
fi

PKG_NAME="aurora-rs-v${VERSION}-macos-${ARCH_LABEL}"
STAGE_DIR="$DIST_DIR/$PKG_NAME"
rm -rf "$STAGE_DIR"
mkdir -p "$STAGE_DIR/docs" "$STAGE_DIR/assets"

cp "$BIN_PATH" "$STAGE_DIR/aurora"
chmod +x "$STAGE_DIR/aurora"
strip -x "$STAGE_DIR/aurora" || true
[[ "$UNIVERSAL" -eq 1 ]] && rm -f "$BIN_PATH"

cp README.md LICENSE CHANGELOG.md "$STAGE_DIR/"
cp docs/USER-GUIDE.md "$STAGE_DIR/docs/"
[[ -f assets/aurora-icon.png ]] && cp assets/aurora-icon.png "$STAGE_DIR/assets/"

ARCHIVE="$DIST_DIR/${PKG_NAME}.tar.gz"
tar -C "$DIST_DIR" -czf "$ARCHIVE" "$PKG_NAME"
rm -rf "$STAGE_DIR"

HASH="$(shasum -a 256 "$ARCHIVE" | awk '{print $1}')"
echo "${HASH}  ${PKG_NAME}.tar.gz" > "$DIST_DIR/SHA256SUMS.txt"

echo ""
echo "macOS release package ready:"
echo "  Archive : $ARCHIVE"
echo "  SHA256  : $HASH"
