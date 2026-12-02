#!/bin/bash
# Smoke test of the release checksum and gate scripts with fake assets (no network, no build).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
d="$tmp/dist"; mkdir "$d"
echo a > "$d/CeiboCap-1.2.3.dmg"; echo "<rss/>" > "$d/appcast.xml"; echo b > "$d/CeiboCap-1.2.3.dSYM.zip"; echo c > "$d/ceibo-1.2.3-linux-x86_64.tar.gz"
echo e > "$d/ceibo-1.2.3-gnome-extension.zip"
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
echo l > "$w/ceibo-2.0.0-linux-x86_64.tar.gz"; echo e > "$w/ceibo-2.0.0-gnome-extension.zip"
echo w > "$w/ceibo-2.0.0-windows-x86_64.zip"
"$here/release-checksums.sh" "$w" >/dev/null
"$here/check-release-assets.sh" "$w" 2.0.0 --linux --windows >/dev/null || { echo "gate failed on a complete linux+windows release" >&2; exit 1; }

: > "$w/CeiboCap-2.0.0.dSYM.zip"                    # a zero-byte asset is not an asset
"$here/release-checksums.sh" "$w" >/dev/null
expect_fail "missing or empty asset: CeiboCap-2.0.0.dSYM.zip" "$w" 2.0.0 --linux --windows

# A name that only matches SHA256SUMS as a regex (dots) must not count as listed.
echo b > "$w/CeiboCap-2.0.0.dSYM.zip"; "$here/release-checksums.sh" "$w" >/dev/null
sed -i.bak 's/ceibo-2.0.0-gnome-extension.zip/ceibo-2.0.0-gnome_extension.zip/' "$w/SHA256SUMS"; rm "$w/SHA256SUMS.bak"
expect_fail "ceibo-2.0.0-gnome-extension.zip is not listed" "$w" 2.0.0 --linux --windows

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
echo "release scripts: ok"
