# robustness-and-gaps: close open items 2-6 and 9 of the 2026-12-02 status list, then the Homebrew technical debt
Covers the Sparkle update check, the updater without `gh`, Wayland, per-app audio, covered windows, the tray/recorder lock deadlock and the Follow-ups of `odd/tasks/homebrew-linux.md`. Status: closed 2026-12-03, all tasks done (T1-T7d); real-machine tests remain pending for everything platform-specific (see «Still open»).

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
- [x] T1 (S7) [M, Risk: item 4 concurrency] Deadlock: in `Source/Desktop/crates/ceibo-app/src/recorder.rs` take the recorder lock only for state transitions (`start_named`, `stop_blocking`, `tick`) and do tray/notify work after `drop(guard)`; event-thread callers (`tray.rs:207,353`, `recorder.rs:112`) use `try_lock` or an atomic state mirror; regression test proving no hang with a blocking fake (timeout). Route: writer. Outcome: CONFIRMED from the pinned tauri 2.13.0 sources that tray setters (`set_icon`, `set_menu`, `set_tooltip`, menu `set_text`) use `run_on_main_thread` and block on `rx.recv()`, so a worker holding the recorder lock deadlocks against a main thread blocked on that lock; fixed with the state mutex only in `transition()`, an atomic phase mirror, a `ui` mutex with `try_render` on the event thread and a new `Starting` state; regression tests with a fake main thread (RED: 2 tests time out with the old structure). NOT run on a real Windows/Linux tray. Release v0.9.11, bot PR #76. commit: 73848d14 (#70)
- [x] T2 (S3) [M, Risk: item 2 integrity of downloaded installers] Updater without `gh`: in `ceibo-core`, `update.rs:66` `fetch_latest` and `updater.rs:164` `download_and_verify` use the GitHub REST `releases/latest` endpoint and direct asset URLs via `curl` (Windows: `curl.exe`, fallback PowerShell `Invoke-RestMethod`/`Invoke-WebRequest`), no new crate (Cargo.lock has no TLS crate); SHA256SUMS verification kept; clear error when neither tool exists; tests stubbing `curl` replace the `gh` stubs in `crates/ceibo-app/tests/subcommands.rs`; docs. Route: writer. Outcome: `curl` (PowerShell fallback on Windows), no new crate, SHA-256 fail-closed; stall-based package timeouts. Release v0.9.12, bot PR #77. Follow-up: flaky `system_http_drives_curl_safely` found in CI (run 47010713885) = ETXTBSY race, fixed in 6d25c49d (#78), v0.9.14; cause confirmed from the code, NOT reproduced (macOS does not raise ETXTBSY). PowerShell/`curl.exe` paths never run on Windows. commit: 63844ed7 (#72), 6d25c49d (#78)
- [x] T3 (S2) [M, Risk: item 5] `Builds/release/check-appcast.sh <appcast.xml> <dmg> <pubkey> <prev-build>` run in the `publish` job next to `check-release-assets.sh`: well-formed XML, `sparkle:version` strictly greater than the previous build, enclosure url pattern, length equal to the DMG size, Ed25519 signature verified with the public key only; fixtures with a bad signature and a lower version in `Builds/release/test-release-scripts.sh`. The manual Mac smoke of a real update stays a pending human check. Route: writer. Outcome: verified offline against the REAL v0.9.9/v0.9.10 appcasts and DMGs (v0.9.10 build 63 > 62 passes; v0.9.10 appcast vs the v0.9.9 DMG fails on length); runs for real in the publish job from v0.9.11 on («Previous release v0.9.10 has build 63»). The manual Mac smoke test of a real Sparkle update is STILL pending (human). commit: 44eba266 (#68)
- [x] T4 (S4) [M, Risk: item 5 if a dependency is added: add none] Wayland spike: design doc (in `docs/` or this document) plus the pure testable parts of a portal ScreenCast backend (arg/pipeline builders, portal request/response parsing, mock zbus); NOT wired by default. Route: writer. Outcome: design `docs/wayland-capture-design.md` + pure unwired helpers `ceibo-core/src/portal.rs`; recording/tray/GNOME untouched; no dependency added; the zbus dependency decision (risk item 5) is PENDING with the user; nothing run on Wayland. commit: cfb4689f (#83)
- [x] T5 (S5) [S, Risk: none] Add `pid` to `WindowInfo` on Windows (`windows.rs:88-98,307`) and X11 (`_NET_WM_PID` in the xprop call `windows.rs:481-487`) as the base for per-process audio; record the Windows process-loopback and Linux PipeWire/Pulse per-stream work as technical debt in `parity-gaps.md` with the unresolved fact (minimum Windows build 20348 vs 2004). Route: writer. Outcome: `pid: Option<u32>` in `WindowInfo`; `windows --json` deliberately unchanged (user decision, option B); Windows PowerShell script column never run on Windows. Release v0.9.16, bot PR #82. commit: f313cede (#75)
- [x] T6 (S6) [S, Risk: none] Covered windows: a documented, scripted X11 check with and without a compositor (cannot run here: write the script and the expected results); the Windows Graphics Capture design recorded in `parity-gaps.md`. Route: writer. Outcome: `Builds/linux/check-cover.sh` (never run on X11), expected results unverified, WGC design recorded as debt; native review caught false-PASS defects twice (empty/garbage frame; cover not overlapping). commit: 97b28f5a (#73)
- [x] T7a (S8) [S, Risk: none] Clearer message when host libraries are missing (Linux only). Route: writer. Outcome: Homebrew wrapper `bin/ceibo-app` with the real binary in `libexec`, reports MISSING linked libraries with the package per distro (ldd sees only link-time deps: the dlopen'd tray indicator library is not detected, documented); `brew install`/`audit`/`test` of the new layout green in CI. Release v0.9.17, bot PR #86. commit: 4f4ba50d (#85)
- [x] T7b (S8) [S, Risk: item 5] Retry for `brew install`/apt in the CI job. Route: writer. Outcome: done. commit: 4069e3aa (#69)
- [x] T7c (S8) [S, Risk: none] Integrity check of the zip from `CEIBO_GNOME_EXTENSION_ZIP` or next to the helper. Route: writer. Outcome: done. Release v0.9.15, bot PR #81. commit: efbb269b (#74)
- [x] T7d (S8) [S, Risk: item 5] `update-brew.sh` details: retry PR body listing more files than the leftover branch holds, `gh pr list` without `--limit`, old `cask/ceibo-cap-<v>` branches. Route: writer. Outcome: done. Release v0.9.13, bot PR #79. commit: acca4d20 (#71)

Order: T1, T2, T3 first (independent, verifiable here: separate worktrees), then T4-T6, then T7. Real-machine tests remain pending for everything platform-specific.

## Log
- L1: "vamos con 2-6 y 9 y luego las deidas tecnicas" — answers the 2026-12-02 status list whose open items were: 2 a real Sparkle update between two releases; 3 updater without gh; 4 Wayland; 5 per-app audio; 6 covered windows; 7 notarization; 8 ARM Linux; 9 possible tray/recorder lock deadlock; «deuda técnica» = the Follow-ups section of `odd/tasks/homebrew-linux.md`.
- L2: 2026-12-02, user answers: Wayland → «Spike + diseño ahora, deuda anotada (Recomendado)»; Audio por app → «Solo lo seguro ahora, resto deuda (Recomendado)»; Ventanas tapadas → «Verificar X11 y dejar Windows con diseño (Recomendado)».
- L3: 2026-12-02, T1-T3 done in separate worktrees, decisions of L2 applied: T4 spike + design only, T5 safe part only, T6 X11 script + Windows design.
- L4: 2026-12-02, T5 user decision: option B, `windows --json` unchanged (no JSON change).
- L5: 2026-12-03, T7a user decision: «Wrapper en la fórmula (Recomendado)».
- L6: 2026-12-03, RELEASE INCIDENT: the v0.9.14 first attempt failed because `build-linux` hung 30 min in `apt-get` (job timeout); the publish asset gate correctly refused to publish; manual `gh run rerun --failed` fixed it; the auto-rerun correctly treats a job that HAD a runner as a real failure. Root-cause fix cb2a9f6f (#84): update and `--download-only` bounded by `timeout -k 10 300` and retried (3 attempts), the local install unbounded so dpkg is never killed; first real use in a release: v0.9.17 (green).
- L7: 2026-12-03, weekly quota exhaustion stopped two writers mid-work; resumed after the user said: «ya reinicie la cuota, sigue con lo bloqueado».
- L8: 2026-12-03, document closed; all tasks `[x]`, remaining work under «Still open».

## Lessons and decisions
- Force-push is blocked by policy: a conflicted PR branch is resolved by merging main into it.
- Each squash-merge makes the other open PRs «behind» (branch must be up to date), so merges are sequential; each `fix:` cuts a patch release whose bot PR is verified against SHA256SUMS (the hash check caught nothing wrong in six releases).
- Repeated native review finding class: tests that cover only the helper and not the enforcement branch, and false-PASS evidence.
- Known timing flake `stubs::eof_on_stdin_does_not_stop_early` fails often when the suite runs in parallel on the Mac but passes alone and in CI (root cause not investigated).
- Never type a commit SHA by hand for `baseRef`.
- The independent verifier launch needs `Risk: item N` at the start of a line.
- Weekly quota exhaustion killed two writers mid-work; their partial diffs were rebased and finished, nothing trusted until `cargo test` ran.

## Still open (technical debt)
- Real-machine tests: Windows (incl. PowerShell paths), Linux/GNOME/Wayland+X11 (incl. `check-cover.sh`), the Homebrew wrapper with a really missing library, GNOME `ceibo-path`.
- Real Sparkle update smoke test on a Mac.
- Wayland: zbus dependency decision and the real capture (portal + PipeWire).
- Per-app audio: Windows process loopback (unresolved minimum build 20348 vs 2004) and Linux per-stream PipeWire/Pulse.
- Windows Graphics Capture for covered windows.
- `check-cover.sh --self-test` exit code 1 collides with FAIL and is not run in CI.
- Retry helper duplicated in four workflow steps (move to a shared script).
- Package names in the wrapper unverified (Fedora `libxdo`, `libayatana-appindicator-gtk3`); ldd/dlopen gap.
- Notarization and ARM Linux (unchanged from before).
