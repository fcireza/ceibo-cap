#!/bin/bash
# Smoke test of the release checksum and gate scripts with fake assets (no network, no build).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
d="$tmp/dist"; mkdir "$d"
echo a > "$d/CeiboCap-1.2.3.dmg"; echo "<rss/>" > "$d/appcast.xml"; echo b > "$d/CeiboCap-1.2.3.dSYM.zip"; echo c > "$d/ceibo-1.2.3-linux-x86_64.tar.gz"
echo e > "$d/ceibo@fcireza.github.io.shell-extension.zip"
"$here/release-checksums.sh" "$d" >/dev/null
"$here/check-release-assets.sh" "$d" 1.2.3 --linux >/dev/null || { echo "gate failed on a complete release" >&2; exit 1; }
# expect_fail <message fragment> <gate args...>: the gate must fail AND say why.
expect_fail() {
  local want="$1"; shift
  local out
  if out="$("$here/check-release-assets.sh" "$@" 2>&1)"; then echo "gate should have failed: $*" >&2; exit 1; fi
  case "$out" in *"$want"*) ;; *) echo "gate failed for the wrong reason (wanted '$want'): $out" >&2; exit 1 ;; esac
}
expect_fail "no asset matching ceibo-1.2.3-windows" "$d" 1.2.3 --linux --windows
expect_fail "unexpected asset: ceibo-1.2.3-linux" "$d" 1.2.3                        # linux file while BUILD_LINUX is off
cp "$d/CeiboCap-1.2.3.dmg" "$tmp/dmg.orig"   # pristine copy to restore after tampering
echo x >> "$d/CeiboCap-1.2.3.dmg"
expect_fail "does not verify" "$d" 1.2.3 --linux                                  # tampered asset
cp "$tmp/dmg.orig" "$d/CeiboCap-1.2.3.dmg"
rm "$d/CeiboCap-1.2.3.dmg.sha256"
expect_fail "missing checksum file: CeiboCap-1.2.3.dmg.sha256" "$d" 1.2.3 --linux
"$here/release-checksums.sh" "$d" >/dev/null
rm "$d/CeiboCap-1.2.3.dSYM.zip"
"$here/release-checksums.sh" "$d" >/dev/null                                      # checksums are fresh: only the dSYM is missing
expect_fail "missing or empty asset: CeiboCap-1.2.3.dSYM.zip" "$d" 1.2.3 --linux
rm "$d/SHA256SUMS"
expect_fail "missing SHA256SUMS" "$d" 1.2.3 --linux
rm "$d/appcast.xml"
"$here/release-checksums.sh" "$d" >/dev/null
expect_fail "missing or empty asset: appcast.xml" "$d" 1.2.3 --linux
echo "<rss/>" > "$d/appcast.xml"
"$here/release-checksums.sh" "$d" >/dev/null
# A stray hidden file: the checksum script must include it (so everything else verifies) and the gate must flag it.
cp "$tmp/dmg.orig" "$d/CeiboCap-1.2.3.dSYM.zip"      # any content works for the restored dSYM
echo h > "$d/.hidden"
"$here/release-checksums.sh" "$d" >/dev/null
[ -s "$d/.hidden.sha256" ] || { echo "release-checksums.sh skipped a hidden file" >&2; exit 1; }
grep -q "  .hidden\$" "$d/SHA256SUMS" || { echo "SHA256SUMS does not list the hidden file" >&2; exit 1; }
expect_fail "unexpected asset: .hidden" "$d" 1.2.3 --linux
rm "$d/.hidden" "$d/.hidden.sha256"; "$here/release-checksums.sh" "$d" >/dev/null
"$here/check-release-assets.sh" "$d" 1.2.3 --linux >/dev/null || { echo "gate failed on a complete release (dotglob regression)" >&2; exit 1; }

# --- more behaviors -------------------------------------------------------------------------
w="$tmp/win"; mkdir "$w"
echo a > "$w/CeiboCap-2.0.0.dmg"; echo "<rss/>" > "$w/appcast.xml"; echo b > "$w/CeiboCap-2.0.0.dSYM.zip"
echo l > "$w/ceibo-2.0.0-linux-x86_64.tar.gz"; echo e > "$w/ceibo@fcireza.github.io.shell-extension.zip"
echo w > "$w/ceibo-2.0.0-windows-x86_64.zip"
"$here/release-checksums.sh" "$w" >/dev/null
"$here/check-release-assets.sh" "$w" 2.0.0 --linux --windows >/dev/null || { echo "gate failed on a complete linux+windows release" >&2; exit 1; }

: > "$w/CeiboCap-2.0.0.dSYM.zip"                    # a zero-byte asset is not an asset
"$here/release-checksums.sh" "$w" >/dev/null
expect_fail "missing or empty asset: CeiboCap-2.0.0.dSYM.zip" "$w" 2.0.0 --linux --windows

# A name that only matches SHA256SUMS as a regex (dots) must not count as listed.
echo b > "$w/CeiboCap-2.0.0.dSYM.zip"; "$here/release-checksums.sh" "$w" >/dev/null
sed -i.bak 's/ceibo@fcireza.github.io.shell-extension.zip/ceibo@fcireza-github-io-shell-extension.zip/' "$w/SHA256SUMS"; rm "$w/SHA256SUMS.bak"
expect_fail "ceibo@fcireza.github.io.shell-extension.zip is not listed" "$w" 2.0.0 --linux --windows

expect_fail "Unknown option: --bogus" "$w" 2.0.0 --bogus
mkdir "$tmp/empty"
if "$here/release-checksums.sh" "$tmp/empty" >/dev/null 2>&1; then echo "release-checksums.sh should fail on an empty directory" >&2; exit 1; fi

# --- appcast generation (fake generate_appcast; checks arguments, key handling and cleanup) ---
a="$tmp/appcast"; mkdir -p "$a/in" "$a/bin"
echo dmg > "$a/in/CeiboCap-1.2.3.dmg"; echo stray > "$a/in/other.zip"
cat > "$a/bin/generate_appcast" <<'FAKE'
#!/bin/bash
# records its arguments, and what the key file looked like, then writes an appcast listing the dir
[ "$1" = "--ed-key-file" ] && [ "$3" = "--download-url-prefix" ] || exit 3
case "$2" in *.b64) ;; *) exit 4 ;; esac
[ "$(cat "$2")" = "fake-seed" ] || exit 5
echo "$2" > "$(dirname "$0")/keyfile"; echo "$4" > "$(dirname "$0")/prefix"
ls "$5" > "$(dirname "$0")/feed-contents"
echo "<rss/>" > "$5/appcast.xml"
FAKE
chmod +x "$a/bin/generate_appcast"
out="$(SPARKLE_ED_PRIVATE_KEY=fake-seed "$here/make-appcast.sh" "$a/in" v1.2.3 "$a/out/appcast.xml" "$a/bin" 2>&1)"
[ -s "$a/out/appcast.xml" ] || { echo "make-appcast.sh wrote no appcast" >&2; exit 1; }
[ "$(cat "$a/bin/prefix")" = "https://github.com/fcireza/ceibo-cap/releases/download/v1.2.3/" ] || { echo "wrong download prefix" >&2; exit 1; }
[ "$(cat "$a/bin/feed-contents")" = "CeiboCap-1.2.3.dmg" ] || { echo "appcast dir must hold only the dmg" >&2; exit 1; }
[ ! -e "$(cat "$a/bin/keyfile")" ] || { echo "temp key file was not deleted" >&2; exit 1; }
case "$out" in *fake-seed*) echo "make-appcast.sh leaked the key" >&2; exit 1 ;; esac
if SPARKLE_ED_PRIVATE_KEY= "$here/make-appcast.sh" "$a/in" v1.2.3 "$a/o2.xml" "$a/bin" >/dev/null 2>&1; then echo "make-appcast.sh should fail without a key" >&2; exit 1; fi
echo "release scripts: ok"
