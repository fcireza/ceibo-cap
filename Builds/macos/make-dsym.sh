#!/bin/zsh
# Packages the debug symbols of the release binary (the app binary) as Builds/out/dist/CeiboCap-<version>.dSYM.zip.
# Run after Builds/macos/build.sh, with CEIBO_VERSION set. Symbols let a crash report be symbolicated later.
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${CEIBO_VERSION:?CEIBO_VERSION is required}"
BIN=Builds/out/macos/CeiboCap.app/Contents/MacOS/ceibo   # the shipped binary (host or universal)
[ -x "$BIN" ] || { echo "Missing $BIN: run Builds/macos/build.sh first" >&2; exit 1; }
OUT=Builds/out/macos/CeiboCap.dSYM
rm -rf "$OUT"
dsymutil "$BIN" -o "$OUT" >/dev/null
[ -d "$OUT/Contents/Resources/DWARF" ] || { echo "dsymutil produced no DWARF data" >&2; exit 1; }
mkdir -p Builds/out/dist
ditto -c -k --keepParent "$OUT" "Builds/out/dist/CeiboCap-${CEIBO_VERSION}.dSYM.zip"
echo "Builds/out/dist/CeiboCap-${CEIBO_VERSION}.dSYM.zip"
