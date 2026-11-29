<p align="center"><img src="brand/png/banner.png" alt="Ceibo Cap, one-click screen recorder" width="760"></p>

[Español](README.md) | English

**One click and it records.** **Ceibo Cap** (Ceibo Capture) lives in the menu bar (or the system tray) and records your whole screen or a single app, with system audio, your microphone or neither. No accounts, no cloud, no extra windows: videos land in your Videos folder.

<p align="center">
  <img src="https://img.shields.io/badge/macOS-15%2B-1A1218?labelColor=1A1218&color=EC3A22&style=for-the-badge" alt="macOS 15+">
  <img src="https://img.shields.io/badge/Windows-11-1A1218?labelColor=1A1218&color=FF7A3A&style=for-the-badge" alt="Windows 11">
  <img src="https://img.shields.io/badge/Linux-X11%20%C2%B7%20GNOME-1A1218?labelColor=1A1218&color=B8161C&style=for-the-badge" alt="Linux X11 and GNOME">
  <img src="https://img.shields.io/badge/no%20accounts%20%C2%B7%20no%20cloud-1A1218?labelColor=1A1218&color=8E8E93&style=for-the-badge" alt="No accounts, no cloud">
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Swift-macOS-1A1218?labelColor=1A1218&color=F05138&style=flat-square" alt="Swift">
  <img src="https://img.shields.io/badge/Rust-Windows%20%C2%B7%20Linux-1A1218?labelColor=1A1218&color=DEA584&style=flat-square" alt="Rust">
  <img src="https://img.shields.io/badge/Tauri-2-1A1218?labelColor=1A1218&color=24C8DB&style=flat-square" alt="Tauri 2">
  <img src="https://img.shields.io/badge/ScreenCaptureKit-%C2%B7-1A1218?labelColor=1A1218&color=0A84FF&style=flat-square" alt="ScreenCaptureKit">
</p>

<p align="center">
  <a href="https://github.com/Gentleman-Programming/gentle-ai"><img src="https://raw.githubusercontent.com/Gentleman-Programming/gentle-ai/main/docs/assets/brand/built-with-gentle-ai.png" height="64" alt="Built with Gentle-AI"></a>
</p>

## Documentation

- [Index](docs/en/README.md): starting point of the English documentation.
- [Installation](docs/en/install.md): macOS, Windows, Linux and GNOME; update and remove.
- [Usage](docs/en/usage.md): recording, the menu, shortcuts and where videos go.
- [Settings](docs/en/settings.md): every setting, the presets and the defaults.
- [Command line](docs/en/cli.md): the `ceibo` command on Windows and Linux.
- [How it works](docs/en/how-it-works.md): architecture, capture per system, data and privacy.
- [Troubleshooting](docs/en/troubleshooting.md): symptoms, causes and fixes.
- [Development](docs/en/development.md): build, test, CI, releases, brand and design.
- [Releasing](docs/RELEASING.md), [Linux and Windows](docs/PLATFORMS.md), [GNOME extension](gnome-extension/README.md), [Design](design/ceibo-cap/README.md) and [Security](SECURITY.md).

## How to use it

1. **Click the icon** in the bar: it starts recording. Click again: it stops and tells you where the file went.
2. **Right click** (or the menu on Linux): pick the whole screen or one app, turn system audio or the microphone on, and open **Ajustes… (Settings)**.
3. The icon shows the state at a glance: **gray** when idle; **full color with a red dot** and the timer while recording.

<p align="center">
  <img src="brand/png/menubar-idle@2x.png" alt="Ceibo Cap idle, gray" height="48">
  &nbsp;&nbsp;➜&nbsp;&nbsp;
  <img src="brand/png/menubar-recording@2x.png" alt="Ceibo Cap recording, in color with a red dot" height="48">
</p>

| Action | macOS | Windows | Linux / GNOME |
| --- | --- | --- | --- |
| Start or stop | click the icon | click the icon | click the icon (extension) or the menu's first item |
| Menu | right click | right click | right click (extension) or click |
| Global shortcut | ⌥⌘R | Ctrl+Alt+R | Ctrl+Alt+R |
| Settings | menu → Ajustes… (⌘,) | menu → Ajustes… | menu → Ajustes… |

The menu is the same everywhere: **Record full screen**, **Record an app / window**, **System audio**, **Microphone**, **Settings…**, **Open recordings folder** and **Quit**. (The app's own text is in Spanish.) If you quit while recording, Ceibo Cap stops and saves before closing.

<p align="center"><img src="docs/images/design-plataformas.png" alt="Ceibo Cap on macOS, Windows and Linux: bar icon, menu and Settings window" width="860"><br><sub>The Ceibo Cap design on every system: the same menu and the same Settings; only the frame and the tray change.</sub></p>

## Settings

One window with the same sections on every system and an explicit **Save** (and **Cancel** to go back):

| Section | What you set |
| --- | --- |
| **Quality** | Three presets: **Small** (720p · 15 fps · HEVC), **Normal** (1080p · 30 fps · H.264) and **High** (original resolution). Changing a value by hand turns it into «Custom». |
| **Video** | Resolution, frames per second and codec. |
| **Sound** | System audio, microphone and audio quality. |
| **Notices** | Recording saved, recording started, low disk space, very large file, missing permission. |
| **General** | Shortcut, open at login and destination folder (macOS). |

<p align="center"><img src="docs/images/design-macos.png" alt="Ceibo Cap on macOS: recording in the menu bar, menu and Settings" width="860"><br><sub>macOS: recording, with the menu open and the Settings window.</sub></p>

<p align="center"><img src="docs/images/design-windows.png" alt="Ceibo Cap on Windows: tray recording, menu, notice and Settings" width="860"><br><sub>Windows: system audio is not available yet, and the app says so.</sub></p>

<p align="center"><img src="docs/images/design-linux.png" alt="Ceibo Cap on Linux: GNOME panel recording, menu and Settings" width="860"><br><sub>Linux (GNOME): extension with an indicator in the top panel.</sub></p>

> These images come from the **design**: working demos that simulate the bar or tray, the menu and Settings in a browser (with simulated sizes and disk). They are not screenshots of the running apps; the macOS app uses the same layout with native controls.

## Status per system

| System | App | Capture | System audio | Status |
| --- | --- | --- | --- | --- |
| **macOS 15+** (Apple Silicon) | native Swift, menu bar | ScreenCaptureKit | Yes | The most complete. Full screen or one app, system audio and microphone. |
| **Windows 11** | Tauri 2 (Rust), tray | `ffmpeg` + `gdigrab` | **Not yet** (records without it and warns) | Builds and passes tests in CI; not tried on a real PC. |
| **Linux** | Tauri 2 (Rust), tray | `ffmpeg` + `x11grab` | Yes (PulseAudio / PipeWire) | **X11 only**; **Wayland not yet**. Not tried on a real machine. |
| **GNOME** | Shell extension | same as Linux | same as Linux | Native indicator with left and right click; not tried on a real GNOME. |

Pending: Wayland capture (portal + PipeWire), Windows system audio (WASAPI), the window list, and signing/notarizing the builds.

## Install

No versions are published yet: for now you build from source.

### macOS

```sh
git clone https://github.com/fcireza/ceibo-cap.git && cd ceibo-cap
./scripts/install.sh     # builds and copies CeiboCap.app to ~/Applications
```

Accept the **Screen & System Audio Recording** permission the first time. Without a stable signing identity macOS asks again after every build: see [`scripts/setup-signing.sh`](scripts/setup-signing.sh) and [Releasing](docs/RELEASING.md).

### Windows and Linux

Requirements: `ffmpeg` on the `PATH` and [Rust](https://rustup.rs). On Linux also `libwebkit2gtk-4.1` and `libayatana-appindicator`.

```sh
cd rust && cargo build --release -p ceibo-app -p ceibo-cli
./target/release/ceibo-app          # tray + Settings
./target/release/ceibo --help       # command line: settings, record, dry-run
```

### GNOME extension

```sh
./gnome-extension/install.sh
gnome-extensions enable ceibo@fcireza.github.io   # on Wayland: log out and back in
```

## Privacy

Everything happens on your machine. Ceibo Cap uploads nothing, asks for no account and has no telemetry. Videos are saved to `~/Movies/Grabaciones` (macOS) or to your Videos folder, inside `Grabaciones`. It only asks for the screen permission and, if you turn the microphone on, the microphone one.

## Layout

```
Sources/ceibo/        macOS app (Swift: menu bar, Settings, recording)
rust/                 shared core, `ceibo` CLI and `ceibo-app` tray app (Windows and Linux)
gnome-extension/      GNOME Shell extension
brand/                logo and assets generated from a single geometry
docs/                 documentation (es and en), releases, platforms and screenshots
design/ceibo-cap/     design: Settings, menu, per-system demos and the logo
scripts/  linux/  windows/    install, packaging and signing
.github/workflows/    CI, draft release and scans
```

## The brand

The logo is a bunch of C-shaped petals of the ceibo flower, almost touching and increasingly transparent, like shadows trailing from one point: the red record dot. `python3 brand/gen_assets.py` regenerates every file (`brand/svg`, `brand/png`) and `./scripts/make-icns.sh` updates the macOS resources.

## Development

```sh
swift build -c release                         # macOS app
cd rust && cargo test --workspace --locked      # core, CLI and tray app
```

CI runs on every pull request and on demand: build and packaging on macOS, Rust on Ubuntu and Windows, extension validation, secret scanning and a workflow audit. Releases come out as a **draft** for you to publish.

## License

Not defined yet.
