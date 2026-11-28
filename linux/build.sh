#!/usr/bin/env bash
# Builds the Linux CLI (rust/) and packages it into dist/ceibo-<version>-linux-<arch>.tar.gz.
# CEIBO_VERSION sets the version in the file name (default: 0.0.0-dev).
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION="${CEIBO_VERSION:-0.0.0-dev}"
ARCH="$(uname -m)"
NAME="ceibo-${VERSION}-linux-${ARCH}"

( cd rust && cargo build --release --locked -p ceibo-cli )

STAGE="$(mktemp -d)"; trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$STAGE/$NAME" dist
cp rust/target/release/ceibo "$STAGE/$NAME/ceibo"
cat > "$STAGE/$NAME/README.txt" <<TXT
Ceibo ${VERSION} (Linux, command line)

Requires ffmpeg and a PulseAudio/PipeWire-pulse session. X11 capture for now
(Wayland capture through the desktop portal is planned).

  ./ceibo settings          show the saved settings
  ./ceibo record --seconds 10
  ./ceibo --help
TXT
tar -C "$STAGE" -czf "dist/${NAME}.tar.gz" "$NAME"
"$STAGE/$NAME/ceibo" version
echo "Built dist/${NAME}.tar.gz"
