#!/usr/bin/env bash
# Builds the web version into dist/web. Needs the wasm32-unknown-unknown target
# and a wasm-bindgen program of the version in Cargo.lock.
set -euo pipefail
cd "$(dirname "$0")/.."
# Keeps the list of processor features that wasm-bindgen reads.
export CARGO_PROFILE_RELEASE_STRIP=debuginfo
cargo build --release --locked --target wasm32-unknown-unknown --bin hexawrite
mkdir -p dist/web
wasm-bindgen --target web --no-typescript --remove-name-section --out-dir dist/web "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/hexawrite.wasm"
cp web/index.html assets/icon.png dist/web/
ls -l dist/web
