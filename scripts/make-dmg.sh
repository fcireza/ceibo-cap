#!/bin/zsh
# Packages build/Ceibo.app into build/Ceibo.dmg with an Applications shortcut (drag to install).
# Run ./build.sh first (or pass CEIBO_SIGN_IDENTITY to it) so the app inside is signed.
set -euo pipefail
cd "$(dirname "$0")/.."
[ -d build/Ceibo.app ] || { echo "build/Ceibo.app not found: run ./build.sh first" >&2; exit 1; }
STAGE=$(mktemp -d); trap 'rm -rf "$STAGE"' EXIT
cp -R build/Ceibo.app "$STAGE/Ceibo.app"
ln -s /Applications "$STAGE/Applications"
DMG="build/Ceibo${CEIBO_VERSION:+-$CEIBO_VERSION}.dmg"
rm -f "$DMG"
hdiutil create -volname "Ceibo" -srcfolder "$STAGE" -ov -format UDZO "$DMG" >/dev/null
hdiutil verify "$DMG" >/dev/null
echo "Built $DMG ($(du -h "$DMG" | cut -f1))"
