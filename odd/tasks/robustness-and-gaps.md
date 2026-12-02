# robustness-and-gaps: close open items 2-6 and 9 of the 2026-12-02 status list, then the Homebrew technical debt
Covers the Sparkle update check, the updater without `gh`, Wayland, per-app audio, covered windows, the tray/recorder lock deadlock and the Follow-ups of `odd/tasks/homebrew-linux.md`. Status: planned, no task started; real-machine tests remain pending for everything platform-specific.

## Specs
- S1: "vamos con 2-6 y 9 y luego las deidas tecnicas"
- S2 (derived from S1 «2», not a user quote): Sparkle: verify a real update between two releases offline, by checking the appcast against the DMG and the public key in the release pipeline.
- S3 (derived from S1 «3», not a user quote): the updater works without `gh`.
- S4 (derived from S1 «4», not a user quote): Wayland. Decision «Spike + diseño ahora, deuda anotada (Recomendado)»: spike and design now, remaining work recorded as debt.
- S5 (derived from S1 «5», not a user quote): per-app audio. Decision «Solo lo seguro ahora, resto deuda (Recomendado)»: only the safe part now, the rest recorded as debt.
- S6 (derived from S1 «6», not a user quote): covered windows. Decision «Verificar X11 y dejar Windows con diseño (Recomendado)»: verify X11, leave Windows as a design.
- S7 (derived from S1 «9», not a user quote): fix the possible tray/recorder lock deadlock.
- S8 (derived from S1 «deudas técnicas», not a user quote): the technical debt = the Follow-ups section of `odd/tasks/homebrew-linux.md`.
- S9 (derived, repo rule from AGENTS.md, not a user quote): a new feature ships at parity on macOS, Windows, Linux X11 and GNOME; a single-system result is recorded as possible technical debt in `odd/tasks/parity-gaps.md`.

## Tasks
- [ ] T1 (S7) [M, Risk: item 4 concurrency] Deadlock: in `Source/Desktop/crates/ceibo-app/src/recorder.rs` take the recorder lock only for state transitions (`start_named`, `stop_blocking`, `tick`) and do tray/notify work after `drop(guard)`; event-thread callers (`tray.rs:207,353`, `recorder.rs:112`) use `try_lock` or an atomic state mirror; regression test proving no hang with a blocking fake (timeout). Route: writer. commit: _pending_
- [ ] T2 (S3) [M, Risk: item 2 integrity of downloaded installers] Updater without `gh`: in `ceibo-core`, `update.rs:66` `fetch_latest` and `updater.rs:164` `download_and_verify` use the GitHub REST `releases/latest` endpoint and direct asset URLs via `curl` (Windows: `curl.exe`, fallback PowerShell `Invoke-RestMethod`/`Invoke-WebRequest`), no new crate (Cargo.lock has no TLS crate); SHA256SUMS verification kept; clear error when neither tool exists; tests stubbing `curl` replace the `gh` stubs in `crates/ceibo-app/tests/subcommands.rs`; docs. Route: writer. commit: _pending_
- [ ] T3 (S2) [M, Risk: item 5] `Builds/release/check-appcast.sh <appcast.xml> <dmg> <pubkey> <prev-build>` run in the `publish` job next to `check-release-assets.sh`: well-formed XML, `sparkle:version` strictly greater than the previous build, enclosure url pattern, length equal to the DMG size, Ed25519 signature verified with the public key only; fixtures with a bad signature and a lower version in `Builds/release/test-release-scripts.sh`. The manual Mac smoke of a real update stays a pending human check. Route: writer. commit: _pending_
- [ ] T4 (S4) [M, Risk: item 5 if a dependency is added: add none] Wayland spike: design doc (in `docs/` or this document) plus the pure testable parts of a portal ScreenCast backend (arg/pipeline builders, portal request/response parsing, mock zbus); NOT wired by default. Route: writer. commit: _pending_
- [ ] T5 (S5) [S, Risk: none] Add `pid` to `WindowInfo` on Windows (`windows.rs:88-98,307`) and X11 (`_NET_WM_PID` in the xprop call `windows.rs:481-487`) as the base for per-process audio; record the Windows process-loopback and Linux PipeWire/Pulse per-stream work as technical debt in `parity-gaps.md` with the unresolved fact (minimum Windows build 20348 vs 2004). Route: writer. commit: _pending_
- [ ] T6 (S6) [S, Risk: none] Covered windows: a documented, scripted X11 check with and without a compositor (cannot run here: write the script and the expected results); the Windows Graphics Capture design recorded in `parity-gaps.md`. Route: writer. commit: _pending_
- [ ] T7a (S8) [S, Risk: none] Clearer message when host libraries are missing (Linux only). Route: writer. commit: _pending_
- [ ] T7b (S8) [S, Risk: item 5] Retry for `brew install`/apt in the CI job. Route: writer. commit: _pending_
- [ ] T7c (S8) [S, Risk: none] Integrity check of the zip from `CEIBO_GNOME_EXTENSION_ZIP` or next to the helper. Route: writer. commit: _pending_
- [ ] T7d (S8) [S, Risk: item 5] `update-brew.sh` details: retry PR body listing more files than the leftover branch holds, `gh pr list` without `--limit`, old `cask/ceibo-cap-<v>` branches. Route: writer. commit: _pending_

Order: T1, T2, T3 first (independent, verifiable here: separate worktrees), then T4-T6, then T7. Real-machine tests remain pending for everything platform-specific.

## Log
- L1: "vamos con 2-6 y 9 y luego las deidas tecnicas" — answers the 2026-12-02 status list whose open items were: 2 a real Sparkle update between two releases; 3 updater without gh; 4 Wayland; 5 per-app audio; 6 covered windows; 7 notarization; 8 ARM Linux; 9 possible tray/recorder lock deadlock; «deuda técnica» = the Follow-ups section of `odd/tasks/homebrew-linux.md`.
- L2: 2026-12-02, user answers: Wayland → «Spike + diseño ahora, deuda anotada (Recomendado)»; Audio por app → «Solo lo seguro ahora, resto deuda (Recomendado)»; Ventanas tapadas → «Verificar X11 y dejar Windows con diseño (Recomendado)».
