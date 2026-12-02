#!/usr/bin/env bash
# Builds the Linux app (Source/Desktop) and packages it into Builds/out/dist/ceibo-<version>-linux-<arch>.tar.gz.
# CEIBO_VERSION sets the version in the file name (default: 0.0.0-dev).
# CEIBO_GLIBC_MAX sets the glibc baseline: the build fails if ceibo-app needs a newer GLIBC_x.y symbol.
# The release job sets it to its runner's glibc (ubuntu-22.04: 2.35); unset, the check only reports.
# Test hooks (no build): `--max-glibc` prints the highest GLIBC_x.y in `objdump -T` text read on stdin;
# `--glibc-above A B` exits 0 when version A is newer than B; `--check-glibc <binary>` runs only the gate
# (objdump from PATH). Unset baseline: a missing/failing objdump only prints a notice; set: it fails closed.
set -euo pipefail
max_glibc() {
  grep -oE 'GLIBC_[0-9]+(\.[0-9]+)+' | sed 's/^GLIBC_//' | sort -t. -k1,1n -k2,2n -k3,3n | tail -n 1 || true
}
glibc_above() {
  [ "$1" != "$2" ] && [ "$(printf '%s\n%s\n' "$1" "$2" | sort -t. -k1,1n -k2,2n -k3,3n | tail -n 1)" = "$1" ]
}
check_glibc() {
  local dump needed
  if ! dump="$(objdump -T "$1" 2>/dev/null)"; then
    if [ -n "${CEIBO_GLIBC_MAX:-}" ]; then
      echo "objdump failed or is missing; cannot enforce the GLIBC baseline ${CEIBO_GLIBC_MAX}" >&2; return 1
    fi
    echo "Notice: objdump failed or is missing; GLIBC version not reported"; return 0
  fi
  needed="$(printf '%s\n' "$dump" | max_glibc)"
  if [ -n "${CEIBO_GLIBC_MAX:-}" ]; then
    [ -n "$needed" ] || { echo "No GLIBC_x.y symbol found in ceibo-app" >&2; return 1; }
    if glibc_above "$needed" "$CEIBO_GLIBC_MAX"; then
      echo "ceibo-app needs GLIBC_${needed}, above the baseline ${CEIBO_GLIBC_MAX}" >&2; return 1
    fi
  fi
  echo "ceibo-app needs GLIBC_${needed:-?} (baseline: ${CEIBO_GLIBC_MAX:-not enforced})"
}
case "${1:-}" in
  --check-glibc)
    [ $# -ge 2 ] || { echo "usage: build.sh --check-glibc <binary>" >&2; exit 2; }
    check_glibc "$2"; exit ;;
  --max-glibc) max_glibc; exit 0 ;;
  --glibc-above)
    [ $# -ge 3 ] || { echo "usage: build.sh --glibc-above <version> <baseline>" >&2; exit 2; }
    glibc_above "$2" "$3"; exit ;;
esac
cd "$(dirname "$0")/../.."
DIST=Builds/out/dist
VERSION="${CEIBO_VERSION:-0.0.0-dev}"
[[ "$VERSION" =~ ^[0-9A-Za-z._-]+$ ]] || { echo "Invalid CEIBO_VERSION: $VERSION" >&2; exit 1; }
ARCH="$(uname -m)"
NAME="ceibo-${VERSION}-linux-${ARCH}"

( cd Source/Desktop && cargo build --release --locked -p ceibo-app )

check_glibc Source/Desktop/target/release/ceibo-app

STAGE="$(mktemp -d)"; trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$STAGE/$NAME" "$DIST"
cp Source/Desktop/target/release/ceibo-app "$STAGE/$NAME/"
# GNOME extension installer used by the Homebrew formula (installs the zip into the user's profile).
cp Extensions/GNOME/ceibo-gnome-extension "$STAGE/$NAME/"
cat > "$STAGE/$NAME/README.txt" <<TXT
Ceibo Cap ${VERSION} (Linux)

  ./ceibo-app               tray icon + Settings window (needs libwebkit2gtk-4.1
                            libayatana-appindicator and x11-utils (xprop,
                            xwininfo: window list); GNOME needs the
                            "AppIndicator" shell extension to show the icon)
  ./ceibo-app record        headless subcommands used by the GNOME extension:
  ./ceibo-app settings      record, settings [set <key> <value>], update --json

Requires ffmpeg and a PulseAudio/PipeWire-pulse session. Records on X11 only;
on Wayland it refuses to record and says so.
TXT
tar -C "$STAGE" -czf "${DIST}/${NAME}.tar.gz" "$NAME"
# Assert the package layout, not only that the binary runs.
for f in ceibo-app ceibo-gnome-extension README.txt; do
  # Sin `grep -q`: con `pipefail`, cerrar la tubería antes de tiempo hace fallar a `tar` por SIGPIPE.
  tar -tzf "${DIST}/${NAME}.tar.gz" | grep -x "${NAME}/${f}" >/dev/null || { echo "Package is missing ${f}" >&2; exit 1; }
done
# The CLI crate is gone: the tarball must not ship a separate `ceibo` binary.
if tar -tzf "${DIST}/${NAME}.tar.gz" | grep -x "${NAME}/ceibo" >/dev/null; then echo "Package must not ship a ceibo CLI" >&2; exit 1; fi
# The GNOME Shell extension ships next to the app package.
./Extensions/GNOME/pack.sh
# Same naming scheme as the other assets; `gnome-extensions install` reads the UUID from metadata.json, not from the file name.
GNOME_ZIP="${DIST}/ceibo-${VERSION}-gnome-extension.zip"
cp Builds/out/gnome/*.shell-extension.zip "$GNOME_ZIP"
for f in extension.js metadata.json LICENSE schemas/org.gnome.shell.extensions.ceibo.gschema.xml icons/ceibo-idle.svg icons/ceibo-recording.svg; do
  unzip -l "$GNOME_ZIP" | grep " ${f}$" >/dev/null || { echo "Extension zip is missing ${f}" >&2; exit 1; }
done
# Smoke test: the packaged binary runs headless and reads settings from a scratch file.
CEIBO_SETTINGS_PATH="$STAGE/settings.json" "$STAGE/$NAME/ceibo-app" settings >/dev/null
echo "Built ${DIST}/${NAME}.tar.gz"
