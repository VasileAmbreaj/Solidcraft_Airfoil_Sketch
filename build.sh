#!/bin/sh
# Build the wasm component and check the package.
# Set SOLIDCRAFT_CLI if `solidcraft-cli` is not the one you want on PATH,
# for example: SOLIDCRAFT_CLI=/usr/bin/solidcraft-cli ./build.sh
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)

cd "$root/airfoil-sketch-src"
cargo build --release --target wasm32-unknown-unknown
wasm-tools component new \
  target/wasm32-unknown-unknown/release/airfoil_sketch.wasm \
  -o "$root/airfoil-sketch/airfoil-sketch.wasm"

cd "$root"
"${SOLIDCRAFT_CLI:-solidcraft-cli}" plugin check airfoil-sketch
