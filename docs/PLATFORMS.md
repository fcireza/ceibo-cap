# Platform status

Ceibo Cap is a native Swift app on macOS and a Rust (Tauri 2) tray app on Windows and Linux, with a GNOME Shell extension for GNOME. See [How it works](en/how-it-works.md) for the architecture and [Troubleshooting](en/troubleshooting.md) for fixes.

| | macOS | Windows | Linux | GNOME |
|---|---|---|---|---|
| App | Swift, menu bar | Tauri 2, tray | Tauri 2, tray | Shell extension |
| Capture | ScreenCaptureKit | `ffmpeg` + `gdigrab` | `ffmpeg` + `x11grab` | same as Linux |
| System audio | yes | **no** (records without it and warns) | yes (PulseAudio / PipeWire monitor) | same as Linux |
| Microphone | yes | yes (`dshow`, device required) | yes | same as Linux |
| Verified | built and tested in CI; the first version was tried by hand, later changes (Settings, notices, icons) were not exercised in a running app | built and tested in CI only | built and tested in CI only | syntax, schema and helper tests only |

## Known gaps

- **Linux**: X11 only. Wayland capture (xdg-desktop-portal + PipeWire, or GNOME's screencast service) is not implemented, so on Wayland sessions the app and the extension show a notification instead of recording.
- **Windows**: no system audio (WASAPI loopback is not implemented). The microphone needs the `dshow` device name (set `CEIBO_MIC_DEVICE`).
- **Window list**: "Grabar una app / ventana" lists apps on macOS; on Windows and Linux it shows no windows yet (the X11 and Windows listers are stubs).
- **Not tried on real machines**: nothing on Windows, Linux or GNOME has been run beyond CI (build, lint, unit and fake-`ffmpeg` tests). The tray, the Settings window, the plugins, the shortcut and a real `ffmpeg` capture are unverified there.
- **Signing**: macOS builds are ad-hoc signed (see [Installation](en/install.md)); nothing is notarized.

## Where each piece lives

| Piece | Path |
|---|---|
| macOS app | `Source/macOS/Sources/ceibo/` |
| Shared Rust core (settings, presets, alerts, paths, `ffmpeg` command) | `Source/Desktop/crates/ceibo-core` |
| Tray app, Settings window and the headless subcommands the GNOME extension uses (Windows, Linux) | `Source/Desktop/crates/ceibo-app` |
| GNOME Shell extension | `Extensions/GNOME/` |
| Packaging scripts | `Builds/linux/build.sh`, `Builds/windows/build.ps1`, `Builds/macos/`, `Builds/release/` |

Linux and Windows release packages are described in [Releasing](RELEASING.md).

Windows system audio: WASAPI loopback through `cpal` (`ceibo-core/src/loopback.rs`), served to ffmpeg as raw
`f32le` over a 127.0.0.1 socket. It builds on the Windows CI runner and the pure parts are unit-tested, but it has
never run with real sound on a Windows machine.
