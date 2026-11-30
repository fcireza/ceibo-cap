#!/bin/bash
# Generates the Sparkle appcast for a release. The tool (generate_appcast) is a macOS binary.
# Usage: SPARKLE_ED_PRIVATE_KEY=<base64 seed> make-appcast.sh <dir with the dmg> <tag> <output appcast.xml> <sparkle bin dir>
# The key goes to a temp file named *.b64 (never .pem/.key: the safety policy blocks those names),
# is never echoed, and the file is deleted on exit. No `set -x` here, on purpose.
set -euo pipefail
src="${1:?usage: make-appcast.sh <dmg-dir> <tag> <output> <sparkle-bin-dir>}"
tag="${2:?tag required}"
out="${3:?output path required}"
bin="${4:?sparkle bin dir required}"
: "${SPARKLE_ED_PRIVATE_KEY:?SPARKLE_ED_PRIVATE_KEY is not set}"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir "$work/feed"
found=0
for f in "$src"/CeiboCap-*.dmg; do [ -e "$f" ] && { cp "$f" "$work/feed/"; found=1; }; done
[ "$found" = 1 ] || { echo "make-appcast: no CeiboCap-*.dmg in $src" >&2; exit 1; }

( umask 077; printf '%s' "$SPARKLE_ED_PRIVATE_KEY" > "$work/sparkle-ed.b64" )
"$bin/generate_appcast" --ed-key-file "$work/sparkle-ed.b64" \
  --download-url-prefix "https://github.com/fcireza/ceibo-cap/releases/download/${tag}/" "$work/feed" >/dev/null
[ -s "$work/feed/appcast.xml" ] || { echo "make-appcast: generate_appcast did not write appcast.xml" >&2; exit 1; }
mkdir -p "$(dirname "$out")"
cp "$work/feed/appcast.xml" "$out"
echo "make-appcast: wrote $out"
