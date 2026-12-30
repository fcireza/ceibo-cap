# Ceibo Cap for GNOME Shell

> **Wayland recording is experimental** (off by default, never verified on real machines). Enable it in
> **Ajustes → Experimental** or with `ceibo-app settings set experimental true`: the extension then delegates to
> `ceibo-app record`, which records through xdg-desktop-portal + PipeWire + GStreamer, and the system picker chooses
> what to record. Without it, on Wayland sessions the recording menu items are disabled, a non-clickable item says
> why, and every attempt to record (menu or shortcut) shows «En Wayland la captura es experimental:
> activala en Ajustes → Experimental, o iniciá sesión con X11 si tu sistema lo ofrece.». GNOME 50 and later only have
> Wayland sessions, so there the extension records only with the experimental option.

Native top-bar indicator for the Ceibo Cap screen recorder. GNOME hides classic tray icons, and an
extension can tell the buttons apart: **left click** starts/stops recording, **right click** opens
the menu (same items and order as the Mac app). While recording the icon is red and shows `mm:ss`.
The shortcut also toggles recording. It is `Ctrl+Alt+R` by default and follows the `shortcut` setting of `ceibo-app`
(edit it in the Settings window or with `ceibo-app settings set shortcut "Ctrl+Shift+K"`): when the menu opens, the
extension converts it to an accelerator (`<Primary><Shift>k`) and writes it to the GSettings key `toggle-recording`,
which the registered keybinding picks up without reloading.
The saved shortcut (e.g. `Ctrl+Alt+R`) is also shown right-aligned on **Grabar pantalla completa** and **Detener grabación**, and refreshed when the menu opens.

Recording goes through `ceibo-app record`; "Ajustes…" runs `ceibo-app --settings`.

**Grabar una app** is filled every time the menu opens: the extension runs `ceibo-app windows --json` asynchronously
(10 s limit, never blocks the shell) and parses it with `parseWindowList` in `lib.js` (golden file `fixtures/windows.json`).
Each app appears once; an app with one window records it directly, an app with several expands into a nested submenu
with «Todas las ventanas» first and then one entry per window title (a browser window's title is its active tab). A click saves the id in
the `last-target` key and records with `ceibo-app record --window <id>` (x11grab `-window_id`). `ceibo-app` lists windows with
`xprop` and `xwininfo` (package `x11-utils`); when the list comes back empty the extension runs `ceibo-app requirements --json` (same async 10 s limit, dropped after `disable()`) and, if `x11-utils` is missing, the submenu says «Falta xprop (paquete x11-utils)» (design 04); otherwise, or on Wayland, it says "No hay ventanas disponibles" (on Wayland the entry
stays disabled with the usual explanation). «Todas las ventanas» records the screen area that covers all the app's visible windows (their bounding rectangle clamped to the screen), so any other window inside that area is captured too: it runs `ceibo-app record --app <name>` and the rectangle is computed in Rust when the recording starts (the extension has no geometry logic) and saves `app:<name>` in `last-target`. ffmpeg cannot capture a whole app, so otherwise you pick one window. The shortcut and the left click repeat `last-target`: before replaying a window or an app the extension runs `ceibo-app windows --json` (same async 10 s limit) and, if that window or app is gone, records the full screen and notifies «La ventana o app que habías elegido ya no está: se graba la pantalla completa.» (decision in `resolveLastTarget` in `lib.js`, same wording as the Tauri tray); if the listing fails or comes back empty (for example without `xprop`) it trusts the saved target and `ceibo-app` reports any error. Windows has no «Todas las ventanas» yet (TODO).

## Requirements

- GNOME Shell 46–51
- `ffmpeg`
- On Wayland (experimental option only): `gst-launch-1.0` with the `pipewiresrc` element, and xdg-desktop-portal
- `ceibo-app` on `PATH` (or in `~/.local/bin`, or set the `ceibo-path` key). It is the Tauri binary even for the headless calls the extension makes, so it also needs its runtime libraries, `libwebkit2gtk-4.1` and `libayatana-appindicator`, even on a GNOME-only install; without them the calls fail at load time (see Troubleshooting).

## Install

```sh
./install.sh
gnome-extensions enable ceibo@fcireza.github.io
```

With the Linux Homebrew formula (`brew install ceibo-cap`, see the root `README.md`), run `ceibo-gnome-extension`
instead to install or update the extension in your profile.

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
| `ceibo-app settings` | Prints JSON with `systemAudio`, `mic`, `notifyStart`, `notifySaved` and `saveDir` (the «Guardar en» folder; empty = `<Videos>/Grabaciones`). «Abrir carpeta de grabaciones» and the low-disk check use it when it is a writable folder, otherwise the default one with the «Carpeta no disponible» notice once per enable (again after the folder changes; `saveDirNoticeToShow` in `lib.js`) |
| `ceibo-app settings set <key> on\|off` | Saves the key (`system-audio`, `mic`); exit code 0 on success. `save-dir <absolute path>` (or `""` for the default) sets «Guardar en» |
| `ceibo-app windows --json` | The apps and windows, see `fixtures/windows.json` |
| `ceibo-app requirements --json` | `{"missing": [{"id","title","hint"}]}` (ids `ffmpeg`, `x11-utils`, `x11`), see `fixtures/requirements.json`; asked only when the window list is empty |

If stdout gives no path, the notification falls back to the newest file in the recordings folder
modified since the recording started (only when save notifications are on).

## Output contract with `ceibo-app`

The extension parses the stdout/stderr and exit codes of `ceibo-app record`, `settings` and
`update --json`. The files in `fixtures/` (see `fixtures/README.md`) **are the contract**: the JS test
(`lib.test.mjs`) feeds them to the real parsers in `lib.js`, and the Rust test
(`Source/Desktop/crates/ceibo-app/tests/subcommands.rs`) runs the real binary and compares its output
with them byte for byte. If an output or a parser changes, change the fixture and both sides in the
same commit; changing only one side makes the other test fail.

## Store review checklist

Rules of extensions.gnome.org ([review guidelines](https://gjs.guide/extensions/review-guidelines/review-guidelines.html)) and where this extension satisfies them. Nothing here was tested on a real GNOME Shell.

| Rule | Where |
| --- | --- |
| Nothing created before `enable()`; everything destroyed, disconnected and removed in `disable()` | `extension.js`: the constructor only resets plain fields; `enable()` builds the indicator, keybinding and signals; `disable()` removes the keybinding, signal, tick and kill sources, cancels the cancellable, destroys the indicator and message source. The one documented exception (a ≤5 s timeout while ffmpeg closes the file) is described in "Lock screen and shutdown behaviour" |
| `unlock-dialog` session mode explained | comment above `disable()` in `extension.js` |
| Schema id under `org.gnome.shell.extensions`, file named `<id>.gschema.xml`, shipped in the zip | `schemas/org.gnome.shell.extensions.ceibo.gschema.xml`; `pack.sh` includes `schemas` |
| `uuid` is `extension-id@namespace`, namespace not `gnome.org` | `metadata.json`: `ceibo@fcireza.github.io` |
| `shell-version` lists only stable releases (46–51), no unneeded keys | `metadata.json` |
| No binaries or libraries in the zip | `pack.sh` lists only `metadata.json`, JS, CSS, `LICENSE`, SVG icons and the schema; `Builds/linux/build.sh` checks the zip layout |
| External dependencies documented | `ceibo-app` (the Ceibo Cap binary, shipped separately) and `ffmpeg`: see "Requirements"; processes are spawned with an argv array (no shell), have time limits and are stopped on `disable()` |
| Compatible license | GPL-2.0-or-later: `LICENSE`, SPDX header in every JS file, included in the zip |
| Linter | `eslint.config.mjs` (GNOME's rules), run in the `gnome-extension` CI job; see "Lint". The upstream jsdoc preset is not enabled |
| Functional | On Wayland recording is experimental and off by default, disabled with an explanation unless enabled (see the note at the top); neither Wayland nor X11 recording is tested on a real session |

**Authorship.** The store rejects submissions that look AI-generated or carry unnecessary code, and
asks developers to be able to explain what they submit. Parts of this code were written with AI
assistance. Before submitting, the owner must read `extension.js` and `lib.js` end to end and be able
to explain each piece (lifecycle, the stop/detach logic, the `ceibo-app` contract); anything that
cannot be explained should be removed or rewritten. The only provably dead code found while linting
(a stored but never read `_menuSignalId`; the menu is destroyed with the indicator) was removed.

## Lint

The store reviewers use GNOME's ESLint rules, vendored in `eslint.config.mjs`. Nothing is installed in the repository: `package.json` and `package-lock.json` only pin the tooling (every transitive dependency too, so the result is reproducible). Install it in a scratch folder with `npm ci` and point the config at it:

```sh
mkdir -p /tmp/ceibo-lint && cp package.json package-lock.json /tmp/ceibo-lint/
(cd /tmp/ceibo-lint && npm ci)
CEIBO_LINT_DEPS=/tmp/ceibo-lint /tmp/ceibo-lint/node_modules/.bin/eslint --config eslint.config.mjs .
```

The `gnome-extension` CI job runs the same command.

## License

Copyright © 2026 Federico Cireza. The extension in this folder is GPL-2.0-or-later (see `LICENSE`), as the GNOME extensions store requires GPL-compatible terms. The rest of the repository is MIT.

## Tests

`node --test Extensions/GNOME/lib.test.mjs` (pure helpers and the fixture contract; the GNOME Shell code cannot run there).

## Known limits

- Capture uses the CLI: X11 `x11grab`, or on Wayland the experimental portal path (see the note at the top), never
  verified on real machines. The extension detects the session with `isWaylandSession` (no
  `Meta.is_wayland_compositor()` on GNOME 50+ means Wayland) and decides with `recordingSupport`, both in `lib.js`.
- "Grabar una app" needs X11 (it stays disabled on Wayland, also with the experimental option) and `xprop`/`xwininfo` (a missing `x11-utils` is named in the submenu; a missing `ffmpeg` is the «Falta ffmpeg» notice when you try to record); the list is read when the menu opens, so a window opened afterwards appears the next time. A window that is covered by another one or minimised is captured as the screen shows it (x11grab).
- Not yet tested on a real GNOME session.
