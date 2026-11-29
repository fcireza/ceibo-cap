#!/bin/zsh
# Packages build/CeiboCap.app into build/CeiboCap.dmg with an Applications shortcut (drag to install).
# Run ./build.sh first (or pass CEIBO_SIGN_IDENTITY to it) so the app inside is signed.
set -euo pipefail
cd "$(dirname "$0")/.."
[ -d build/CeiboCap.app ] || { echo "build/CeiboCap.app not found: run ./build.sh first" >&2; exit 1; }
STAGE=$(mktemp -d); trap 'rm -rf "$STAGE"' EXIT
cp -R build/CeiboCap.app "$STAGE/CeiboCap.app"
ln -s /Applications "$STAGE/Applications"
DMG="build/CeiboCap${CEIBO_VERSION:+-$CEIBO_VERSION}.dmg"
rm -f "$DMG"
hdiutil create -volname "Ceibo Cap" -srcfolder "$STAGE" -ov -format UDZO "$DMG" >/dev/null
hdiutil verify "$DMG" >/dev/null
echo "Built $DMG ($(du -h "$DMG" | cut -f1))"
