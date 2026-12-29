#!/bin/bash
# Smoke test of the release checksum and gate scripts with fake assets (no network, no build).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
# Throwaway Ed25519 pair: prints "<base64 seed> <base64 public key>".
read -r test_seed test_pub < <(node -e '
const k = require("crypto").generateKeyPairSync("ed25519");
const last32 = (key, type) => key.export({ format: "der", type }).subarray(-32).toString("base64");
console.log(last32(k.privateKey, "pkcs8") + " " + last32(k.publicKey, "spki"));')
# checksums <dir>: what the publish job does, checksums and then their signature.
checksums() {
  "$here/release-checksums.sh" "$1" >/dev/null
  SPARKLE_ED_PRIVATE_KEY="$test_seed" "$here/sign-checksums.sh" "$1" "$test_pub" >/dev/null
}
d="$tmp/dist"; mkdir "$d"
echo a > "$d/CeiboCap-1.2.3.dmg"; echo "<rss/>" > "$d/appcast.xml"; echo b > "$d/CeiboCap-1.2.3.dSYM.zip"; echo c > "$d/ceibo-1.2.3-linux-x86_64.tar.gz"
echo e > "$d/ceibo-1.2.3-gnome-extension.zip"
checksums "$d"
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
checksums "$d"
rm "$d/CeiboCap-1.2.3.dSYM.zip"
checksums "$d"                                      # checksums are fresh: only the dSYM is missing
expect_fail "missing or empty asset: CeiboCap-1.2.3.dSYM.zip" "$d" 1.2.3 --linux
rm "$d/SHA256SUMS"
expect_fail "missing SHA256SUMS" "$d" 1.2.3 --linux
checksums "$d"; rm "$d/SHA256SUMS.sig"
expect_fail "missing SHA256SUMS.sig" "$d" 1.2.3 --linux
# Signing: no key or a key that is not the published one fails and leaves no signature.
if SPARKLE_ED_PRIVATE_KEY= "$here/sign-checksums.sh" "$d" "$test_pub" >/dev/null 2>&1; then echo "sign-checksums.sh should fail without a key" >&2; exit 1; fi
if out="$(SPARKLE_ED_PRIVATE_KEY="$test_seed" "$here/sign-checksums.sh" "$d" "pOyzM8mH76ZX0ErkK2CaM8yewNNasf/E+693cqHUF7M=" 2>&1)"; then echo "sign-checksums.sh should fail with another key" >&2; exit 1; fi
case "$out" in *"does not verify against the public key"*) ;; *) echo "sign-checksums.sh failed for the wrong reason: $out" >&2; exit 1 ;; esac
[ ! -e "$d/SHA256SUMS.sig" ] || { echo "sign-checksums.sh left a bad signature" >&2; exit 1; }
rm "$d/appcast.xml"
checksums "$d"
expect_fail "missing or empty asset: appcast.xml" "$d" 1.2.3 --linux
echo "<rss/>" > "$d/appcast.xml"
checksums "$d"
# A stray hidden file: the checksum script must include it (so everything else verifies) and the gate must flag it.
cp "$tmp/dmg.orig" "$d/CeiboCap-1.2.3.dSYM.zip"      # any content works for the restored dSYM
echo h > "$d/.hidden"
checksums "$d"
[ -s "$d/.hidden.sha256" ] || { echo "release-checksums.sh skipped a hidden file" >&2; exit 1; }
grep -q "  .hidden\$" "$d/SHA256SUMS" || { echo "SHA256SUMS does not list the hidden file" >&2; exit 1; }
expect_fail "unexpected asset: .hidden" "$d" 1.2.3 --linux
rm "$d/.hidden" "$d/.hidden.sha256"; checksums "$d"
"$here/check-release-assets.sh" "$d" 1.2.3 --linux >/dev/null || { echo "gate failed on a complete release (dotglob regression)" >&2; exit 1; }

# --- more behaviors -------------------------------------------------------------------------
w="$tmp/win"; mkdir "$w"
echo a > "$w/CeiboCap-2.0.0.dmg"; echo "<rss/>" > "$w/appcast.xml"; echo b > "$w/CeiboCap-2.0.0.dSYM.zip"
echo l > "$w/ceibo-2.0.0-linux-x86_64.tar.gz"; echo e > "$w/ceibo-2.0.0-gnome-extension.zip"
echo w > "$w/ceibo-2.0.0-windows-x86_64.zip"
checksums "$w"
"$here/check-release-assets.sh" "$w" 2.0.0 --linux --windows >/dev/null || { echo "gate failed on a complete linux+windows release" >&2; exit 1; }

: > "$w/CeiboCap-2.0.0.dSYM.zip"                    # a zero-byte asset is not an asset
checksums "$w"
expect_fail "missing or empty asset: CeiboCap-2.0.0.dSYM.zip" "$w" 2.0.0 --linux --windows

# A name that only matches SHA256SUMS as a regex (dots) must not count as listed.
echo b > "$w/CeiboCap-2.0.0.dSYM.zip"; checksums "$w"
sed -i.bak 's/ceibo-2.0.0-gnome-extension.zip/ceibo-2.0.0-gnome_extension.zip/' "$w/SHA256SUMS"; rm "$w/SHA256SUMS.bak"
expect_fail "ceibo-2.0.0-gnome-extension.zip is not listed" "$w" 2.0.0 --linux --windows

expect_fail "Unknown option: --bogus" "$w" 2.0.0 --bogus
mkdir "$tmp/empty"
if "$here/release-checksums.sh" "$tmp/empty" >/dev/null 2>&1; then echo "release-checksums.sh should fail on an empty directory" >&2; exit 1; fi

# --- ARM Linux (BUILD_LINUX_ARM): --linux-arm expects ceibo-<v>-linux-aarch64.tar.gz -------------
a="$tmp/arm"; mkdir "$a"
echo a > "$a/CeiboCap-3.0.0.dmg"; echo "<rss/>" > "$a/appcast.xml"; echo b > "$a/CeiboCap-3.0.0.dSYM.zip"
echo r > "$a/ceibo-3.0.0-linux-aarch64.tar.gz"
checksums "$a"
[ -s "$a/ceibo-3.0.0-linux-aarch64.tar.gz.sha256" ] && grep -q '  ceibo-3.0.0-linux-aarch64.tar.gz$' "$a/SHA256SUMS" \
  || { echo "release-checksums.sh did not checksum the aarch64 tarball" >&2; exit 1; }
"$here/check-release-assets.sh" "$a" 3.0.0 --linux-arm >/dev/null || { echo "gate failed on a complete arm-only release" >&2; exit 1; }
expect_fail "unexpected asset: ceibo-3.0.0-linux-aarch64.tar.gz" "$a" 3.0.0              # arm file while BUILD_LINUX_ARM is off
expect_fail "no asset matching ceibo-3.0.0-gnome-extension.zip" "$a" 3.0.0 --linux --linux-arm
# --linux expects exactly the x86_64 package: an aarch64 one never stands in for it.
echo e > "$a/ceibo-3.0.0-gnome-extension.zip"; checksums "$a"
expect_fail "no asset matching ceibo-3.0.0-linux-x86_64.tar.gz" "$a" 3.0.0 --linux --linux-arm   # only aarch64 present
expect_fail "no asset matching ceibo-3.0.0-linux-x86_64.tar.gz" "$a" 3.0.0 --linux               # --linux alone, only aarch64
echo l > "$a/ceibo-3.0.0-linux-x86_64.tar.gz"
checksums "$a"
out="$("$here/check-release-assets.sh" "$a" 3.0.0 --linux --linux-arm)" || { echo "gate failed on a complete linux+arm release" >&2; exit 1; }
[ "$out" = "release gate: 6 expected assets present and verified." ] || { echo "linux+arm: wrong asset count: $out" >&2; exit 1; }
rm "$a/ceibo-3.0.0-linux-aarch64.tar.gz"; checksums "$a"
expect_fail "no asset matching ceibo-3.0.0-linux-aarch64.tar.gz" "$a" 3.0.0 --linux --linux-arm   # enabled, asset missing (only x86_64)
"$here/check-release-assets.sh" "$a" 3.0.0 --linux >/dev/null || { echo "gate failed on linux without arm" >&2; exit 1; }
expect_fail "usage: check-release-assets.sh <dist-dir> <version> [--linux] [--linux-arm] [--windows]" ""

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
# --- appcast gate (check-appcast.sh): throwaway Ed25519 key made here, never a real one ---------
ac="$tmp/appcast-gate"; mkdir -p "$ac"
head -c 4096 /dev/urandom > "$ac/CeiboCap-1.2.3.dmg"
# Prints "<raw public key base64> <signature base64>" for the file in $1 (fresh key pair each call).
node -e '
const c = require("crypto"), fs = require("fs");
const { publicKey, privateKey } = c.generateKeyPairSync("ed25519");
const raw = publicKey.export({ type: "spki", format: "der" }).subarray(12);
const sig = c.sign(null, fs.readFileSync(process.argv[1]), privateKey);
console.log(raw.toString("base64") + " " + sig.toString("base64"));' "$ac/CeiboCap-1.2.3.dmg" > "$ac/keys"
read -r ac_pub ac_sig < "$ac/keys"
read -r ac_other_pub ac_other_sig <<EOF
$(node -e 'const c=require("crypto");const k=c.generateKeyPairSync("ed25519");console.log(k.publicKey.export({type:"spki",format:"der"}).subarray(12).toString("base64")+" "+c.sign(null,Buffer.from("x"),k.privateKey).toString("base64"))')
EOF
ac_len=$(( $(wc -c < "$ac/CeiboCap-1.2.3.dmg") ))
# appcast_xml <sparkle:version> <url> <length> <signature> [extra enclosure attrs replacement]
appcast_xml() {
  cat <<EOF
<?xml version="1.0" standalone="yes"?>
<rss xmlns:sparkle="http://www.andymatuschak.org/xml-namespaces/sparkle" version="2.0">
    <channel>
        <title>Ceibo Cap</title>
        <item>
            <title>1.2.3</title>
            <sparkle:version>$1</sparkle:version>
            <sparkle:shortVersionString>1.2.3</sparkle:shortVersionString>
            <enclosure url="$2" length="$3" type="application/octet-stream" sparkle:edSignature="$4"/>
        </item>
    </channel>
</rss>
EOF
}
ac_url="https://github.com/fcireza/ceibo-cap/releases/download/v1.2.3/CeiboCap-1.2.3.dmg"
appcast_xml 64 "$ac_url" "$ac_len" "$ac_sig" > "$ac/good.xml"
out="$("$here/check-appcast.sh" "$ac/good.xml" "$ac/CeiboCap-1.2.3.dmg" "$ac_pub" 63 2>&1)" || { echo "appcast gate failed on a valid appcast: $out" >&2; exit 1; }
case "$out" in *"signature verifies"*) ;; *) echo "appcast gate: no success line: $out" >&2; exit 1 ;; esac
"$here/check-appcast.sh" "$ac/good.xml" "$ac/CeiboCap-1.2.3.dmg" "$ac_pub" - >/dev/null 2>&1 || { echo "appcast gate failed without a previous build" >&2; exit 1; }
# expect_appcast_fail <message fragment> <appcast> <dmg> <pubkey> <prev>
expect_appcast_fail() {
  local want="$1"; shift
  local out
  if out="$("$here/check-appcast.sh" "$@" 2>&1)"; then echo "appcast gate should have failed ($want)" >&2; exit 1; fi
  case "$out" in *"$want"*) echo "  appcast gate: $want" ;; *) echo "appcast gate failed for the wrong reason (wanted '$want'): $out" >&2; exit 1 ;; esac
}
expect_appcast_fail "signature does not verify" "$ac/good.xml" "$ac/CeiboCap-1.2.3.dmg" "$ac_other_pub" 63      # wrong key
appcast_xml 64 "$ac_url" "$ac_len" "$ac_other_sig" > "$ac/badsig.xml"
expect_appcast_fail "signature does not verify" "$ac/badsig.xml" "$ac/CeiboCap-1.2.3.dmg" "$ac_pub" 63         # wrong signature
cp "$ac/CeiboCap-1.2.3.dmg" "$ac/tampered.dmg"; echo x >> "$ac/tampered.dmg"
expect_appcast_fail "length $ac_len does not match the dmg size $((ac_len + 2))" "$ac/good.xml" "$ac/tampered.dmg" "$ac_pub" 63
expect_appcast_fail "sparkle:version 64 is not greater than the previous build 64" "$ac/good.xml" "$ac/CeiboCap-1.2.3.dmg" "$ac_pub" 64
expect_appcast_fail "sparkle:version 64 is not greater than the previous build 70" "$ac/good.xml" "$ac/CeiboCap-1.2.3.dmg" "$ac_pub" 70
appcast_xml 6x "$ac_url" "$ac_len" "$ac_sig" > "$ac/nonint.xml"
expect_appcast_fail "sparkle:version '6x' is not an integer" "$ac/nonint.xml" "$ac/CeiboCap-1.2.3.dmg" "$ac_pub" 63
sed 's|</channel>||' "$ac/good.xml" > "$ac/malformed.xml"
expect_appcast_fail "not well-formed XML" "$ac/malformed.xml" "$ac/CeiboCap-1.2.3.dmg" "$ac_pub" 63
appcast_xml 64 "https://example.com/CeiboCap-1.2.3.dmg" "$ac_len" "$ac_sig" > "$ac/url.xml"
expect_appcast_fail "enclosure url does not match" "$ac/url.xml" "$ac/CeiboCap-1.2.3.dmg" "$ac_pub" 63
appcast_xml 64 "${ac_url%1.2.3.dmg}1.2.4.dmg" "$ac_len" "$ac_sig" > "$ac/url2.xml"
expect_appcast_fail "enclosure url does not match" "$ac/url2.xml" "$ac/CeiboCap-1.2.3.dmg" "$ac_pub" 63
sed 's| sparkle:edSignature="[^"]*"||' "$ac/good.xml" > "$ac/nosig.xml"
expect_appcast_fail "enclosure has no sparkle:edSignature" "$ac/nosig.xml" "$ac/CeiboCap-1.2.3.dmg" "$ac_pub" 63
sed 's| length="[^"]*"||' "$ac/good.xml" > "$ac/nolen.xml"
expect_appcast_fail "enclosure has no length" "$ac/nolen.xml" "$ac/CeiboCap-1.2.3.dmg" "$ac_pub" 63
sed 's|<enclosure [^>]*/>||' "$ac/good.xml" > "$ac/noenc.xml"
expect_appcast_fail "item has no enclosure" "$ac/noenc.xml" "$ac/CeiboCap-1.2.3.dmg" "$ac_pub" 63
sed 's|<item>|<item><title>x</title></item><item>|' "$ac/good.xml" > "$ac/two.xml"
expect_appcast_fail "expected exactly one <item>, found 2" "$ac/two.xml" "$ac/CeiboCap-1.2.3.dmg" "$ac_pub" 63
sed '/shortVersionString/d' "$ac/good.xml" > "$ac/noshort.xml"
expect_appcast_fail "item has no sparkle:shortVersionString" "$ac/noshort.xml" "$ac/CeiboCap-1.2.3.dmg" "$ac_pub" 63
expect_appcast_fail "previous build 'abc' is not an integer" "$ac/good.xml" "$ac/CeiboCap-1.2.3.dmg" "$ac_pub" abc
expect_appcast_fail "public key is not a base64 Ed25519 key" "$ac/good.xml" "$ac/CeiboCap-1.2.3.dmg" "Zm9v" 63
# --- automatic rerun decision (should-rerun-failed.sh; fixture JSON shaped like the jobs API) ---
# A job GitHub cancelled after ~15 min without a runner looks like this (run 46749393557): empty name, id 0.
starved='{"name":"build-macos","conclusion":"cancelled","runner_name":"","runner_id":0}'
failed='{"name":"macos","conclusion":"failure","runner_name":"GitHub Actions 12","runner_id":12}'
ok='{"name":"rust (ubuntu-latest)","conclusion":"success","runner_name":"GitHub Actions 3","runner_id":3}'
# expect_decision <name> <wanted prefix> <attempt> <stdin>
expect_decision() {
  local got
  got="$(printf '%s' "$4" | RUN_ATTEMPT="$3" "$here/should-rerun-failed.sh")" || { echo "rerun decision exited non-zero: $1" >&2; exit 1; }
  case "$got" in "$2"*) echo "  rerun decision: $1 -> $got" ;; *) echo "rerun decision '$1': wanted '$2', got '$got'" >&2; exit 1 ;; esac
}
expect_decision "runner-starved cancelled" rerun 1 "{\"jobs\":[$ok,$starved]}"
expect_decision "starved, null runner fields" rerun 1 '{"jobs":[{"name":"appcast","conclusion":"cancelled","runner_name":null,"runner_id":null}]}'
expect_decision "starved over two pages" rerun 2 "{\"jobs\":[$ok]}{\"jobs\":[$starved]}"
expect_decision "real failure" "skip: real failure in macos" 1 "{\"jobs\":[$ok,$failed]}"
expect_decision "mixed starved + real" "skip: real failure" 1 "{\"jobs\":[$starved,$failed]}"
expect_decision "cancelled with a runner" "skip: real failure" 1 '{"jobs":[{"name":"x","conclusion":"cancelled","runner_name":"r","runner_id":7}]}'
expect_decision "attempt 3 (cap)" "skip: attempt 3" 3 "{\"jobs\":[$starved]}"
expect_decision "all success" "skip: no failed" 1 "{\"jobs\":[$ok]}"
expect_decision "empty input" "skip: no jobs" 1 ""
expect_decision "bad attempt" "skip: RUN_ATTEMPT" x "{\"jobs\":[$starved]}"
# Large job lists (> pipe buffer): the decision must not depend on a pipe that can die of SIGPIPE.
big_jobs() { jq -n --argjson last "$1" '{jobs: ([range(0;3000) | {name: "job \(.)", conclusion: "success", runner_name: "GitHub Actions \(.)", runner_id: (. + 1)}] + [$last])}'; }
big_jobs "$starved" > "$tmp/big-starved.json"; big_jobs "$failed" > "$tmp/big-failed.json"
[ "$(wc -c < "$tmp/big-starved.json")" -ge 300000 ] || { echo "big fixture is too small" >&2; exit 1; }
expect_decision "big input, starved" rerun 1 "$(cat "$tmp/big-starved.json")"
expect_decision "big input, real failure" "skip: real failure in macos" 1 "$(cat "$tmp/big-failed.json")"

# --- swift build retry helper (Builds/macos/build.sh sourced with CEIBO_RETRY_ONLY=1; stubs on PATH) ---
r="$tmp/retry"; mkdir -p "$r/bin"
cat > "$r/bin/flaky" <<'STUB'
#!/bin/bash
# counts calls in $STUB_DIR/calls; fails while the count is below $STUB_OK_AT (0 = never succeeds) with code 7
n=$(( $(cat "$STUB_DIR/calls" 2>/dev/null || echo 0) + 1 )); echo "$n" > "$STUB_DIR/calls"
[ "$STUB_OK_AT" -ne 0 ] && [ "$n" -ge "$STUB_OK_AT" ] && exit 0
exit 7
STUB
printf '#!/bin/bash\necho "$1" >> "$STUB_DIR/sleeps"\n' > "$r/bin/sleep"
chmod +x "$r/bin/flaky" "$r/bin/sleep"
# expect_retry <name> <ok at call> <wanted exit> <wanted calls> <wanted sleeps>
expect_retry() {
  rm -f "$r/calls" "$r/sleeps"
  local rc=0
  ( export PATH="$r/bin:$PATH" STUB_DIR="$r" STUB_OK_AT="$2" CEIBO_RETRY_ONLY=1 CEIBO_RETRY_PAUSE=3
    . "$here/../macos/build.sh"; retry flaky arg ) 2>/dev/null || rc=$?
  local calls sleeps
  calls="$(cat "$r/calls" 2>/dev/null || echo 0)"; sleeps=0; if [ -f "$r/sleeps" ]; then sleeps=$(( $(wc -l < "$r/sleeps") )); fi
  [ "$rc" = "$3" ] && [ "$calls" = "$4" ] && [ "$sleeps" = "$5" ] || { echo "retry '$1': wanted exit $3, $4 calls, $5 sleeps; got $rc, $calls, $sleeps" >&2; exit 1; }
  if [ "$5" != 0 ]; then [ "$(cat "$r/sleeps")" = 3 ] || { echo "retry '$1': CEIBO_RETRY_PAUSE was not used" >&2; exit 1; }; fi
  echo "  build retry: $1 -> exit $rc, $calls calls, $sleeps sleeps"
}
expect_retry "succeeds first time" 1 0 1 0
expect_retry "fails once then succeeds" 2 0 2 1
expect_retry "always fails (code 7)" 0 7 2 1
# --- Linux glibc baseline: build.sh --max-glibc reads `objdump -T` text on stdin ------------
glibc_sample='
ceibo-app:     file format elf64-x86-64

DYNAMIC SYMBOL TABLE:
0000000000000000      DF *UND*	0000000000000000 (GLIBC_2.2.5) malloc
0000000000000000      DF *UND*	0000000000000000 (GLIBC_2.34) __libc_start_main
0000000000000000      DF *UND*	0000000000000000 (GLIBC_2.9) pipe2
0000000000000000  w   DF *UND*	0000000000000000 (GLIBC_PRIVATE) __x
0000000000000000      DF *UND*	0000000000000000 (GLIBCXX_3.4.30) _ZSt
0000000000000000      DF *UND*	0000000000000000  GLIBC_2.17  clock_gettime'
got="$(printf '%s\n' "$glibc_sample" | "$here/../linux/build.sh" --max-glibc)"
[ "$got" = "2.34" ] || { echo "max GLIBC: wanted 2.34, got '$got'" >&2; exit 1; }
got="$(printf 'no versions here\n' | "$here/../linux/build.sh" --max-glibc)"
[ -z "$got" ] || { echo "max GLIBC without symbols: wanted empty, got '$got'" >&2; exit 1; }
for pair in "2.35 2.35 0" "2.34 2.35 0" "2.36 2.35 1" "2.10 2.9 1" "2.9 2.10 0"; do
  set -- $pair
  if "$here/../linux/build.sh" --glibc-above "$1" "$2"; then r=1; else r=0; fi
  [ "$r" = "$3" ] || { echo "--glibc-above $1 $2: wanted $3, got $r" >&2; exit 1; }
done
# --glibc-above with a missing argument: usage on stderr, exit 2.
for args in "" "2.35"; do
  set +e; err="$("$here/../linux/build.sh" --glibc-above $args 2>&1 >/dev/null)"; r=$?; set -e
  [ "$r" = 2 ] || { echo "--glibc-above '$args': wanted exit 2, got $r" >&2; exit 1; }
  case "$err" in *"usage: build.sh --glibc-above"*) ;; *) echo "--glibc-above '$args': no usage, got '$err'" >&2; exit 1 ;; esac
done
# --- Linux glibc gate: build.sh --check-glibc <binary> runs `objdump -T` from PATH (stubbed) --
# A `cargo` stub that fails guards against a hook falling through to a real build.
stub="$tmp/glibc-stub"; mkdir -p "$stub"
printf '#!/bin/sh\necho "cargo must not run" >&2; exit 99\n' > "$stub/cargo"
# Minimal PATH without objdump nor cargo, for the "objdump missing" cases.
bare="$tmp/glibc-bare"; mkdir -p "$bare"
for t in bash env grep sed sort tail dirname; do ln -sf "$(command -v "$t")" "$bare/$t"; done
chmod +x "$stub/cargo"
# check_glibc <label> <path> <objdump output|FAIL|MISSING> <max|-> <wanted exit> <wanted text>
check_glibc() {
  local p="$stub:$PATH"
  case "$3" in
    FAIL) printf '#!/bin/sh\necho boom >&2; exit 3\n' > "$stub/objdump" ;;
    MISSING) p="$bare" ;;
    *) printf '#!/bin/sh\ncat <<EOF\n%s\nEOF\n' "$3" > "$stub/objdump" ;;
  esac
  [ ! -f "$stub/objdump" ] || chmod +x "$stub/objdump"
  set +e
  if [ "$4" = - ]; then out="$(env -u CEIBO_GLIBC_MAX PATH="$p" "$here/../linux/build.sh" --check-glibc /x/ceibo-app 2>&1)"
  else out="$(CEIBO_GLIBC_MAX="$4" PATH="$p" "$here/../linux/build.sh" --check-glibc /x/ceibo-app 2>&1)"; fi
  r=$?; set -e
  [ "$r" = "$5" ] || { echo "check-glibc $1: wanted exit $5, got $r ($out)" >&2; exit 1; }
  case "$out" in *"$6"*) ;; *) echo "check-glibc $1: wanted '$6', got '$out'" >&2; exit 1 ;; esac
}
check_glibc "above baseline" x "$glibc_sample" 2.33 1 "ceibo-app needs GLIBC_2.34, above the baseline 2.33"
check_glibc "at baseline" x "$glibc_sample" 2.34 0 "ceibo-app needs GLIBC_2.34 (baseline: 2.34)"
check_glibc "below baseline" x "$glibc_sample" 2.35 0 "ceibo-app needs GLIBC_2.34 (baseline: 2.35)"
check_glibc "set, no symbol" x "no versions here" 2.35 1 "No GLIBC_x.y symbol found in ceibo-app"
check_glibc "set, objdump fails" x FAIL 2.35 1 "objdump failed or is missing; cannot enforce the GLIBC baseline 2.35"
check_glibc "set, objdump missing" x MISSING 2.35 1 "objdump failed or is missing; cannot enforce the GLIBC baseline 2.35"
check_glibc "unset, objdump fails" x FAIL - 0 "Notice: objdump failed or is missing; GLIBC version not reported"
check_glibc "unset, objdump missing" x MISSING - 0 "Notice: objdump failed or is missing; GLIBC version not reported"
check_glibc "unset, symbol" x "$glibc_sample" - 0 "ceibo-app needs GLIBC_2.34 (baseline: not enforced)"
# --- update-brew.sh: cask + formula update logic (no network, no git: `apply` edits a fixture tree) --
ub="$here/update-brew.sh"
for v in 1.2.3 10.0.0; do "$ub" validate-version "$v" || { echo "valid version $v refused" >&2; exit 1; }; done
for v in v1.2.3 1.2 1.2.3-rc1 "" "1.2.3 "; do
  if "$ub" validate-version "$v" 2>/dev/null; then echo "invalid version '$v' accepted" >&2; exit 1; fi
done
"$ub" is-newer 0.9.8 0.9.10 || { echo "0.9.10 should be newer than 0.9.8" >&2; exit 1; }
for pair in "1.0.0 1.0.0" "1.0.0 0.9.9" "0.9.10 0.9.8"; do
  if "$ub" is-newer $pair; then echo "is-newer $pair should refuse (never backwards)" >&2; exit 1; fi
done
h1=$(printf 'a%.0s' $(seq 64)); h2=$(printf 'b%.0s' $(seq 64)); h3=$(printf 'c%.0s' $(seq 64)); h0=$(printf '0%.0s' $(seq 64))
sums="$tmp/SHA256SUMS"
printf '%s  CeiboCap-2.0.0.dmg\n%s  ceibo-2.0.0-linux-x86_64.tar.gz\n%s  ceibo-2.0.0-gnome-extension.zip\n%s  xCeiboCap-2.0.0.dmg\n' "$h1" "$h2" "$h3" "$h0" > "$sums"
[ "$("$ub" sha "$sums" CeiboCap-2.0.0.dmg)" = "$h1" ] || { echo "sha lookup failed" >&2; exit 1; }
[ "$("$ub" sha "$sums" ceibo-2.0.0-gnome-extension.zip)" = "$h3" ] || { echo "sha lookup (zip) failed" >&2; exit 1; }
if "$ub" sha "$sums" CeiboCap-9.9.9.dmg >/dev/null 2>&1; then echo "sha of a missing line should fail" >&2; exit 1; fi
if "$ub" sha "$sums" 'CeiboCap-2.0.0.dm.' >/dev/null 2>&1; then echo "sha lookup must be literal, not a regex" >&2; exit 1; fi
# brew_tree <dir> <cask version> <formula version|none>: a fixture checkout.
brew_tree() {
  mkdir -p "$1/Casks"
  cp "$here/../../Casks/ceibo-cap.rb" "$1/Casks/ceibo-cap.rb"
  sed -i.bak -E "s/^  version \".*\"$/  version \"$2\"/" "$1/Casks/ceibo-cap.rb"; rm -f "$1/Casks/ceibo-cap.rb.bak"
  [ "$3" = none ] && return 0
  mkdir -p "$1/Formula"
  cat > "$1/Formula/ceibo-cap.rb" <<EOF
class CeiboCap < Formula
  desc "Screen recorder"
  url "https://github.com/fcireza/ceibo-cap/releases/download/v$3/ceibo-$3-linux-x86_64.tar.gz"
  sha256 "$h0"

  resource "gnome-extension" do
    url "https://github.com/fcireza/ceibo-cap/releases/download/v$3/ceibo-$3-gnome-extension.zip"
    sha256 "$h0"
  end
end
EOF
}
# apply_ok <label> <dir> <sums> <wanted stdout>
apply_ok() {
  set +e; out="$("$ub" apply 2.0.0 "$3" "$2" 2>&1)"; r=$?; set -e
  [ "$r" = 0 ] || { echo "apply $1: exit $r ($out)" >&2; exit 1; }
  case "$out" in *"$4"*) ;; *) echo "apply $1: wanted '$4', got '$out'" >&2; exit 1 ;; esac
}
b="$tmp/brew-both"; brew_tree "$b" 1.0.0 1.0.0
apply_ok both "$b" "$sums" "updated: Casks/ceibo-cap.rb Formula/ceibo-cap.rb"
grep -qx "  version \"2.0.0\"" "$b/Casks/ceibo-cap.rb" && grep -qx "  sha256 \"$h1\"" "$b/Casks/ceibo-cap.rb" || { echo "cask not updated" >&2; exit 1; }
rel="https://github.com/fcireza/ceibo-cap/releases/download/v2.0.0"
grep -qx "  url \"$rel/ceibo-2.0.0-linux-x86_64.tar.gz\"" "$b/Formula/ceibo-cap.rb" && grep -qx "  sha256 \"$h2\"" "$b/Formula/ceibo-cap.rb" \
  && grep -qx "    url \"$rel/ceibo-2.0.0-gnome-extension.zip\"" "$b/Formula/ceibo-cap.rb" \
  && grep -qx "    sha256 \"$h3\"" "$b/Formula/ceibo-cap.rb" || { echo "formula not updated: $(cat "$b/Formula/ceibo-cap.rb")" >&2; exit 1; }
! grep -Eq '1\.0\.0|version' "$b/Formula/ceibo-cap.rb" || { echo "formula kept an old version or gained a version line" >&2; exit 1; }
apply_ok "nothing to do" "$b" "$sums" "nothing to do"
cp "$b/Casks/ceibo-cap.rb" "$tmp/cask.snap"; cp "$b/Formula/ceibo-cap.rb" "$tmp/formula.snap"
set +e; "$ub" apply 1.5.0 "$sums" "$b" >/dev/null 2>&1; set -e        # an older release never moves anything back
cmp -s "$b/Casks/ceibo-cap.rb" "$tmp/cask.snap" && cmp -s "$b/Formula/ceibo-cap.rb" "$tmp/formula.snap" || { echo "apply moved backwards" >&2; exit 1; }
lin="$tmp/SHA256SUMS.nolinux"; grep -v 'gnome-extension' "$sums" > "$lin"
c="$tmp/brew-noassets"; brew_tree "$c" 1.0.0 1.0.0
apply_ok "linux assets missing" "$c" "$lin" "updated: Casks/ceibo-cap.rb"
grep -qx '  version "2.0.0"' "$c/Casks/ceibo-cap.rb" || { echo "cask not updated when linux assets missing" >&2; exit 1; }
grep -q '/v1.0.0/ceibo-1.0.0-linux' "$c/Formula/ceibo-cap.rb" && ! grep -q "$h2" "$c/Formula/ceibo-cap.rb" || { echo "formula touched without linux assets" >&2; exit 1; }
f="$tmp/brew-formula-behind"; brew_tree "$f" 2.0.0 1.0.0; cp "$f/Casks/ceibo-cap.rb" "$tmp/cask2.snap"
apply_ok "formula only behind" "$f" "$sums" "updated: Formula/ceibo-cap.rb"
cmp -s "$f/Casks/ceibo-cap.rb" "$tmp/cask2.snap" || { echo "current cask was edited" >&2; exit 1; }
grep -q '/v2.0.0/ceibo-2.0.0-linux-x86_64.tar.gz"$' "$f/Formula/ceibo-cap.rb" || { echo "behind formula not updated" >&2; exit 1; }
k="$tmp/brew-cask-only"; brew_tree "$k" 1.0.0 none
apply_ok "no formula file" "$k" "$sums" "updated: Casks/ceibo-cap.rb"
[ ! -e "$k/Formula" ] || { echo "formula created out of nothing" >&2; exit 1; }
nodmg="$tmp/SHA256SUMS.nodmg"; grep -v 'CeiboCap-2' "$sums" > "$nodmg"
m="$tmp/brew-nodmg"; brew_tree "$m" 1.0.0 1.0.0; cp "$m/Formula/ceibo-cap.rb" "$tmp/formula3.snap"
set +e; out="$("$ub" apply 2.0.0 "$nodmg" "$m" 2>&1)"; r=$?; set -e
[ "$r" != 0 ] || { echo "apply should fail when the cask is behind and the dmg has no sha" >&2; exit 1; }
case "$out" in *"No SHA-256 for CeiboCap-2.0.0.dmg"*) ;; *) echo "wrong error: $out" >&2; exit 1 ;; esac
cmp -s "$m/Formula/ceibo-cap.rb" "$tmp/formula3.snap" || { echo "formula edited before a failing cask lookup" >&2; exit 1; }
# A formula that breaks the contract never blocks the cask: warning, formula skipped byte-identical, cask updated.
bad_formula() { # <label> <sed expression> <wanted reason>
  local x="$tmp/brew-bad-$1"; brew_tree "$x" 1.0.0 1.0.0
  sed -i.bak -E "$2" "$x/Formula/ceibo-cap.rb"; rm -f "$x/Formula/ceibo-cap.rb.bak"
  cp "$x/Formula/ceibo-cap.rb" "$tmp/bad.snap"
  set +e; out="$("$ub" apply 2.0.0 "$sums" "$x" 2>&1)"; r=$?; set -e
  [ "$r" = 0 ] || { echo "bad formula $1: exit $r ($out)" >&2; exit 1; }
  case "$out" in *"::warning::"*"$3"*) ;; *) echo "bad formula $1: wanted warning '$3', got '$out'" >&2; exit 1 ;; esac
  case "$out" in *"updated: Casks/ceibo-cap.rb"*"skipped: Formula/ceibo-cap.rb ("*"$3"*) ;; *) echo "bad formula $1: wanted cask updated + formula skipped, got '$out'" >&2; exit 1 ;; esac
  grep -qx '  version "2.0.0"' "$x/Casks/ceibo-cap.rb" || { echo "bad formula $1: cask not updated" >&2; exit 1; }
  cmp -s "$x/Formula/ceibo-cap.rb" "$tmp/bad.snap" || { echo "bad formula $1: formula edited" >&2; exit 1; }
}
bad_formula version-line 's/^  sha256 (.*)$/  version "1.0.0"\
  sha256 \1/' "unexpected version line"
bad_formula interp-url 's|v1\.0\.0/ceibo-1\.0\.0-linux|v#{version}/ceibo-#{version}-linux|' "expected one class-level url"
bad_formula no-res-sha 's/^    sha256 .*$//' "expected one sha256 line inside resource"
bad_formula res-url-mismatch 's|v1\.0\.0/ceibo-1\.0\.0-gnome|v0.9.0/ceibo-0.9.0-gnome|' "expected one gnome-extension url"
bad_formula short-sha 's/^  sha256 "0(0*)"$/  sha256 "\1"/' "expected one class-level sha256 line"
bad_formula long-res-sha 's/^    sha256 "(0*)"$/    sha256 "\10"/' "expected one sha256 line inside resource"
# Missing Linux assets also report the skip (it ends up in the PR body).
case "$("$ub" apply 2.0.0 "$lin" "$(b2="$tmp/brew-noassets2"; brew_tree "$b2" 1.0.0 1.0.0; echo "$b2")" 2>&1)" in
  *"::warning::"*"skipped: Formula/ceibo-cap.rb (Linux assets"*) ;; *) echo "missing linux assets: no warning/skip line" >&2; exit 1 ;; esac
bad_formula res-url-near-miss 's|ceibo-1\.0\.0-gnome-extension\.zip|ceibo-1.0.0-gnome-extensionXzip|' "expected one gnome-extension url"
# The cask is the macOS channel: off-contract is a hard error and nothing (cask nor formula) is edited.
bad_cask() { # <label> <sed expression>
  local x="$tmp/brew-badcask-$1"; brew_tree "$x" 1.0.0 1.0.0
  sed -i.bak -E "$2" "$x/Casks/ceibo-cap.rb"; rm -f "$x/Casks/ceibo-cap.rb.bak"
  cp "$x/Casks/ceibo-cap.rb" "$tmp/bc.snap"; cp "$x/Formula/ceibo-cap.rb" "$tmp/bf.snap"
  set +e; out="$("$ub" apply 2.0.0 "$sums" "$x" 2>&1)"; r=$?; set -e
  [ "$r" != 0 ] || { echo "bad cask $1 accepted: $out" >&2; exit 1; }
  case "$out" in *"Casks/ceibo-cap.rb: expected"*) ;; *) echo "bad cask $1: wrong error '$out'" >&2; exit 1 ;; esac
  cmp -s "$x/Casks/ceibo-cap.rb" "$tmp/bc.snap" && cmp -s "$x/Formula/ceibo-cap.rb" "$tmp/bf.snap" || { echo "bad cask $1: files edited" >&2; exit 1; }
}
bad_cask two-versions 's/^  version (.*)$/  version \1\
  version \1/'
bad_cask short-sha 's/^  sha256 "[0-9a-f](.*)"$/  sha256 "\1"/'
bad_cask no-sha 's/^  sha256 .*$//'
bad_cask bad-version 's/^  version ".*"$/  version "1.0"/'
# The real Formula/ceibo-cap.rb (with its inline ceibo-app wrapper heredoc) keeps the update contract: apply
# rewrites exactly its two url and two sha256 lines and nothing else.
# Frozen copy (fixtures/ceibo-cap.pre-arm.rb = Formula/ceibo-cap.rb at main 60956bba, x86_64-only): the live file
# changes with every release (and gains the arm block), so these exact-content checks never read it.
pre_arm="$here/fixtures/ceibo-cap.pre-arm.rb"
rf="$tmp/brew-realformula"; brew_tree "$rf" 1.0.0 none; mkdir -p "$rf/Formula"
cp "$pre_arm" "$rf/Formula/ceibo-cap.rb"
apply_ok "real formula" "$rf" "$sums" "updated: Casks/ceibo-cap.rb Formula/ceibo-cap.rb"
grep -q '^  url "https://github.com/fcireza/ceibo-cap/releases/download/v2.0.0/ceibo-2.0.0-linux-x86_64.tar.gz"$' "$rf/Formula/ceibo-cap.rb" \
  && grep -q "^  sha256 \"$h2\"$" "$rf/Formula/ceibo-cap.rb" && grep -q "^    sha256 \"$h3\"$" "$rf/Formula/ceibo-cap.rb" \
  || { echo "real formula: url/sha256 not updated" >&2; exit 1; }
[ "$(diff "$pre_arm" "$rf/Formula/ceibo-cap.rb" | grep -c '^>')" = 4 ] \
  || { echo "real formula: apply changed more than the 4 url/sha256 lines" >&2; exit 1; }

# --- update-brew.sh: ARM Linux (on_linux > on_arm block with the aarch64 url + sha256) -------------
h4=$(printf 'd%.0s' $(seq 64))
armsums="$tmp/SHA256SUMS.arm"; { cat "$sums"; printf '%s  ceibo-2.0.0-linux-aarch64.tar.gz\n' "$h4"; } > "$armsums"
arm_block() { # <version> <sha>: the exact block update-brew.sh writes and maintains
  printf '  on_linux do\n    on_arm do\n      url "https://github.com/fcireza/ceibo-cap/releases/download/v%s/ceibo-%s-linux-aarch64.tar.gz"\n      sha256 "%s"\n    end\n  end\n' "$1" "$1" "$2"
}
# arm_tree <dir> <cask v> <formula v>: fixture formula that already has the arm block (no depends_on arch).
arm_tree() {
  brew_tree "$1" "$2" "$3"
  blk="$(arm_block "$3" "$h0")" awk '/^  resource "gnome-extension" do$/ { print "  depends_on :linux"; print ""; print ENVIRON["blk"]; print "" } { print }' \
    "$1/Formula/ceibo-cap.rb" > "$1/f.tmp" && mv "$1/f.tmp" "$1/Formula/ceibo-cap.rb"
}
# Both assets: x86_64, aarch64 and the extension all move to 2.0.0.
ab="$tmp/brew-arm-both"; arm_tree "$ab" 1.0.0 1.0.0
apply_ok "arm both assets" "$ab" "$armsums" "updated: Casks/ceibo-cap.rb Formula/ceibo-cap.rb"
[ "$(blk="$(arm_block 2.0.0 "$h4")" awk 'BEGIN { n = split(ENVIRON["blk"], w, "\n") } { l[NR] = $0 } END { for (i = 1; i <= NR; i++) { ok = 1; for (j = 1; j <= n; j++) if (l[i + j - 1] != w[j]) ok = 0; if (ok) c++ } print c + 0 }' "$ab/Formula/ceibo-cap.rb")" = 1 ] \
  && grep -qx "  sha256 \"$h2\"" "$ab/Formula/ceibo-cap.rb" && grep -qx "    sha256 \"$h3\"" "$ab/Formula/ceibo-cap.rb" \
  && ! grep -q '1\.0\.0' "$ab/Formula/ceibo-cap.rb" || { echo "arm formula not fully updated: $(cat "$ab/Formula/ceibo-cap.rb")" >&2; exit 1; }
apply_ok "arm nothing to do" "$ab" "$armsums" "nothing to do"
# Arm block present, aarch64 asset missing (BUILD_LINUX_ARM off): the whole formula is skipped (both arches
# stay on the same release), with the warning; the cask is still updated.
am="$tmp/brew-arm-missing"; arm_tree "$am" 1.0.0 1.0.0; cp "$am/Formula/ceibo-cap.rb" "$tmp/armmiss.snap"
set +e; out="$("$ub" apply 2.0.0 "$sums" "$am" 2>&1)"; r=$?; set -e
[ "$r" = 0 ] || { echo "arm missing: exit $r ($out)" >&2; exit 1; }
case "$out" in *"::warning::Formula/ceibo-cap.rb skipped: aarch64 asset of 2.0.0 missing from SHA256SUMS"*"updated: Casks/ceibo-cap.rb"*"skipped: Formula/ceibo-cap.rb (aarch64 asset of 2.0.0 missing"*) ;;
  *) echo "arm missing: wanted warning + cask updated + formula skipped, got '$out'" >&2; exit 1 ;; esac
grep -qx '  version "2.0.0"' "$am/Casks/ceibo-cap.rb" && cmp -s "$am/Formula/ceibo-cap.rb" "$tmp/armmiss.snap" \
  || { echo "arm missing: cask not updated or formula edited" >&2; exit 1; }
# No arm block and no aarch64 asset: today's behaviour (x86_64 + extension only), checked above by "both".
# A malformed arm block never blocks the cask: warning, formula byte-identical, cask updated.
bad_arm() { # <label> <sed expression> <wanted reason>
  local x="$tmp/brew-badarm-$1"; arm_tree "$x" 1.0.0 1.0.0
  sed -i.bak -E "$2" "$x/Formula/ceibo-cap.rb"; rm -f "$x/Formula/ceibo-cap.rb.bak"
  cp "$x/Formula/ceibo-cap.rb" "$tmp/badarm.snap"
  set +e; out="$("$ub" apply 2.0.0 "$armsums" "$x" 2>&1)"; r=$?; set -e
  [ "$r" = 0 ] || { echo "bad arm $1: exit $r ($out)" >&2; exit 1; }
  case "$out" in *"::warning::"*"$3"*"updated: Casks/ceibo-cap.rb"*"skipped: Formula/ceibo-cap.rb ("*"$3"*) ;;
    *) echo "bad arm $1: wanted warning '$3' + cask updated + formula skipped, got '$out'" >&2; exit 1 ;; esac
  grep -qx '  version "2.0.0"' "$x/Casks/ceibo-cap.rb" || { echo "bad arm $1: cask not updated" >&2; exit 1; }
  cmp -s "$x/Formula/ceibo-cap.rb" "$tmp/badarm.snap" || { echo "bad arm $1: formula edited" >&2; exit 1; }
}
# Multi-line sed fixtures use backslash + real newline (POSIX; `\n` in the replacement is GNU-only, older BSD sed
# writes a literal n). strict_arm checks the two-blocks and arch-dep fixtures really hold what they are named for.
strict_arm() { # <label> <wanted line count: grep -cx pattern> <pattern>
  local x="$tmp/brew-badarm-$1"
  [ "$(grep -cx -- "$3" "$x/Formula/ceibo-cap.rb" || true)" = "$2" ] || { echo "bad arm $1: fixture lacks $2 x '$3': $(cat "$x/Formula/ceibo-cap.rb")" >&2; exit 1; }
}
bad_arm url-mismatch 's|v1\.0\.0/ceibo-1\.0\.0-linux-aarch64|v0.9.0/ceibo-0.9.0-linux-aarch64|' "expected the on_arm block"
bad_arm short-sha 's/^      sha256 "0(0*)"$/      sha256 "\1"/' "expected the on_arm block"
bad_arm no-sha 's/^      sha256 .*$//' "expected the on_arm block"
bad_arm no-on-linux 's/^  on_linux do$//' "expected the on_arm block"
bad_arm two-blocks 's/^    on_arm do$/    on_arm do\
    end\
    on_arm do/' "expected the on_arm block"
printf '%s\n' "$out" | grep -qxF '::warning::Formula/ceibo-cap.rb skipped: expected the on_arm block (on_linux > on_arm with url "https://github.com/fcireza/ceibo-cap/releases/download/v1.0.0/ceibo-1.0.0-linux-aarch64.tar.gz" and a 64-hex sha256), once' \
  || { echo "bad arm two-blocks: wrong warning: $out" >&2; exit 1; }
strict_arm two-blocks 2 '    on_arm do'
bad_arm top-level 's/^    on_arm do$/  on_arm do/' "expected the on_arm block"
bad_arm arch-dep 's/^  depends_on :linux$/  depends_on arch: :x86_64\
  depends_on :linux/' "depends_on arch"
printf '%s\n' "$out" | grep -qxF '::warning::Formula/ceibo-cap.rb skipped: unexpected depends_on arch line next to the on_arm block' \
  || { echo "bad arm arch-dep: wrong warning: $out" >&2; exit 1; }
strict_arm arch-dep 1 '  depends_on arch: :x86_64'
strict_arm arch-dep 1 '  depends_on :linux'
# The real formula (no arm block yet; v0.9.17 has no aarch64 asset) still applies unchanged without the asset
# ("real formula" above). When the aarch64 asset first appears, apply ADDS the block after `depends_on :linux`
# and drops `depends_on arch: :x86_64`; nothing else changes.
ra="$tmp/brew-realformula-arm"; brew_tree "$ra" 1.0.0 none; mkdir -p "$ra/Formula"
cp "$pre_arm" "$ra/Formula/ceibo-cap.rb"
grep -qx '  depends_on arch: :x86_64' "$ra/Formula/ceibo-cap.rb" && ! grep -q '^ *on_arm' "$ra/Formula/ceibo-cap.rb" \
  || { echo "fixture ceibo-cap.pre-arm.rb: expected depends_on arch: :x86_64 and no arm block" >&2; exit 1; }
apply_ok "real formula + arm" "$ra" "$armsums" "updated: Casks/ceibo-cap.rb Formula/ceibo-cap.rb"
blk="$(arm_block 2.0.0 "$h4")" awk '{ print } /^  depends_on :linux$/ { print ""; print ENVIRON["blk"] }' "$rf/Formula/ceibo-cap.rb" \
  | grep -vx '  depends_on arch: :x86_64' > "$tmp/real-arm.want"
cmp -s "$tmp/real-arm.want" "$ra/Formula/ceibo-cap.rb" \
  || { echo "real formula + arm: unexpected result: $(diff "$tmp/real-arm.want" "$ra/Formula/ceibo-cap.rb")" >&2; exit 1; }
apply_ok "real formula + arm again" "$ra" "$armsums" "nothing to do"
# The with-ARM shape (generated above) moves all six url/sha256 lines on the next release.
ra3="$tmp/brew-realformula-arm3"; brew_tree "$ra3" 2.0.0 none; mkdir -p "$ra3/Formula"; cp "$ra/Formula/ceibo-cap.rb" "$ra3/Formula/ceibo-cap.rb"
awk '{ h = substr($0, 1, 64); n = substr($0, 67); gsub(/b/, "e", h); gsub(/c/, "f", h); gsub(/d/, "1", h); gsub(/2\.0\.0/, "3.0.0", n); print h "  " n }' \
  "$armsums" > "$tmp/SHA256SUMS.arm3"   # new version, new hashes
set +e; out="$("$ub" apply 3.0.0 "$tmp/SHA256SUMS.arm3" "$ra3" 2>&1)"; r=$?; set -e
[ "$r" = 0 ] && [ "$out" = "updated: Casks/ceibo-cap.rb Formula/ceibo-cap.rb" ] && ! grep -q '2\.0\.0' "$ra3/Formula/ceibo-cap.rb" \
  && [ "$(diff "$ra/Formula/ceibo-cap.rb" "$ra3/Formula/ceibo-cap.rb" | grep -c '^>')" = 6 ] \
  || { echo "with-arm shape: next release not applied to exactly 6 lines: exit $r '$out'" >&2; exit 1; }
# Thin check of the LIVE Formula/ceibo-cap.rb: it keeps the update contract in either shape (with or without the
# arm block). Applying a far-future release with every asset updates it without a skip; nothing is said about
# which shape it has.
lv="$tmp/brew-live"; brew_tree "$lv" 1.0.0 none; mkdir -p "$lv/Formula"; cp "$here/../../Formula/ceibo-cap.rb" "$lv/Formula/ceibo-cap.rb"
sed 's/2\.0\.0/99.0.0/' "$armsums" > "$tmp/SHA256SUMS.live"
set +e; out="$("$ub" apply 99.0.0 "$tmp/SHA256SUMS.live" "$lv" 2>&1)"; r=$?; set -e
[ "$r" = 0 ] && [ "$out" = "updated: Casks/ceibo-cap.rb Formula/ceibo-cap.rb" ] \
  || { echo "live Formula/ceibo-cap.rb breaks the update-brew.sh contract: exit $r '$out'" >&2; exit 1; }
# Adding needs the anchor: a formula without `  depends_on :linux` is skipped (cask still updated).
na="$tmp/brew-arm-noanchor"; brew_tree "$na" 1.0.0 1.0.0; cp "$na/Formula/ceibo-cap.rb" "$tmp/noanchor.snap"
set +e; out="$("$ub" apply 2.0.0 "$armsums" "$na" 2>&1)"; r=$?; set -e
case "$r:$out" in 0:*"::warning::"*"depends_on :linux"*"updated: Casks/ceibo-cap.rb"*"skipped: Formula/ceibo-cap.rb"*) ;;
  *) echo "arm no anchor: got exit $r '$out'" >&2; exit 1 ;; esac
cmp -s "$na/Formula/ceibo-cap.rb" "$tmp/noanchor.snap" || { echo "arm no anchor: formula edited" >&2; exit 1; }

# --- update-brew.sh run: stub gh and git on PATH record their arguments (offline) ---------------
rs="$tmp/run-stub"; mkdir -p "$rs"
cat > "$rs/gh" <<'EOF'
#!/bin/bash
printf 'gh %s\n' "$*" >> "$STUB_LOG"
case "$*" in *"${STUB_GH_FAIL:-@never@}"*) echo "HTTP 502" >&2; exit 1 ;; esac
pg=0; if [ "$1" = api ] && [ "$2" = --paginate ]; then pg=1; shift 2; set -- api "$@"; fi
case "$1 $2" in
  "api repos/o/r/releases/latest") echo "v2.0.0" ;;
  "release download") while [ $# -gt 0 ]; do [ "$1" = --output ] && cp "$STUB_SUMS" "$2"; shift; done ;;
  "pr list") h=""; st=""; lim=30; while [ $# -gt 0 ]; do case "$1" in --head) h="$2" ;; --state) st="$2" ;; --limit) lim="$2" ;; esac; shift; done
     case "$st" in open) list="$STUB_OPEN" ;; merged) list="$STUB_MERGED_PR" ;; *) echo "unexpected state $st" >&2; exit 9 ;; esac
     # like gh: at most --limit results (default 30), filtered by --head first
     i=0; for o in $list; do { [ -z "$h" ] || [ "$o" = "$h" ]; } || continue; i=$((i + 1)); [ "$i" -le "$lim" ] && echo "$o"; done; true ;;
  "pr create") ;;
  api\ repos/o/r/compare/*) b="${2#repos/o/r/compare/main...}"; b="${b%%\?*}"
     # like GitHub: one file per page here, so without --paginate only the first file comes back
     case "$*" in *".files"*)
       i=0; for f in ${STUB_BRANCH_FILES-Casks/ceibo-cap.rb Formula/ceibo-cap.rb}; do i=$((i + 1)); { [ "$pg" = 1 ] || [ "$i" = 1 ]; } && echo "$f"; done; exit 0 ;; esac
     case " $STUB_MERGED " in *" $b "*) echo behind ;; *) echo ahead ;; esac ;;
  *) echo "unexpected gh $*" >&2; exit 9 ;;
esac
EOF
cat > "$rs/git" <<'EOF'
#!/bin/bash
printf 'git %s\n' "$*" >> "$STUB_LOG"
case "$1" in
  ls-remote) b="${!#}"; case " $STUB_REMOTE " in *" $b "*) exit 0 ;; *) exit 2 ;; esac ;;
  config|checkout|commit|push) ;;
  *) echo "unexpected git $*" >&2; exit 9 ;;
esac
EOF
chmod +x "$rs/gh" "$rs/git"
# run_case <label> <cask v> <formula v|none> <sums> <open PR heads> <remote branches> <merged branches>
run_case() {
  local x="$tmp/run-$1"; brew_tree "$x" "$2" "$3"; log="$x.log"; : > "$log"
  set +e
  out="$(cd "$x" && PATH="$rs:$PATH" REPO=o/r STUB_LOG="$log" STUB_SUMS="$4" STUB_OPEN="$5" STUB_REMOTE="$6" STUB_MERGED="$7" "$ub" run 2>&1)"
  r=$?; set -e
  [ "$r" = 0 ] || { echo "run $1: exit $r ($out)" >&2; cat "$log" >&2; exit 1; }
}
want_log() { grep -qF -- "$2" "$log" || { echo "run $1: log lacks '$2': $(cat "$log")" >&2; exit 1; }; }
nolog() { ! grep -qF -- "$2" "$log" || { echo "run $1: log has '$2': $(cat "$log")" >&2; exit 1; }; }
run_case fresh 1.0.0 1.0.0 "$sums" "" "" ""
want_log fresh "git checkout -b brew/ceibo-cap-2.0.0"
want_log fresh "git commit -m chore(brew): ceibo-cap 2.0.0 -- Casks/ceibo-cap.rb Formula/ceibo-cap.rb"
want_log fresh "git push origin brew/ceibo-cap-2.0.0"
want_log fresh "gh pr create --base main --head brew/ceibo-cap-2.0.0 --title chore(brew): ceibo-cap 2.0.0 --body Points the Homebrew files (Casks/ceibo-cap.rb Formula/ceibo-cap.rb)"
run_case skipped 1.0.0 1.0.0 "$lin" "" "" ""
want_log skipped "git commit -m chore(brew): ceibo-cap 2.0.0 -- Casks/ceibo-cap.rb"
nolog skipped "Formula/ceibo-cap.rb Formula"; nolog skipped "-- Casks/ceibo-cap.rb Formula"
want_log skipped "Skipped: Formula/ceibo-cap.rb (Linux assets of 2.0.0 missing from SHA256SUMS)."
run_case open-pr 1.0.0 1.0.0 "$sums" "brew/ceibo-cap-2.0.0" "brew/ceibo-cap-2.0.0" ""
nolog open-pr "pr create"; nolog open-pr "git commit"
run_case nothing 2.0.0 2.0.0 "$sums" "" "" ""
nolog nothing "pr create"; nolog nothing "git commit"
run_case retry 1.0.0 1.0.0 "$sums" "" "brew/ceibo-cap-2.0.0" ""
want_log retry "gh pr create --base main --head brew/ceibo-cap-2.0.0 "; nolog retry "git commit"; nolog retry "git push"
want_log retry "--body Points the Homebrew files (Casks/ceibo-cap.rb Formula/ceibo-cap.rb) at v2.0.0"
# Cask merged earlier for 2.0.0, formula follows: the merged branch is not reused.
run_case follow-up 2.0.0 1.0.0 "$sums" "" "brew/ceibo-cap-2.0.0 brew/ceibo-cap-2.0.0-2" "brew/ceibo-cap-2.0.0 brew/ceibo-cap-2.0.0-2"
want_log follow-up "git checkout -b brew/ceibo-cap-2.0.0-3"
want_log follow-up "git commit -m chore(brew): ceibo-cap 2.0.0 -- Formula/ceibo-cap.rb"
want_log follow-up "gh pr create --base main --head brew/ceibo-cap-2.0.0-3 "
nolog follow-up "--base main --head brew/ceibo-cap-2.0.0 "
run_case open-follow-up 2.0.0 1.0.0 "$sums" "brew/ceibo-cap-2.0.0-2" "brew/ceibo-cap-2.0.0 brew/ceibo-cap-2.0.0-2" "brew/ceibo-cap-2.0.0"
nolog open-follow-up "pr create"
# Squash merges: a merged bot branch compares `ahead`, yet its merged PR makes it spent -> follow-up on -2.
STUB_MERGED_PR="brew/ceibo-cap-2.0.0" run_case squash 2.0.0 1.0.0 "$sums" "" "brew/ceibo-cap-2.0.0" ""
want_log squash "git checkout -b brew/ceibo-cap-2.0.0-2"
want_log squash "gh pr create --base main --head brew/ceibo-cap-2.0.0-2 "; nolog squash "--base main --head brew/ceibo-cap-2.0.0 "
# A closed, unmerged PR (no open, no merged PR, compare ahead) is a leftover: retry on the branch.
run_case closed 1.0.0 1.0.0 "$sums" "" "brew/ceibo-cap-2.0.0" ""
want_log closed "gh pr create --base main --head brew/ceibo-cap-2.0.0 "; nolog closed "git push"
# Leftover holding only the cask while this run would update both: the body lists what the branch holds.
STUB_BRANCH_FILES="Casks/ceibo-cap.rb" run_case retry-fewer 1.0.0 1.0.0 "$sums" "" "brew/ceibo-cap-2.0.0" ""
want_log retry-fewer "--head brew/ceibo-cap-2.0.0 --title chore(brew): ceibo-cap 2.0.0 --body Points the Homebrew files (Casks/ceibo-cap.rb) at v2.0.0"
nolog retry-fewer "git push"
# More than 30 open PRs (gh's default page): the brew PR at the end is still found.
many=""; for i in $(seq 1 40); do many="$many other/branch-$i"; done
run_case many-open 1.0.0 1.0.0 "$sums" "$many brew/ceibo-cap-2.0.0" "brew/ceibo-cap-2.0.0" ""
nolog many-open "pr create"; nolog many-open "git commit"
# An open PR from the pre-rename prefix cask/ceibo-cap-<v> counts as open for that version.
run_case old-prefix 1.0.0 1.0.0 "$sums" "cask/ceibo-cap-2.0.0" "" ""
nolog old-prefix "pr create"; nolog old-prefix "git commit"
# ...but not one for another version.
run_case old-prefix-other 1.0.0 1.0.0 "$sums" "cask/ceibo-cap-1.9.0" "" ""
want_log old-prefix-other "gh pr create --base main --head brew/ceibo-cap-2.0.0 "
# A failed lookup never falls through to the retry path: non-zero exit, no PR.
for fail in "pr list --head brew/ceibo-cap-2.0.0 --state merged" "compare/main...brew/ceibo-cap-2.0.0 --jq .status"; do
  x="$tmp/run-fail"; rm -rf "$x"; brew_tree "$x" 1.0.0 1.0.0; log="$x.log"; : > "$log"
  set +e
  out="$(cd "$x" && PATH="$rs:$PATH" REPO=o/r STUB_LOG="$log" STUB_SUMS="$sums" STUB_OPEN="" STUB_REMOTE="brew/ceibo-cap-2.0.0" STUB_MERGED="" STUB_GH_FAIL="$fail" "$ub" run 2>&1)"
  r=$?; set -e
  [ "$r" != 0 ] || { echo "run lookup failure ($fail): exit 0" >&2; exit 1; }
  case "$out" in *"Could not check whether brew/ceibo-cap-2.0.0 was merged"*) ;; *) echo "run lookup failure ($fail): wrong message '$out'" >&2; exit 1 ;; esac
  nolog lookup-failure "pr create"
done
# New stop paths: the open-PR list or the leftover's file list fails, or the leftover holds no Homebrew file.
# run_die <label> <wanted message> <env assignments...>: non-zero exit, message, no PR, no push.
run_die() {
  local label="$1" want="$2"; shift 2
  x="$tmp/run-die-$label"; rm -rf "$x"; brew_tree "$x" 1.0.0 1.0.0; log="$x.log"; : > "$log"
  set +e
  out="$(cd "$x" && env PATH="$rs:$PATH" REPO=o/r STUB_LOG="$log" STUB_SUMS="$sums" STUB_OPEN="" STUB_REMOTE="brew/ceibo-cap-2.0.0" STUB_MERGED="" "$@" "$ub" run 2>&1)"
  r=$?; set -e
  [ "$r" != 0 ] || { echo "run $label: exit 0" >&2; exit 1; }
  case "$out" in *"$want"*) ;; *) echo "run $label: wrong message '$out'" >&2; exit 1 ;; esac
  nolog "$label" "pr create"; nolog "$label" "git push"
}
run_die open-list-fails "Could not list open PRs" STUB_GH_FAIL="pr list --state open"
run_die files-fail "Could not list the files of brew/ceibo-cap-2.0.0" STUB_GH_FAIL=".files[].filename"
run_die no-brew-files "brew/ceibo-cap-2.0.0 holds no Homebrew file changes against main" STUB_BRANCH_FILES="README.md"
run_die empty-files "brew/ceibo-cap-2.0.0 holds no Homebrew file changes against main" STUB_BRANCH_FILES=""
echo "release scripts: ok"
