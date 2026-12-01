<p align="center"><img src="brand/png/banner.png" alt="Ceibo Cap, one-click screen recorder" width="760"></p>

[Español](README.md) | English

**One click and it records.** **Ceibo Cap** (Ceibo Capture) lives in the menu bar (or the system tray) and records your whole screen, an app or a single window, with system audio, your microphone or neither. No accounts, no cloud, no extra windows: videos land in your Videos folder.

<p align="center">
  <a href="https://github.com/fcireza/ceibo-cap/releases/latest"><img src="https://img.shields.io/github/v/release/fcireza/ceibo-cap?style=flat-square&color=EC3A22&label=release" alt="Latest release"></a>
  <a href="https://github.com/fcireza/ceibo-cap/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/fcireza/ceibo-cap/ci.yml?branch=main&style=flat-square&label=CI" alt="CI status"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/fcireza/ceibo-cap?style=flat-square" alt="MIT license"></a>
</p>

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

<p align="center"><img src="docs/images/design-macos.png" alt="Ceibo Cap on macOS: the menu bar menu and the Settings window" width="760"></p>

## Quick install

```sh
# macOS (Apple Silicon and Intel)
brew tap fcireza/ceibo-cap https://github.com/fcireza/ceibo-cap
brew trust fcireza/ceibo-cap     # Homebrew 7+
brew install --cask ceibo-cap
```

Windows and Linux packages are on [GitHub Releases](https://github.com/fcireza/ceibo-cap/releases/latest); details in [Installation](docs/en/install.md). If you download the macOS `.dmg` instead of using Homebrew, the first time you have to allow the app in System Settings → Privacy & Security → **Open Anyway** (explained in [Installation](docs/en/install.md)).

## Documentation

- [Index](docs/en/README.md): starting point of the English documentation.
- [Installation](docs/en/install.md): macOS, Windows, Linux and GNOME; update and remove.
- [Usage](docs/en/usage.md): recording, the menu, shortcuts and where videos go.
- [Settings](docs/en/settings.md): every setting, the presets and the defaults.
- [How it works](docs/en/how-it-works.md): architecture, capture per system, data and privacy.
- [Troubleshooting](docs/en/troubleshooting.md): symptoms, causes and fixes.
- [Development](docs/en/development.md): build, test, CI, releases, brand and design.
- [Releasing](docs/RELEASING.md), [Linux and Windows](docs/PLATFORMS.md), [GNOME extension](Extensions/GNOME/README.md), [Design](design/ceibo-cap/README.md) and [Security](SECURITY.md).

## How to use it

1. **Click the icon** in the bar: it starts recording. Click again: it stops and tells you where the file went.
2. **Right click** (or the menu on Linux): pick the whole screen, an app or a window, turn system audio or the microphone on, and open **Ajustes… (Settings)**.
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

The menu is the same everywhere: **Record full screen**, **Record an app** (each app once; one with several windows expands so you can pick a window), **System audio**, **Microphone**, **Open recordings folder**, **Appearance**, **Settings…** and **Quit**. (The app's own text is in Spanish.) If you quit while recording, Ceibo Cap stops and saves before closing.

## Settings

One window with the same sections on every system and an explicit **Save** (and **Cancel** to go back):

| Section | What you set |
| --- | --- |
| **Quality** | Three presets: **Small** (720p · 15 fps · HEVC), **Normal** (1080p · 30 fps · H.264) and **High** (original resolution). Changing a value by hand turns it into «Custom». |
| **Video** | Resolution, frames per second and codec. |
| **Sound** | System audio, microphone and audio quality. |
| **Notices** | Recording saved, recording started, low disk space, very large file, missing permission. |
| **General** | Shortcut, open at login and destination folder (macOS). |

<p align="center"><img src="docs/images/design-macos.png" alt="Ceibo Cap on macOS: menu bar, menu with the shortcut and «Grabar una app» expanded, and Settings with «Faltan permisos»" width="860"><br><sub>macOS: menu with the shortcut and «Grabar una app» expanded (Chrome with two windows, with «Todas las ventanas»), and Settings with the «Faltan permisos» notice.</sub></p>

<p align="center"><img src="docs/images/design-windows.png" alt="Ceibo Cap on Windows: tray, menu with the shortcut and «Grabar una app» expanded, and Settings" width="860"><br><sub>Windows: menu with the shortcut and «Grabar una app» expanded (one entry per window, plus «Todas las ventanas»: the area covering all the app's windows), and Settings.</sub></p>

<p align="center"><img src="docs/images/design-linux.png" alt="Ceibo Cap on Linux: GNOME panel, menu with the shortcut and «Grabar una app» expanded, and Settings" width="860"><br><sub>Linux (GNOME): extension with an indicator in the top panel; the menu lists one entry per window, plus «Todas las ventanas» (the area covering all the app's windows, on X11).</sub></p>

> These images come from the **design**: working demos that simulate the bar or tray, the menu and Settings in a browser (with simulated sizes and disk). They are not screenshots of the running apps (the «Faltan permisos» notice exists only on macOS); the macOS app uses the same layout with native controls.

## Status per system

| System | App | Capture | System audio | Status |
| --- | --- | --- | --- | --- |
| **macOS 15+** (Apple Silicon and Intel) | native Swift, menu bar | ScreenCaptureKit | Yes | The most complete. Full screen, an app or one window, system audio and microphone. Asks for its permissions on first open and leaves a notice in Settings if one is missing. |
| **Windows 11** | Tauri 2 (Rust), tray | `ffmpeg` + `gdigrab` | Yes (WASAPI loopback; if it cannot open, records without it and warns) | Full screen, an app or one window. Builds and passes tests in CI; not tried on a real PC. |
| **Linux** | Tauri 2 (Rust), tray | `ffmpeg` + `x11grab` | Yes (PulseAudio / PipeWire) | **X11 only** (full screen or one window); **Wayland not yet** (the app says so and does not record). Not tried on a real machine. |
| **GNOME** | Shell extension | same as Linux | same as Linux | Native indicator with left and right click; not tried on a real GNOME. |

Pending: Wayland capture (portal + PipeWire), a real-machine test of Windows system audio (WASAPI loopback, already implemented), trying the window list on real Windows and Linux machines, and signing/notarizing the builds.

## Install

Releases are published on [GitHub Releases](https://github.com/fcireza/ceibo-cap/releases); on macOS you can also install with Homebrew.

### macOS

```sh
brew tap fcireza/ceibo-cap https://github.com/fcireza/ceibo-cap
brew trust fcireza/ceibo-cap   # Homebrew 7+
brew install --cask ceibo-cap
```

Or from source:

```sh
git clone https://github.com/fcireza/ceibo-cap.git && cd ceibo-cap
./Builds/macos/install.sh     # builds and copies CeiboCap.app to ~/Applications
```

Accept the **Screen & System Audio Recording** permission the first time. Without a stable signing identity macOS asks again after every build: see [`Builds/macos/setup-signing.sh`](Builds/macos/setup-signing.sh) and [Releasing](docs/RELEASING.md).

### Windows and Linux

Requirements: `ffmpeg` on the `PATH` and [Rust](https://rustup.rs). On Linux also `libwebkit2gtk-4.1` and `libayatana-appindicator`.

```sh
cd Source/Desktop && cargo build --release -p ceibo-app
./target/release/ceibo-app          # tray + Settings
```

### GNOME extension

```sh
./Extensions/GNOME/install.sh
gnome-extensions enable ceibo@fcireza.github.io   # on Wayland: log out and back in
```

## License

Copyright © 2026 Federico Cireza. [MIT](LICENSE): use it, change it and share it, keeping the copyright notice. The GNOME extension (`Extensions/GNOME`) is GPL-2.0-or-later, as the extensions store requires.

---

<p align="center">
  <strong>One click and it records.</strong><br>
  Made to record your screen without thinking about anything else.<br>
  If it helped you, leave a ⭐ on <a href="https://github.com/fcireza/ceibo-cap">GitHub</a>.
</p>
<p align="center"><img src="brand/svg/mark-color.svg" alt="Ceibo Cap" width="120"></p>

<p align="center"><sub>By <a href="https://github.com/fcireza">@fcireza</a></sub></p>
