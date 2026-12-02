# Fixtures: stdout/stderr contract between `ceibo-app` and the GNOME extension

Each file is the exact output of one case. Both `../lib.test.mjs` (parses them with `lib.js`) and
`Source/Desktop/crates/ceibo-app/tests/subcommands.rs` (runs the real binary and compares bytes) read them.
Placeholders: `{OUTPUT}` = recording path, `{CURRENT}` = app version (the Rust test substitutes the real
values before comparing; the JS test substitutes sample values).

| File | Command / case | Exit |
|---|---|---|
| record-success.stdout | `ceibo-app record` finishes (fake ffmpeg) | 0 |
| record-ffmpeg-failed.stdout / .stderr | `record`, ffmpeg exits non-zero | 1 |
| record-exists.stderr | `record --output` on an existing file (stdout empty) | 2 |
| settings.json | `ceibo-app settings` with no settings file (defaults) | 0 |
| windows.json | `ceibo-app windows --json`, X11 session with a fake `xprop` (Firefox with two windows, XTerm; a dock and a window without a title are left out) | 0 |
| requirements.json | `ceibo-app requirements --json`, Linux X11 with a fake PATH holding only `xprop` (no ffmpeg, no xwininfo): rows `ffmpeg` and `x11-utils` | 0 |
| update-available.json | `update --json`, `gh` reports a newer release | 0 |
| update-none.json | `update --json`, no `gh` / no newer release | 0 |
| update-invalid.txt | NOT printed by the app: sample of non-JSON that `parseUpdateInfo` must reject (JS only) | – |

`windows.json` shape: an array of apps sorted case-insensitively, each `{"app", "windows": [{"id", "title"}]}`
(`id`: X11 window id such as `0x1a00003`; an app with one window is an array of one). Pretty-printed with
2 spaces and a final newline. On Wayland, without `xprop` or when listing fails it is `[]` + newline.

`requirements.json` shape: `{"missing": [{"id", "title", "hint"}]}` in the order ffmpeg, x11-utils, x11 (Spanish
titles and hints of design 02). Pretty-printed with 2 spaces and a final newline; `{"missing": []}` when nothing is
missing (and always on macOS).
