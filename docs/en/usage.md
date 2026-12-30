# Usage

The app's own text is in Spanish; this page uses the Spanish menu labels in bold with their meaning.

## Record and stop

1. **Click the icon** in the menu bar (or tray): it starts recording the last thing you chose (the whole screen the first time).
2. The icon goes from **gray** to **full color with a red dot** and shows the timer.
3. **Click again** to stop and save. If you turned the notice on, a notification shows the file name and size.

The global shortcut also toggles: **⌥⌘R** on macOS and **Ctrl+Alt+R** on Windows and Linux.

On Windows and Linux there is one icon per user: opening the app again while it is already in the tray opens **Ajustes** (Settings).

## The menu

Right click the icon (on Linux, without the GNOME extension, a click). It is the same on every system:

| Item | What it does |
| --- | --- |
| **Grabar pantalla completa** (Record full screen) | Records the whole screen (on macOS with several displays, the one with the pointer). It has a ✓ when it is the current target. On every system it shows the saved shortcut on the right (for example `⌥⌘R` on macOS or `Ctrl+Alt+R` on Windows and Linux), and so does **Detener grabación**. |
| **Grabar una app** (Record an app) | Picks an app (macOS) or a window (Windows and Linux). On macOS each running app appears once; an app with more than one window opens a submenu with **Todas las ventanas** (records the whole app) and one entry per window title (up to 15, long titles shortened). A browser window's title is its active tab. The app has a ✓ when it or one of its windows is the current target. A single window is recorded as that window only, but the audio stays app-level (ScreenCaptureKit limitation: it captures the app's sound, not the window's). If the window is gone when you record again, the app is recorded; if the app is gone, the screen. Only windows on screen are listed: those on other Spaces or minimized are not. On Windows and Linux (X11) each app appears once; an app with several windows opens a submenu with one entry per window title (up to 15), and a single-window app records that window directly. On Windows and Linux the submenu also starts with **Todas las ventanas**, which records the screen area covering all the app's visible windows, so anything else inside that area is captured too (ffmpeg cannot record only an app's windows). A window is recorded with gdigrab on Windows and x11grab on Linux. On Wayland the list is empty (with the experimental Wayland capture on, the system picker chooses what to record). The list refreshes when the menu opens or rebuilds. |
| **Audio del sistema** (System audio) | Turns what plays on the computer on or off. On macOS it appears only with the **Screen Recording** permission. |
| **Micrófono** (Microphone) | Turns your voice on or off. On macOS it appears only with the **Microphone** permission. |
| **Actualizar a X ●** (Update to X) | Only shown when there is a newer version (with an orange dot), right after **Ajustes…**, and not while recording. On macOS it appears when Sparkle finds a newer version (when the app opens and once a day, if automatic checks are on); a click opens Sparkle's dialog to install it, which is in Spanish on a Spanish system and in English on the others. It disappears once that version is installed. On macOS **Buscar actualizaciones…** (Check for updates, Sparkle) is also always there, disabled while recording. On Windows and Linux the app checks when it opens and once a day, and announces each version once; Settings shows the installed and the new version. It checks GitHub's public API and downloads from the release with `curl` (on Windows `curl.exe`, built in since Windows 10, or PowerShell if it is missing), with no account or sign-in. If GitHub rate-limits the check or there is no connection, it does not announce that day. **Actualizar a X** downloads the package, checks the release signature (`SHA256SUMS.sig`) and its SHA-256 against `SHA256SUMS`, installs and restarts the app (not while recording: if you start recording during the download, it is installed when the app closes). With the **Updates** switch on, the download happens by itself and is installed when the app closes. If anything fails (no `curl` nor PowerShell, no connection, a signature or checksum mismatch, a folder without write permission), it says so and opens the download page; a failed automatic download is retried at the next check. If the installation itself fails, you keep the version you had and the app says so the next time it opens. A copy installed with Homebrew on Linux is not updated from the app: it asks you to run `brew upgrade ceibo-cap`. The GNOME extension does not update itself: install it by hand from the release. |
| **Abrir carpeta de grabaciones** (Open recordings folder) | Opens the destination folder. |
| **Ajustes…** (Settings…) | Opens the [Settings](settings.md) window. Always available, also while recording; on macOS the window does not appear in the video. |
| **Salir** (Quit) | Closes Ceibo Cap. If you are recording, it stops and saves first. |

While recording, the menu shows **Detener grabación mm:ss** (Stop recording; the saved shortcut is shown on the right, as on **Grabar pantalla completa**) instead of the record items, and hides **Audio del sistema** and **Micrófono** (pick them before starting). On Windows and Linux, after stopping, for a few seconds it says **Guardando…** (Saving…) until the file is fully closed; macOS has no such item.

How it looks on Windows and Linux (images of the design, not screenshots of the running app; the missing requirements are simulated):

<p align="center"><img src="../images/design-windows.png" alt="Ceibo Cap on Windows: tray, menu with «Grabar una app» expanded, and Settings with «Faltan requisitos»" width="760"></p>

<p align="center"><img src="../images/design-linux.png" alt="Ceibo Cap on GNOME: top panel, menu with «Falta xprop (paquete x11-utils)», and Settings with «Faltan requisitos»" width="760"></p>

## Where videos go

| System | Default folder |
| --- | --- |
| macOS | `~/Movies/Grabaciones` |
| Windows | `Videos\Grabaciones` |
| Linux | the XDG Videos folder, inside `Grabaciones` |

On all three systems it can be changed in Settings → General → Save to (**Cambiar…**). **Abrir carpeta de grabaciones** opens that folder; when it is not available, the default one with a notice.

Files are named `ceibo-YYYY-MM-DD_HH-mm-ss.mp4`.

## Notices

Set in Settings → Notices: recording saved, recording started, low disk space (under 10 GB free), very large file (2, 5 or 10 GB) and a missing permission or `ffmpeg`. The space and size notices show once per recording.
