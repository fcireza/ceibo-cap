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
cp Resources/MenuBar*.png Resources/Watermark.png "$APP/Contents/Resources/"
# Release builds stamp the version (e.g. CEIBO_VERSION=1.2.3 CEIBO_BUILD=45).
if [ -n "${CEIBO_VERSION:-}" ]; then
  /usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $CEIBO_VERSION" "$APP/Contents/Info.plist"
  /usr/libexec/PlistBuddy -c "Add :CFBundleVersion string ${CEIBO_BUILD:-$CEIBO_VERSION}" "$APP/Contents/Info.plist"
fi
# macOS keeps the screen/audio permission by the app's designated requirement. A plain ad-hoc signature
# has one tied to the code hash, which changes on every build, so each update would ask again.
# The ad-hoc signature below carries a fixed requirement (the bundle id) instead, so every build and
# every release counts as the same app, with no certificate or secret to manage.
# A real identity (CEIBO_SIGN_IDENTITY, see scripts/setup-signing.sh) still wins when given.
BUNDLE_ID=$(/usr/libexec/PlistBuddy -c "Print :CFBundleIdentifier" "$APP/Contents/Info.plist")
if [ -n "${CEIBO_SIGN_IDENTITY:-}" ]; then
  keychain_args=()
  [ -n "${CEIBO_KEYCHAIN:-}" ] && keychain_args=(--keychain "$CEIBO_KEYCHAIN")
  codesign --force --sign "$CEIBO_SIGN_IDENTITY" "${keychain_args[@]}" "$APP"
else
  codesign --force --sign - -r="designated => identifier \"$BUNDLE_ID\"" "$APP"
fi
codesign --verify --strict "$APP"
echo "Built $APP"
