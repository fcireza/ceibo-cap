# Platform status

Ceibo Cap is a native Swift app on macOS and a Rust (Tauri 2) tray app on Windows and Linux, with a GNOME Shell extension for GNOME. See [How it works](en/how-it-works.md) for the architecture and [Troubleshooting](en/troubleshooting.md) for fixes.

| | macOS | Windows | Linux | GNOME |
|---|---|---|---|---|
| App | Swift, menu bar | Tauri 2, tray | Tauri 2, tray | Shell extension |
| Capture | ScreenCaptureKit | `ffmpeg` + `gdigrab` | `ffmpeg` + `x11grab` | same as Linux |
| System audio | yes | yes (WASAPI loopback; records without it and warns if it cannot open) | yes (PulseAudio / PipeWire monitor) | same as Linux |
| Microphone | yes | yes (`dshow`: the first device `ffmpeg` lists, or `CEIBO_MIC_DEVICE`) | yes | same as Linux |
| Verified | built and tested in CI; the first version was tried by hand, later changes (Settings, notices, icons) were not exercised in a running app | built and tested in CI only | built and tested in CI only | syntax, schema and helper tests only |

## Known gaps

- **Linux**: X11 only. Wayland capture (xdg-desktop-portal + PipeWire, or GNOME's screencast service) is not implemented (design and pure helpers only: [wayland-capture-design.md](wayland-capture-design.md)), so on Wayland sessions the tray app (and headless `ceibo-app record`, which exits with code 1) and the extension refuse to record and say so ("La captura en Wayland todavía no está disponible; iniciá sesión con X11."), instead of recording. The tray app also notifies once if the global shortcut cannot be registered.
- **Windows**: system audio uses WASAPI loopback (see below), never tried with real sound. The microphone uses the first `dshow` audio device that `ffmpeg -list_devices true -f dshow -i dummy` lists; set `CEIBO_MIC_DEVICE` to choose another one. If no device is found it records without the microphone and says so.
- **Window list** ("Grabar una app"): every app appears once; an app with several windows expands into one entry per window title, capped at 15 windows per app (`ceibo-app windows --json` prints the same list).
  - **Windows**: top-level visible windows come from PowerShell with an inline C# `EnumWindows` call (no extra install); the same call returns each window's bounds (`DWMWA_EXTENDED_FRAME_BOUNDS`, `GetWindowRect` as fallback; minimized and zero-size windows have none) and the virtual desktop (`SM_*VIRTUALSCREEN`, origin possibly negative). The script marks itself DPI aware so everything is in physical pixels. A window is recorded with `gdigrab -i hwnd=0x…`, an option that needs FFmpeg 6.1 or newer; an id that is not an HWND falls back to `title=`.
  - **Linux (X11)**: windows come from `xprop` and their position and size from `xwininfo` (both in package `x11-utils`; `ceibo-app windows --json` adds `x`, `y`, `width`, `height` to each visible window). One window is recorded with `x11grab -window_id`. On Wayland, or without `xprop`, the list is empty.
  - **«Todas las ventanas» (macOS, Windows and Linux X11)**: on Windows and Linux it is the first entry of an expanded app. It records the screen *area* that covers all the app's visible windows (their bounding rectangle, clamped to the screen (on Windows the virtual desktop, whose origin can be negative), even width and height) with `x11grab -video_size WxH -i :0.0+X,Y` on Linux and `gdigrab -offset_x X -offset_y Y -video_size WxH -i desktop` on Windows (`ceibo-app record --app <name>`, or `--app-area x,y,w,h` for a fixed rectangle). The area is fixed when the recording starts, and any other window inside it is captured too. If the app has no visible windows any more, the tray says so and records nothing. The tray remembers it as `app:<name>` (falling back to the screen with a notice when the app is gone). `record --app` and `--app-area` are rejected on macOS builds.
  - ffmpeg cannot capture a whole app, so Windows and Linux offer the area of all the app's windows and macOS the whole app. The tray refreshes the list whenever the menu is rebuilt and every 10 s while idle, never while recording; the GNOME extension refreshes it when the menu opens. A minimised window is captured as the screen shows it. For a covered window see **Covered windows** below.
- **Covered windows** (a single window, partly hidden by another one):
  - **macOS**: captured in full by design: `SCContentFilter(desktopIndependentWindow:)` records the window's own content even when it is occluded (WWDC22 session 10155; `RecApp+Capture.swift`).
  - **Linux X11** (`x11grab -window_id`): expected PASS under a compositing window manager (GNOME Shell/Mutter, KWin, picom, …), because the window is redirected to its own buffer; expected FAIL without a compositor, where the capture reads screen pixels and includes the cover. Unverified: run `Builds/linux/check-cover.sh` on a real X11 desktop (exit 0 PASS, 1 FAIL, 2 prerequisites missing, capture unusable, or the cover not overlapping the back window, e.g. under a tiling WM; it prints the window manager and compositor it found) and record the result in `odd/tasks/parity-gaps.md` (R4).
  - **Windows** (`gdigrab -i hwnd=`): unknown. FFmpeg documents that it captures a window regardless of its position, not whether an overlapping window shows in the result; never tried. A Windows Graphics Capture design is recorded as technical debt (R4 in `odd/tasks/parity-gaps.md`).
  - «Todas las ventanas» on Windows and Linux records a screen area, so anything covering it is always captured (R5).
- **Save to** («Guardar en», every system): the same enabled row with **Cambiar…** as design 02. macOS stores `recordingsPath`; Windows and Linux store `saveDir` in the settings JSON (contract `settings.saveDir`, empty = the default folder), resolved by `ceibo-core/src/paths.rs` `resolve_save_dir` for the tray, `ceibo-app record`, «Abrir carpeta de grabaciones» and the low-disk/size checks (they follow the output file). An unavailable folder (missing, not a directory, not writable, or a relative path) falls back to the default with the macOS notice, shown once per launch by the tray and the GNOME extension (headless `record` prints it on every run). `ceibo-app settings set save-dir` writes it with the Settings window rule (absolute path or `""`). Concurrent probes of the same folder share one thread (`ProbeRegistry`), and tray/hotkey starts resolve the folder on a worker thread after the idle check. On Windows the requirements check also looks for `ffmpeg` next to `ceibo-app.exe`, in `%SystemRoot%\System32` and in `%SystemRoot%`, like `Command::new`. The picker needs no extra crate: Windows `FolderBrowserDialog` through PowerShell, Linux `zenity` then `kdialog`, otherwise a path field. The GNOME extension reads `saveDir` from `ceibo-app settings` (`lib.js` `resolveSaveDir`). Not tried on a real Windows, Linux or GNOME session; the real picker was never opened.
- **Missing requirements** (Windows and Linux): Settings shows a «Faltan requisitos» block (design 02) with one row per missing tool: `ffmpeg` (not on the `PATH`), `x11-utils` (Linux X11 without `xprop` or `xwininfo`) and «Sesión X11» (Linux on Wayland). No buttons, it hides no setting, and it refreshes when the window opens or regains focus. While the window list is empty because a tool is missing, «Grabar una app» shows one disabled line: «Falta xprop (paquete x11-utils)» on Linux (tray and GNOME extension), «No se pudo listar ventanas» on Windows. The check is pure (`ceibo-core/src/requirements.rs`) and `ceibo-app requirements --json` prints it; macOS has its own «Faltan permisos» block instead.
- **Not tried on real machines**: nothing on Windows, Linux or GNOME has been run beyond CI (build, lint, unit and fake-`ffmpeg`/`xprop` tests). The window lists, the `xwininfo` geometry parsing, the `x11grab` area of «Todas las ventanas», the Windows PowerShell window bounds, the `gdigrab` region (`-offset_x/-offset_y`, negative offsets on multi-monitor setups, DPI scaling) of «Todas las ventanas», `gdigrab hwnd=`, `x11grab -window_id`, the tray, the Settings window, the plugins, the shortcut and a real `ffmpeg` capture are unverified there.
- **Signing**: macOS builds are ad-hoc signed (see [Installation](en/install.md)); nothing is notarized.

## Where each piece lives

| Piece | Path |
|---|---|
| macOS app | `Source/macOS/Sources/ceibo/` |
| Shared Rust core (settings, presets, alerts, paths, `ffmpeg` command) | `Source/Desktop/crates/ceibo-core` |
| Tray app, Settings window and the headless subcommands the GNOME extension uses (Windows, Linux) | `Source/Desktop/crates/ceibo-app` |
| GNOME Shell extension | `Extensions/GNOME/` |
| Packaging scripts | `Builds/linux/build.sh`, `Builds/windows/build.ps1`, `Builds/macos/`, `Builds/release/` |

Linux and Windows release packages are described in [Releasing](RELEASING.md).

Windows system audio: WASAPI loopback through `cpal` (`ceibo-core/src/loopback.rs`), served to ffmpeg as raw
`f32le` over a 127.0.0.1 socket. It builds on the Windows CI runner and the pure parts are unit-tested, but it has
never run with real sound on a Windows machine.
