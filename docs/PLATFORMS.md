# Linux and Windows plan

The Mac app is native Swift. Capture, per-app selection and system audio are OS-specific, so
Windows and Linux get a separate implementation with the same UX (see `odd/tasks/ceibo-menubar.md`).

| | Capture | System audio | Tray |
|---|---|---|---|
| Linux | xdg-desktop-portal + PipeWire (Wayland), X11 fallback | PipeWire monitor source | AppIndicator (GNOME needs an extension) |
| Windows | Windows Graphics Capture | WASAPI loopback, per-process loopback on Windows 10 2004+ | Notification area |

Proposed stack: Rust (`scap` for capture, `cpal` for audio) with a Tauri shell for the two systems.
Layout: `linux/` and `windows/`, each with a build script that writes release files into `dist/`
(see `docs/RELEASING.md`). Start with Linux.

## Status (branch feat/linux-windows)

- `rust/crates/ceibo-core`: settings (JSON in the OS config dir), quality presets, alert rules, recordings
  folder (`<Videos>/Grabaciones`) and the ffmpeg command builder. Unit-tested; same rules as the Mac app.
- `rust/crates/ceibo-cli`: the `ceibo` command (`settings`, `record`, `dry-run`, `version`).
  `ceibo dry-run --os linux|windows` prints the exact ffmpeg command without running anything.
- Linux backend: X11 (`x11grab`) with PulseAudio/PipeWire-pulse audio. Wayland is not supported yet.
- Windows backend: `gdigrab`; microphone through `dshow` (`--mic-device`); system audio is not supported
  yet, so run `ceibo settings set system-audio off` first.
- Not done: tray UI, launch at login, notifications, and any run against a real ffmpeg (needs real machines).
