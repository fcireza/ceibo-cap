#!/bin/bash
# Writes the checksum files of a release directory: one "<file>.sha256" per asset and SHA256SUMS
# listing every asset (never itself or the .sha256 files). Usage: release-checksums.sh <dist-dir>
set -euo pipefail
dir="${1:?usage: release-checksums.sh <dist-dir>}"
cd "$dir"
find . -maxdepth 1 -type f \( -name 'SHA256SUMS' -o -name 'SHA256SUMS.sig' -o -name '*.sha256' \) -delete
assets=()
while IFS= read -r f; do assets+=("$f"); done < <(find . -maxdepth 1 -type f -exec basename {} \; | LC_ALL=C sort)
[ "${#assets[@]}" -gt 0 ] || { echo "No assets in $dir" >&2; exit 1; }
for f in "${assets[@]}"; do shasum -a 256 -- "$f" > "$f.sha256"; done
shasum -a 256 -- "${assets[@]}" > SHA256SUMS
cat SHA256SUMS
