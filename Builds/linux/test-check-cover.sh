#!/usr/bin/env bash
# Tests the exit codes of `check-cover.sh --self-test` (0 = all cases pass, 3 = a case failed),
# which must not collide with the capture verdicts (1 = FAIL, 2 = not valid). The broken classifier
# is a scratch COPY of the script under $TMPDIR; the real file is never edited. No X11 needed.
set -u
here="$(cd "$(dirname "$0")" && pwd)"
script="$here/check-cover.sh"
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
failures=0
fail() { echo "FAIL: $*" >&2; failures=$((failures + 1)); }
[ -f "$script" ] || { echo "FAIL: script missing: $script" >&2; exit 1; }

# 1. real classifier: exit 0, "self-test: ok" on stdout, nothing on stderr.
out=$(bash "$script" --self-test 2>"$tmp/err"); rc=$?
[ "$rc" -eq 0 ] || fail "real self-test: exit $rc, want 0"
[ "$out" = "self-test: ok" ] || fail "real self-test stdout: '$out'"
[ ! -s "$tmp/err" ] || fail "real self-test wrote to stderr: $(cat "$tmp/err")"

# 2. broken classifier (copy): is_cover_pixel always false -> "magenta only" cases fail -> exit 3.
sed 's/^  \[ "\$1" -ge 200 \] && \[ "\$2" -le 60 \] && \[ "\$3" -ge 200 \]$/  false/' "$script" > "$tmp/broken.sh"
cmp -s "$script" "$tmp/broken.sh" && fail "could not break the scratch copy (sed did not match)"
out=$(bash "$tmp/broken.sh" --self-test 2>"$tmp/err"); rc=$?
[ "$rc" -eq 3 ] || fail "broken self-test: exit $rc, want 3"
case "$out" in *"self-test: ok"*) fail "broken self-test printed ok" ;; esac
grep -q "magenta only" "$tmp/err" || fail "failing case name 'magenta only' not on stderr: $(cat "$tmp/err")"
grep -q "near-magenta" "$tmp/err" || fail "failing case name 'near-magenta' not on stderr"

# 3. broken overlap helper (copy): exit 3 too, names on stderr.
sed 's/^    echo ok$/    echo no/' "$script" > "$tmp/broken2.sh"
cmp -s "$script" "$tmp/broken2.sh" && fail "could not break overlap_verdict in the copy"
bash "$tmp/broken2.sh" --self-test >/dev/null 2>"$tmp/err"; rc=$?
[ "$rc" -eq 3 ] || fail "broken overlap self-test: exit $rc, want 3"
grep -q "overlap" "$tmp/err" || fail "overlap case names not on stderr"

# 4. contract documented, and unchanged entry points keep working.
for flag in --help --print-plan; do
  out=$(bash "$script" "$flag" 2>&1); rc=$?
  [ "$rc" -eq 0 ] || fail "$flag: exit $rc"
  printf '%s\n' "$out" | grep -Eq '(^ *3 .*(failed|broken)|exits 0 = .*, 3 = )' || fail "$flag does not document self-test exit 3"
done
bash "$script" --bogus >/dev/null 2>&1; rc=$?
[ "$rc" -eq 2 ] || fail "unknown option: exit $rc, want 2"
bash -n "$script" || fail "bash -n"

if [ "$failures" -eq 0 ]; then echo "test-check-cover: ok"; else echo "test-check-cover: $failures failure(s)" >&2; exit 1; fi
