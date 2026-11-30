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
| update-available.json | `update --json`, `gh` reports a newer release | 0 |
| update-none.json | `update --json`, no `gh` / no newer release | 0 |
| update-invalid.txt | NOT printed by the app: sample of non-JSON that `parseUpdateInfo` must reject (JS only) | – |
