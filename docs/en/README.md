# Ceibo Cap documentation

[Español](../es/README.md) | English

Ceibo Cap (Ceibo Capture) is a one-click screen recorder for the macOS menu bar and the Windows and Linux system tray. This documentation covers how to install, use, configure and develop it.

| Document | What it is for |
| --- | --- |
| [Installation](install.md) | Install on macOS, Windows, Linux and GNOME; update and remove. |
| [Usage](usage.md) | Day to day: recording, the menu, shortcuts and where videos go. |
| [Settings](settings.md) | Every setting, its values, the presets and the defaults. |
| [Command line](cli.md) | The `ceibo` command on Windows and Linux, with examples. |
| [How it works](how-it-works.md) | Architecture, capture per system, where data is stored and privacy. |
| [Troubleshooting](troubleshooting.md) | Symptoms, causes and fixes. |
| [Development](development.md) | Build, test, CI, releases, brand and design. |

Other documents in the repository: [Releasing](../RELEASING.md), [Linux and Windows](../PLATFORMS.md) and the [GNOME extension](../../gnome-extension/README.md).

## Status in one line

macOS is the most complete platform. Windows and Linux build and pass their tests in CI, but **have not been tried on a real machine yet**; Linux records with X11 only and Windows system audio (WASAPI loopback) builds but has not been tried with real sound.
