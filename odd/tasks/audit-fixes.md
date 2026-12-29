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
- L6: 2026-12-29, native review `review-f76da848e411f324` (T3+T2+T4, high, lenses risk/resilience/reliability): R3-001/R4-001 asked to protect a staged package from a repeated download; the guard existed but was untested, and a stale staged package after a failed «Actualizar a X» was real. Fixed in aa037e60; approved and closed.
- L7: 2026-12-29, independent verify at aa037e60: S4-S9 met. One regression, fixed in the commit that adds this line: a read-only settings file fails to save again, as before, instead of being replaced. `clippy` for `x86_64-pc-windows-msvc` passes for `ceibo-core`; `ceibo-app` needs `llvm-rc` (not installed), so Windows CI is its first compile.
- L8: accepted limits: a settings symlink into a read-only folder can no longer be saved (S9 needs a sibling file); a second start opens `--settings`, where a shortcut change does not reach the running tray until it restarts, and on Windows that open window keeps the `.exe` busy, so an update fails (old version kept, notice shown).
- L9: 2026-12-29, second independent verify at af849696: S4-S9 met; the read-only refusal had lost the system error text. `Settings::save` now opens the existing file for writing first, so the system decides and the message is the original one.
- L10: 2026-12-29, «Vamos con el 2 y luego el 1»: (2) the Wayland refusal, shared by the extension and the Linux app, now points to Ajustes → Experimental and offers X11 only «si tu sistema lo ofrece»; (1) push the branch and open the PR, no merge. Independent verify of 2aedd2a9: met, no regression.
- L11: 2026-12-29, «Sumalo si»: `windows_script` sets the old `.exe` aside (`.old`) before moving the new one and puts it back on failure (native advisory R3-002). A running `.exe` can be renamed on Windows, so an open Settings window should no longer block an update (replaces that limit of L8; not checked with the real app). Also found: the script had no BOM, so PowerShell 5.1 would misread paths with accents. A `cfg(windows)` test runs the real script with the system PowerShell in the Windows CI job.
