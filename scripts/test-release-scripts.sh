#!/bin/bash
# Smoke test of the release checksum and gate scripts with fake assets (no network, no build).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
d="$tmp/dist"; mkdir "$d"
echo a > "$d/CeiboCap-1.2.3.dmg"; echo b > "$d/CeiboCap-1.2.3.dSYM.zip"; echo c > "$d/ceibo-1.2.3-linux-x86_64.tar.gz"
"$here/release-checksums.sh" "$d" >/dev/null
"$here/check-release-assets.sh" "$d" 1.2.3 --linux >/dev/null || { echo "gate failed on a complete release" >&2; exit 1; }
expect_fail() {
  if "$here/check-release-assets.sh" "$@" >/dev/null 2>&1; then echo "gate should have failed: $*" >&2; exit 1; fi
}
expect_fail "$d" 1.2.3 --linux --windows           # a platform asset is missing
echo x >> "$d/CeiboCap-1.2.3.dmg"; expect_fail "$d" 1.2.3 --linux   # tampered asset
"$here/release-checksums.sh" "$d" >/dev/null
rm "$d/CeiboCap-1.2.3.dSYM.zip"; expect_fail "$d" 1.2.3 --linux     # dSYM missing
echo "release scripts: ok"
