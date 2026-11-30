#!/bin/zsh
# Packages Builds/out/macos/CeiboCap.app into Builds/out/macos/CeiboCap[-<version>].dmg: styled window with a background,
# the app and an Applications shortcut (drag to install). The volume and the app are named "Ceibo Cap".
# Run Builds/macos/build.sh first (or pass CEIBO_SIGN_IDENTITY to it) so the app inside is signed.
# Needs dmgbuild (pip); it is installed into a throwaway virtualenv when missing.
set -euo pipefail
cd "$(dirname "$0")/../.."
[ -d Builds/out/macos/CeiboCap.app ] || { echo "Builds/out/macos/CeiboCap.app not found: run Builds/macos/build.sh first" >&2; exit 1; }
TMP=$(mktemp -d); trap 'rm -rf "$TMP"' EXIT
if ! command -v dmgbuild >/dev/null; then
  python3 -m venv "$TMP/venv"
  "$TMP/venv/bin/pip" install -q "dmgbuild==1.6.5"
  export PATH="$TMP/venv/bin:$PATH"
fi
mkdir "$TMP/stage"
cp -R Builds/out/macos/CeiboCap.app "$TMP/stage/Ceibo Cap.app"
tiffutil -cat Builds/macos/dmg/background.png Builds/macos/dmg/background@2x.png -out "$TMP/background.tiff" >/dev/null
DMG="Builds/out/macos/CeiboCap${CEIBO_VERSION:+-$CEIBO_VERSION}.dmg"
rm -f "$DMG"
dmgbuild -s Builds/macos/dmg/settings.py -D app="$TMP/stage/Ceibo Cap.app" -D background="$TMP/background.tiff" "Ceibo Cap" "$DMG" >/dev/null
hdiutil verify "$DMG" >/dev/null
echo "Built $DMG ($(du -h "$DMG" | cut -f1))"
