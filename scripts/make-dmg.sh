#!/bin/zsh
# Packages build/Rec.app into build/Rec.dmg with an Applications shortcut (drag to install).
# Run ./build.sh first (or pass REC_SIGN_IDENTITY to it) so the app inside is signed.
set -euo pipefail
cd "$(dirname "$0")/.."
[ -d build/Rec.app ] || { echo "build/Rec.app not found: run ./build.sh first" >&2; exit 1; }
STAGE=$(mktemp -d); trap 'rm -rf "$STAGE"' EXIT
cp -R build/Rec.app "$STAGE/Rec.app"
ln -s /Applications "$STAGE/Applications"
rm -f build/Rec.dmg
hdiutil create -volname "Rec" -srcfolder "$STAGE" -ov -format UDZO build/Rec.dmg >/dev/null
hdiutil verify build/Rec.dmg >/dev/null
echo "Built build/Rec.dmg ($(du -h build/Rec.dmg | cut -f1))"
