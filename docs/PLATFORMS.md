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
- Windows backend: `gdigrab`; microphone through `dshow` (`--mic-device`, or `CEIBO_MIC_DEVICE` in the app).
  System audio is not available yet: ceibo records without it and warns ("El audio del sistema todavía no
  está disponible en Windows; se graba sin él."). File names use the local time zone.
- `rust/crates/ceibo-app` (Tauri 2, binary `ceibo-app`): tray icon with the Mac menu (record screen, window
  submenu, system audio, microphone, Ajustes…, open folder, Salir; "Detener grabación mm:ss" while recording),
  the Ajustes window (plain HTML in `ui/`, same sections and Guardar/Cancelar as the approved design), saved /
  started / low-disk / big-file / missing-ffmpeg notifications, launch at login (autostart plugin) and the
  Ctrl+Alt+R global shortcut. Settings are the same JSON file as the CLI. Linux build needs
  libwebkit2gtk-4.1-dev, libayatana-appindicator3-dev, librsvg2-dev and patchelf.
- Not done: the window list ("Grabar una ventana" shows no windows; X11 and Windows listers are TODO stubs),
  Wayland capture, WASAPI system audio, and any run of the tray/window/plugins or a real ffmpeg on real
  Linux/Windows machines (only built and unit-tested on macOS).
- `gnome-extension/` (GNOME Shell 46–50, ESM): native top-bar indicator for GNOME, where classic tray icons are
  hidden. Left click starts/stops recording through the `ceibo` CLI, right click opens the Mac menu; the
  `Ctrl+Alt+R` keybinding goes through GSettings. "Ajustes…" runs `ceibo-app --settings`, a settings-only mode
  (no tray, no shortcut, exits when the window closes; it always opens its own window, even if a tray instance
  runs). Install with `gnome-extension/install.sh`. Wayland sessions show a notification because the CLI cannot
  capture there yet. Written without a GNOME session: untested on a real desktop.
