#!/usr/bin/env bash
# Tests ceibo-gnome-extension with a stubbed `gnome-extensions` on an isolated PATH (no GNOME, no host PATH).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
helper="$here/ceibo-gnome-extension"
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
fail() { echo "FAIL: $*" >&2; exit 1; }
[ -f "$helper" ] || fail "helper missing: $helper"
uuid="ceibo@fcireza.github.io"

# tools/: only what the helper and the stub need. stub/: tools + gnome-extensions.
mkdir -p "$tmp/tools" "$tmp/stub" "$tmp/home"
for t in bash sh dirname readlink; do
  p="$(command -v "$t")" || fail "host lacks $t"
  ln -s "$p" "$tmp/tools/$t"; ln -s "$p" "$tmp/stub/$t"
done
cat > "$tmp/stub/gnome-extensions" <<'SH'
#!/bin/sh
echo "$*" >> "$STUB_LOG"
[ "$1" = enable ] && [ -n "${STUB_ENABLE_FAIL:-}" ] && exit 1
exit 0
SH
chmod +x "$tmp/stub/gnome-extensions"
# gsettings stub: `get` prints $STUB_GS_VALUE (GVariant, default ''); `set` is logged; STUB_GS_FAIL fails it.
cat > "$tmp/stub/gsettings" <<'SH'
#!/bin/sh
echo "$*" >> "$STUB_GS_LOG"
case " $* " in
  *" get "*) printf '%s\n' "${STUB_GS_VALUE:-''}" ;;
  *" set "*) [ -n "${STUB_GS_FAIL:-}" ] && { echo "No such schema" >&2; exit 1; } ;;
esac
exit 0
SH
chmod +x "$tmp/stub/gsettings"
# nogs/: stub without gsettings.
mkdir -p "$tmp/nogs"
for t in bash sh dirname readlink gnome-extensions; do ln -s "$tmp/stub/$t" "$tmp/nogs/$t"; done

# run <path> <desktop> <session> <script> [VAR=value...] -> sets out, rc; resets the stub log.
run() {
  local path="$1" desktop="$2" session="$3" script="$4"; shift 4
  : > "$tmp/log"; : > "$tmp/gslog"
  set +e
  out="$(env -i HOME="$tmp/home" PATH="$path" XDG_CURRENT_DESKTOP="$desktop" XDG_SESSION_TYPE="$session" \
    STUB_LOG="$tmp/log" STUB_GS_LOG="$tmp/gslog" "$@" "$tmp/tools/bash" "$script" 2>&1)"
  rc=$?; set -e
}
has() { case "$out" in *"$1"*) ;; *) fail "${2}: wanted '$1' in: $out" ;; esac; }
calls_for() { printf 'install --force %s\nenable %s' "$1" "$uuid"; }

echo zip > "$tmp/ext.zip"
Z="CEIBO_GNOME_EXTENSION_ZIP=$tmp/ext.zip"

# Non-GNOME desktop: polite, exit 0, no gnome-extensions call, nothing written in HOME.
run "$tmp/stub" KDE x11 "$helper" "$Z"
[ "$rc" -eq 0 ] || fail "non-GNOME exit $rc"
has "not a GNOME session" "non-GNOME"
[ ! -s "$tmp/log" ] || fail "non-GNOME called gnome-extensions"
[ -z "$(ls -A "$tmp/home")" ] || fail "helper wrote in HOME"

# GNOME without gnome-extensions (isolated PATH, no host dirs): polite, exit 0.
run "$tmp/tools" ubuntu:GNOME x11 "$helper" "$Z"
[ "$rc" -eq 0 ] || fail "missing tool exit $rc: $out"
has "not found" "missing tool"

# GNOME on X11: install --force then enable, in that order; X11 hint, no Wayland hint.
run "$tmp/stub" ubuntu:GNOME x11 "$helper" "$Z"
[ "$rc" -eq 0 ] || fail "GNOME exit $rc: $out"
[ "$(cat "$tmp/log")" = "$(calls_for "$tmp/ext.zip")" ] || fail "calls: $(cat "$tmp/log")"
has "Alt+F2" "X11 hint"; case "$out" in *"log out"*) fail "X11 run shows Wayland hint" ;; esac

# Idempotent: a second run succeeds with the same calls.
run "$tmp/stub" ubuntu:GNOME x11 "$helper" "$Z"
[ "$rc" -eq 0 ] || fail "second run exit $rc"
[ "$(cat "$tmp/log")" = "$(calls_for "$tmp/ext.zip")" ] || fail "second run calls: $(cat "$tmp/log")"

# Wayland: log-out hint, no X11 hint.
run "$tmp/stub" GNOME wayland "$helper" "$Z"
[ "$rc" -eq 0 ] || fail "wayland exit $rc"
has "log out" "Wayland hint"; case "$out" in *"Alt+F2"*) fail "Wayland run shows X11 hint" ;; esac

# enable fails (GNOME Shell has not seen the new extension yet): message, exit 0.
run "$tmp/stub" GNOME x11 "$helper" "$Z" STUB_ENABLE_FAIL=1
[ "$rc" -eq 0 ] || fail "enable failure exit $rc"
has "gnome-extensions enable $uuid" "enable failure"
has "must reload" "enable failure"

# Missing zip: clear error, non-zero.
run "$tmp/stub" GNOME x11 "$helper" "CEIBO_GNOME_EXTENSION_ZIP=$tmp/nope.zip"
[ "$rc" -ne 0 ] || fail "missing zip should fail"
has "extension zip not found" "missing zip"

# Default lookup, Homebrew layout: <prefix>/bin/helper + <prefix>/share/ceibo-cap/ceibo-gnome-extension.zip,
# invoked through a symlink elsewhere (like HOMEBREW_PREFIX/bin -> Cellar).
cellar="$tmp/Cellar/ceibo-cap/1.0.0"; mkdir -p "$cellar/bin" "$cellar/share/ceibo-cap" "$tmp/brewbin"
cp "$helper" "$cellar/bin/ceibo-gnome-extension"
echo zip > "$cellar/share/ceibo-cap/ceibo-gnome-extension.zip"
ln -s "../Cellar/ceibo-cap/1.0.0/bin/ceibo-gnome-extension" "$tmp/brewbin/ceibo-gnome-extension"
run "$tmp/stub" GNOME x11 "$tmp/brewbin/ceibo-gnome-extension"
[ "$rc" -eq 0 ] || fail "brew symlink exit $rc: $out"
[ "$(cat "$tmp/log")" = "$(calls_for "$cellar/bin/../share/ceibo-cap/ceibo-gnome-extension.zip")" ] \
  || fail "brew symlink calls: $(cat "$tmp/log")"

# Default lookup, sibling fallback (unpacked release tarball next to the GNOME zip).
mkdir -p "$tmp/unpacked"; cp "$helper" "$tmp/unpacked/ceibo-gnome-extension"
echo zip > "$tmp/unpacked/ceibo-1.0.0-gnome-extension.zip"
run "$tmp/stub" GNOME x11 "$tmp/unpacked/ceibo-gnome-extension"
[ "$rc" -eq 0 ] || fail "sibling exit $rc: $out"
[ "$(cat "$tmp/log")" = "$(calls_for "$tmp/unpacked/ceibo-1.0.0-gnome-extension.zip")" ] \
  || fail "sibling calls: $(cat "$tmp/log")"

# ceibo-path: the helper points the extension at the ceibo-app next to it, only when the key is empty.
sd="$tmp/home/.local/share/gnome-shell/extensions/$uuid/schemas"
gs_get="--schemadir $sd get org.gnome.shell.extensions.ceibo ceibo-path"
mkdir -p "$tmp/app"; cp "$helper" "$tmp/app/ceibo-gnome-extension"
printf '#!/bin/sh\n' > "$tmp/app/ceibo-app"; chmod +x "$tmp/app/ceibo-app"
gs_set() { printf '%s\n%s' "$gs_get" "--schemadir $sd set org.gnome.shell.extensions.ceibo ceibo-path $1"; }

# Empty key: set to the absolute ceibo-app path (exact args), one line saying so.
run "$tmp/stub" GNOME x11 "$tmp/app/ceibo-gnome-extension" "$Z"
[ "$rc" -eq 0 ] || fail "ceibo-path exit $rc: $out"
[ "$(cat "$tmp/gslog")" = "$(gs_set "$tmp/app/ceibo-app")" ] || fail "gsettings calls: $(cat "$tmp/gslog")"
has "ceibo-path set to $tmp/app/ceibo-app" "ceibo-path set"

# Idempotent second run (key still reads empty in the stub): same calls, exit 0.
run "$tmp/stub" GNOME x11 "$tmp/app/ceibo-gnome-extension" "$Z"
[ "$rc" -eq 0 ] || fail "ceibo-path second run exit $rc"
[ "$(cat "$tmp/gslog")" = "$(gs_set "$tmp/app/ceibo-app")" ] || fail "second gsettings calls: $(cat "$tmp/gslog")"

# Non-empty user value: never overwritten.
run "$tmp/stub" GNOME x11 "$tmp/app/ceibo-gnome-extension" "$Z" "STUB_GS_VALUE='/opt/mine'"
[ "$rc" -eq 0 ] || fail "user value exit $rc"
[ "$(cat "$tmp/gslog")" = "$gs_get" ] || fail "user value overwritten: $(cat "$tmp/gslog")"
case "$out" in *"ceibo-path set to"*) fail "user value: claims set" ;; esac

# gsettings missing: note with the exact manual command, exit 0, extension still installed.
manual="gsettings --schemadir \"$sd\" set org.gnome.shell.extensions.ceibo ceibo-path \"$tmp/app/ceibo-app\""
run "$tmp/nogs" GNOME x11 "$tmp/app/ceibo-gnome-extension" "$Z"
[ "$rc" -eq 0 ] || fail "no gsettings exit $rc: $out"
has "$manual" "no gsettings"
[ "$(cat "$tmp/log")" = "$(calls_for "$tmp/ext.zip")" ] || fail "no gsettings calls: $(cat "$tmp/log")"

# gsettings set fails: note with the manual command, exit 0.
run "$tmp/stub" GNOME x11 "$tmp/app/ceibo-gnome-extension" "$Z" STUB_GS_FAIL=1
[ "$rc" -eq 0 ] || fail "gsettings fail exit $rc: $out"
has "$manual" "gsettings fail"
case "$out" in *"ceibo-path set to"*) fail "gsettings fail: claims set" ;; esac

# Homebrew symlink layout: uses the stable <prefix>/bin/ceibo-app link, not the versioned Cellar path.
printf '#!/bin/sh\n' > "$cellar/bin/ceibo-app"; chmod +x "$cellar/bin/ceibo-app"
ln -s "../Cellar/ceibo-cap/1.0.0/bin/ceibo-app" "$tmp/brewbin/ceibo-app"
run "$tmp/stub" GNOME x11 "$tmp/brewbin/ceibo-gnome-extension"
[ "$rc" -eq 0 ] || fail "brew ceibo-path exit $rc: $out"
[ "$(cat "$tmp/gslog")" = "$(gs_set "$tmp/brewbin/ceibo-app")" ] || fail "brew gsettings calls: $(cat "$tmp/gslog")"

# Fallback: ceibo-app found on PATH when not next to the helper.
mkdir -p "$tmp/pathbin"; for t in "$tmp/stub"/*; do ln -s "$t" "$tmp/pathbin/"; done
ln -s "$tmp/app/ceibo-app" "$tmp/pathbin/ceibo-app"
run "$tmp/pathbin" GNOME x11 "$helper" "$Z"
[ "$rc" -eq 0 ] || fail "PATH fallback exit $rc"
[ "$(cat "$tmp/gslog")" = "$(gs_set "$tmp/pathbin/ceibo-app")" ] || fail "PATH fallback calls: $(cat "$tmp/gslog")"
echo "ceibo-gnome-extension tests passed"
