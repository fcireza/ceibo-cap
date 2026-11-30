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
Ceibo Cap ${VERSION} (Linux)

  ./ceibo-app               tray icon + Settings window (needs libwebkit2gtk-4.1
                            and libayatana-appindicator; GNOME needs the
                            "AppIndicator" shell extension to show the icon)
  ./ceibo                   command line: settings, record, dry-run

Requires ffmpeg and a PulseAudio/PipeWire-pulse session. X11 capture for now
(Wayland capture through the desktop portal is planned).
TXT
tar -C "$STAGE" -czf "dist/${NAME}.tar.gz" "$NAME"
# Assert the package layout, not only that the binary runs.
for f in ceibo ceibo-app README.txt; do
  # Sin `grep -q`: con `pipefail`, cerrar la tubería antes de tiempo hace fallar a `tar` por SIGPIPE.
  tar -tzf "dist/${NAME}.tar.gz" | grep -x "${NAME}/${f}" >/dev/null || { echo "Package is missing ${f}" >&2; exit 1; }
done
# The GNOME Shell extension ships next to the CLI package.
./gnome-extension/pack.sh
# Same naming scheme as the other assets; `gnome-extensions install` reads the UUID from metadata.json, not from the file name.
GNOME_ZIP="dist/ceibo-${VERSION}-gnome-extension.zip"
cp gnome-extension/dist/*.shell-extension.zip "$GNOME_ZIP"
for f in extension.js metadata.json schemas/org.gnome.shell.extensions.ceibo.gschema.xml icons/ceibo-idle.svg icons/ceibo-recording.svg; do
  unzip -l "$GNOME_ZIP" | grep " ${f}$" >/dev/null || { echo "Extension zip is missing ${f}" >&2; exit 1; }
done
"$STAGE/$NAME/ceibo" version
echo "Built dist/${NAME}.tar.gz"
