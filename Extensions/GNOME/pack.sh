#!/usr/bin/env bash
# Empaqueta la extensión en Builds/out/gnome/ceibo@fcireza.github.io.shell-extension.zip
set -euo pipefail
cd "$(dirname "$0")"
UUID="ceibo@fcireza.github.io"
OUT="$(cd ../.. && pwd)/Builds/out/gnome"
mkdir -p "$OUT"
if command -v gnome-extensions >/dev/null 2>&1; then
  gnome-extensions pack --force --out-dir="$OUT" \
    --schema=schemas/org.gnome.shell.extensions.ceibo.gschema.xml \
    --extra-source=lib.js --extra-source=icons --extra-source=LICENSE .
else
  ZIP="$OUT/$UUID.shell-extension.zip"
  rm -f "$ZIP"
  zip -r "$ZIP" metadata.json extension.js lib.js stylesheet.css LICENSE icons schemas -x '*.compiled' 'gschemas.compiled'
fi
echo "Listo: $OUT/$UUID.shell-extension.zip"
