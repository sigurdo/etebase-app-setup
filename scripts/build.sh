#!/usr/bin/env bash
# Builds the static site into dist/.
#
# ETEBASE_SERVER_URL (optional) overrides the server that the login form suggests.
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(sed -n '/^name = "wasm-bindgen"$/{n;s/version = "\(.*\)"/\1/p}' Cargo.lock)
if [[ "$(wasm-bindgen --version 2>/dev/null || true)" != "wasm-bindgen $version" ]]; then
  cargo install wasm-bindgen-cli --version "$version" --locked
fi

cargo build --release --locked --target wasm32-unknown-unknown

rm -rf dist
cp -r web dist
wasm-bindgen --target web --no-typescript --out-dir dist/pkg \
  target/wasm32-unknown-unknown/release/etebase_pastebin.wasm

if [[ -n "${ETEBASE_SERVER_URL:-}" ]]; then
  node -e 'console.log(`export const defaultServerUrl = ${JSON.stringify(process.argv[1])};`)' \
    "$ETEBASE_SERVER_URL" > dist/config.js
fi
