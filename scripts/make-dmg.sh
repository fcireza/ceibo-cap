#!/bin/zsh
# Packages build/Rec.app into build/Rec.dmg with an Applications shortcut (drag to install).
# Run ./build.sh first (or pass REC_SIGN_IDENTITY to it) so the app inside is signed.
set -euo pipefail
cd "$(dirname "$0")/.."
[ -d build/Rec.app ] || { echo "build/Rec.app not found: run ./build.sh first" >&2; exit 1; }
STAGE=$(mktemp -d); trap 'rm -rf "$STAGE"' EXIT
cp -R build/Rec.app "$STAGE/Rec.app"
ln -s /Applications "$STAGE/Applications"
DMG="build/Rec${REC_VERSION:+-$REC_VERSION}.dmg"
rm -f "$DMG"
hdiutil create -volname "Rec" -srcfolder "$STAGE" -ov -format UDZO "$DMG" >/dev/null
hdiutil verify "$DMG" >/dev/null
echo "Built $DMG ($(du -h "$DMG" | cut -f1))"
