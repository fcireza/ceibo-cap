#!/usr/bin/env bash
# Builds the Linux CLI (rust/) and packages it into dist/ceibo-<version>-linux-<arch>.tar.gz.
# CEIBO_VERSION sets the version in the file name (default: 0.0.0-dev).
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION="${CEIBO_VERSION:-0.0.0-dev}"
[[ "$VERSION" =~ ^[0-9A-Za-z._-]+$ ]] || { echo "Invalid CEIBO_VERSION: $VERSION" >&2; exit 1; }
ARCH="$(uname -m)"
NAME="ceibo-${VERSION}-linux-${ARCH}"

( cd rust && cargo build --release --locked -p ceibo-cli -p ceibo-app )

STAGE="$(mktemp -d)"; trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$STAGE/$NAME" dist
cp rust/target/release/ceibo rust/target/release/ceibo-app "$STAGE/$NAME/"
cat > "$STAGE/$NAME/README.txt" <<TXT
Ceibo ${VERSION} (Linux)

  ./ceibo-app               tray icon + Settings window (needs libwebkit2gtk-4.1
                            and libayatana-appindicator; GNOME needs the
                            "AppIndicator" shell extension to show the icon)
  ./ceibo                   command line: settings, record, dry-run

Requires ffmpeg and a PulseAudio/PipeWire-pulse session. X11 capture for now
(Wayland capture through the desktop portal is planned).
TXT
tar -C "$STAGE" -czf "dist/${NAME}.tar.gz" "$NAME"
# The GNOME Shell extension ships next to the CLI package.
./gnome-extension/pack.sh
cp gnome-extension/dist/*.shell-extension.zip dist/
"$STAGE/$NAME/ceibo" version
echo "Built dist/${NAME}.tar.gz"
