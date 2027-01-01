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

build() {
  cargo build --locked --target wasm32-unknown-unknown "$@"
}
build --package setup-worker --package demo-worker --release
build --package setup-ui --package demo-ui --profile small

# Everything that an app loads is in its own directory, so the apps share no files
# Usage: assemble <app> <directory>
assemble() {
  local wasm=target/wasm32-unknown-unknown
  mkdir -p "$2"
  cp shared/web/* "$1"/*.{html,css} "$2"
  bindgen "$wasm/small/$1_ui.wasm" ui "$2"
  bindgen "$wasm/release/$1_worker.wasm" worker "$2"
}
bindgen() {
  wasm-bindgen --target web --no-typescript --remove-name-section --out-name "$2" \
    --out-dir "$3/pkg" "$1"
}
rm -rf dist
assemble setup dist
assemble demo dist/demo
