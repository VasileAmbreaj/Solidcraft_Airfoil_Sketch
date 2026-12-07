#!/bin/sh
# Build the installable archive and check it.
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)

cd "$root/airfoil-sketch"
rm -f "$root/airfoil-sketch.zip"
zip -r "$root/airfoil-sketch.zip" plugin.json airfoil-sketch.wasm icons

cd "$root"
"${SOLIDCRAFT_CLI:-solidcraft-cli}" plugin check airfoil-sketch.zip
