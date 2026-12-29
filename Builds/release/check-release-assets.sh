#!/bin/bash
# Release gate: fails when an expected asset is missing, a checksum file is absent or wrong, or an
# unexpected file would be published. Usage: check-release-assets.sh <dist-dir> <version> [--linux] [--linux-arm] [--windows]
set -euo pipefail
dir="${1:?usage: check-release-assets.sh <dist-dir> <version> [--linux] [--linux-arm] [--windows]}"
version="${2:?version required}"
shift 2
linux=0; linux_arm=0; windows=0
for a in "$@"; do
  case "$a" in --linux) linux=1 ;; --linux-arm) linux_arm=1 ;; --windows) windows=1 ;; *) echo "Unknown option: $a" >&2; exit 2 ;; esac
done
cd "$dir"
shopt -s dotglob   # hidden files count as assets too (every loop over * below includes them on purpose)
fail=0
err() { echo "release gate: $*" >&2; fail=1; }

expected=("CeiboCap-${version}.dmg" "CeiboCap-${version}.dSYM.zip" "appcast.xml")   # appcast.xml feeds Sparkle (S6)
# Packages carry the architecture in the name. Linux names are exact (Builds/linux/build.sh: ARCH from uname -m;
# build-linux runs on x86_64, build-linux-arm on aarch64), so one architecture never stands in for the other.
# Windows: at least one match, and every match is an expected asset.
platform_asset() {
  local found=0
  for f in $1; do [ -e "$f" ] && { expected+=("$f"); found=1; }; done
  [ "$found" = 1 ] || err "no asset matching $1"
}
if [ "$linux" = 1 ]; then
  platform_asset "ceibo-${version}-linux-x86_64.tar.gz"
  platform_asset "ceibo-${version}-gnome-extension.zip"   # the GNOME extension is packaged by Builds/linux/build.sh
fi
# ARM Linux (BUILD_LINUX_ARM): only the aarch64 package; the GNOME extension zip comes from the x86_64 job.
if [ "$linux_arm" = 1 ]; then platform_asset "ceibo-${version}-linux-aarch64.tar.gz"; fi
if [ "$windows" = 1 ]; then platform_asset "ceibo-${version}-windows-*.zip"; fi

for f in "${expected[@]}"; do
  [ -s "$f" ] || err "missing or empty asset: $f"
  [ -s "$f.sha256" ] || err "missing checksum file: $f.sha256"
done
[ -s SHA256SUMS ] || err "missing SHA256SUMS"
[ -s SHA256SUMS.sig ] || err "missing SHA256SUMS.sig"   # the Windows/Linux updater refuses a release without it

# Nothing outside the expected list is published (for example a Linux package while BUILD_LINUX is off).
for f in *; do
  case "$f" in SHA256SUMS|SHA256SUMS.sig|*.sha256) continue ;; esac
  [[ " ${expected[*]} " == *" $f "* ]] || err "unexpected asset: $f"
done

# Every asset is listed in SHA256SUMS and its checksums verify.
if [ -s SHA256SUMS ]; then
  shasum -a 256 -c SHA256SUMS >/dev/null 2>&1 || err "SHA256SUMS does not verify"
  for f in *; do
    case "$f" in SHA256SUMS|SHA256SUMS.sig|*.sha256) continue ;; esac
    # Exact match on the name column ("<64 hex>  <name>"); no regex, so dots in names cannot over-match.
    awk -v n="$f" 'substr($0, 67) == n { found = 1 } END { exit !found }' SHA256SUMS || err "$f is not listed in SHA256SUMS"
    [ -s "$f.sha256" ] && { shasum -a 256 -c "$f.sha256" >/dev/null 2>&1 || err "$f.sha256 does not verify"; }
  done
fi
[ "$fail" = 0 ] && echo "release gate: ${#expected[@]} expected assets present and verified."
exit "$fail"
