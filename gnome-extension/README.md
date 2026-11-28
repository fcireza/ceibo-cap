# Ceibo for GNOME Shell

Native top-bar indicator for the Ceibo screen recorder. GNOME hides classic tray icons, and an
extension can tell the buttons apart: **left click** starts/stops recording, **right click** opens
the menu (same items and order as the Mac app). While recording the icon is red and shows `mm:ss`.
The shortcut `Ctrl+Alt+R` (GSettings key `toggle-recording`) also toggles recording.

Recording goes through the `ceibo` CLI; "Ajustes…" runs `ceibo-app --settings`.

## Requirements

- GNOME Shell 46–50
- `ffmpeg`
- `ceibo` and `ceibo-app` on `PATH` (or in `~/.local/bin`, or set the `ceibo-path` key)

## Install

```sh
./install.sh
gnome-extensions enable ceibo@fcireza.github.io
```

On Wayland, log out and back in first. `./pack.sh` writes
`dist/ceibo@fcireza.github.io.shell-extension.zip`.

## Known limits

- Capture uses the CLI (X11 `x11grab`). On Wayland sessions (default on current Ubuntu and Fedora)
  it cannot capture yet: the extension shows a notification and does not record. Next step (not
  implemented): `org.gnome.Shell.Screencast` D-Bus API or the xdg-desktop-portal ScreenCast route.
- "Grabar una ventana" lists no windows yet.
- Not yet tested on a real GNOME session.
