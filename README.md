<p align="center"><img src="brand/png/banner.png" alt="Ceibo, grabador de pantalla de un clic" width="720"></p>

# Ceibo

A one-click screen recorder that lives in the macOS menu bar. Records the whole screen or a single
app, with or without system audio and microphone, and saves MP4 files to `~/Movies/Grabaciones/`.

- **Left click** the icon: start or stop (repeats the last target). **Right click**: menu.
- **⌥⌘R**: global start/stop shortcut.
- **Ajustes…**: quality presets (Pequeña, Normal, Alta), video, sound, notifications, launch at login.

Requires macOS 15 or later on Apple Silicon. Swift, no third-party dependencies.

## Build

```sh
./build.sh                 # build/Ceibo.app
./scripts/make-dmg.sh      # build/Ceibo.dmg
./scripts/install.sh       # copies to ~/Applications
```

Signing, permissions and releases: see `scripts/setup-signing.sh` and `docs/RELEASING.md`.
Linux and Windows are planned (see `docs/PLATFORMS.md`).

## Design snapshots

`.build/release/ceibo --snapshot <dir>` renders the real Settings view to `macos-claro.png` and
`macos-oscuro.png` without opening a window on screen (used to review the implemented design).

## Brand

The logo is a bunch of C-shaped ceibo petals, a few degrees apart and increasingly transparent
like trailing shadows, growing from the record dot. In the menu bar it is gray when idle and full
color with the red dot while recording. `python3 brand/gen_assets.py` regenerates every asset
(`brand/svg`, `brand/png`) from one geometry; `./scripts/make-icns.sh` updates the macOS resources.
