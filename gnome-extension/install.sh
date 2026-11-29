#!/usr/bin/env bash
# Instala la extensión para el usuario actual.
set -euo pipefail
cd "$(dirname "$0")"
UUID="ceibo@fcireza.github.io"
DEST="$HOME/.local/share/gnome-shell/extensions/$UUID"
mkdir -p "$DEST"
cp -R metadata.json extension.js lib.js stylesheet.css icons schemas "$DEST/"
glib-compile-schemas "$DEST/schemas"
echo "Instalada en $DEST"
echo "Activala con: gnome-extensions enable $UUID"
echo "En Wayland hay que cerrar sesión y volver a entrar para que GNOME la detecte."
echo "En X11 alcanza con Alt+F2, escribir r y Enter."
