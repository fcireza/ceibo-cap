#!/usr/bin/env bash
# check-cover.sh — does `x11grab -window_id` capture a window's own content
# when another window covers it? (Linux X11 only; no sudo.) See usage() below.
#
# CAPTURE_ARGS (built by set_capture_args) mirrors the window capture of
# Source/Desktop/crates/ceibo-core/src/record.rs (TargetOs::Linux, Target::Window):
# -f x11grab -framerate <fps> -window_id <id> -i <display>. Keep the two in sync;
# both the real ffmpeg run and --print-plan use CAPTURE_ARGS.
set -u

FPS=30
SECONDS_TO_RECORD=2
BACK_COLOR="#2040a0"
COVER_COLOR="#ff00ff"
# Percent of sampled pixels that must be magenta to call the capture covered.
COVER_THRESHOLD_PERCENT=5
# Percent of sampled pixels that must be the back window's blue for a usable capture.
BACK_THRESHOLD_PERCENT=50
# Percent of the back window's area the cover must overlap for a valid test.
OVERLAP_THRESHOLD_PERCENT=25
COMPOSITOR_PROCS="picom compton gnome-shell kwin_x11 kwin xfwm4 mutter marco compiz"
REQUIRED_TOOLS="ffmpeg xwininfo xdotool timeout od tr head"

usage() {
  cat <<EOF
Usage: check-cover.sh [--print-plan | --self-test | --help]

Opens two solid-colour windows (xterm, or python3 + Tkinter as fallback): the
BACK one blue ($BACK_COLOR) and the COVER one magenta ($COVER_COLOR) partly on
top, records ~${SECONDS_TO_RECORD} s of the BACK window with the capture arguments
ceibo-app uses, extracts one frame and classifies its pixels.

Exit codes:
  0 PASS  the frame is mostly the back window's blue and has no cover magenta
  1 FAIL  the cover's magenta appears in the frame
  2       prerequisites missing, capture unusable (empty/black/garbage frame),
          or the cover does not overlap/sit above the back window (tiling WM?)
  130/143 interrupted (INT/TERM)

--self-test has its own exit codes, never a capture verdict:
  0 all classifier cases pass
  3 at least one case failed (names on stderr): the classifier is broken, not an X11 result

  --print-plan  print what would run (nothing is run)
  --self-test   test the pixel classifier offline (exit 0 or 3, see above)
EOF
}

# set_capture_args WINDOW_ID DISPLAY OUTPUT -> fills the CAPTURE_ARGS array.
set_capture_args() {
  CAPTURE_ARGS=(-y -f x11grab -framerate "$FPS" -window_id "$1" -i "$2" -t "$SECONDS_TO_RECORD" "$3")
}

# is_cover_pixel R G B -> 0 when the pixel is close to the cover colour (#ff00ff).
is_cover_pixel() {
  [ "$1" -ge 200 ] && [ "$2" -le 60 ] && [ "$3" -ge 200 ]
}

# is_back_pixel R G B -> 0 when the pixel is close to the back colour (#2040a0).
is_back_pixel() {
  [ "$1" -le 80 ] && [ "$2" -ge 30 ] && [ "$2" -le 110 ] && [ "$3" -ge 120 ] && [ "$3" -le 210 ]
}

# classify_pixels "R G B R G B ..." -> prints "covered", "back" or "unusable".
classify_pixels() {
  local total=0 cover=0 back=0 r g b
  # shellcheck disable=SC2086
  set -- $1
  while [ "$#" -ge 3 ]; do
    r=$1 g=$2 b=$3
    shift 3
    total=$((total + 1))
    if is_cover_pixel "$r" "$g" "$b"; then cover=$((cover + 1)); fi
    if is_back_pixel "$r" "$g" "$b"; then back=$((back + 1)); fi
  done
  if [ "$total" -eq 0 ]; then
    echo unusable
  elif [ $((cover * 100)) -ge $((total * COVER_THRESHOLD_PERCENT)) ]; then
    echo covered
  elif [ $((back * 100)) -ge $((total * BACK_THRESHOLD_PERCENT)) ]; then
    echo back
  else
    echo unusable
  fi
}

# px N "R G B" -> the pixel repeated N times (self-test helper).
px() {
  local i=0 out=""
  while [ "$i" -lt "$1" ]; do out="$out $2"; i=$((i + 1)); done
  echo "$out"
}

# overlap_verdict BX BY BW BH CX CY CW CH -> "ok" when the cover rectangle (C)
# overlaps at least OVERLAP_THRESHOLD_PERCENT of the back rectangle's (B) area, else "no".
overlap_verdict() {
  local bx=$1 by=$2 bw=$3 bh=$4 cx=$5 cy=$6 cw=$7 ch=$8 l r t b iw ih
  l=$(( bx > cx ? bx : cx )); r=$(( bx + bw < cx + cw ? bx + bw : cx + cw ))
  t=$(( by > cy ? by : cy )); b=$(( by + bh < cy + ch ? by + bh : cy + ch ))
  iw=$(( r - l )); ih=$(( b - t ))
  if [ "$bw" -gt 0 ] && [ "$bh" -gt 0 ] && [ "$iw" -gt 0 ] && [ "$ih" -gt 0 ] \
      && [ $(( iw * ih * 100 )) -ge $(( bw * bh * OVERLAP_THRESHOLD_PERCENT )) ]; then
    echo ok
  else
    echo no
  fi
}

# stacking_verdict "ID ID ..." BACK FRONT -> "above", "below" or "unknown".
# The list is bottom-to-top (_NET_CLIENT_LIST_STACKING); ids are hex or decimal.
stacking_verdict() {
  local back front i=0 id bpos="" fpos=""
  back=$(printf '%d' "$2" 2>/dev/null) || { echo unknown; return; }
  front=$(printf '%d' "$3" 2>/dev/null) || { echo unknown; return; }
  # shellcheck disable=SC2086
  set -- $1
  for id in "$@"; do
    i=$((i + 1))
    id=$(printf '%d' "$id" 2>/dev/null) || continue
    [ "$id" = "$back" ] && bpos=$i
    [ "$id" = "$front" ] && fpos=$i
  done
  if [ -z "$bpos" ] || [ -z "$fpos" ]; then echo unknown
  elif [ "$fpos" -gt "$bpos" ]; then echo above
  else echo below
  fi
}

self_test() {
  local fails=0 got blue4="32 64 160 32 64 160 32 64 160 32 64 160"
  fail_case() { # label got want -> counts the failure and names it on stderr
    echo "not ok: $1 -> $2 (want $3)" >&2; fails=$((fails + 1))
  }
  check() { # expected label pixels
    got=$(classify_pixels "$3")
    [ "$got" = "$1" ] || fail_case "$2" "$got" "$1"
  }
  check unusable "empty input" ""
  check unusable "all black" "0 0 0 0 0 0 0 0 0 0 0 0"
  check unusable "all white" "255 255 255 255 255 255"
  check back "blue only" "$blue4"
  check covered "magenta only" "255 0 255 255 0 255"
  check covered "near-magenta" "250 10 245 250 10 245"
  check covered "one cover pixel in four (mixed blue/magenta)" "32 64 160 255 0 255 32 64 160 32 64 160"
  check back "mixed: mostly blue, one black" "32 64 160 32 64 160 32 64 160 0 0 0"
  check unusable "mixed: blue minority, rest black" "32 64 160 0 0 0 0 0 0 0 0 0"
  # Thresholds: cover >= 5%, back >= 50% (exactly at and just around).
  local blue="32 64 160" mag="255 0 255" blk="0 0 0"
  check covered "cover exactly 5% (1 of 20)" "$(px 1 "$mag") $(px 19 "$blue")"
  check back "cover just under 5% (1 of 21)" "$(px 1 "$mag") $(px 20 "$blue")"
  check covered "cover just over 5% (2 of 39)" "$(px 2 "$mag") $(px 37 "$blue")"
  check back "back exactly 50% (50 of 100)" "$(px 50 "$blue") $(px 50 "$blk")"
  check unusable "back just under 50% (49 of 100)" "$(px 49 "$blue") $(px 51 "$blk")"
  check back "back just over 50% (51 of 100)" "$(px 51 "$blue") $(px 49 "$blk")"
  # Overlap: back 100x100 at 0,0; cover must cover >= 25% of the back area.
  check_overlap() { # expected label cx cy cw ch
    got=$(overlap_verdict 0 0 100 100 "$3" "$4" "$5" "$6")
    [ "$got" = "$1" ] || fail_case "overlap $2" "$got" "$1"
  }
  check_overlap ok "partly overlapping (50x50 at 50,50 = 25%)" 50 50 50 50
  check_overlap ok "overlapping, large share (60x60 at 40,40)" 40 40 60 60
  check_overlap no "adjacent (touching right edge)" 100 0 50 100
  check_overlap no "disjoint" 300 300 50 50
  check_overlap ok "cover contains the back window" -10 -10 200 200
  check_overlap no "cover contained but small (10x10 = 1%)" 10 10 10 10
  check_overlap ok "contained, at threshold (50x50 inside)" 10 10 50 50
  check_overlap no "partial, just under 25% (50x49)" 50 51 50 49
  check_overlap ok "partial, just over 25% (51x50)" 49 50 51 50
  check_overlap no "partial overlap, well under 25% (offset)" 90 90 50 50
  # Stacking (bottom to top, as _NET_CLIENT_LIST_STACKING): ids may be hex or decimal.
  check_stack() { # expected label list back front
    got=$(stacking_verdict "$3" "$4" "$5")
    [ "$got" = "$1" ] || fail_case "stacking $2" "$got" "$1"
  }
  check_stack above "cover above back" "0x10 0x20 0x30" 16 48
  check_stack below "cover below back" "0x30 0x20 0x10" 16 48
  check_stack unknown "cover missing from the list" "0x10 0x20" 16 48
  check_stack unknown "empty list" "" 16 48
  if [ "$fails" -eq 0 ]; then echo "self-test: ok"; return 0; fi
  echo "self-test: $fails case(s) failed" >&2
  return 3
}

print_plan() {
  local CAPTURE_ARGS
  set_capture_args "<back-id>" '$DISPLAY' "<tmp>/back.mkv"
  cat <<EOF
Plan (nothing is run):
1. Check DISPLAY is set and not a Wayland-only session; need $REQUIRED_TOOLS,
   and xterm or python3 with Tkinter. Missing -> message, exit 2.
2. Report compositor context: window manager name from xprop -root _NET_SUPPORTING_WM_CHECK
   (+ xprop -id <wm> _NET_WM_NAME), and running compositing-capable processes via
   pgrep -x for: $COMPOSITOR_PROCS ("unknown (pgrep missing)" without pgrep).
3. Open BACK window (bg $BACK_COLOR, 600x400+100+100, title ceibo-cover-back).
4. Open COVER window (bg $COVER_COLOR, 300x200+250+200, title ceibo-cover-front), raise it.
   Validate the setup with xwininfo -id (absolute X/Y, width, height, Map State): both
   windows IsViewable and the cover overlapping >= ${OVERLAP_THRESHOLD_PERCENT}% of the back window's area;
   if xprop is present, the cover must be above the back in xprop -root
   _NET_CLIENT_LIST_STACKING (unreadable -> reported, not enforced). Otherwise exit 2:
   "the cover does not overlap the back window (tiling WM?): result not valid".
5. Record the BACK window:
   ffmpeg ${CAPTURE_ARGS[*]}
6. Extract the frame at 1 s, scale to 32x32, read rgb24 pixels.
7. If >= ${COVER_THRESHOLD_PERCENT}% of pixels are near $COVER_COLOR:
     "FAIL: the cover appears in the capture" (exit 1);
   else if >= ${BACK_THRESHOLD_PERCENT}% are near $BACK_COLOR:
     "PASS: window content captured despite the cover" (exit 0);
   else "capture unusable" (exit 2).
   (--self-test, which runs none of this, exits 0 = all classifier cases pass, 3 = a case failed.)
8. Close both windows and delete the temp directory (on exit; INT/TERM exit 130/143).
EOF
}

case "${1:-}" in
  --print-plan) print_plan; exit 0 ;;
  --self-test) self_test; exit $? ;;
  -h|--help) usage; exit 0 ;;
  "") ;;
  *) echo "unknown option: $1" >&2; usage >&2; exit 2 ;;
esac

missing() { echo "Missing prerequisite: $1"; exit 2; }

[ "$(uname -s)" = Linux ] || missing "Linux X11 (this is $(uname -s))"
[ -n "${DISPLAY:-}" ] || missing "DISPLAY is not set (an X11 session is needed)"
if [ "${XDG_SESSION_TYPE:-}" = wayland ]; then
  missing "an X11 session (XDG_SESSION_TYPE=wayland; x11grab only sees XWayland)"
fi
for tool in $REQUIRED_TOOLS; do
  command -v "$tool" >/dev/null 2>&1 || missing "$tool"
done

WINDOW_TOOL=""
if command -v xterm >/dev/null 2>&1; then
  WINDOW_TOOL=xterm
elif command -v python3 >/dev/null 2>&1 && python3 -c 'import tkinter' >/dev/null 2>&1; then
  WINDOW_TOOL=tk
else
  missing "a way to open two windows: xterm, or python3 with Tkinter (python3-tk)"
fi

echo "== Compositor context =="
if command -v xprop >/dev/null 2>&1; then
  wm_id=$(xprop -root _NET_SUPPORTING_WM_CHECK 2>/dev/null | awk '{print $NF}')
  wm_name=""
  case "$wm_id" in 0x*) wm_name=$(xprop -id "$wm_id" _NET_WM_NAME 2>/dev/null | sed 's/.*= //') ;; esac
  echo "Window manager: ${wm_name:-unknown}"
else
  echo "Window manager: unknown (xprop not installed)"
fi
if command -v pgrep >/dev/null 2>&1; then
  compositor=""
  for p in $COMPOSITOR_PROCS; do
    if pgrep -x "$p" >/dev/null 2>&1; then compositor="$compositor $p"; fi
  done
  echo "Compositing-capable processes:${compositor:- none}"
else
  echo "Compositing-capable processes: unknown (pgrep missing)"
fi
echo "(xfwm4/marco may run with compositing turned off; check their settings.)"

TMP=$(mktemp -d)
PIDS=""
cleanup() {
  for pid in $PIDS; do kill "$pid" >/dev/null 2>&1; done
  rm -rf "$TMP"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

open_window() { # title colour geometry(WxH+X+Y)
  if [ "$WINDOW_TOOL" = xterm ]; then
    xterm -T "$1" -bg "$2" -fg "$2" -cr "$2" -geometry "$3" -e sleep 60 &
  else
    python3 - "$1" "$2" "$3" <<'PY' &
import sys, tkinter as tk
root = tk.Tk(); root.title(sys.argv[1]); root.configure(bg=sys.argv[2])
root.geometry(sys.argv[3]); root.after(60000, root.destroy); root.mainloop()
PY
  fi
  PIDS="$PIDS $!"
}

# xterm geometry is in characters; Tk geometry is in pixels. Both overlap either way.
if [ "$WINDOW_TOOL" = xterm ]; then
  open_window ceibo-cover-back "$BACK_COLOR" "80x24+100+100"
else
  open_window ceibo-cover-back "$BACK_COLOR" "600x400+100+100"
fi
back_id=$(timeout 10 xdotool search --sync --name '^ceibo-cover-back$' | head -n 1)
[ -n "$back_id" ] || missing "the back window did not appear"
if [ "$WINDOW_TOOL" = xterm ]; then
  open_window ceibo-cover-front "$COVER_COLOR" "40x12+250+200"
else
  open_window ceibo-cover-front "$COVER_COLOR" "300x200+250+200"
fi
front_id=$(timeout 10 xdotool search --sync --name '^ceibo-cover-front$' | head -n 1)
[ -n "$front_id" ] || missing "the cover window did not appear"
xdotool windowraise "$front_id" >/dev/null 2>&1
sleep 1
echo "Back window $back_id, cover window $front_id"

# window_geometry ID -> "X Y W H MAPSTATE" from xwininfo.
window_geometry() {
  xwininfo -id "$1" 2>/dev/null | awk -F: '
    /Absolute upper-left X/ {x=$2} /Absolute upper-left Y/ {y=$2}
    /^ *Width/ {w=$2} /^ *Height/ {h=$2} /Map State/ {m=$2}
    END {gsub(/ /,"",m); printf "%d %d %d %d %s\n", x, y, w, h, m}'
}
not_overlapping() {
  echo "the cover does not overlap the back window (tiling WM?): result not valid ($1)"
  exit 2
}
read -r bx by bw bh bstate <<EOF
$(window_geometry "$back_id")
EOF
read -r cx cy cw ch cstate <<EOF
$(window_geometry "$front_id")
EOF
echo "Back:  ${bw}x${bh}+${bx}+${by} $bstate"
echo "Cover: ${cw}x${ch}+${cx}+${cy} $cstate"
[ "$bstate" = IsViewable ] || not_overlapping "back window not viewable: ${bstate:-unknown}"
[ "$cstate" = IsViewable ] || not_overlapping "cover window not viewable: ${cstate:-unknown}"
[ "$(overlap_verdict "$bx" "$by" "$bw" "$bh" "$cx" "$cy" "$cw" "$ch")" = ok ] \
  || not_overlapping "overlap below ${OVERLAP_THRESHOLD_PERCENT}% of the back window"
if command -v xprop >/dev/null 2>&1; then
  stack=$(xprop -root _NET_CLIENT_LIST_STACKING 2>/dev/null | sed -n 's/.*# //p' | tr -d ',')
  case "$(stacking_verdict "$stack" "$back_id" "$front_id")" in
    above) echo "Stacking: cover above back" ;;
    below) not_overlapping "cover is below the back window in _NET_CLIENT_LIST_STACKING" ;;
    *) echo "Stacking: unknown (windows not in _NET_CLIENT_LIST_STACKING); not enforced" ;;
  esac
else
  echo "Stacking: unknown (xprop not installed); not enforced"
fi

set_capture_args "$back_id" "$DISPLAY" "$TMP/back.mkv"
if ! ffmpeg -hide_banner -loglevel error "${CAPTURE_ARGS[@]}"; then
  echo "ffmpeg capture failed"; exit 2
fi
if ! ffmpeg -hide_banner -loglevel error -y -ss 1 -i "$TMP/back.mkv" -frames:v 1 \
    -vf scale=32:32:flags=neighbor -f rawvideo -pix_fmt rgb24 "$TMP/frame.rgb"; then
  echo "frame extraction failed"; exit 2
fi
pixels=$(od -An -v -tu1 "$TMP/frame.rgb" | tr -s ' \n' ' ')

case "$(classify_pixels "$pixels")" in
  covered) echo "FAIL: the cover appears in the capture"; exit 1 ;;
  back) echo "PASS: window content captured despite the cover"; exit 0 ;;
  *) echo "capture unusable: the frame is not the back window ($BACK_COLOR); empty, black or garbage"; exit 2 ;;
esac
