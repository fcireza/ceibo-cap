# Ceibo Cap for GNOME Shell

> **Wayland is not supported yet.** On Wayland sessions (default on current Ubuntu and Fedora) the
> extension cannot record: the recording menu items are disabled, a non-clickable item says why, and
> the first attempt to record (menu or shortcut) shows «La captura en Wayland todavía no está
> disponible; iniciá sesión con X11.». Use an X11 session.

Native top-bar indicator for the Ceibo Cap screen recorder. GNOME hides classic tray icons, and an
extension can tell the buttons apart: **left click** starts/stops recording, **right click** opens
the menu (same items and order as the Mac app). While recording the icon is red and shows `mm:ss`.
The shortcut `Ctrl+Alt+R` (GSettings key `toggle-recording`) also toggles recording.

Recording goes through `ceibo-app record`; "Ajustes…" runs `ceibo-app --settings`.

## Requirements

- GNOME Shell 46–50
- `ffmpeg`
- `ceibo-app` on `PATH` (or in `~/.local/bin`, or set the `ceibo-path` key). It is the Tauri binary even for the headless calls the extension makes, so it also needs its runtime libraries, `libwebkit2gtk-4.1` and `libayatana-appindicator`, even on a GNOME-only install; without them the calls fail at load time (see Troubleshooting).

## Install

```sh
./install.sh
gnome-extensions enable ceibo@fcireza.github.io
```

On Wayland, log out and back in first. `./pack.sh` writes
`Builds/out/gnome/ceibo@fcireza.github.io.shell-extension.zip`.

## Lock screen and shutdown behaviour

`metadata.json` declares `"session-modes": ["user", "unlock-dialog"]`, so GNOME keeps the extension
enabled while the screen is locked and a recording in progress survives a lock. A real disable
(turning the extension off, "Salir") asks the CLI to finish cleanly (Enter on stdin) without blocking
the shell, keeps draining its stdout/stderr until it exits, and removes every handler and source.
One exception remains: a single GLib timeout of at most 5 s outlives `disable()` while the recording is
being finalized. It is removed as soon as the process exits; if it fires, it force-exits `ceibo-app record`.
Without it a hung ffmpeg would stay running. It touches no shell objects. Starting a recording reads
`ceibo-app settings` with a 5 s limit; if that fails it falls back to defaults (notify on save only) and
records anyway.

## `ceibo-app` subcommand contract

The extension depends on these `ceibo-app` behaviours (parsed in `lib.js`, tested in `lib.test.mjs`):

| Command | Contract |
| --- | --- |
| `ceibo-app record` | Stops cleanly when a newline arrives on stdin; stdout prints `Archivo: <path>` or `Grabación guardada: <path>` |
| `ceibo-app settings` | Prints JSON with `systemAudio`, `mic`, `notifyStart`, `notifySaved` |
| `ceibo-app settings set <key> on\|off` | Saves the key (`system-audio`, `mic`); exit code 0 on success |

If stdout gives no path, the notification falls back to the newest file in the recordings folder
modified since the recording started (only when save notifications are on).

## Output contract with `ceibo-app`

The extension parses the stdout/stderr and exit codes of `ceibo-app record`, `settings` and
`update --json`. The files in `fixtures/` (see `fixtures/README.md`) **are the contract**: the JS test
(`lib.test.mjs`) feeds them to the real parsers in `lib.js`, and the Rust test
(`Source/Desktop/crates/ceibo-app/tests/subcommands.rs`) runs the real binary and compares its output
with them byte for byte. If an output or a parser changes, change the fixture and both sides in the
same commit; changing only one side makes the other test fail.

## Lint

The store reviewers use GNOME's ESLint rules, vendored in `eslint.config.mjs`. Nothing is installed in the repository; install the pinned versions in a scratch folder and point the config at it:

```sh
npm install --prefix /tmp/ceibo-lint --no-save eslint@9.39.5 @eslint/js@9.39.5
CEIBO_LINT_DEPS=/tmp/ceibo-lint /tmp/ceibo-lint/node_modules/.bin/eslint --config eslint.config.mjs .
```

The `gnome-extension` CI job runs the same command.

## License

The extension in this folder is GPL-2.0-or-later (see `LICENSE`), as the GNOME extensions store requires GPL-compatible terms. The rest of the repository is MIT.

## Tests

`node --test Extensions/GNOME/lib.test.mjs` (pure helpers and the fixture contract; the GNOME Shell code cannot run there).

## Known limits

- Capture uses the CLI (X11 `x11grab`). On Wayland sessions (default on current Ubuntu and Fedora)
  it cannot capture yet: the extension (via `Meta.is_wayland_compositor()`, decision in `recordingSupport` in `lib.js`) disables the items and does not record. Next step (not
  implemented): `org.gnome.Shell.Screencast` D-Bus API or the xdg-desktop-portal ScreenCast route.
- "Grabar una app" lists no windows yet.
- Not yet tested on a real GNOME session.
