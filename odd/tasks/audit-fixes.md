# audit-fixes: fix the findings of the 2026-12-29 audit (ceibo-shot lessons)
GNOME 50/51 compatibility, the Windows/Linux updater, single instance, settings writes and stale docs. Branch `fix/audit-gnome-updater` from `104af04a`. Local commits only: no push and no merge (a merge to `main` publishes a release).
Delivery: one commit per task, about 400 authored lines in total. Item 8 of the audit (signature for Windows/Linux packages) is out of scope until the user creates the key.

## Specs
Every S# is derived from the audit report the user approved with L1 and L2, not a user quote.
- S1: the extension starts on GNOME 50 and 51. `Meta.is_wayland_compositor()` does not exist in mutter 50+ (checked in `meta/util.h` of gnome-46/49/50/51); there every session is Wayland, so a missing function means Wayland. On 46-49 the function still decides. One helper, used by `_support()` and `_start()`.
- S2: one click does one thing on 46-51: primary button or touch records/stops and never opens the menu; secondary button toggles the menu once; any other button does nothing. In gnome-50/51 `PanelMenu.Button` toggles the menu from `this._clickGesture` (a `Clutter.ClickGesture`, absent in 46-49, enabled in `_init` and by `setMenu`), and no longer defines `vfunc_event`, so `super.vfunc_event` may not be implemented there: events the class does not handle return `Clutter.EVENT_PROPAGATE` (what the 46-49 base returns for them).
- S3: `metadata.json` declares 51 and the docs say 46-51.
- S4: the update package is downloaded to a folder only the user can write (`dirs::cache_dir()/ceibo/update`, emptied before each download so nothing accumulates), never to the shared `/tmp`. If the old folder cannot be removed, the update stops with an error instead of reusing it.
- S5: a copy managed by Homebrew (the executable is under a `Cellar` folder) is never overwritten: «Actualizar a X» says to run `brew upgrade ceibo-cap`, downloads nothing and does not open the download page; the automatic update stages nothing.
- S6: if the helper script cannot extract, find or copy the new binary, the old binary stays intact, the app is reopened when a relaunch was asked, and the next start of the app notifies that the update failed. Same behaviour on Linux and Windows.
- S7: a failed automatic download is retried at the next check (daily or at the next start); the «Hay una versión nueva» notice still appears once per version.
- S8: only one tray instance per user on Windows and Linux. A second plain start opens the Settings window (the existing `--settings` mode: no tray, no shortcut) instead of a second tray. Subcommands and `--settings` keep working while the tray runs. If the lock itself cannot be used (I/O error, unsupported), the app starts as before. No new dependency: `std::fs::File::try_lock`.
- S9: `Settings::save` never leaves a partial file: write a sibling temporary file, sync it, rename it over the target. A failed save keeps the previous content and leaves no temporary file. A settings file that is a symlink stays a symlink.
- S10: `README.en.md` and `Extensions/GNOME/README.md` match the current behaviour of the Linux formula and of experimental Wayland (as `README.md` says).

Parity: macOS needs none of S4-S9 (Sparkle verifies and installs, LaunchServices keeps one instance, UserDefaults is atomic); the GNOME extension is a single instance and only links to the download page.

## Tasks
- [x] T1 (S1, S2, S3, S10 for `Extensions/GNOME/README.md`) GNOME extension. Risk: none. Route: writer. commit: 13f65fb1
- [x] T2 (S4, S5, S6, S7) Updater, `ceibo-core/src/updater.rs` and `ceibo-app/src/update_check.rs`. Risk: item 2 (installs downloaded code). Route: writer. commit: 36d6c903
- [x] T3 (S8, S9) Single instance and atomic settings. Risk: item 1 (rewrites the stored settings). Route: same writer as T2, after it. commit: f0684875
- [x] T4 (S10, docs of S5-S8) `README.en.md`, `docs/`. Risk: none. Route: inline. commit: the one that adds this line

## Log
- L1: «arranca con la implementacion» (2026-12-29), approving the audit report and its order: GNOME (1, 2, 4), updater (3, 5, 6, 7), single instance and settings (9, 10) plus docs (11); signature (8) apart.
- L2: «sigue» (2026-12-29), after a session cut before anything was written.
- L3: 2026-12-29, checks: Rust workspace tests, fmt and clippy green on macOS (`arch -arm64`, the shell runs under Rosetta); extension tests 61/61. The real `windows_script` was run with PowerShell 7 on Linux (Docker): success, corrupt zip, package without the binary and read-only install folder behave as S6. Not verified: real Windows (Windows PowerShell 5.1), real Linux, any real GNOME Shell; the code was not compiled for Windows or Linux (CI does it on the PR).
- L4: 2026-12-29, native assess of T1 was unavailable: «untracked files require an explicit declaration» (`.agents/`, `.claude/`, `skills-lock.json`, not part of this work).
- L5: 2026-12-29, left open: on GNOME 50+ the refusal message still says «iniciá sesión con X11», which is impossible there; clicking «Actualizar a X» during the automatic background download uses the same folder and one of the two can fail with a notice (the hash check still applies).
