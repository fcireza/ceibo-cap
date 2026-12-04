# Wayland capture: design and implementation state

Status: **implemented behind the `experimental` flag (off by default), unverified on a real Wayland session** (PR #98, commit fe6ff065). Without the flag Ceibo still refuses to record on Wayland. The portal behavior described comes from the xdg-desktop-portal documentation; it was not observed on a real desktop.

## Implemented (what is where)
- `ceibo-core/src/portal.rs`: the pure helpers (request/session paths, handle tokens, option builders, `Start` response parsing, gst/ffmpeg argument builders, restore-token file).
- `ceibo-app/src/wayland.rs`: the D-Bus client (zbus 5.19, a direct dependency of `ceibo-app` only; never `ceibo-core`), CreateSession / SelectSources / Start / OpenPipeWireRemote, restore-token persistence in `wayland-portal.json` next to the settings file, the preflight (`gst-launch-1.0` and the `pipewiresrc` element), spawning `gst-launch-1.0 pipewiresrc … | ffmpeg`, and the private log `wayland-last.log` (0600, truncated at every start, lines mentioning the restore token omitted).
- `ceibo-app/src/fd_inherit.rs`: clears `FD_CLOEXEC` on the PipeWire fd so `gst-launch-1.0` inherits it. It is the only unsafe code of `ceibo-app` (see `AGENTS.md`, «Unsafe code»). Unix only (`cfg(unix)`).
- Recording wiring: the Wayland refusal is removed only with the flag on (`headless.rs`, `recorder.rs`); the tray shows one «Grabar pantalla» entry (picker); the GNOME extension re-reads `experimental` and delegates to `ceibo-app record`; Settings «Faltan requisitos» asks for GStreamer with PipeWire instead of X11.

## What is verified and what is not
- Verified (CI, macOS and Linux unit/integration tests): the pure helpers, the client logic against a **mock portal** (an in-process `PortalBus` mock in `wayland.rs`, not a real D-Bus service), the preflight and spawn logic with stubbed `gst-launch-1.0`/`ffmpeg`, the log permissions and redaction, the policy tests.
- NOT verified: any real portal (GNOME, KDE, wlroots backends), a real PipeWire stream, the GStreamer plugin per distro, the picker from a tray-less background process, the restore token being honoured, the tray Wayland integration (only unit-tested), a real recording.

## Known gaps
- Portals older than v4 ignore `persist_mode`: the picker shows every time.
- Odd stream sizes: handled (rounded down to even; error below 2 or above 16384). Mock-tested only.
- Window sources that resize mid-recording: handled by a GStreamer `compositor` with fixed output caps (first reported size, later frames cropped or padded with black). The pipeline behaviour on real PipeWire is unverified.
- `Response` signals are accepted only from the current owner of `org.freedesktop.portal.Desktop` (re-checked; an owner change fails with `PortalChanged`). Not covered: a process that owns the name before the real portal starts.
- Multi-monitor: `multiple=false` keeps one stream.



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
- The PipeWire fd is inherited by `gst-launch-1.0` (`FD_CLOEXEC` cleared in `fd_inherit.rs`).
- `W×H` from the stream `size`. A window source that resizes is normalized in gst (see Known gaps).

## UX
- First start: the system picker appears (monitor or window). Afterwards: one click, no picker, while the token is valid.
- Tray and shortcut call the same recorder; the GNOME extension already shells out to `ceibo-app record`, so the portal dialog is owned by `ceibo-app`.
- On Wayland the tray would show one «Grabar pantalla» entry (picker) instead of the window list.
- Cancelled picker (code 1): no recording, no error notification.

## GNOME extension changes
Only remove the refusal (`recordingSupport` in `Extensions/GNOME/lib.js`, and the TODO in `extension.js`) once the backend is wired and tested. No D-Bus code in the extension.

## Dependency decision (done: S7, `odd/tasks/experimental-parity.md`)
- Runtime: `gst-launch-1.0` plus the GStreamer PipeWire plugin (`gstreamer1.0-pipewire` / `gst-plugin-pipewire`); «Faltan requisitos» checks the programs when the flag is on and the preflight checks the element at record time; alternative: PipeWire tools, unproven for this.
- Build: a small D-Bus client. `zbus` is already in `Cargo.lock` only transitively; using it directly inside `ceibo-app` (never in `ceibo-core`) adds a direct dependency. Decided with the user: «Sumar zbus solo en ceibo-app (Recomendado)». The alternative without crates was: `gdbus call`/`gdbus monitor` subprocesses (fragile signal handling, no fd passing).

## Test strategy
- Done: pure parts in `portal.rs`; an in-process mock of the portal (`PortalBus`) answering the four methods (client logic without a compositor; a mock service on a private `dbus-daemon --session` is still not done); stubbed `gst-launch-1.0`/`ffmpeg` in `ceibo-app/tests/wayland.rs`.
- Conceivable, unverified: a headless CI job with `mutter --headless` + PipeWire + xdg-desktop-portal-gnome.
- Required before enabling by default: a real Wayland session (GNOME, and ideally KDE). Report results as in [Troubleshooting](en/troubleshooting.md#experimental-features-what-to-report-when-they-fail).

## Open questions and risks
- GStreamer plugin availability per distro; Flatpak/Snap packaging (not used today).
- Whether GNOME's picker appears when called from a tray-less background process.
- The gaps listed above under «Known gaps».
