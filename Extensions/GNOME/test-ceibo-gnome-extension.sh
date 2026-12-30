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
  *" get "*) [ -n "${STUB_GS_GET_FAIL:-}" ] && { echo "No such schema" >&2; exit 1; }
             printf '%s\n' "${STUB_GS_VALUE:-''}" ;;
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

# Integrity (T7c): override/sibling zips are checked against <zip>.sha256 when present.
# sha/: stub tools plus one host sha256 tool (sha256sum or shasum), linked by its real name.
shatool="$(command -v sha256sum || command -v shasum)" || fail "host lacks sha256sum/shasum"
mkdir -p "$tmp/sha"; for t in "$tmp/stub"/*; do ln -s "$t" "$tmp/sha/"; done
ln -s "$shatool" "$tmp/sha/$(basename "$shatool")"
for t in perl; do p="$(command -v "$t" 2>/dev/null)" && ln -s "$p" "$tmp/sha/$t"; done
hash_of() { local h; case "$shatool" in *sha256sum) h="$("$shatool" "$1")" ;; *) h="$("$shatool" -a 256 "$1")" ;; esac; echo "${h%% *}"; }
mkdir -p "$tmp/sum"; echo zip > "$tmp/sum/ext.zip"
good="$(hash_of "$tmp/sum/ext.zip")"; ZS="CEIBO_GNOME_EXTENSION_ZIP=$tmp/sum/ext.zip"

# Matching checksum: installs, says it was verified.
printf '%s  ext.zip\n' "$good" > "$tmp/sum/ext.zip.sha256"
run "$tmp/sha" GNOME x11 "$helper" "$ZS"
[ "$rc" -eq 0 ] || fail "checksum ok exit $rc: $out"
[ "$(cat "$tmp/log")" = "$(calls_for "$tmp/sum/ext.zip")" ] || fail "checksum ok calls: $(cat "$tmp/log")"
has "checksum verified" "checksum ok"

# Mismatching checksum: exit 1, clear message, no gnome-extensions call.
printf '%064d  ext.zip\n' 0 > "$tmp/sum/ext.zip.sha256"
run "$tmp/sha" GNOME x11 "$helper" "$ZS"
[ "$rc" -eq 1 ] || fail "checksum mismatch exit $rc: $out"
has "checksum mismatch" "checksum mismatch"
[ ! -s "$tmp/log" ] || fail "checksum mismatch installed: $(cat "$tmp/log")"

# Sibling zip with a mismatching checksum: refused too.
mkdir -p "$tmp/sib"; cp "$helper" "$tmp/sib/ceibo-gnome-extension"
echo zip > "$tmp/sib/ceibo-1.0.0-gnome-extension.zip"
printf '%064d  ceibo-1.0.0-gnome-extension.zip\n' 0 > "$tmp/sib/ceibo-1.0.0-gnome-extension.zip.sha256"
run "$tmp/sha" GNOME x11 "$tmp/sib/ceibo-gnome-extension"
[ "$rc" -eq 1 ] || fail "sibling mismatch exit $rc: $out"
has "checksum mismatch" "sibling mismatch"
[ ! -s "$tmp/log" ] || fail "sibling mismatch installed: $(cat "$tmp/log")"

# Uppercase-hex checksum file: verifies and installs.
upper=""; for ((i=0; i<${#good}; i++)); do c="${good:i:1}"
  case "$c" in a) c=A;; b) c=B;; c) c=C;; d) c=D;; e) c=E;; f) c=F;; esac; upper="$upper$c"; done
printf '%s  ext.zip\n' "$upper" > "$tmp/sum/ext.zip.sha256"
run "$tmp/sha" GNOME x11 "$helper" "$ZS"
[ "$rc" -eq 0 ] || fail "uppercase checksum exit $rc: $out"
has "checksum verified" "uppercase checksum"
[ "$(cat "$tmp/log")" = "$(calls_for "$tmp/sum/ext.zip")" ] || fail "uppercase calls: $(cat "$tmp/log")"

# Empty / malformed checksum file: fail closed, clear message, nothing installed.
for bad in "" "garbage  ext.zip" "${good%?}  ext.zip" "${good}0  ext.zip" "${good%?}g  ext.zip"; do
  printf '%s' "$bad" > "$tmp/sum/ext.zip.sha256"
  run "$tmp/sha" GNOME x11 "$helper" "$ZS"
  [ "$rc" -eq 1 ] || fail "bad sumfile '$bad' exit $rc: $out"
  has "not a valid sha256 checksum file" "bad sumfile '$bad'"
  [ ! -s "$tmp/log" ] || fail "bad sumfile '$bad' installed: $(cat "$tmp/log")"
done

# Unreadable checksum file (skipped as root, which can read it anyway).
printf '%s  ext.zip\n' "$good" > "$tmp/sum/ext.zip.sha256"
if [ "$(id -u)" -ne 0 ]; then
  chmod 000 "$tmp/sum/ext.zip.sha256"
  run "$tmp/sha" GNOME x11 "$helper" "$ZS"
  chmod 644 "$tmp/sum/ext.zip.sha256"
  [ "$rc" -eq 1 ] || fail "unreadable sumfile exit $rc: $out"
  has "cannot read" "unreadable sumfile"
  [ ! -s "$tmp/log" ] || fail "unreadable sumfile installed: $(cat "$tmp/log")"
else
  echo "skip: unreadable checksum case (running as root)"
fi

# Checksum file present but no sha256 tool (stub PATH): fail closed.
printf '%s  ext.zip\n' "$good" > "$tmp/sum/ext.zip.sha256"
run "$tmp/stub" GNOME x11 "$helper" "$ZS"
[ "$rc" -eq 1 ] || fail "no sha tool exit $rc: $out"
has "neither sha256sum nor shasum" "no sha tool"
[ ! -s "$tmp/log" ] || fail "no sha tool installed: $(cat "$tmp/log")"

# No checksum file: one-line notice with how to verify, then installs.
run "$tmp/sha" GNOME x11 "$helper" "$Z"
[ "$rc" -eq 0 ] || fail "unverified exit $rc: $out"
has "installing it unverified" "unverified"; has "put the release's SHA256SUMS next to it" "unverified"
[ "$(cat "$tmp/log")" = "$(calls_for "$tmp/ext.zip")" ] || fail "unverified calls: $(cat "$tmp/log")"

# SHA256SUMS next to the zip (releases without per-file .sha256): same checks, on the line of this zip.
mkdir -p "$tmp/sums"; echo zip > "$tmp/sums/ext.zip"; ZL="CEIBO_GNOME_EXTENSION_ZIP=$tmp/sums/ext.zip"
printf '%064d  other.zip\n%s  ext.zip' 0 "$good" > "$tmp/sums/SHA256SUMS"   # no final newline on purpose
run "$tmp/sha" GNOME x11 "$helper" "$ZL"
[ "$rc" -eq 0 ] || fail "SHA256SUMS ok exit $rc: $out"
has "checksum verified ($tmp/sums/SHA256SUMS)" "SHA256SUMS ok"
[ "$(cat "$tmp/log")" = "$(calls_for "$tmp/sums/ext.zip")" ] || fail "SHA256SUMS ok calls: $(cat "$tmp/log")"
printf '%s  other.zip\n%064d  ext.zip\n' "$good" 0 > "$tmp/sums/SHA256SUMS"
run "$tmp/sha" GNOME x11 "$helper" "$ZL"
[ "$rc" -eq 1 ] || fail "SHA256SUMS mismatch exit $rc: $out"
has "checksum mismatch" "SHA256SUMS mismatch"
[ ! -s "$tmp/log" ] || fail "SHA256SUMS mismatch installed: $(cat "$tmp/log")"
# CRLF line endings (a converted file): still checked, both ways.
printf '%064d  ext.zip\r\n' 0 > "$tmp/sums/SHA256SUMS"
run "$tmp/sha" GNOME x11 "$helper" "$ZL"
[ "$rc" -eq 1 ] || fail "SHA256SUMS CRLF mismatch exit $rc: $out"
[ ! -s "$tmp/log" ] || fail "SHA256SUMS CRLF mismatch installed: $(cat "$tmp/log")"
printf '%s  ext.zip\r\n' "$good" > "$tmp/sums/SHA256SUMS"
run "$tmp/sha" GNOME x11 "$helper" "$ZL"
[ "$rc" -eq 0 ] || fail "SHA256SUMS CRLF ok exit $rc: $out"
has "checksum verified" "SHA256SUMS CRLF ok"
# A SHA256SUMS that does not list the zip (another download in the same folder) is not about it.
printf '%s  other.zip\n' "$good" > "$tmp/sums/SHA256SUMS"
run "$tmp/sha" GNOME x11 "$helper" "$ZL"
[ "$rc" -eq 0 ] || fail "SHA256SUMS unlisted exit $rc: $out"
has "installing it unverified" "SHA256SUMS unlisted"

# Override not a regular file / not .zip: clear error, nothing installed.
mkdir -p "$tmp/dir.zip"
run "$tmp/sha" GNOME x11 "$helper" "CEIBO_GNOME_EXTENSION_ZIP=$tmp/dir.zip"
[ "$rc" -eq 1 ] || fail "dir override exit $rc: $out"
has "not a regular readable file" "dir override"; [ ! -s "$tmp/log" ] || fail "dir override installed"
echo zip > "$tmp/ext.tar"
run "$tmp/sha" GNOME x11 "$helper" "CEIBO_GNOME_EXTENSION_ZIP=$tmp/ext.tar"
[ "$rc" -eq 1 ] || fail "non-zip override exit $rc: $out"
has "must be a .zip file" "non-zip override"; [ ! -s "$tmp/log" ] || fail "non-zip override installed"

# Homebrew-layout zip (pinned by the formula sha256): no checksum demand, no notice, even without a sha tool.
run "$tmp/stub" GNOME x11 "$tmp/brewbin/ceibo-gnome-extension"
[ "$rc" -eq 0 ] || fail "brew no-checksum exit $rc: $out"
case "$out" in *unverified*|*checksum*) fail "brew zip got a checksum message: $out" ;; esac
[ "$(cat "$tmp/log")" = "$(calls_for "$cellar/bin/../share/ceibo-cap/ceibo-gnome-extension.zip")" ] \
  || fail "brew no-checksum calls: $(cat "$tmp/log")"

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

# gsettings get fails: note with the manual command, exit 0, no set call.
run "$tmp/stub" GNOME x11 "$tmp/app/ceibo-gnome-extension" "$Z" STUB_GS_GET_FAIL=1
[ "$rc" -eq 0 ] || fail "get fail exit $rc: $out"
has "$manual" "get fail"
[ "$(cat "$tmp/gslog")" = "$gs_get" ] || fail "get fail calls: $(cat "$tmp/gslog")"

# ceibo-app nowhere (not next to invoked/resolved helper, not on PATH): note, exit 0, no gsettings call.
mkdir -p "$tmp/noapp"; cp "$helper" "$tmp/noapp/ceibo-gnome-extension"
run "$tmp/stub" GNOME x11 "$tmp/noapp/ceibo-gnome-extension" "$Z"
[ "$rc" -eq 0 ] || fail "no app exit $rc: $out"
has "ceibo-app not found" "no app"
[ ! -s "$tmp/gslog" ] || fail "no app called gsettings: $(cat "$tmp/gslog")"

# glib-compile-schemas: called once with the schemas dir when gschemas.compiled is missing; not when present.
mkdir -p "$tmp/gcs"; for t in "$tmp/stub"/*; do ln -s "$t" "$tmp/gcs/"; done
printf '#!/bin/sh\necho "$*" >> "$STUB_GCS_LOG"\n' > "$tmp/gcs/glib-compile-schemas"; chmod +x "$tmp/gcs/glib-compile-schemas"
mkdir -p "$sd"; : > "$tmp/gcslog"
run "$tmp/gcs" GNOME x11 "$tmp/app/ceibo-gnome-extension" "$Z" STUB_GCS_LOG="$tmp/gcslog"
[ "$rc" -eq 0 ] || fail "compile exit $rc: $out"
[ "$(cat "$tmp/gcslog")" = "$sd" ] || fail "compile calls: $(cat "$tmp/gcslog")"
: > "$sd/gschemas.compiled"; : > "$tmp/gcslog"
run "$tmp/gcs" GNOME x11 "$tmp/app/ceibo-gnome-extension" "$Z" STUB_GCS_LOG="$tmp/gcslog"
[ "$rc" -eq 0 ] || fail "compiled exit $rc: $out"
[ ! -s "$tmp/gcslog" ] || fail "compiled: glib-compile-schemas called: $(cat "$tmp/gcslog")"
echo "ceibo-gnome-extension tests passed"
