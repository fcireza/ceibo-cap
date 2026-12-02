#!/usr/bin/env bash
# Tests ceibo-gnome-extension with a stubbed `gnome-extensions` on a temp PATH (no GNOME needed).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
helper="$here/ceibo-gnome-extension"
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/bin" "$tmp/home" "$tmp/share"
echo zip > "$tmp/share/ext.zip"
cat > "$tmp/bin/gnome-extensions" <<'SH'
#!/bin/sh
echo "$*" >> "$STUB_LOG"
SH
chmod +x "$tmp/bin/gnome-extensions"
fail() { echo "FAIL: $*" >&2; exit 1; }
base_path="/usr/bin:/bin"
run() { # run <desktop> <path> -> sets out, rc
  set +e
  out="$(env -i HOME="$tmp/home" PATH="$2" XDG_CURRENT_DESKTOP="$1" XDG_SESSION_TYPE=x11 \
    STUB_LOG="$tmp/log" CEIBO_GNOME_EXTENSION_ZIP="$tmp/share/ext.zip" bash "$helper" 2>&1)"
  rc=$?; set -e
}
[ -f "$helper" ] || fail "helper missing: $helper"

# Non-GNOME desktop: polite, exit 0, no gnome-extensions call, nothing written in HOME.
: > "$tmp/log"; run KDE "$tmp/bin:$base_path"
[ "$rc" -eq 0 ] || fail "non-GNOME exit $rc"
case "$out" in *"not a GNOME session"*) ;; *) fail "non-GNOME message: $out" ;; esac
[ ! -s "$tmp/log" ] || fail "non-GNOME called gnome-extensions"
[ -z "$(ls -A "$tmp/home")" ] || fail "helper wrote in HOME"

# GNOME without gnome-extensions: polite, exit 0.
run ubuntu:GNOME "$base_path"
[ "$rc" -eq 0 ] || fail "missing tool exit $rc"
case "$out" in *"gnome-extensions"*"not found"*) ;; *) fail "missing tool message: $out" ;; esac

# GNOME: install --force then enable, in that order.
: > "$tmp/log"; run ubuntu:GNOME "$tmp/bin:$base_path"
[ "$rc" -eq 0 ] || fail "GNOME exit $rc: $out"
expected="install --force $tmp/share/ext.zip
enable ceibo@fcireza.github.io"
[ "$(cat "$tmp/log")" = "$expected" ] || fail "calls: $(cat "$tmp/log")"
case "$out" in *"Alt+F2"*) ;; *) fail "X11 restart hint missing: $out" ;; esac

# Idempotent: a second run succeeds with the same calls.
: > "$tmp/log"; run ubuntu:GNOME "$tmp/bin:$base_path"
[ "$rc" -eq 0 ] || fail "second run exit $rc"
[ "$(cat "$tmp/log")" = "$expected" ] || fail "second run calls: $(cat "$tmp/log")"

# Missing zip: clear error, non-zero.
set +e
out="$(env -i HOME="$tmp/home" PATH="$tmp/bin:$base_path" XDG_CURRENT_DESKTOP=GNOME STUB_LOG="$tmp/log" \
  CEIBO_GNOME_EXTENSION_ZIP="$tmp/nope.zip" bash "$helper" 2>&1)"; rc=$?; set -e
[ "$rc" -ne 0 ] || fail "missing zip should fail"
case "$out" in *"extension zip not found"*) ;; *) fail "missing zip message: $out" ;; esac
echo "ceibo-gnome-extension tests passed"
