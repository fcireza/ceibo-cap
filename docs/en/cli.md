# Command line

The `ceibo` command exists on **Windows and Linux** (on macOS you use the menu-bar app). It shares the settings file with the tray app: what you change in one shows up in the other. Its messages are in Spanish.

```
ceibo settings                      Show the current settings as JSON
ceibo settings set <key> <value>    Change a setting
ceibo record [options]              Record (ends with Enter or --seconds)
ceibo dry-run [options]             Print the ffmpeg command without running it
ceibo update [--json|--install]     Look for a newer version (uses the `gh` CLI); --install installs it
ceibo version                       Show the version
ceibo help                          Show the help
```

## `settings set` keys

| Key | Values |
| --- | --- |
| `quality` | `small`, `normal`, `high` (applies the whole preset) |
| `resolution` | `original`, `1080`, `720` |
| `fps` | `15`, `30`, `60` |
| `codec` | `h264`, `hevc` |
| `audio` | `high`, `medium`, `low` |
| `system-audio`, `mic` | `on`, `off` |
| `notify-saved`, `notify-start`, `notify-disk`, `notify-big` | `on`, `off` |
| `notify-big-gb` | `2`, `5`, `10` |
| `launch-at-login` | `on`, `off` (only stores the value) |
| `auto-update` | `on`, `off` (update by itself: downloads the new version and installs it when the app closes) |
| `appearance` | `light`, `auto`, `dark` (applied by the Settings window when it opens) |

Booleans also accept `true/false`, `yes/no`, `si/sí` and `1/0`. An invalid value exits with code 2 and a message listing the options.

## `record` and `dry-run` options

| Option | What it does |
| --- | --- |
| `--window <id-or-title>` | Records a window (Linux: X11 id; Windows: title). |
| `--seconds N` | Stops the recording after N seconds. |
| `--display :0.0` | X11 display (Linux only). Ignored on Windows, with a warning. |
| `--mic-device NAME` | `dshow` microphone (Windows only). Ignored on Linux, with a warning. |
| `--output PATH` | Output file (by default, the `Grabaciones` folder with a timestamped name). |
| `--force` | Allows overwriting an existing `--output`. Without it, an existing file is an error. |
| `--os linux\|windows` | `dry-run` only: simulate another system. |
| `--verbose` | Show the `ffmpeg` log. |

Without `--seconds`, the recording ends when you press **Enter**. If standard input is closed (scripts, cron), that does not count as Enter: the recording continues until `--seconds` is reached.

## Examples

```sh
ceibo settings set quality normal       # 1080p, 30 fps, H.264
ceibo settings set mic on
ceibo record --seconds 30               # record 30 seconds
ceibo record --output ~/class.mp4 --force
ceibo dry-run --os windows              # see the ffmpeg command for Windows
```

## Environment variables

| Variable | Effect |
| --- | --- |
| `CEIBO_SETTINGS_PATH` | Use another settings file (useful for tests). |
| `CEIBO_MIC_DEVICE` | Microphone device for the tray app on Windows. |

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | All good. |
| 1 | Runtime error (for example, `ffmpeg` failed or is not installed). |
| 2 | Invalid input (option, value or an existing file without `--force`). |

On Windows, with system audio turned on, the CLI captures it through WASAPI loopback (what plays on the default audio output). If it cannot open the capture, it writes a warning to standard error and records without it. `dry-run` does not open the capture and shows the warning.
