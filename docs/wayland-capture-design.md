# Wayland capture: design (spike)

Status: design plus pure, unit-tested helpers (`Source/Desktop/crates/ceibo-core/src/portal.rs`). **Not wired into recording.** Ceibo still refuses to record on Wayland. Nothing here has been run on a Wayland session. The portal behavior described comes from the xdg-desktop-portal documentation; it was not observed.

## Goal and non-goals
- Goal: `ceibo-app record` (tray, shortcut and GNOME extension) records the screen or one window on a Wayland session with the same ffmpeg encoding, audio and output as X11.
- Non-goals: listing windows (Wayland has none to list, so «Grabar una app» and «Todas las ventanas» do not map; the system picker chooses), per-app audio (R2), recording covered windows beyond what the compositor gives.

## Why the portal
| Option | Verdict |
|---|---|
| ffmpeg `pipewiregrab` | Only a patch thread on ffmpeg-devel, not in released ffmpeg. |
| ffmpeg `kmsgrab` | Needs `CAP_SYS_ADMIN`; unacceptable for a desktop app. |
| GNOME `org.gnome.Shell.Screencast` | Restricted to allowed callers, writes its own WebM, GNOME only. |
| **xdg-desktop-portal ScreenCast + PipeWire** | Works on GNOME, KDE, wlroots (each with its portal backend); the user consents through the system picker. **Chosen.** |

## Flow (interface `org.freedesktop.portal.ScreenCast` on `org.freedesktop.portal.Desktop`, `/org/freedesktop/portal/desktop`)
Every call returns a `Request` object whose `Response(u code, a{sv} results)` signal carries the result. Subscribe to the predicted path **before** calling: `/org/freedesktop/portal/desktop/request/<sender without ':' and '.'→'_'>/<handle_token>` (`portal::request_path`). Codes: 0 success, 1 cancelled by the user, 2 other (`portal::ResponseCode`).

1. `CreateSession(a{sv})`: `handle_token` (s), `session_handle_token` (s) → `results.session_handle` (`portal::CreateSessionOptions`, `portal::session_path`).
2. `SelectSources(o session, a{sv})`: `handle_token` (s), `types` (u: 1 monitor | 2 window | 4 virtual; Ceibo: 3), `multiple` (b: false), `cursor_mode` (u: 1 hidden, 2 embedded, 4 metadata; Ceibo: 2), `persist_mode` (u: 0 no, 1 transient, 2 until revoked; Ceibo: 2), `restore_token` (s, only if stored) (`portal::SelectSourcesOptions::ceibo_default`). Check `AvailableSourceTypes`/`AvailableCursorModes`/`version` (persist needs v4) first.
3. `Start(o session, s parent_window = "", a{sv})`: `handle_token` (s). Response: `streams` `a(ua{sv})` (PipeWire node id + `position` (ii), `size` (ii), `source_type` (u)) and a new `restore_token` (s) (`portal::parse_start_response`).
4. `OpenPipeWireRemote(o session, a{sv} {})` → `h` (a PipeWire fd).
5. Stop: `org.freedesktop.portal.Session.Close` on the session handle (or let the process exit).

Handle tokens are `[A-Za-z0-9_]+` (`portal::handle_token`, `ceibo_<n>`).

## restore_token persistence
- Stored as `{"version":1,"restore_token":"…"}` in `wayland-portal.json` inside Ceibo's existing config directory (same place as the settings) (`portal::serialize_restore_token` / `parse_restore_token`).
- The token is single-use: every successful `Start` returns a new one, which replaces the stored one.
- Privacy: the token only lets this app skip the picker for the same source; it holds no image data. Deleting the file restores the picker.
- Revoked/invalid/garbage token: the portal ignores it and shows the picker again; an unreadable file is treated as "no token". Never a hard error.

## How frames reach ffmpeg
```
gst-launch-1.0 -q pipewiresrc fd=<fd> path=<node> do-timestamp=true ! videoconvert ! videorate ! video/x-raw,format=BGRx,framerate=<fps>/1 ! fdsink fd=1
  | ffmpeg -f rawvideo -pixel_format bgr0 -video_size <W>x<H> -framerate <fps> -i - [-f pulse …] <existing encoding args>
```
- `portal::gst_pipeline_args` and `portal::ffmpeg_rawvideo_input_args` build both; they replace only the `-f x11grab … -i <display>` input of `record.rs`. Audio stays `-f pulse` (`default`, `@DEFAULT_MONITOR@`).
- The PipeWire fd must be inherited by `gst-launch-1.0`: clear `FD_CLOEXEC` on it (or `dup2` to a fixed number in `pre_exec`) before spawning. Not implemented.
- `W×H` from the stream `size`. Open: a window source can resize mid-recording; rawvideo with a fixed size would break (scale in gst with a fixed caps size, or restart).

## UX
- First start: the system picker appears (monitor or window). Afterwards: one click, no picker, while the token is valid.
- Tray and shortcut call the same recorder; the GNOME extension already shells out to `ceibo-app record`, so the portal dialog is owned by `ceibo-app`.
- On Wayland the tray would show one «Grabar pantalla» entry (picker) instead of the window list.
- Cancelled picker (code 1): no recording, no error notification.

## GNOME extension changes
Only remove the refusal (`recordingSupport` in `Extensions/GNOME/lib.js`, and the TODO in `extension.js`) once the backend is wired and tested. No D-Bus code in the extension.

## Dependency decision (pending, risk item 5)
- Runtime: `gst-launch-1.0` plus the GStreamer PipeWire plugin (`gstreamer1.0-pipewire` / `gst-plugin-pipewire`), added to the «Faltan requisitos» check; alternative: PipeWire tools, unproven for this.
- Build: a small D-Bus client. `zbus` is already in `Cargo.lock` only transitively; using it directly inside `ceibo-app` (never in `ceibo-core`) adds a direct dependency. **To be decided with the user.** Alternative without crates: `gdbus call`/`gdbus monitor` subprocesses (fragile signal handling, no fd passing).

## Test strategy
- Now: pure parts in `portal.rs`, unit-tested (paths, tokens, options, response parsing incl. malformed input, argument builders, token file).
- Next: a mock portal service on a private session bus (`dbus-daemon --session` in a test) answering the four methods, to test the client without a compositor.
- Conceivable, unverified: a headless CI job with `mutter --headless` + PipeWire + xdg-desktop-portal-gnome.
- Required before enabling: a real Wayland session (GNOME, and ideally KDE).

## Open questions and risks
- Portal versions without `persist_mode` (< v4): picker every time.
- Window sources that resize; multi-monitor (`multiple=false` keeps one stream).
- GStreamer plugin availability per distro; Flatpak/Snap packaging (not used today).
- Whether GNOME's picker appears when called from a tray-less background process.

## Not implemented
- D-Bus client (calls, `Response` subscription, `OpenPipeWireRemote` fd handling).
- fd inheritance and spawning `gst-launch-1.0` piped to ffmpeg.
- Wiring into `record.rs`/recorder, tray, shortcut, requirements check, GNOME extension.
- Reading/writing `wayland-portal.json` on disk.
- Any test on a real Wayland session.
