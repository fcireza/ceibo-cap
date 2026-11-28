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
