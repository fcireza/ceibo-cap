#!/bin/zsh
# Packages the debug symbols of the release binary (.build/release/ceibo) as dist/CeiboCap-<version>.dSYM.zip.
# Run after ./build.sh, with CEIBO_VERSION set. Symbols let a crash report be symbolicated later.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${CEIBO_VERSION:?CEIBO_VERSION is required}"
BIN=build/CeiboCap.app/Contents/MacOS/ceibo   # the shipped binary (host or universal)
[ -x "$BIN" ] || { echo "Missing $BIN: run ./build.sh first" >&2; exit 1; }
OUT=build/CeiboCap.dSYM
rm -rf "$OUT"
dsymutil "$BIN" -o "$OUT" >/dev/null
[ -d "$OUT/Contents/Resources/DWARF" ] || { echo "dsymutil produced no DWARF data" >&2; exit 1; }
mkdir -p dist
ditto -c -k --keepParent "$OUT" "dist/CeiboCap-${CEIBO_VERSION}.dSYM.zip"
echo "dist/CeiboCap-${CEIBO_VERSION}.dSYM.zip"
