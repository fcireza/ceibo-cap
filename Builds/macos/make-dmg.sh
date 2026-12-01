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
# Finder only uses the @2x representation when it is 144 dpi (a PNG is 72): set it on copies, never on the repo files.
cp Builds/macos/dmg/background.png "$TMP/bg.png"; cp Builds/macos/dmg/background@2x.png "$TMP/bg@2x.png"
sips -s dpiWidth 72 -s dpiHeight 72 "$TMP/bg.png" >/dev/null
sips -s dpiWidth 144 -s dpiHeight 144 "$TMP/bg@2x.png" >/dev/null
tiffutil -cat "$TMP/bg.png" "$TMP/bg@2x.png" -out "$TMP/background.tiff" >/dev/null
# Guard: Finder needs a 144 dpi @2x representation inside the TIFF (tiffutil prints "Resolution: 144, 144").
tiffutil -info "$TMP/background.tiff" 2>&1 | grep -q 'Resolution: 144, 144' || { echo "background.tiff: @2x is not 144 dpi" >&2; exit 1; }
DMG="Builds/out/macos/CeiboCap${CEIBO_VERSION:+-$CEIBO_VERSION}.dmg"
rm -f "$DMG"
dmgbuild -s Builds/macos/dmg/settings.py -D app="$TMP/stage/Ceibo Cap.app" -D background="$TMP/background.tiff" "Ceibo Cap" "$DMG" >/dev/null
hdiutil verify "$DMG" >/dev/null
echo "Built $DMG ($(du -h "$DMG" | cut -f1))"
