# Settings

One window, with the same sections on every system and an explicit **Save** (labelled *Guardar*): changes do not apply until you press it, and **Cancel** (*Cancelar*) goes back to the last saved state. They apply from the next recording.

## Quality presets

| Preset | Resolution | Frame rate | Codec | Audio | What it is for |
| --- | --- | --- | --- | --- | --- |
| **Small** (Pequeña) | 720p | 15 fps | HEVC | 24 kHz stereo | The lightest file. |
| **Normal** | 1080p | 30 fps | H.264 | 48 kHz stereo | Balanced. |
| **High** (Alta) | Original | 30 fps | H.264 | 48 kHz stereo | Maximum fidelity. One recording measured on a Mac weighed about 10 GB per hour; it is not a guarantee. |

If you change a Video or Sound value by hand, the quality becomes **Custom** (*Personalizada*). The default quality is **High**.

## Every setting

| Section | Setting | Values | Default |
| --- | --- | --- | --- |
| Video | Resolution | Original, 1080p, 720p | Original |
| Video | Frames per second | 15, 30, 60 | 30 |
| Video | Codec | H.264 (most compatible), HEVC (smaller files) | H.264 |
| Sound | System audio | yes / no | yes |
| Sound | Microphone | yes / no | no |
| Sound | Audio quality | High (48 kHz stereo), Medium (24 kHz stereo), Low (16 kHz mono) | High |
| Notices | Recording saved | yes / no | yes |
| Notices | Recording started | yes / no | no |
| Notices | Low disk space | yes / no (warns under 10 GB free) | yes |
| Notices | Very large file | yes / no, and the size: 2, 5 or 10 GB | yes, 5 GB |
| Notices | Missing permission (or `ffmpeg`) | always | always |
| General | Shortcut | editable; ⌥⌘R on macOS, Ctrl+Alt+R on Windows and Linux. **macOS:** click the key, press the new combination (⌘, ⌥ or ⌃ is required; Esc cancels) and **Save**; ⌘Q, ⌘W, ⌘H and ⌘M are reserved by the system. **Windows and Linux:** click the key and press the combination (at least Ctrl, Alt or Super; Esc cancels), or `ceibo-app settings set shortcut "Ctrl+Shift+K"` (modifiers Ctrl, Alt, Shift, Super plus a letter, a digit or F1–F12; anything else exits with code 2). On GNOME the extension follows it. **Restablecer** (Reset) returns to the default | ⌥⌘R (macOS), Ctrl+Alt+R (Windows and Linux) |
| General | Open at login | yes / no | no |
| General | Updates (automatic: installed when the app closes) | yes / no | no |
| General | Save to | destination folder: **Cambiar…** (Change…) opens the system folder picker (macOS: Finder; Windows: the folder dialog; Linux: `zenity` or, without it, `kdialog`; with neither, the window offers a field to type the full path). Like every other setting it applies with **Guardar** (Save) and **Cancelar** (Cancel) reverts it. Stored as `recordingsPath` (macOS) or `saveDir` (Windows and Linux; empty = the default folder). `ceibo-app settings set save-dir "/full/path"` (or `D:\Videos`); `""` returns to the default folder; a relative path exits with code 2 | `~/Movies/Grabaciones` (macOS), `Videos\Grabaciones` (Windows), the XDG Videos folder + `Grabaciones` (Linux) |
| General | Show the folder on stop | when a recording is saved, opens its folder: Finder with the file selected (macOS), Explorer with the file selected (Windows) or the file manager on the folder (Linux). `ceibo-app settings set reveal-on-stop on\|off` | on |

The GNOME extension follows these same settings: it also shows the folder on stop, opens and watches (low disk space) the **Save to** folder and warns about low disk space and very large files.

If the chosen folder is deleted, unmounted or not writable, Ceibo Cap records into the default folder and shows «Carpeta no disponible · La carpeta elegida no está disponible; se usa <default folder>.» (the chosen folder is not available; the default one is used): once per app launch on macOS, in the Windows and Linux tray and in the GNOME extension (the extension tells again if you change the folder); `ceibo-app record` writes it to stderr as `Aviso: …` on every run. The setting is kept: when the folder comes back it is used again. On Windows and Linux a missing folder is not created (macOS creates it when it can): creating a path typed by hand would leave stray folders on the mount point of a disconnected drive.

The **System audio** and **Microphone** switches in the menu are shortcuts to the same settings.

## Experimental (Windows and Linux)

The last section of Settings, **Experimental** (collapsed), has one switch, **off by default**. It unlocks features that **exist but have not been verified on real machines** (only CI and fakes): they may fail or leave empty recordings. The section lists them with the system each one applies to:

| Feature | System | What it does |
| --- | --- | --- |
| **Audio por app** (per-app audio) | Windows and Linux X11 | Records only the sound of the app whose window you picked. Windows: WASAPI process loopback (minimum Windows build unconfirmed; detected at run time, otherwise the system audio is recorded). Linux: `pactl` finds the app's sink input and `parec --monitor-stream` captures it; your audio routing is never changed, the app must already be playing, and it needs `pulseaudio-utils` (optional row in **Faltan requisitos**). If it cannot be set up, the whole system audio is recorded. |
| **Ventana tapada en Windows** (covered window) | Windows | Records a window with Windows Graphics Capture, so another window on top does not show; `gdigrab` stays the default and the fallback when it cannot start (starting can take a few seconds before falling back). |
| **Captura de Wayland** (Wayland capture) | Linux | On a Wayland session records through xdg-desktop-portal ScreenCast + PipeWire + `gst-launch-1.0`; the system picker chooses what to record (there is no window list). Needs `gst-launch-1.0` with the `pipewiresrc` element and `ffmpeg`, not X11. |

The warning in the section reads «Estas funciones no se verificaron en máquinas reales. Pueden fallar o dejar grabaciones vacías.» Turn it on with the switch (then **Guardar**) or headless with `ceibo-app settings set experimental true|false` (`on|off` also work; anything else exits with code 2). Stored as `experimental` (Windows and Linux; a non-boolean value reads as off). The GNOME extension re-reads it when the menu opens and before recording on Wayland. macOS does not have this setting. If something fails, see [what to report](troubleshooting.md#experimental-features-what-to-report-when-they-fail).

## Permissions (macOS)

On first open Ceibo Cap asks for the permissions it needs, in sequence: **Screen Recording**, **Microphone** and **Notifications**. The screen prompt does not wait for your answer: Ceibo Cap waits up to 60 s (or until you grant it) before asking for the microphone, then notifications. A denied permission is not asked again (macOS ignores it). If one is missing, Settings shows a **Faltan permisos** (Missing permissions) block at the top, with just one row and an **Abrir Ajustes** (Open Settings) button per permission (no explanatory paragraph) that opens the matching System Settings pane. The microphone is only listed if the **Micrófono** option is on. The block refreshes when Settings opens and when you come back to the app, and disappears once everything is granted. While a permission is missing, the settings that depend on it are hidden: without **Screen Recording**, the **Quality**, **Sound** and **Video** sections (the Light/Auto/Dark switch is always visible); without the **Microphone** permission, the **Micrófono** row; without **Notifications**, that section. In the menu, **Audio del sistema** is hidden without **Screen Recording** and **Micrófono** without its permission. They come back once you grant it; hiding never changes the stored values. Windows and Linux do not ask for system permissions.

## Faltan requisitos (Windows and Linux)

Ceibo Cap cannot install the system tools it uses. If one is missing, Settings shows a **Faltan requisitos** (Missing requirements) block at the top, with one row per tool and how to install it, and no buttons:

| Row | When it appears | How to clear it |
| --- | --- | --- |
| **ffmpeg** | Windows and Linux, when `ffmpeg` is not on the `PATH` | `winget install ffmpeg` (Windows) or your package manager (Linux, for example `sudo apt install ffmpeg`) |
| **x11-utils** | Linux on X11, when `xprop` or `xwininfo` is missing (the «Grabar una app» window list needs them) | `sudo apt install x11-utils` |
| **Sesión X11** (X11 session) | Linux in a Wayland session with **Experimental** off (capture does not work there) | Log out and log in with X11, or turn **Experimental** on |
| **GStreamer con PipeWire** | Linux in a Wayland session with **Experimental** on, when `gst-launch-1.0` or `gst-inspect-1.0` is missing (replaces the **Sesión X11** row; the `pipewiresrc` element itself is checked when recording starts) | `sudo apt install gstreamer1.0-tools gstreamer1.0-pipewire` |
| **pulseaudio-utils (opcional)** | Linux X11 with **Experimental** on, when `pactl` or `parec` is missing (optional: without it the whole system audio is recorded) | `sudo apt install pulseaudio-utils` |

The block refreshes when Settings opens and whenever the window regains focus (install `ffmpeg`, come back to the window and the row goes away) and disappears when nothing is missing. Unlike the macOS **Faltan permisos** block, it hides no setting. While the window list is empty because a tool is missing, the menu's **Grabar una app** shows a single disabled line: **Falta xprop (paquete x11-utils)** on Linux, **No se pudo listar ventanas** (could not list windows) on Windows. `ceibo-app requirements --json` prints the same list.

## Where they are stored

See [How it works](how-it-works.md#where-data-is-stored).
