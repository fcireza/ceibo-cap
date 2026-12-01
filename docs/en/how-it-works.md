# How it works

## Pieces

```
macOS                         Windows and Linux                    GNOME
Source/macOS/                 Source/Desktop/crates/ceibo-core     Extensions/GNOME/
  native Swift app              pure logic and the ffmpeg command    top-bar indicator
  (menu bar, Settings,        Source/Desktop/crates/ceibo-app      (runs `ceibo-app record`)
   recording)                   tray + Settings (Tauri 2)
```

- **macOS** is a native Swift app: the menu bar is AppKit, the Settings window is SwiftUI and recording uses ScreenCaptureKit.
- **Windows and Linux** share a Rust core (settings, presets, notice rules, destination folder and building the `ffmpeg` command). On top sits a Tauri 2 tray app (`ceibo-app`) that uses the same Settings window as the design.
- **GNOME** adds an extension that draws the indicator in the top bar and delegates recording to `ceibo-app record`.

## Capture per system

| System | How it captures | System audio | Microphone |
| --- | --- | --- | --- |
| macOS 15+ | ScreenCaptureKit and its file recorder: the full screen or one app, writing the MP4 with the audio. | Yes, no drivers | Yes |
| Linux (X11) | `ffmpeg` with `x11grab`; a window with `-window_id`. | Yes, the PulseAudio or PipeWire monitor source | Yes, `default` |
| Windows | `ffmpeg` with `gdigrab`. | Yes (WASAPI loopback; if it cannot open, records without it and warns) | Yes, `dshow`: the first device `ffmpeg` lists, or the one in `CEIBO_MIC_DEVICE` |

On Windows and Linux the encoding is H.264 (`libx264`, `veryfast`, `crf 23`) or HEVC (`libx265`, `crf 28`), always `yuv420p`, with AAC audio and a **fragmented** MP4, so an abrupt stop still leaves a playable file. To stop, the app writes `q` to `ffmpeg` and waits up to 10 seconds; if it does not finish, it is killed.

Resolution is capped keeping the aspect ratio, never upscaling, and always in even numbers.

## What happens when recording and stopping

1. The recording plan is built from the saved settings.
2. The last chosen target is saved only once the recording started successfully.
3. While recording, a 30-second timer checks free disk space and file size for the notices, once per recording.
4. On stop, the state goes through **Saving** until `ffmpeg` closes the file; only then does it return to idle and the saved notice arrive. An `ffmpeg` that fails to start is reported as an error, not as a saved recording.

On macOS the Settings window is excluded from the full-screen capture so it does not show in the video.

## Where data is stored

| What | macOS | Windows and Linux |
| --- | --- | --- |
| Settings | system preferences, domain `dev.fcireza.ceibo` (`~/Library/Preferences/dev.fcireza.ceibo.plist`) | `ceibo/settings.json` in the config folder: `~/.config` on Linux, `%APPDATA%` on Windows (override with `CEIBO_SETTINGS_PATH`) |
| Videos | `~/Movies/Grabaciones` or the chosen folder | `Grabaciones` inside the Videos folder |

The stored values are those in the [Settings](settings.md) table, plus the last chosen target. An unreadable settings file or invalid values break nothing: each field goes back to its default.

## Privacy

Everything happens on your machine. Ceibo Cap uploads nothing, asks for no account and has no telemetry. It only asks for the screen recording permission and, if you turn the microphone on, the microphone one; on macOS it also asks to send notifications.

## Identifiers worth knowing

| What | Value |
| --- | --- |
| macOS app identifier | `dev.fcireza.ceibo` |
| GNOME extension | `ceibo@fcireza.github.io` |
| macOS app | `CeiboCap.app` |
| Windows and Linux binaries | `ceibo-app` (tray and headless subcommands) |
