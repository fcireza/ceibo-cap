#!/usr/bin/env bash
# Tests the ceibo-app wrapper written inline by Formula/ceibo-cap.rb (between the
# `# BEGIN ceibo-app wrapper` / `# END ceibo-app wrapper` markers), with a stub `ldd` and a stub real
# binary on an isolated PATH. Offline; scratch in a fresh temp dir. Bash and `zsh -n` safe.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
formula="$here/../../Formula/ceibo-cap.rb"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

# Extract: the lines between the markers (inclusive), dedented by the heredoc indentation of the BEGIN line.
mkdir -p "$tmp/prefix/bin" "$tmp/prefix/libexec" "$tmp/tools" "$tmp/noldd"
w="$tmp/prefix/bin/ceibo-app"
# extract <formula> <out>: writes the wrapper body; returns 1 with a message when the markers are missing.
extract() {
  awk '/# BEGIN ceibo-app wrapper$/ { on = 1; match($0, /^ */); ind = RLENGTH }
       on { print substr($0, ind + 1) }
       /# END ceibo-app wrapper$/ { on = 0 }' "$1" > "$2"
  grep -q '# END ceibo-app wrapper$' "$2" || { echo "wrapper markers not found in $1" >&2; return 1; }
  # The formula's <<~SH heredoc interpolates #{...}, #$, #@ and processes backslashes, so the raw text
  # extracted here would differ from what Homebrew installs: refuse it.
  if grep -n -e '#{' -e '#\$' -e '#@' -e '\\' "$2" >&2; then
    echo "wrapper in $1 contains #{, #\$, #@ or a backslash: the Ruby heredoc would alter it (installed text != tested text)" >&2
    return 1
  fi
}
# Negative test: a doctored copy with Ruby-heredoc-sensitive text must be refused.
for bad in '#{x}' '#$x' '#@x' 'a\\b'; do
  awk -v bad="$bad" '{ print } /# BEGIN ceibo-app wrapper$/ { print "      echo " bad }' "$formula" > "$tmp/doctored.rb"
  if extract "$tmp/doctored.rb" "$tmp/doctored" 2>"$tmp/doctored.err"; then
    echo "FAIL: guard accepted a wrapper containing '$bad'" >&2; exit 1
  fi
  grep -q 'Ruby heredoc' "$tmp/doctored.err" || { echo "FAIL: guard message missing for '$bad'" >&2; exit 1; }
done
extract "$formula" "$tmp/body" || exit 1
{ echo '#!/bin/sh'; cat "$tmp/body"; } > "$w"
chmod +x "$w"

# Stub real binary: echoes its args to stdout and stderr, exits with $STUB_EXIT, leaves a "ran" mark.
cat > "$tmp/prefix/libexec/ceibo-app" <<'EOF'
#!/bin/sh
echo "out:$*"
echo "err:$*" >&2
: > "$STUB_MARK"
exit "${STUB_EXIT:-0}"
EOF
chmod +x "$tmp/prefix/libexec/ceibo-app"
# Stub ldd: prints $LDD_OUT.
cat > "$tmp/tools/ldd" <<'EOF'
#!/bin/sh
printf '%s\n' "$LDD_OUT"
EOF
chmod +x "$tmp/tools/ldd"
# Minimal tool set the wrapper may use (no ldd in noldd/).
for t in sh awk cat dirname readlink; do
  p="$(command -v "$t")"; ln -s "$p" "$tmp/tools/$t"; ln -s "$p" "$tmp/noldd/$t"
done
printf 'ID=ubuntu\nID_LIKE=debian\n' > "$tmp/os-ubuntu"
printf 'ID="fedora"\n' > "$tmp/os-fedora"
printf 'ID=manjaro\nID_LIKE=arch\n' > "$tmp/os-arch"
printf 'ID=plan9\n' > "$tmp/os-unknown"

fail() { echo "FAIL: $*" >&2; exit 1; }
# run <path dir> <os-release file>: runs the wrapper; sets out, err, rc.
run() {
  local p="$1" os="$2"; shift 2
  rm -f "$tmp/mark"
  set +e
  out="$(env -i PATH="$p" STUB_MARK="$tmp/mark" STUB_EXIT="${STUB_EXIT:-0}" LDD_OUT="${LDD_OUT:-}" \
    CEIBO_OS_RELEASE="$os" "$w" "$@" 2>"$tmp/err")"
  rc=$?
  set -e
  err="$(cat "$tmp/err")"
}
has() { case "$1" in *"$2"*) ;; *) fail "$3: wanted '$2' in: $1" ;; esac; }

ok_ldd="	linux-vdso.so.1 (0x00007ffd)
	libwebkit2gtk-4.1.so.0 => /usr/lib/x86_64-linux-gnu/libwebkit2gtk-4.1.so.0 (0x00007f00)
	libc.so.6 => /lib/x86_64-linux-gnu/libc.so.6 (0x00007f01)"

# 1. All libraries found: exec with the same args; stdout, stderr, exit code pass through.
LDD_OUT="$ok_ldd" STUB_EXIT=3 run "$tmp/tools" "$tmp/os-ubuntu" record --out "a b"
[ "$rc" = 3 ] || fail "all found: exit $rc, wanted 3"
[ "$out" = "out:record --out a b" ] || fail "all found: stdout '$out'"
[ "$err" = "err:record --out a b" ] || fail "all found: stderr '$err'"
[ -e "$tmp/mark" ] || fail "all found: binary not run"

# 2. One missing library on Ubuntu: names the lib and the apt package, exit 127, binary not run.
miss1="$ok_ldd
	libayatana-appindicator3.so.1 => not found"
LDD_OUT="$miss1" run "$tmp/tools" "$tmp/os-ubuntu" settings
[ "$rc" = 127 ] || fail "one missing: exit $rc, wanted 127"
[ ! -e "$tmp/mark" ] || fail "one missing: binary was run"
[ -z "$out" ] || fail "one missing: stdout should be empty, got '$out'"
has "$err" "libayatana-appindicator3.so.1" "one missing"
has "$err" "sudo apt install libayatana-appindicator3-1" "one missing"
case "$err" in *dnf*|*pacman*) fail "one missing on Ubuntu: other families shown: $err" ;; esac
has "$err" "Also needed (not checked here): the tray indicator library (loaded at runtime), ffmpeg and xprop/xwininfo" "one missing"
has "$err" "Debian/Ubuntu: sudo apt install libayatana-appindicator3-1 ffmpeg x11-utils" "one missing"

# Fedora (quoted ID) and Arch (via ID_LIKE).
LDD_OUT="$miss1" run "$tmp/tools" "$tmp/os-fedora"
[ "$rc" = 127 ] || fail "fedora: exit $rc"
has "$err" "sudo dnf install libayatana-appindicator-gtk3" "fedora"
LDD_OUT="$miss1" run "$tmp/tools" "$tmp/os-arch"
has "$err" "sudo pacman -S libayatana-appindicator" "arch"

# 3. Unknown distro (and a missing os-release file): all three families.
for os in "$tmp/os-unknown" "$tmp/does-not-exist"; do
  LDD_OUT="$miss1" run "$tmp/tools" "$os"
  [ "$rc" = 127 ] || fail "unknown ($os): exit $rc"
  has "$err" "apt install libayatana-appindicator3-1" "unknown"
  has "$err" "dnf install libayatana-appindicator-gtk3" "unknown"
  has "$err" "pacman -S libayatana-appindicator" "unknown"
done

# 4. ldd missing: still execs.
run "$tmp/noldd" "$tmp/os-ubuntu" settings
[ "$rc" = 0 ] && [ "$out" = "out:settings" ] && [ -e "$tmp/mark" ] || fail "no ldd: rc=$rc out='$out'"

# 5. Several libraries missing: all listed, with their packages.
miss3="	libwebkit2gtk-4.1.so.0 => not found
	libayatana-appindicator3.so.1 => not found
	libxdo.so.3 => not found
	libweird.so.9 => not found"
LDD_OUT="$miss3" run "$tmp/tools" "$tmp/os-ubuntu"
[ "$rc" = 127 ] && [ ! -e "$tmp/mark" ] || fail "several missing: rc=$rc"
for s in libwebkit2gtk-4.1.so.0 libayatana-appindicator3.so.1 libxdo.so.3 libweird.so.9 \
         libwebkit2gtk-4.1-0 libayatana-appindicator3-1 libxdo3; do
  has "$err" "$s" "several missing"
done
LDD_OUT="$miss3" run "$tmp/tools" "$tmp/os-arch"
has "$err" "sudo pacman -S webkit2gtk-4.1 libayatana-appindicator xdotool" "several missing (arch)"

# 6. Invoked through a symlink (Homebrew links <prefix>/bin/ceibo-app into the Cellar): still finds libexec.
mkdir -p "$tmp/linked"; ln -s "$w" "$tmp/linked/ceibo-app"
w_saved="$w"; w="$tmp/linked/ceibo-app"
LDD_OUT="$ok_ldd" run "$tmp/tools" "$tmp/os-ubuntu" settings
w="$w_saved"
[ "$rc" = 0 ] && [ "$out" = "out:settings" ] || fail "symlink: rc=$rc out='$out'"

# 7. Relative symlink, multi-hop chain (relative + absolute), and the realistic Homebrew layout:
#    <prefix>/bin/ceibo-app -> ../Cellar/ceibo-cap/1.0/bin/ceibo-app (the wrapper), libexec next to it.
runs_via() { # <label> <invoked path>
  w_saved="$w"; w="$2"
  LDD_OUT="$ok_ldd" run "$tmp/tools" "$tmp/os-ubuntu" settings "x y"
  w="$w_saved"
  [ "$rc" = 0 ] && [ "$out" = "out:settings x y" ] && [ -e "$tmp/mark" ] || fail "$1: rc=$rc out='$out' err='$err'"
}
mkdir -p "$tmp/rel/a"; ln -s ../../prefix/bin/ceibo-app "$tmp/rel/a/ceibo-app"
runs_via "relative symlink" "$tmp/rel/a/ceibo-app"
mkdir -p "$tmp/hop/x" "$tmp/hop/y"
ln -s "$tmp/rel/a/ceibo-app" "$tmp/hop/y/ceibo-app"     # absolute -> relative -> wrapper
ln -s ../y/ceibo-app "$tmp/hop/x/ceibo-app"             # relative -> absolute -> ...
runs_via "multi-hop chain" "$tmp/hop/x/ceibo-app"
hb="$tmp/hb"; mkdir -p "$hb/Cellar/ceibo-cap/1.0/bin" "$hb/Cellar/ceibo-cap/1.0/libexec" "$hb/bin" "$hb/opt"
cp "$w" "$hb/Cellar/ceibo-cap/1.0/bin/ceibo-app"
cp "$tmp/prefix/libexec/ceibo-app" "$hb/Cellar/ceibo-cap/1.0/libexec/ceibo-app"
ln -s ../Cellar/ceibo-cap/1.0/bin/ceibo-app "$hb/bin/ceibo-app"
ln -s ../Cellar/ceibo-cap/1.0 "$hb/opt/ceibo-cap"
runs_via "homebrew prefix/bin link" "$hb/bin/ceibo-app"
runs_via "homebrew opt link" "$hb/opt/ceibo-cap/bin/ceibo-app"

# 8. Two libs from the same package: the package appears once per family command.
miss_dup="	libwebkit2gtk-4.1.so.0 => not found
	libjavascriptcoregtk-4.1.so.0 => not found
	libxdo.so.3 => not found"
LDD_OUT="$miss_dup" run "$tmp/tools" "$tmp/os-unknown"
has "$err" "libjavascriptcoregtk-4.1.so.0" "dedup"
has "$err" "Debian/Ubuntu: sudo apt install libwebkit2gtk-4.1-0 libxdo3
" "dedup (apt)"
has "$err" "Fedora: sudo dnf install webkit2gtk4.1 libxdo
" "dedup (dnf)"
has "$err" "Arch: sudo pacman -S webkit2gtk-4.1 xdotool
" "dedup (pacman)"
# The not-checked line, every family when the distro is unknown.
has "$err" "Debian/Ubuntu: sudo apt install libayatana-appindicator3-1 ffmpeg x11-utils" "also needed (apt)"
has "$err" "Fedora: sudo dnf install libayatana-appindicator-gtk3 ffmpeg-free xprop xwininfo" "also needed (dnf)"
has "$err" "Arch: sudo pacman -S libayatana-appindicator ffmpeg xorg-xprop xorg-xwininfo" "also needed (pacman)"

echo "test-app-wrapper: all checks passed"
