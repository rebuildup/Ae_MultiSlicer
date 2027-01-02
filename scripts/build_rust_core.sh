#!/usr/bin/env bash
# Builds the Rust render core static library for the AE plugin hosts.
#
#   Windows (MSVC):  crates/target/release/render_ffi.lib
#   macOS (universal arm64 + x86_64):
#                    crates/target/universal/release/librender_ffi.a
#
# The Win project consumes the MSVC output via the BuildRustCore MSBuild
# target; the Mac project (.config/xcodegen.json / XcodeGen) runs this script as a
# pre-build phase. See docs/build-rust-core.md.
#
# NOTE: reviewed on Linux, not compile-verified against the AE SDK hosts
# (no Windows/macOS host in this environment).
set -euo pipefail

cd "$(dirname "$0")/.."

if ! command -v cargo >/dev/null 2>&1; then
  echo "error: cargo is not on PATH (install via https://rustup.rs)" >&2
  exit 1
fi

CORE_MANIFEST="crates/Cargo.toml"
if [ ! -f "$CORE_MANIFEST" ]; then
  echo "error: $CORE_MANIFEST not found" >&2
  exit 1
fi

if [ "$(uname -s)" = "Darwin" ]; then
  rustup target add --quiet aarch64-apple-darwin x86_64-apple-darwin
  cargo build --release --manifest-path "$CORE_MANIFEST" --target aarch64-apple-darwin
  cargo build --release --manifest-path "$CORE_MANIFEST" --target x86_64-apple-darwin
  mkdir -p crates/target/universal/release
  lipo -create \
    crates/target/aarch64-apple-darwin/release/librender_ffi.a \
    crates/target/x86_64-apple-darwin/release/librender_ffi.a \
    -output crates/target/universal/release/librender_ffi.a
  echo "built: crates/target/universal/release/librender_ffi.a (arm64 + x86_64)"
else
  cargo build --release --manifest-path "$CORE_MANIFEST"
  echo "built: crates/target/release/ (host target)"
fi
