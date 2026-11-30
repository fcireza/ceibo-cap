# Installation

Releases are on [GitHub Releases](https://github.com/fcireza/ceibo-cap/releases); you can also build from source. To publish a version, see [Releasing](../RELEASING.md).

## macOS

Requirements: macOS 15 or later (Apple Silicon or Intel) and the Xcode command line tools (`xcode-select --install`).

### With Homebrew

```sh
brew tap fcireza/ceibo-cap https://github.com/fcireza/ceibo-cap
brew trust fcireza/ceibo-cap     # Homebrew 7+ asks you to trust third-party taps; older versions have no such command
brew install --cask ceibo-cap
```

This installs the latest published release (the app is signed ad hoc, not notarized; the cask avoids the first-launch prompt). Update with `brew upgrade --cask ceibo-cap`; `brew uninstall --cask --zap ceibo-cap` removes it with its preferences.

### From source

```sh
git clone https://github.com/fcireza/ceibo-cap.git && cd ceibo-cap
./scripts/install.sh
```

The script builds, signs (ad-hoc), copies `CeiboCap.app` to `~/Applications` and opens it. If an older `Ceibo.app` from a previous install exists, it moves it to the Trash so two copies never share the same bundle identifier.

The first time, macOS asks for the **Screen & System Audio Recording** permission (System Settings → Privacy & Security). Accept it and, if needed, restart the app.

### Keep macOS from asking again

With an ad-hoc signature macOS treats every build as a different app and asks for the permission again. To avoid it, create a local signing identity once. You must run the script yourself in your terminal: it uses its own keychain and never touches your login keychain.

```sh
./scripts/setup-signing.sh
```

When it finishes it prints the exact command to build with that identity (using the `CEIBO_SIGN_IDENTITY` and `CEIBO_KEYCHAIN` variables); use it with `./scripts/install.sh`.

### A `.dmg` to install by dragging

```sh
./build.sh && ./scripts/make-dmg.sh      # build/CeiboCap.dmg
```

On another Mac, macOS blocks the first launch of an app that is not notarized: open it with right click → Open.

## Windows

Requirements: Windows 11, [Rust](https://rustup.rs) and `ffmpeg` on the `PATH` (for example `winget install ffmpeg`). The Settings window uses WebView2, which ships with Windows 11.

```powershell
cd rust
cargo build --release -p ceibo-app -p ceibo-cli
.\target\release\ceibo-app.exe        # tray + Settings
.\target\release\ceibo.exe --help     # command line
```

System audio is not available yet: it records without it and the app warns you. For the microphone you must give the device (`--mic-device` in the CLI, or the `CEIBO_MIC_DEVICE` variable for the app).

## Linux

Requirements: `ffmpeg`, Rust and, for the tray app, `libwebkit2gtk-4.1` and `libayatana-appindicator`. You need an **X11** session: Wayland is not supported yet.

```sh
cd rust
cargo build --release -p ceibo-app -p ceibo-cli
./target/release/ceibo-app            # tray + Settings
./target/release/ceibo --help         # command line
```

## GNOME extension

GNOME does not show tray icons without an extension. The Ceibo Cap extension adds a native indicator in the top bar where left click records and right click opens the menu.

```sh
./gnome-extension/install.sh
gnome-extensions enable ceibo@fcireza.github.io
```

On Wayland you have to log out and back in. It needs `ceibo` and `ceibo-app` on the `PATH` (or in `~/.local/bin`) and `ffmpeg`. More details in the [extension README](../../gnome-extension/README.md).

## Update

Run the installer again (macOS) or rebuild (Windows and Linux). On macOS, with a stable signing identity the permissions are kept.

## Remove

- **macOS:** move `~/Applications/CeiboCap.app` to the Trash. To delete the settings too: `defaults delete dev.fcireza.ceibo`. Your videos are not touched.
- **Windows and Linux:** delete the binaries. The settings live in `ceibo/settings.json` inside the system configuration folder (see [How it works](how-it-works.md)).
- **GNOME:** `gnome-extensions disable ceibo@fcireza.github.io` and delete the `ceibo@fcireza.github.io` folder inside `~/.local/share/gnome-shell/extensions`.
