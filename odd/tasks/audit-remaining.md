# audit-remaining: what the 2026-12-29 audit left open after PR #115
Package signature for Windows/Linux, overlapping downloads, the recorded display on macOS, the GNOME menu in the first frames, and release/CI/Homebrew/doc maintenance. Branch `fix/audit-remaining`, stacked on `fix/audit-gnome-updater` (PR #115).
Delivery: one commit per task, one PR on top of #115. No merge (a merge to `main` publishes a release).

## Specs
Derived from the audit report and the list the user answered with L1, not user quotes.
- S1: Windows and Linux updates are signed. The release signs `SHA256SUMS` with the Ed25519 key Sparkle already uses (`SPARKLE_ED_PRIVATE_KEY`; public half `SUPublicEDKey` in `Source/macOS/Info.plist`) and publishes `SHA256SUMS.sig` (base64). The updater verifies it before trusting any checksum and downloads no package when it is missing or invalid. The release fails when the signature does not verify against the public key.
- S2: the automatic download and «Actualizar a X» never run at the same time, and «Actualizar a X» uses the package that is already downloaded for that version.
- S3: macOS records the display the pointer is on when the target is the whole screen. App and window targets do not change.
- S4: the GNOME menu is closed, without its animation, before a recording starts.
- S5: a Release run that fails for good (not one that is being rerun for lack of a runner) opens one issue.
- S6: the Rust version is pinned in the repository and used by CI and releases; Dependabot proposes the updates.
- S7: the cask uses `postflight_steps` instead of the deprecated `postflight`, with the same effect.
- S8: `odd/tasks` checkboxes match the real state.

## Tasks
- [ ] T1 (S1) Signature. Risk: item 2 (integrity of installed code), item 5 (release, new dependency `ed25519-dalek`). Route: inline. commit: _pending_
- [ ] T2 (S2) Downloads one at a time. Risk: item 4. Route: inline. commit: _pending_
- [ ] T3 (S3) macOS display. Risk: none. Route: inline. commit: _pending_
- [ ] T4 (S4) GNOME menu. Risk: none. Route: inline. commit: _pending_
- [ ] T5 (S5, S6, S7) CI, toolchain and cask. Risk: item 5. Route: inline. commit: _pending_
- [ ] T6 (S8) Task documents. Risk: none. Route: inline. commit: _pending_

## Log
- L1: «vamos con lo restante» (2026-12-29), answering the list of what was missing compared with the audit.
