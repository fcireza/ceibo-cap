# Troubleshooting

The app's messages are in Spanish; they are quoted as shown, with their meaning where it helps.

## macOS

| Symptom | Likely cause | Fix |
| --- | --- | --- |
| macOS asks for the recording permission again after every build | The ad-hoc signature changes with each build and macOS takes it for another app | Create the local signing identity once: [Installation](install.md#keep-macos-from-asking-again). |
| The icon does not appear in the menu bar | The bar is full (especially with a notch) | Close another menu-bar app or reorder icons with ⌘ + drag. |
| The video is empty or black | The recording permission is missing | System Settings → Privacy & Security → Screen & System Audio Recording: enable Ceibo Cap and restart the app. |
| No system audio | The permission is missing or the option is off | Check that **Audio del sistema** is on in the menu or in Settings. |
| Two similar apps in Applications | An old `Ceibo.app` is left over | Run `./Builds/macos/install.sh` again, which moves it to the Trash, or delete it by hand. |
| «Carpeta no disponible · La carpeta elegida no está disponible; se usa …» (the chosen folder is not available) | The **Save to** folder was deleted, unmounted (external or network drive) or is not writable; a folder on an unreachable mount (network down, unresponsive drive) counts as unavailable after ~2 s | The default folder is used (`~/Movies/Grabaciones`, `Videos\Grabaciones` or the XDG Videos folder + `Grabaciones`) and the setting is kept: reconnect the drive or pick another in Settings → General → **Cambiar…**. On Windows and Linux a relative path typed by hand does the same. The notice shows once per app launch (on GNOME, again if you change the folder); `ceibo-app record` repeats it on every run. |
| **Cambiar…** says «No se encontró un selector de carpetas» (no folder picker, Linux) | Neither `zenity` nor `kdialog` is installed | Install one (`sudo apt install zenity`) or type the full path in the field that appears and **Guardar** (Save). |
| «No se pudo usar ese atajo: ya lo usa otra app o el sistema.» (the shortcut is already taken) | Another app or macOS already registered that combination | The previous shortcut is kept. Pick another one in Ajustes → General → Atajo, or press **Restablecer** to go back to ⌥⌘R. |
| A white circle with a square appears next to the Ceibo icon while recording | It is macOS's own ScreenCaptureKit indicator: every app that records the screen with ScreenCaptureKit gets a Video menu-bar item with a stop control | Ceibo cannot hide it. To stop, use Ceibo's own icon or the shortcut. |
| The Settings window is not visible | It is behind another window | Menu → **Ajustes…** brings it to the front. |
| Notifications do not arrive | macOS has them turned off for Ceibo Cap, or two copies of the app exist (`~/Applications/CeiboCap.app` and `/Applications/Ceibo Cap.app` share the bundle id) | System Settings → Notifications → Ceibo Cap (Settings → Notifications has a button that opens it). Keep a single copy of the app and reopen it. |

## Windows

| Symptom | Likely cause | Fix |
| --- | --- | --- |
| «No se encontró ffmpeg» (ffmpeg not found) | `ffmpeg` is not on the `PATH` | `winget install ffmpeg` and reopen the terminal or the app. |
| Settings shows **Faltan requisitos → ffmpeg** | `ffmpeg` is not on the `PATH` | `winget install ffmpeg`; the row goes away when you come back to the Settings window (if not, reopen the app so it picks up the new `PATH`). |
| «Grabar una app» says **No se pudo listar ventanas** (could not list windows) | The window listing (PowerShell) failed | Try again in a few seconds; if it persists, run `ceibo-app windows --json` in a terminal to check that PowerShell is available. |
| The recording has no system audio | Windows: there was no default audio output, or the capture could not open | The app warns and records without it (system audio uses WASAPI loopback). Check that an audio output is active and record again. Windows audio has not been tried on a real machine yet. |
| «En Windows hace falta indicar el micrófono.», or it records another microphone | The app picks the first `dshow` audio device that `ffmpeg` lists by itself; this message only appears when it found none | Plug in or enable a microphone, or set `CEIBO_MIC_DEVICE` to the exact `dshow` name of the device you want (also to pick one other than the first). List names with `ffmpeg -list_devices true -f dshow -i dummy`. |
| The tray icon is not visible | Windows hides it under the ⌃ arrow | Drag it to the bar or pin it from the taskbar settings. |

## Linux

| Symptom | Likely cause | Fix |
| --- | --- | --- |
| It does not record and says Wayland capture is experimental | Wayland capture is experimental and off by default (the tray app and the extension say so and do not record) | Log in with X11, or turn on **Settings → Experimental** (not verified on real machines; see [what to report](#experimental-features-what-to-report-when-they-fail)). |
| «No se encontró ffmpeg» | `ffmpeg` is not installed | Install it with your distribution's package manager. |
| `ceibo-app` does not start: `error while loading shared libraries: libwebkit2gtk-4.1.so.0: cannot open shared object file` | A host library (WebKitGTK, ayatana-appindicator, libxdo) is not installed | Install it with your package manager (Debian/Ubuntu: `sudo apt install libwebkit2gtk-4.1-0 libayatana-appindicator3-1 libxdo3`). With the Homebrew formula, a missing linked library (such as WebKitGTK) gives, instead of this error, a message that lists it and the package to install for your distribution (apt, dnf or pacman); the tray indicator library is loaded at runtime and is not checked there. |
| Settings shows **Faltan requisitos** (missing requirements) | `ffmpeg` or `x11-utils` (`xprop`, `xwininfo`) is missing, or the session is Wayland (with **Experimental** on, GStreamer with PipeWire is asked for instead of X11) | Install what each row says (`sudo apt install ffmpeg x11-utils`) or log in with X11; the row goes away when you come back to the window. See [Settings](settings.md#faltan-requisitos-windows-and-linux). |
| «Grabar una app» says **Falta xprop (paquete x11-utils)** | `xprop` or `xwininfo` is missing | `sudo apt install x11-utils` and open the menu again. |
| No icon in GNOME | GNOME does not show tray icons | Install the [GNOME extension](install.md#gnome-extension) or the «AppIndicator» extension. |
| The Ctrl+Alt+R shortcut does nothing | On Wayland global shortcuts may not work | With the GNOME extension the shell itself registers the shortcut; otherwise use the menu. |
| Saving a new shortcut says «No se pudo usar ese atajo: ya lo usa otra app o el sistema.» (that app or the system already uses it) | Another app or the system already owns that combination | Pick another one, or **Restablecer** (Reset) to go back to Ctrl+Alt+R. The previous shortcut stays active. |
| `ceibo-app` does not start | `libwebkit2gtk-4.1` or `libayatana-appindicator` is missing | Install those packages. |

## Experimental features: what to report when they fail

Per-app audio, covered windows on Windows and Wayland capture (turn them on with **Settings → Experimental** or `ceibo-app settings set experimental true`) have never been run on a real Windows, Linux audio stack or Wayland machine. If one fails or leaves an empty recording, open an issue with:

- The operating system, the desktop (GNOME, KDE…), the session (X11 or Wayland), the Ceibo Cap version and, for audio, PulseAudio or PipeWire.
- The `ceibo:` lines that `ceibo-app` writes to stderr (run `ceibo-app record --verbose` from a terminal, or start the tray app from one): they say which layer failed and whether it fell back (for example to the whole system audio or to `gdigrab`).
- On Wayland, the file `wayland-last.log`, next to the settings file (`~/.config/ceibo/` on Linux): the last GStreamer and ffmpeg errors, truncated at every start. It is created with permissions `0600` and lines that mention the `restore_token` are left out, but read it before attaching it. The restore token itself lives in `wayland-portal.json` in the same folder: **do not attach that file**; deleting it brings the picker back.
- The GNOME extension reads the `experimental` setting when the menu opens and before recording on Wayland: after turning it on or off, open the menu again (no reload of GNOME is needed).
- For a covered window on Windows, whether the result was black, empty or showed the window that was on top.

To go back to the old behaviour, turn **Experimental** off.

## On any system

| Symptom | Likely cause | Fix |
| --- | --- | --- |
| «ffmpeg terminó con error; el archivo puede faltar o estar incompleto» (ffmpeg exited with an error; the file may be missing or incomplete) | `ffmpeg` failed to start (invalid display, window or device) | Try again with `--verbose` to see the reason. |
| «ya existe; usa --force» (already exists; use --force) | `--output` points at an existing file | Pick another name or add `--force`. |
| Files are too big | **High** quality is around 10 GB per hour on a Mac | Use the **Normal** or **Small** preset in Settings → Quality. |
| The space or large-file notice does not appear | The notice is off, or it already showed for that recording | Check Settings → Notices. They show once per recording. |
| A setting did not apply | **Save** was not pressed | Changes apply from the next recording and only after saving. |
| macOS: it does not record, the microphone is silent or notices do not arrive | Permissions were denied on first open (macOS does not ask again) | Settings → **Faltan permisos** → **Abrir Ajustes** and turn Ceibo Cap on in the pane that opens. |

If the problem is not here, open an issue in the repository with your operating system, the version and what the `ffmpeg` log says with `--verbose`.
