#!/usr/bin/env bash
# Builds the static site into dist/.
#
# ETEBASE_SERVER_URL (optional) overrides the server that the forms suggest.
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(sed -n '/^name = "wasm-bindgen"$/{n;s/version = "\(.*\)"/\1/p}' Cargo.lock)
if [[ "$(wasm-bindgen --version 2>/dev/null || true)" != "wasm-bindgen $version" ]]; then
  cargo install wasm-bindgen-cli --version "$version" --locked
fi

cargo build --locked --target wasm32-unknown-unknown --package worker --release
cargo build --locked --target wasm32-unknown-unknown --package ui --profile small

rm -rf dist
cp -r web dist
for wasm in release/worker small/ui; do
  wasm-bindgen --target web --no-typescript --remove-name-section --out-dir dist/pkg \
    "target/wasm32-unknown-unknown/$wasm.wasm"
done
