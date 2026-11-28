#!/bin/zsh
# Rebuilds Resources/AppIcon.icns and the menu-bar PNGs from the brand assets.
# Regenerate the assets first with: python3 brand/gen_assets.py (needs Google Chrome).
set -euo pipefail
cd "$(dirname "$0")/.."
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
P=brand/png; I="$T/AppIcon.iconset"; mkdir -p "$I"
cp $P/app-icon-16.png "$I/icon_16x16.png";   cp $P/app-icon-32.png "$I/icon_16x16@2x.png"
cp $P/app-icon-32.png "$I/icon_32x32.png";   cp $P/app-icon-64.png "$I/icon_32x32@2x.png"
cp $P/app-icon-128.png "$I/icon_128x128.png"; cp $P/app-icon-256.png "$I/icon_128x128@2x.png"
cp $P/app-icon-256.png "$I/icon_256x256.png"; cp $P/app-icon-512.png "$I/icon_256x256@2x.png"
cp $P/app-icon-512.png "$I/icon_512x512.png"; cp $P/app-icon-1024.png "$I/icon_512x512@2x.png"
iconutil -c icns "$I" -o Resources/AppIcon.icns
cp $P/menubar-idle.png Resources/MenuBarIdle.png;           cp $P/menubar-idle@2x.png Resources/MenuBarIdle@2x.png
cp $P/menubar-recording.png Resources/MenuBarRecording.png; cp $P/menubar-recording@2x.png Resources/MenuBarRecording@2x.png
echo "Updated Resources/ from brand/png"
