# experimental-parity: implement the deferred parity items behind an experimental flag, off by default
Covers per-app audio (Windows + Linux), Windows Graphics Capture for covered windows, Wayland real capture and ARM Linux (build + formula) from «Still open» of `odd/tasks/robustness-and-gaps.md` and R1-R4/R8 of `odd/tasks/parity-gaps.md`. Status: open 2026-12-03; nothing here can be verified on real hardware from this environment.

## Specs
- S1: "si, luego con paridad"
- S2: «Audio por app (Windows + Linux)» (user-selected): per-app audio on Windows (process loopback) and Linux (PipeWire/Pulse per stream).
- S3: «Ventana tapada en Windows (WGC)» (user-selected): Windows Graphics Capture for covered windows.
- S4: «Wayland: captura real» (user-selected): real Wayland capture (portal ScreenCast + PipeWire).
- S5: «ARM Linux (build + fórmula)» (user-selected): Linux aarch64 release build and Homebrew formula.
- S6: «Flag experimental, apagado (Recomendado)» = «Entra a main detrás de una opción experimental desactivada por defecto y documentada como no verificada; se activa cuando alguien lo pruebe en una máquina real. No afecta a los usuarios actuales.» Applies to S2-S4.
- S7: «Sumar zbus solo en ceibo-app (Recomendado)»: zbus is already in `Source/Desktop/Cargo.lock` transitively (`Cargo.lock:5346`, versions 5.19.0 and 6.5.0); it becomes a DIRECT dependency only in `ceibo-app`, never in `ceibo-core`.
- S8 (derived, repo rule from AGENTS.md, not a user quote): a new feature ships at parity on macOS, Windows, Linux X11 and GNOME, or the missing platforms are recorded as debt in `odd/tasks/parity-gaps.md`. macOS already has app-level audio via SCStream and full capture of occluded windows by design; Wayland and ARM Linux are Linux-only by nature; the GNOME extension delegates to `ceibo-app record`.
- S9 (derived, not a user quote): nothing here can be verified on real hardware from this environment: every task states what is unverified, ships behind the flag (S6) and is documented as unverified.
- Not selected: macOS notarization (needs an Apple Developer account); stays debt (R6).

## Tasks
- [ ] T1 (S6, S8, S9) [S] Experimental flag infrastructure: boolean setting `experimental` (default false) in `Source/contract/ceibo-contract.json` and `ceibo-core/src/settings.rs`; a Settings section «Experimental» with an explicit «no verificado en máquinas reales» warning on the Windows/Linux/GNOME settings UIs (macOS unaffected); headless `ceibo-app settings set experimental true|false`; contract/fixture tests. Every other task (T2-T5) is gated by it. Route: writer. commit: _pending_
Risk: none (adds an optional setting)
- [ ] T2 (S2, S6, S9) [L] Windows per-app audio via WASAPI process loopback in `ceibo-core/src/loopback.rs` using the `windows` crate COM (`ActivateAudioInterfaceAsync` + `AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS`, include-process-tree), using the `pid` already in `WindowInfo` (`Source/Desktop/crates/ceibo-core/src/windows.rs:100`, #75). Minimum Windows build unresolved (20348 vs 2004): must be confirmed from Microsoft docs and guarded at runtime (fall back to the current system loopback). Behind the flag. Unverified: never run on Windows. Route: writer. commit: _pending_
Risk: item 6 (no test would catch a regression on real Windows)
- [ ] T3 (S2, S6, S9) [L] Linux per-app audio via PipeWire/Pulse per stream: pid → sink-input lookup; capture via a `pw-record`/`parec --monitor-stream` helper or a null-sink approach, decided in the task. Trade-off: null-sink + `move-sink-input` changes the user's routing (must restore it on stop/crash); per-stream monitor leaves routing untouched. Behind the flag. Unverified: never run on a Linux desktop. Route: writer. commit: _pending_
Risk: item 6
- [ ] T4 (S3, S6, S9) [L] Windows Graphics Capture for covered windows per «R4 design» in `odd/tasks/parity-gaps.md`: `GraphicsCaptureItem` from HWND via `IGraphicsCaptureItemInterop` (Win10 1803+/build 17134), `Direct3D11CaptureFramePool`, frames to ffmpeg as rawvideo over a pipe/socket like `loopback.rs` serves audio; `gdigrab` stays the default; behind the flag. Unverified: never run on Windows. Route: writer. commit: _pending_
Risk: item 6
- [ ] T5 (S4, S6, S7, S9) [L] Wayland real capture per `docs/wayland-capture-design.md` on top of `Source/Desktop/crates/ceibo-core/src/portal.rs` (pure helpers already merged: `parse_start_response` `:297`, `gst_pipeline_args` `:368`, `ffmpeg_rawvideo_input_args` `:390`, `validate_restore_token` `:424`): D-Bus client in `ceibo-app` with zbus (S7), CreateSession/SelectSources/Start/OpenPipeWireRemote, restore_token persistence, fd inheritance, `gst-launch-1.0 pipewiresrc` piped into the existing ffmpeg arguments; remove the Wayland refusal (`ceibo-app/src/headless.rs:96`, `ceibo-app/src/recorder.rs:451`) only when the flag is on; GNOME extension delegates to `ceibo-app record`. The Cargo.lock change is reviewed on its own. Unverified: never run on a Wayland session. Route: writer. commit: _pending_
Risk: item 5 (new direct dependency zbus in ceibo-app) and item 6
- [ ] T6 (S5, S8, S9) [M] ARM Linux build + Homebrew formula: a new release job for aarch64 in the release workflow (GitHub-hosted arm runner; do NOT rename or alter existing jobs `build-macos`/`build-linux`/`build-windows`/`publish` or artifact names; the new job name must not be added to required checks); assets `ceibo-<v>-linux-aarch64.tar.gz` with `.sha256` and the SHA256SUMS entry; `Builds/release/check-release-assets.sh` expectations; formula `on_arm` block AND the `Builds/release/update-brew.sh` format contract extension (today: exactly one class-level url and sha256 plus the resource block; it must learn the arm block without ever blocking the cask: skip-with-warning behaviour kept) with offline tests in `Builds/release/test-release-scripts.sh`; glibc gate for aarch64. Unverified: the binary never runs on a real ARM Linux machine here. Route: writer. commit: _pending_
Risk: item 5
- [ ] T7 (S8, S9) [S] Docs and parity notes: README/install docs es+en, `docs/PLATFORMS.md`, `odd/tasks/parity-gaps.md` rows R1-R3/R8 updated to «implemented behind the experimental flag, unverified»; how to enable the flag and how to report a result. Route: writer. commit: _pending_
Risk: none

Order: T1 and T6 first (independent); then T2, T3, T4, T5 in parallel worktrees (`record.rs`/recorder conflicts are resolved by merging main into the branch, force-push is blocked); T7 last. Each task gets its own PR, with a native review for the high-risk ones (T2-T6); release flow as before (each fix cuts a patch release, bot PR verified against SHA256SUMS).

## Log
- L1: "si, luego con paridad" — answers «¿Arranco con las ramas?» after the status list; the parity items offered came from «Funcionalidad diferida (paridad)»: audio por app en Windows (process loopback) y Linux (PipeWire/Pulse por stream), Windows Graphics Capture para ventanas tapadas, Wayland: la captura real, ARM Linux y notarización de macOS.
- L2: 2026-12-03, user answers: items → «Audio por app (Windows + Linux)», «Ventana tapada en Windows (WGC)», «Wayland: captura real», «ARM Linux (build + fórmula)» (notarization not selected, stays debt); how it ships → «Flag experimental, apagado (Recomendado)» = «Entra a main detrás de una opción experimental desactivada por defecto y documentada como no verificada; se activa cuando alguien lo pruebe en una máquina real. No afecta a los usuarios actuales.»; Wayland dependency → «Sumar zbus solo en ceibo-app (Recomendado)» = zbus already in Cargo.lock transitively, direct dependency only in ceibo-app, not in ceibo-core.
- L3: 2026-12-03, preceding branch cleanup («las ramas»): 27 local-only branches archived under `refs/archive/<name>`; recover one with `git branch <name> refs/archive/<name>`.

## Lessons and decisions
- Everything platform-specific here ships unverified behind `experimental` (off); enabling it by default requires a recorded real-machine result.
- zbus stays out of `ceibo-core`, which keeps only the pure portal helpers.
