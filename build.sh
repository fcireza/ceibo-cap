#!/bin/zsh
# Builds Rec.app (menu-bar app). A real .app bundle is needed so macOS asks for
# screen/mic permissions for "Rec" instead of attributing them to Terminal.
set -euo pipefail
cd "$(dirname "$0")"
swift build -c release
APP=build/Rec.app
rm -rf "$APP"; mkdir -p "$APP/Contents/MacOS"
cp .build/release/rec "$APP/Contents/MacOS/rec"
cp Info.plist "$APP/Contents/Info.plist"
mkdir -p "$APP/Contents/Resources"
cp Resources/AppIcon.icns "$APP/Contents/Resources/AppIcon.icns"
# Release builds stamp the version (e.g. REC_VERSION=1.2.3 REC_BUILD=45).
if [ -n "${REC_VERSION:-}" ]; then
  /usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $REC_VERSION" "$APP/Contents/Info.plist"
  /usr/libexec/PlistBuddy -c "Add :CFBundleVersion string ${REC_BUILD:-$REC_VERSION}" "$APP/Contents/Info.plist"
fi
# Stable identity keeps macOS permissions across rebuilds (see scripts/setup-signing.sh).
# Without REC_SIGN_IDENTITY it falls back to ad-hoc, which re-asks for permission every build.
if [ -n "${REC_SIGN_IDENTITY:-}" ]; then
  codesign --force --sign "$REC_SIGN_IDENTITY" ${REC_KEYCHAIN:+--keychain "$REC_KEYCHAIN"} "$APP"
else
  echo "warning: ad-hoc signing; macOS will ask for permissions again after this build" >&2
  codesign --force --sign - "$APP"
fi
echo "Built $APP"
