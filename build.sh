#!/bin/zsh
# Builds CeiboCap.app (menu-bar app). A real .app bundle is needed so macOS asks for
# screen/mic permissions for "Ceibo Cap" instead of attributing them to Terminal.
set -euo pipefail
cd "$(dirname "$0")"
swift build -c release
APP=build/CeiboCap.app
rm -rf "$APP"; mkdir -p "$APP/Contents/MacOS"
cp .build/release/ceibo "$APP/Contents/MacOS/ceibo"
cp Info.plist "$APP/Contents/Info.plist"
mkdir -p "$APP/Contents/Resources"
cp Resources/AppIcon.icns "$APP/Contents/Resources/AppIcon.icns"
cp Resources/MenuBar*.png "$APP/Contents/Resources/"
# Release builds stamp the version (e.g. CEIBO_VERSION=1.2.3 CEIBO_BUILD=45).
if [ -n "${CEIBO_VERSION:-}" ]; then
  /usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $CEIBO_VERSION" "$APP/Contents/Info.plist"
  /usr/libexec/PlistBuddy -c "Add :CFBundleVersion string ${CEIBO_BUILD:-$CEIBO_VERSION}" "$APP/Contents/Info.plist"
fi
# Stable identity keeps macOS permissions across rebuilds (see scripts/setup-signing.sh).
# Without CEIBO_SIGN_IDENTITY it falls back to ad-hoc, which re-asks for permission every build.
if [ -n "${CEIBO_SIGN_IDENTITY:-}" ]; then
  keychain_args=()
  [ -n "${CEIBO_KEYCHAIN:-}" ] && keychain_args=(--keychain "$CEIBO_KEYCHAIN")
  codesign --force --sign "$CEIBO_SIGN_IDENTITY" "${keychain_args[@]}" "$APP"
else
  echo "warning: ad-hoc signing; macOS will ask for permissions again after this build" >&2
  codesign --force --sign - "$APP"
fi
echo "Built $APP"
