#!/bin/zsh
# Rebuilds Source/macOS/Resources/AppIcon.icns, the menu-bar PNGs and Watermark.png from the brand assets.
# Regenerate the assets first with: python3 brand/gen_assets.py (needs Google Chrome).
set -euo pipefail
cd "$(dirname "$0")/../.."
CHROME="${CHROME:-/Applications/Google Chrome.app/Contents/MacOS/Google Chrome}"
[ -x "$CHROME" ] || { echo "Google Chrome not found at $CHROME (set CHROME=/path/to/chrome); needed to render Source/macOS/Resources/Watermark.png" >&2; exit 1; }
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
P=brand/png; I="$T/AppIcon.iconset"; mkdir -p "$I"
cp $P/app-icon-16.png "$I/icon_16x16.png";   cp $P/app-icon-32.png "$I/icon_16x16@2x.png"
cp $P/app-icon-32.png "$I/icon_32x32.png";   cp $P/app-icon-64.png "$I/icon_32x32@2x.png"
cp $P/app-icon-128.png "$I/icon_128x128.png"; cp $P/app-icon-256.png "$I/icon_128x128@2x.png"
cp $P/app-icon-256.png "$I/icon_256x256.png"; cp $P/app-icon-512.png "$I/icon_256x256@2x.png"
cp $P/app-icon-512.png "$I/icon_512x512.png"; cp $P/app-icon-1024.png "$I/icon_512x512@2x.png"
iconutil -c icns "$I" -o Source/macOS/Resources/AppIcon.icns
cp $P/menubar-idle.png Source/macOS/Resources/MenuBarIdle.png;           cp $P/menubar-idle@2x.png Source/macOS/Resources/MenuBarIdle@2x.png
cp $P/menubar-recording.png Source/macOS/Resources/MenuBarRecording.png; cp $P/menubar-recording@2x.png Source/macOS/Resources/MenuBarRecording@2x.png
# Settings watermark: brand/svg/mark-color.svg rendered at 512 px on a transparent background.
printf '<html><body style="margin:0;background:transparent"><img src="file://%s/brand/svg/mark-color.svg" style="width:512px;height:512px;display:block"></body></html>' "$PWD" > "$T/w.html"
if ! "$CHROME" --headless=new --disable-gpu --default-background-color=00000000 --hide-scrollbars --window-size=512,512 --screenshot="$T/Watermark.png" "file://$T/w.html" >"$T/chrome.log" 2>&1; then
    cat "$T/chrome.log" >&2; echo "Chrome failed to render the watermark" >&2; exit 1
fi
# A valid 512 x 512 PNG, not just a non-empty file.
file "$T/Watermark.png" | grep -q "PNG image data, 512 x 512" || { cat "$T/chrome.log" >&2; echo "Chrome did not produce a 512 x 512 PNG for the watermark" >&2; exit 1; }
mv "$T/Watermark.png" Source/macOS/Resources/Watermark.png
echo "Updated Source/macOS/Resources/ from brand/png"
