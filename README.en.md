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

On Linux (x86_64, X11) there is also a Homebrew formula, new and not yet tried on a real machine: see [Linux](#linux). Windows has no Homebrew. For Windows, Linux and the GNOME extension without Homebrew (download from [GitHub Releases](https://github.com/fcireza/ceibo-cap/releases/latest) or from source) see [Install](#install); details in [Installation](docs/en/install.md). If you download the macOS `.dmg` instead of using Homebrew, the first time you have to allow the app in System Settings → Privacy & Security → **Open Anyway** (explained in [Installation](docs/en/install.md)).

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
| **General** | Shortcut, open at login and destination folder. |

<p align="center"><img src="docs/images/design-macos.png" alt="Ceibo Cap on macOS: menu bar, menu with the shortcut and «Grabar una app» expanded, and Settings with «Faltan permisos»" width="860"><br><sub>macOS: menu with the shortcut and «Grabar una app» expanded (Chrome with two windows, with «Todas las ventanas»), and Settings with the «Faltan permisos» notice; while those permissions are missing, the menu hides «Audio del sistema» and «Micrófono».</sub></p>

<p align="center"><img src="docs/images/design-windows.png" alt="Ceibo Cap on Windows: tray, menu with the shortcut and «Grabar una app» expanded, and Settings with «Faltan requisitos»" width="860"><br><sub>Windows: menu with the shortcut and «Grabar una app» expanded (one entry per window, plus «Todas las ventanas»: the area covering all the app's windows), and Settings with the «Faltan requisitos» notice (ffmpeg missing, simulated).</sub></p>

<p align="center"><img src="docs/images/design-linux.png" alt="Ceibo Cap on Linux: GNOME panel, menu with «Grabar una app» showing «Falta xprop (paquete x11-utils)», and Settings with «Faltan requisitos»" width="860"><br><sub>Linux (GNOME): extension with an indicator in the top panel. Without x11-utils (simulated), «Grabar una app» shows «Falta xprop (paquete x11-utils)» and Settings shows «Faltan requisitos» (ffmpeg and x11-utils); with x11-utils, the menu lists one entry per window, plus «Todas las ventanas» (the area covering all the app's windows, on X11).</sub></p>

> These images come from the **design**: working demos that simulate the bar or tray, the menu and Settings in a browser (with simulated sizes and disk). They are not screenshots of the running apps (the «Faltan permisos» notice exists only on macOS); the macOS app uses the same layout with native controls. Everything they show is in the apps (since v0.9.3–v0.9.6): «Actualizar a X ●», the macOS menu without «Audio del sistema» and «Micrófono» while permissions are missing, «Faltan requisitos», the destination folder and «Todas las ventanas»; on Windows, Linux and GNOME it is not yet tried on a real machine (see below).

## Status per system

| System | App | Capture | System audio | Status |
| --- | --- | --- | --- | --- |
| **macOS 15+** (Apple Silicon and Intel) | native Swift, menu bar | ScreenCaptureKit | Yes | The most complete. Full screen, an app or one window, system audio and microphone. Asks for its permissions on first open and leaves a notice in Settings if one is missing. |
| **Windows 11** | Tauri 2 (Rust), tray | `ffmpeg` + `gdigrab` | Yes (WASAPI loopback; if it cannot open, records without it and warns) | Full screen, an app or one window. Builds and passes tests in CI; not tried on a real PC. |
| **Linux** | Tauri 2 (Rust), tray | `ffmpeg` + `x11grab` | Yes (PulseAudio / PipeWire) | **X11** (full screen or one window). **Wayland: experimental**, off by default (without it the app says so and does not record). Not tried on a real machine. |
| **GNOME** | Shell extension | same as Linux | same as Linux | Native indicator with left and right click; not tried on a real GNOME. |

### Experimental features

There are three **experimental features, off by default and not verified on real machines** (they can fail or leave empty recordings; they were built and tested only in CI and with simulations): **per-app audio** (Windows and Linux X11), **covered windows on Windows** (Windows Graphics Capture; `gdigrab` stays the default and the fallback) and **Wayland capture** (xdg-desktop-portal + PipeWire + GStreamer, Linux). macOS does not need them: ScreenCaptureKit already captures the app's audio and the whole covered window.

To turn them on: **Ajustes → Experimental** (a switch in the collapsed section at the end) or `ceibo-app settings set experimental true` (`false` turns them off). If they fail, see [Troubleshooting](docs/en/troubleshooting.md#experimental-features-what-to-report-when-they-fail) and tell us what happened. Details per system in [docs/PLATFORMS.md](docs/PLATFORMS.md).

Pending: trying all of the above on real machines (Windows 11, Linux X11, Wayland with GNOME/KDE, ARM Linux: the aarch64 build is off and never ran), trying the window list on real Windows and Linux machines, and signing/notarizing the builds.

## Install

Each system has more than one way to install. With Homebrew: on macOS you install the cask (`--cask`); on Linux, which has no casks, a formula with the same name (`ceibo-cap`, x86_64 and X11 only) that brings the app and a helper for the GNOME extension. There is no Homebrew on Windows.

| System | Homebrew | Download from [Releases](https://github.com/fcireza/ceibo-cap/releases/latest) | From source |
| --- | --- | --- | --- |
| **macOS 15+** | Yes (`brew install --cask ceibo-cap`) | `CeiboCap-<version>.dmg` (universal: Apple Silicon and Intel) | `./Builds/macos/install.sh` |
| **Windows 11** | No | `ceibo-<version>-windows-x86_64.zip` | `.\Builds\windows\build.ps1` or `cargo` |
| **Linux (X11)** | Yes, a formula (`brew install ceibo-cap`, x86_64; new, not tried on a real machine) | `ceibo-<version>-linux-x86_64.tar.gz` | `./Builds/linux/build.sh` or `cargo` |
| **GNOME extension** | Comes with the Linux formula; you install it with `ceibo-gnome-extension` | `ceibo-<version>-gnome-extension.zip` | `./Extensions/GNOME/install.sh` |

Each release also carries one `.sha256` per file, `SHA256SUMS` (every checksum) and its signature `SHA256SUMS.sig` (checked by the Windows and Linux updater), `appcast.xml` (macOS automatic updates) and a `CeiboCap-<version>.dSYM.zip` (macOS debug symbols); you do not need to download those. In the examples, replace `0.9.0` with the version you download.

**Verify a download.** Download `SHA256SUMS` to the same folder and:

```sh
shasum -a 256 -c --ignore-missing SHA256SUMS      # macOS and Linux (on Linux also sha256sum -c --ignore-missing SHA256SUMS)
```

```powershell
# Windows: True when it matches the file's .sha256
$f = 'ceibo-0.9.0-windows-x86_64.zip'
(Get-FileHash $f -Algorithm SHA256).Hash -eq (Get-Content "$f.sha256").Split(' ')[0]
```

### macOS

With Homebrew (the cask removes the quarantine flag, so it opens without warnings):

```sh
brew tap fcireza/ceibo-cap https://github.com/fcireza/ceibo-cap
brew trust fcireza/ceibo-cap   # Homebrew 7+
brew install --cask ceibo-cap
```

With the `.dmg` from Releases: open it and drag **Ceibo Cap** to Applications. The app is not notarized: the first time, allow it in System Settings → Privacy & Security → **Open Anyway** ([step by step](docs/en/install.md#the-first-time-you-open-the-app-from-the-dmg)).

From source:

```sh
git clone https://github.com/fcireza/ceibo-cap.git && cd ceibo-cap
./Builds/macos/install.sh     # builds and copies CeiboCap.app to ~/Applications
```

Accept the **Screen & System Audio Recording** permission the first time. Without a stable signing identity macOS asks again after every build: see [`Builds/macos/setup-signing.sh`](Builds/macos/setup-signing.sh) and [Releasing](docs/RELEASING.md).

### Windows

Requirement: `ffmpeg` on the `PATH` (for example `winget install ffmpeg`). The Settings window uses WebView2, which ships with Windows 11.

With the `.zip` from Releases: it holds a `ceibo-<version>-windows-x86_64` folder with `ceibo-app.exe` and a `README.txt`.

```powershell
Expand-Archive ceibo-0.9.0-windows-x86_64.zip -DestinationPath .
.\ceibo-0.9.0-windows-x86_64\ceibo-app.exe      # tray + Settings
```

From source (also needs [Rust](https://rustup.rs)):

```powershell
git clone https://github.com/fcireza/ceibo-cap.git; cd ceibo-cap
.\Builds\windows\build.ps1     # writes Builds\out\dist\ceibo-0.0.0-dev-windows-x86_64.zip
# or just build and open:
cd Source\Desktop; cargo build --release -p ceibo-app; .\target\release\ceibo-app.exe
```

The microphone is the first `ffmpeg` audio device, picked by itself; to choose another, set `CEIBO_MIC_DEVICE` ([Troubleshooting](docs/en/troubleshooting.md)).

### Linux

Requirements: an **X11** session (on Wayland the app says so and does not record, unless you turn on the experimental Wayland capture: see [Experimental features](#experimental-features), which needs `gst-launch-1.0` with the `pipewiresrc` element and not X11), `ffmpeg`, `libwebkit2gtk-4.1` and `libayatana-appindicator`. On GNOME the tray icon needs the AppIndicator extension, or use the GNOME extension below.

With Homebrew (a formula for x86_64; it is new and not yet tried on a real Linux machine):

```sh
brew tap fcireza/ceibo-cap https://github.com/fcireza/ceibo-cap
brew trust fcireza/ceibo-cap   # Homebrew 7+
brew install ceibo-cap         # no --cask: on Linux it is a formula
ceibo-gnome-extension          # optional, on GNOME: installs or updates the extension in your profile
```

Homebrew does not install `ffmpeg`, `libwebkit2gtk-4.1`, `libayatana-appindicator` or `x11-utils`: install them with your distribution's package manager. Homebrew never writes into your home folder, so you install the extension yourself with `ceibo-gnome-extension`. Then, on X11 reload GNOME with Alt+F2 → `r`; on Wayland log out and back in (on Wayland it records only with the experimental option on).

With the `.tar.gz` from Releases: it holds a `ceibo-<version>-linux-x86_64` folder with `ceibo-app` and a `README.txt`.

```sh
tar -xzf ceibo-0.9.0-linux-x86_64.tar.gz
./ceibo-0.9.0-linux-x86_64/ceibo-app      # tray + Settings
```

From source (also needs [Rust](https://rustup.rs)):

```sh
git clone https://github.com/fcireza/ceibo-cap.git && cd ceibo-cap
./Builds/linux/build.sh       # writes Builds/out/dist/ceibo-0.0.0-dev-linux-<arch>.tar.gz and the extension zip
# or just build and open:
cd Source/Desktop && cargo build --release -p ceibo-app && ./target/release/ceibo-app
```

### GNOME extension

It needs `ffmpeg` and the Linux `ceibo-app` binary (the one above) on the `PATH` or in `~/.local/bin`, for example `install -Dm755 ceibo-0.9.0-linux-x86_64/ceibo-app ~/.local/bin/ceibo-app`. It records on X11; on Wayland (the only session of GNOME 50 and later) only with the [experimental capture](#experimental-features) on.

With the `.zip` from Releases:

```sh
gnome-extensions install --force ceibo-0.9.0-gnome-extension.zip
gnome-extensions enable ceibo@fcireza.github.io   # on Wayland: log out and back in first
```

From source:

```sh
./Extensions/GNOME/install.sh
gnome-extensions enable ceibo@fcireza.github.io
```

More details in [Install](docs/en/install.md) and the [extension README](Extensions/GNOME/README.md).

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
