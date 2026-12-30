<p align="center"><img src="brand/png/banner.png" alt="Ceibo Cap, one-click screen recorder for macOS, Windows and Linux" width="760"></p>

[Español](README.md) | English

**One click and it records.** **Ceibo Cap** (Ceibo Capture) is an open source screen recorder for **macOS, Windows and Linux** (X11 and GNOME). It lives in the menu bar or the tray: one click records your whole screen, an app or a single window, with system audio, your microphone or neither. No accounts, no cloud: videos land in your Videos folder.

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

<p align="center"><img src="docs/images/design-macos.png" alt="Ceibo Cap design on macOS: the menu bar menu with «Grabar una app» expanded and the Settings window" width="760"><br><sub>Image of the design, not a screenshot of the app.</sub></p>

Sister of [Ceibo Shot](https://github.com/fcireza/ceibo-shot), one-shortcut screenshots. Native Swift on macOS; Rust + Tauri 2 on Windows and Linux.

## Installation

Pick your system and the way you prefer: Homebrew or the files on [GitHub Releases](https://github.com/fcireza/ceibo-cap/releases/latest) (each release has a `SHA256SUMS`).

| System | With Homebrew | With the Releases files |
| --- | --- | --- |
| **macOS 15+** (Apple Silicon and Intel) | `brew tap fcireza/ceibo-cap https://github.com/fcireza/ceibo-cap`<br>`brew trust fcireza/ceibo-cap` (Homebrew 7+)<br>`brew install --cask ceibo-cap` | `CeiboCap-<version>.dmg` |
| **Linux** (x86_64, X11) | the same first two lines, then `brew install ceibo-cap` | `linux-x86_64.tar.gz` |
| **Windows 11** | | `windows-x86_64.zip` (portable) |
| **GNOME 46 to 51** | with the Linux formula, `ceibo-gnome-extension` | `gnome-extension.zip` |

Windows and Linux need `ffmpeg`. The steps, the requirements, how to verify a download and what to do the first time on each system are in [Installation](docs/en/install.md).

## How to use it

1. **Click the icon** (or use the shortcut: ⌥⌘R on macOS, Ctrl+Alt+R on Windows and Linux): it starts recording.
2. **Click again** to stop and save; it tells you where the file went.
3. **Right click** opens the menu: whole screen, an app or a window, system audio and microphone. On Linux without the GNOME extension, a click opens the menu.

The icon shows the state at a glance: gray when idle; in color, with a red dot and the timer, while recording.

<p align="center">
  <img src="brand/png/menubar-idle@2x.png" alt="Ceibo Cap idle, gray" height="48">
  &nbsp;&nbsp;➜&nbsp;&nbsp;
  <img src="brand/png/menubar-recording@2x.png" alt="Ceibo Cap recording, in color with a red dot" height="48">
</p>

More in [Usage](docs/en/usage.md).

## Settings

<p align="center"><img src="docs/images/settings.png" alt="Ceibo Cap Settings on macOS: quality Pequeña, Normal or Alta, appearance, and the General section with the shortcut, updates and destination folder" width="480"></p>

The interface is in Spanish, so the labels appear as they are in the app. From the icon's menu (**Ajustes…**, Settings) you can:

- pick the **quality**: Pequeña (small), Normal or Alta (high), or set resolution, frame rate and codec by hand;
- change the **shortcut**, the **folder** where videos are saved and whether the app **opens at login**;
- record **system audio** and the **microphone**, and pick the audio quality;
- turn on **notices** for a saved or started recording, low disk space and a very large file;
- change the **appearance**: light, dark or the system's.

Every setting is explained in [Settings](docs/en/settings.md).

## Platforms

- **macOS 15+** (Apple Silicon and Intel): the most complete.
- **Windows 11** and **Linux X11**: they build and pass the tests in CI, not tried on real machines.
- **GNOME**: an extension adds the panel button, with left and right click; not tried on a real GNOME. From GNOME 50 on, every session is Wayland.
- **Experimental**, off by default and not tried on real machines: **Wayland** capture, per-app audio (Windows and Linux X11) and covered windows on Windows. Turn it on in [Settings → Experimental](docs/en/settings.md#experimental-windows-and-linux).

Details and known gaps are in [State per system](docs/PLATFORMS.md).

## Documentation

- [Index](docs/en/README.md), [Installation](docs/en/install.md), [Usage](docs/en/usage.md) and [Settings](docs/en/settings.md).
- [How it works](docs/en/how-it-works.md), [Troubleshooting](docs/en/troubleshooting.md) and [Development](docs/en/development.md).
- [State per system](docs/PLATFORMS.md), [Releasing](docs/RELEASING.md), [GNOME extension](Extensions/GNOME/README.md) and [Design](design/ceibo-cap/README.md).
- [Contributing](CONTRIBUTING.md) and [Security](SECURITY.md).

## License

Copyright © 2026 Federico Cireza. [MIT](LICENSE): use it, change it and share it, keeping the copyright notice. The GNOME extension (`Extensions/GNOME`) is GPL-2.0-or-later, as the extensions store requires.

---

<p align="center">
  <strong>One click and it records.</strong><br>
  If it helped you, leave a ⭐ on <a href="https://github.com/fcireza/ceibo-cap">GitHub</a>.
</p>
<p align="center"><img src="brand/svg/mark-color.svg" alt="Ceibo Cap" width="120"></p>

<p align="center"><sub>By <a href="https://github.com/fcireza">@fcireza</a></sub></p>
