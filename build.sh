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
codesign --force --sign - "$APP"
echo "Built $APP"
