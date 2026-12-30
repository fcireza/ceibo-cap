# Installation

Releases are on [GitHub Releases](https://github.com/fcireza/ceibo-cap/releases); you can also build from source. To publish a version, see [Releasing](../RELEASING.md).

In the examples, replace `0.9.26` with the version you download.

## Verify a download

Each release carries `SHA256SUMS` (every checksum) and its signature `SHA256SUMS.sig` (checked by the Windows and Linux updater). `appcast.xml` and the `.dSYM.zip` are for macOS updates and debugging: you do not need them. Download `SHA256SUMS` to the same folder and:

```sh
shasum -a 256 -c --ignore-missing SHA256SUMS      # macOS; on Linux: sha256sum -c --ignore-missing SHA256SUMS
```

```powershell
# Windows: True when it matches
$f = 'ceibo-0.9.26-windows-x86_64.zip'
(Get-FileHash $f -Algorithm SHA256).Hash -eq (Select-String -Path SHA256SUMS -SimpleMatch $f).Line.Split(' ')[0]
```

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
./Builds/macos/install.sh
```

The script builds, signs (ad-hoc), copies `CeiboCap.app` to `~/Applications` and opens it. If an older `Ceibo.app` from a previous install exists, it moves it to the Trash so two copies never share the same bundle identifier.

The first time, macOS asks for the **Screen & System Audio Recording** permission (System Settings → Privacy & Security). Accept it and, if needed, restart the app.

### Keep macOS from asking again

With an ad-hoc signature macOS treats every build as a different app and asks for the permission again. To avoid it, create a local signing identity once. You must run the script yourself in your terminal: it uses its own keychain and never touches your login keychain.

```sh
./Builds/macos/setup-signing.sh
```

When it finishes it prints the exact command to build with that identity (using the `CEIBO_SIGN_IDENTITY` and `CEIBO_KEYCHAIN` variables); use it with `./Builds/macos/install.sh`.

### A `.dmg` to install by dragging

```sh
./Builds/macos/build.sh && ./Builds/macos/make-dmg.sh      # Builds/out/macos/CeiboCap.dmg
```

### The first time you open the app from the `.dmg`

The app is not notarized by Apple, so macOS blocks it the first time ("cannot verify…"). On macOS 15, right click → Open no longer lets it through. To allow it:

1. Try to open **Ceibo Cap** once and dismiss the notice with **Done**.
2. Open **System Settings → Privacy & Security**, scroll to the message about "Ceibo Cap" and click **Open Anyway**.
3. Confirm with your password or Touch ID and open it again. It does not ask again.

From Terminal: `xattr -dr com.apple.quarantine "/Applications/Ceibo Cap.app"`. With Homebrew (`brew install --cask ceibo-cap`) none of this is needed: the cask removes the quarantine flag. The recording permissions are a separate matter: the app asks for them afterwards, when it opens.

## Windows

Requirements: Windows 11 and `ffmpeg` on the `PATH` (for example `winget install ffmpeg`). The Settings window uses WebView2, which ships with Windows 11.

### With the file from Releases

The `.zip` holds a folder with `ceibo-app.exe` and a `README.txt`; it needs no installer.

```powershell
Expand-Archive ceibo-0.9.26-windows-x86_64.zip -DestinationPath .
.\ceibo-0.9.26-windows-x86_64\ceibo-app.exe      # tray + Settings
```

### From source

Also needs [Rust](https://rustup.rs).

```powershell
git clone https://github.com/fcireza/ceibo-cap.git; cd ceibo-cap
.\Builds\windows\build.ps1          # writes the .zip into Builds\out\dist
# or just build and open:
cd Source\Desktop
cargo build --release -p ceibo-app
.\target\release\ceibo-app.exe        # tray + Settings
```

### Audio

System audio is captured with WASAPI loopback (if it cannot open, it records without it and the app warns you). The microphone uses the first `dshow` device that `ffmpeg` lists; to pick another, set the `CEIBO_MIC_DEVICE` variable.

## Linux

Requirements: `ffmpeg` and, for the tray app, `libwebkit2gtk-4.1` and `libayatana-appindicator`, plus `x11-utils` (provides `xprop` and `xwininfo`, which the window list needs). You need an **X11** session: on Wayland the app says so and does not record, unless you turn on the experimental Wayland capture (off by default, not verified on real machines; it needs `gst-launch-1.0` with the `pipewiresrc` element instead of X11; see [Settings](settings.md#experimental-windows-and-linux)).

### With Homebrew

There is a `ceibo-cap` formula (same tap as the macOS cask) for Linux x86_64 with **X11**. ARM Linux (aarch64): there is no aarch64 release yet, so on ARM `brew install` stops with Homebrew's architecture error; the formula gains ARM support automatically with the first release that ships `ceibo-<version>-linux-aarch64.tar.gz` (unverified on real ARM hardware). It is new and has not been tested on a real Linux machine, GNOME or Homebrew yet: the first real test is pending.

```sh
brew tap fcireza/ceibo-cap https://github.com/fcireza/ceibo-cap
brew trust fcireza/ceibo-cap     # Homebrew 7+
brew install ceibo-cap           # no --cask: on Linux it is a formula
```

It installs `ceibo-app` and the `ceibo-gnome-extension` helper. The system libraries do not come with Homebrew: install `ffmpeg`, `libwebkit2gtk-4.1`, `libayatana-appindicator` and `x11-utils` with your distribution's package manager. If a library `ceibo-app` links against (such as `libwebkit2gtk-4.1`) is missing, it does not start and instead lists the missing libraries and the package that provides each one (apt, dnf or pacman, by distribution). The tray indicator library (`libayatana-appindicator`, loaded at runtime), `ffmpeg` and `x11-utils` are not checked: that message only reminds you of them. Update with `brew upgrade ceibo-cap`; remove with `brew uninstall ceibo-cap`.

On GNOME, Homebrew never writes into your home folder: you install (or update, after each `brew upgrade`) the extension yourself by running

```sh
ceibo-gnome-extension
```

On X11 reload GNOME with Alt+F2 → `r`; on Wayland you have to log out and back in (Wayland records only with the experimental option on).

### With the file from Releases

The `.tar.gz` holds a folder with `ceibo-app` and a `README.txt`.

```sh
tar -xzf ceibo-0.9.26-linux-x86_64.tar.gz
./ceibo-0.9.26-linux-x86_64/ceibo-app      # tray + Settings
```

### From source

Also needs [Rust](https://rustup.rs).


```sh
git clone https://github.com/fcireza/ceibo-cap.git && cd ceibo-cap
./Builds/linux/build.sh               # writes the .tar.gz and the extension .zip into Builds/out/dist
# or just build and open:
cd Source/Desktop
cargo build --release -p ceibo-app
./target/release/ceibo-app            # tray + Settings
```

## GNOME extension

GNOME does not show tray icons without an extension. The Ceibo Cap extension adds a native indicator in the top bar where left click records and right click opens the menu.

With the `.zip` from Releases (with the Homebrew formula, run `ceibo-gnome-extension` instead):

```sh
install -Dm755 ceibo-0.9.26-linux-x86_64/ceibo-app ~/.local/bin/ceibo-app   # if you do not have it on the PATH
gnome-extensions install --force ceibo-0.9.26-gnome-extension.zip
gnome-extensions enable ceibo@fcireza.github.io
```

From source:

```sh
./Extensions/GNOME/install.sh
gnome-extensions enable ceibo@fcireza.github.io
```

On Wayland you have to log out and back in. It needs `ceibo-app` on the `PATH` (or in `~/.local/bin`) and `ffmpeg`. More details in the [extension README](../../Extensions/GNOME/README.md).

## Update

- **macOS:** **Buscar actualizaciones…** (Sparkle) in the menu, `brew upgrade --cask ceibo-cap`, or download the new `.dmg` from [Releases](https://github.com/fcireza/ceibo-cap/releases/latest). With a stable signing identity the permissions are kept.
- **Windows and Linux:** the **Actualizar a X** tray item (see [Usage](usage.md)), or download the new `.zip` (Windows) or `.tar.gz` (Linux) from [Releases](https://github.com/fcireza/ceibo-cap/releases/latest), or rebuild from source. With Homebrew on Linux: `brew upgrade ceibo-cap`.
- **GNOME:** install the new `ceibo-<version>-gnome-extension.zip` again; the extension does not update itself. With the Homebrew formula: `ceibo-gnome-extension` after `brew upgrade ceibo-cap`.

## Remove

- **macOS:** move the app to the Trash (`/Applications/Ceibo Cap.app`, or `~/Applications/CeiboCap.app` if you built it from source). To delete the settings too: `defaults delete dev.fcireza.ceibo`. Your videos are not touched.
- **Windows and Linux:** delete the binaries. The settings live in `ceibo/settings.json` inside the system configuration folder (see [How it works](how-it-works.md)).
- **GNOME:** `gnome-extensions disable ceibo@fcireza.github.io` and delete the `ceibo@fcireza.github.io` folder inside `~/.local/share/gnome-shell/extensions`.
