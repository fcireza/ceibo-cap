# parity-gaps: close the remaining Windows/Linux differences with macOS that can be fixed now, and record the ones that cannot
A parity audit after v0.9.x found small gaps (stale texts, missing requirement notices, destination folder) plus structural differences; this document tracks both.

## Specs
- S1: User question: "que de tidas esas diferencias podemos implementar ahora? se la mas chicha a la grande" — answer given in the Log (L2).
- S2: "implementemos esas, y deja nota de las restantes para igualar"
- S3 (derived, not a user quote): stale leftovers are removed: the Windows demo toast saying the system audio is «todavía no disponible» (`design/ceibo-cap/gen_demos.py` ~line 173; regenerate demos 06-08) and the `README.txt` that `Builds/windows/build.ps1` writes into the Windows zip (it says the microphone needs `CEIBO_MIC_DEVICE`; Windows now picks the first dshow device, the variable is only an override). `Builds/linux/build.sh`'s `README.txt` is checked for the same kind of stale claim.
- S4 (derived, not a user quote): a «Faltan requisitos» block on Windows and Linux Settings, the analogue of macOS «Faltan permisos»: it lists what is missing (ffmpeg on both; `xprop` and `xwininfo` from x11-utils on Linux X11, which the window list needs; on Wayland a line saying capture is not supported) with a one-line hint each (how to install), disappears when everything is present, and the tray/GNOME menu shows a notice when the window list is empty because a tool is missing. Design 02/04 + demos first, then code (`commands.rs` `requirements`, UI, tests with a fake PATH), docs.
- S5 (derived, not a user quote): the destination folder is editable on Windows and Linux too («Guardar en» row with «Cambiar…», today read-only outside macOS): folder picker, persisted in the existing setting key (check `Source/contract/ceibo-contract.json` and ceibo-core `settings.rs`; macOS already stores it), validated (exists/writable, falls back with a notice like macOS `Capture.swift` ~22-30), used by the tray, headless `record` and the GNOME extension (it reads `ceibo-app settings --json`), docs and design.
- S6: The Linux Homebrew formula + GNOME helper is tracked in `odd/tasks/homebrew-linux.md` (T1-T5 there); this document only links it.

## Tasks
- [x] T1 (S3) [XS] Stale leftovers: Windows demo toast in `gen_demos.py` + regenerate demos 06-08, Windows zip `README.txt` in `build.ps1`, check the Linux `README.txt` in `build.sh`. Route: writer. Done on main: `design/ceibo-cap/gen_demos.py` and demos 06-08 no longer contain «todavía no disponible»; the `README.txt` written by `Builds/windows/build.ps1` says the microphone is the first dshow device and `CEIBO_MIC_DEVICE` only chooses another one; the one in `Builds/linux/build.sh` has no stale claim. commit: 5c4e616b (#41)
- [x] T2 (S4) [S-M] Design for the «Faltan requisitos» block: design 02, 04, `gen_demos.py`, demos, README images. Canvas review before code. Route: writer. Done on main: «Faltan requisitos» section in design 02 (`#reqs`), empty-list line in design 04, demos 06-08 with `#selftest` checks, `gen_demos.py`, docs/images/design-*.png. commit: 378518e5 (#44)
- [x] T3 (S4) [M] Requirements code: Tauri command `requirements` in `commands.rs`, UI block, tray/GNOME empty-list notice, tests with a fake PATH, docs. Route: writer. Done on main: `Source/Desktop/crates/ceibo-core/src/requirements.rs`, `ceibo-app requirements --json` (`command.rs`, `headless.rs`, `tests/subcommands.rs`), UI block (`ui/index.html`, `app.js`, `logic.js`), tray empty-list line (`menu_model.rs`, `tray.rs`), GNOME (`extension.js`, `lib.js`, `fixtures/requirements.json`), docs settings/troubleshooting. commit: 83e095c8 (#48)
- [x] T4 (S5) [S-M] Design of the editable destination folder on Windows/Linux: design 02, `gen_demos.py`, demos, images. Canvas review before code. Route: writer. Done on main: «Guardar en» row with an enabled «Cambiar…» on every system in design 02 and demos 06-08 (fallback notice simulated). commit: 378518e5 (#44)
- [x] T5 (S5) [M, high risk item 5 if it adds a dependency] Destination folder code: folder picker (check which Tauri dialog plugin or crate is least risky and whether it adds a dependency; if it does, justify it), contract key, validation with fallback notice, tray, headless `record`, GNOME extension, tests, docs. Route: writer. Done on main: `ceibo-core/src/paths.rs` `resolve_save_dir` (validation + fallback), `ceibo-app/src/folder_picker.rs`, contract key `saveDir` in `Source/contract/ceibo-contract.json` (+ `settings.rs`), tray/headless `record`/recorder, GNOME `extension.js`/`lib.js`, tests, docs/PLATFORMS.md. commit: 95413ec9 (#50)
- [ ] T6 (S6) Homebrew formula for Linux + GNOME helper: see `odd/tasks/homebrew-linux.md` T1-T5; status tracked there. Route: writer. commit: _pending_

Order: T1 first; T2 then T3; T4 then T5 (independent of T2/T3, but both design tasks edit design 02 and `gen_demos.py`, so run them one after another); T6 (Homebrew) is independent. High risk: none of T1-T5 touches release/CI; T5 may add a dependency (risk item 5).

## Remaining differences
Not tasks: structural differences that cannot be closed now.

| ID | Difference | Why not now | Effort | What it needs |
|----|------------|-------------|--------|---------------|
| R1 | Per-app audio on Windows (macOS captures app-level audio via ScreenCaptureKit) | New Rust code in ceibo-core `loopback.rs` (WASAPI process loopback, Windows 10 2004+); cannot be verified without a real Windows PC | L | A real Windows PC and the WASAPI process-loopback implementation |
| R2 | Per-app audio on Linux | PipeWire per-application node capture; distro variance | L | Real Linux machines across distros |
| R3 | Wayland capture | Design: `docs/wayland-capture-design.md` (xdg-desktop-portal ScreenCast + PipeWire via `gst-launch-1.0` piped to ffmpeg rawvideo). Exists: pure, unit-tested parts in `ceibo-core/src/portal.rs` (request paths, handle tokens, option builders, `Start` response parsing, gst/ffmpeg argument builders, restore-token file). Missing: D-Bus client, PipeWire fd passing, wiring into recording/tray/GNOME extension, a real Wayland test. Dependency decision pending (direct `zbus` in `ceibo-app`, risk item 5). Today the app still refuses with a message (Engram decision `decision/ceibo-wayland-capture`) | L (remaining) | User decision on the D-Bus dependency, then the client/wiring and real Wayland sessions |
| R4 | Recording a covered or partly hidden window | macOS captures it in full by design (`SCContentFilter(desktopIndependentWindow:)`, WWDC22 10155). Linux X11 `x11grab -window_id`: expected to capture the window's own content under a compositor and the cover without one (unverified; `Builds/linux/check-cover.sh` checks it, exit 0 PASS / 1 FAIL / 2 missing prerequisites, capture unusable or cover not overlapping (tiling WM), result not yet recorded). Windows `gdigrab -i hwnd=`: unknown, FFmpeg does not document whether overlapping windows show; never tried. Possible technical debt (Windows): Windows Graphics Capture design below, not implemented | L | A real X11 desktop with and without a compositor to run the script; a real Windows PC for the WGC design |
| R5 | «Todas las ventanas» exactly like macOS (only that app's content even when other windows overlap) | Depends on R4; today Windows/Linux record a screen area covering the app's windows, so overlapping windows are always captured there whatever R4's result | L (after R4) | R4 per-window capture composed per app |
| R6 | macOS notarization | Needs an Apple Developer account (99 USD/year); until then the first open needs System Settings → Privacy & Security → Open Anyway (documented) | S once the account exists | Apple Developer account |
| R7 | (still open) Real-machine verification on Windows 11, a Linux X11 desktop and GNOME Shell | Nothing here has run on real machines: gdigrab DPI-scaling risk (GetWindowRect physical pixels vs ffmpeg's DPI awareness), real `xwininfo`/`xprop` output, GLib timers and nested submenus in GNOME Shell | M | The user, on real machines |
| R8 | Linux aarch64 build | No job exists; Homebrew `on_arm` | S-M | A new build job and formula `on_arm` block |
| R9 | macOS-only by nature (not gaps) | TCC permission prompts and hidden dependent settings, Sparkle (the other platforms have their own updater), tray title text | — | Nothing |

### R4 design: Windows Graphics Capture (technical debt, not implemented)
- API: `Windows.Graphics.Capture`; a `GraphicsCaptureItem` is created from the HWND via `IGraphicsCaptureItemInterop::CreateForWindow`; needs Windows 10 1803 (build 17134) or newer. Frames arrive through a `Direct3D11CaptureFramePool` (`FrameArrived`), are copied to a CPU-readable texture and converted to BGRA rows.
- To ffmpeg: serve the frames like `loopback.rs` serves audio (a 127.0.0.1 socket or a named pipe) and read them with `-f rawvideo -pix_fmt bgra -video_size WxH -framerate N -i <pipe/tcp>`; a window resize needs a fixed output size (scale/pad) or restarting the stream.
- Alternative: `PrintWindow(hwnd, PW_RENDERFULLCONTENT)` per frame (simpler, GDI, slower; some apps render black).
- Effort L; cannot be verified without a real Windows. `gdigrab` stays the Windows window capture until then.

## Follow-ups (from native reviews)
- Probe threads accumulate while a mount stays down (`paths.rs` `probe_with_timeout` leaves a thread per timed-out probe).
- Starting a recording from the menu can wait up to ~2 s on an unreachable mount.
- Windows ffmpeg lookup in `requirements.rs` scans PATH only, while `Command::new` also searches the app folder.
- macOS vs Windows/Linux differ in how often the folder notice appears and in creating a missing folder. Decision: the Windows/Linux apps notify once per launch and do NOT create a missing chosen folder.
- No `ceibo-app settings set` key for the destination folder.

## Log
- L1: "implementemos esas, y deja nota de las restantes para igualar"
- L2: Answer to S1: items 1-3 (stale leftovers, requirements block, editable destination folder) plus Homebrew (`homebrew-linux.md`) approved; R1-R9 recorded as not done now.
- L3: reconciled with main, 2026-12-02: T1-T5 ticked with commit evidence (#41, #44, #48, #50); T6 stays a link to `homebrew-linux.md`; R7 stays open; follow-ups from native reviews recorded.
- L4: parity rule added to `AGENTS.md`: "anota en los Agents.md o Claude.md: Que si se pide una funcion nueva debe ser en paridad para todos. En caso qeu se desee para un sistema solo se anota como posible deuda tecnica" — single-system features are recorded here as possible technical debt.
- L5: covered windows (robustness-and-gaps T6): user decision «Verificar X11 y dejar Windows con diseño (Recomendado)». Added `Builds/linux/check-cover.sh` and expected results in `docs/PLATFORMS.md`; R4/R5 updated and the Windows Graphics Capture design recorded as technical debt. Nothing ran on X11 or Windows.
- L6: Wayland (robustness-and-gaps T4): «Spike + diseño ahora, deuda anotada (Recomendado)» — design and pure portal helpers added, not wired; R3 updated with what remains.
