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
- [x] T1 (S1) Signature. Risk: item 2 (integrity of installed code), item 5 (release, new dependency `ed25519-dalek`). Route: inline. commit: 8a74938f
- [x] T2 (S2) Downloads one at a time. Risk: item 4. Route: inline. commit: d407bd89
- [x] T3 (S3) macOS display. Risk: none. Route: inline. commit: 36ed14ca
- [x] T4 (S4) GNOME menu. Risk: none. Route: inline. commit: 765bc684
- [x] T5 (S5, S6, S7) CI, toolchain and cask. Risk: item 5. Route: inline. commit: 56171a76
- [x] T6 (S8) Task documents. Risk: none. Route: inline. commit: the one that adds this line

## Log
- L1: «vamos con lo restante» (2026-12-29), answering the list of what was missing compared with the audit.
- L2: 2026-12-29, decision: reuse the Sparkle key instead of asking the user for a new one. It already protects macOS updates and lives in the same secret, so a second key would add a step without a real gain; the cost is that losing it affects every platform (documented in `docs/RELEASING.md`).
- L3: 2026-12-29, checks: Rust tests, fmt and clippy; `clippy` of `ceibo-core` for Windows; release script tests; extension tests 63/63; `swift build` with the documented Sparkle override; `brew style`. Without the signature check the new test fails. Swift tests run only in CI. Not run anywhere: the signing step with the real secret, the failed-release issue and the cask install (the same `postflight_steps` block works in ceibo-shot); nor a real GNOME or a second display.
- L4: 2026-12-29, native review `review-59e9e6d0571fe25e` (escalated) and the independent verify found the same two defects: `Source/macOS/Package.resolved` had been deleted by the local `swift build` with the Sparkle override (restored; do not commit after such a build without checking `git status`), and the download turn was released before the process exits (now never released once the install starts).
- L5: 2026-12-29, «si»: «Actualizar a X» checks again after the download; if a recording started meanwhile, the package stays ready and is installed when the app closes.
