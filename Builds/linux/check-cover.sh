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
COMPOSITOR_PROCS="picom compton gnome-shell kwin_x11 kwin xfwm4 mutter marco compiz"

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
  2       prerequisites missing, or capture unusable (empty/black/garbage frame)
  130/143 interrupted (INT/TERM)

  --print-plan  print what would run (nothing is run)
  --self-test   test the pixel classifier offline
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

self_test() {
  local fails=0 got blue4="32 64 160 32 64 160 32 64 160 32 64 160"
  check() { # expected label pixels
    got=$(classify_pixels "$3")
    [ "$got" = "$1" ] || { echo "not ok: $2 -> $got (want $1)"; fails=1; }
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
  if [ "$fails" -eq 0 ]; then echo "self-test: ok"; fi
  return "$fails"
}

print_plan() {
  local CAPTURE_ARGS
  set_capture_args "<back-id>" '$DISPLAY' "<tmp>/back.mkv"
  cat <<EOF
Plan (nothing is run):
1. Check DISPLAY is set and not a Wayland-only session; need ffmpeg, xwininfo, xdotool,
   and xterm or python3 with Tkinter. Missing -> message, exit 2.
2. Report compositor context: window manager name from xprop -root _NET_SUPPORTING_WM_CHECK
   (+ xprop -id <wm> _NET_WM_NAME), and running compositing-capable processes via
   pgrep -x for: $COMPOSITOR_PROCS.
3. Open BACK window (bg $BACK_COLOR, 600x400+100+100, title ceibo-cover-back).
4. Open COVER window (bg $COVER_COLOR, 300x200+250+200, title ceibo-cover-front), raise it.
5. Record the BACK window:
   ffmpeg ${CAPTURE_ARGS[*]}
6. Extract the frame at 1 s, scale to 32x32, read rgb24 pixels.
7. If >= ${COVER_THRESHOLD_PERCENT}% of pixels are near $COVER_COLOR:
     "FAIL: the cover appears in the capture" (exit 1);
   else if >= ${BACK_THRESHOLD_PERCENT}% are near $BACK_COLOR:
     "PASS: window content captured despite the cover" (exit 0);
   else "capture unusable" (exit 2).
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
for tool in ffmpeg xwininfo xdotool; do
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
compositor=""
for p in $COMPOSITOR_PROCS; do
  if pgrep -x "$p" >/dev/null 2>&1; then compositor="$compositor $p"; fi
done
echo "Compositing-capable processes:${compositor:- none}"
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
xwininfo -id "$back_id" | grep -E 'Absolute|Width|Height|Map State'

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
