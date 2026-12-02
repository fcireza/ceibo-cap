# homebrew-linux: install Ceibo Cap and its GNOME extension on Linux with Homebrew (formula)
The macOS cask stays; Linux gets a formula `ceibo-cap` in the same tap that installs the prebuilt X11 app and ships a helper for the GNOME extension. Status: not started (no task is done).

## Specs
- S1: "me gustaria implementar hombrew para linux y su extension gnome"
- S2: User question: "Honebrew no sirve para Linux, y GNOME tambien?" — answer given: Homebrew on Linux has no casks, formulae only; a GNOME extension is not a package-manager thing.
- S3: Decision (user chose «Mismo nombre: ceibo-cap (Recomendado)»): the Linux formula is named `ceibo-cap`, same as the macOS cask; macOS keeps `brew install --cask ceibo-cap`; the combination must be verified on a real Homebrew (formula/cask resolution changed recently: Homebrew/brew PR #24770).
- S4: Decision (user chose «Compilar en un Ubuntu más viejo (Recomendado)»): the Linux release build must target an older glibc baseline (an older Ubuntu runner or a container) so the binary runs on current mainstream distros, not only on the newest; the job names required by the repo rulesets are never renamed.
- S5 (derived from the exploration, not a user quote): the formula installs the prebuilt `ceibo-<v>-linux-x86_64.tar.gz` (binary `ceibo-app`) and the GNOME extension files under the prefix, plus a helper `ceibo-gnome-extension` that installs/updates the extension into the user's GNOME profile when run by the user (Homebrew never writes into $HOME at install time); caveats explain it, the host libraries (webkit2gtk-4.1, ayatana-appindicator, ffmpeg) and the X11-only limit.
- S6 (derived, not a user quote): the existing release→«Update cask» automation also updates `Formula/ceibo-cap.rb` (version + sha256 of the Linux tar.gz and the GNOME zip) in the same bot PR and does not block the cask when the Linux assets are missing.
- S7 (derived, not a user quote): a new NON-required CI job checks the formula on an ubuntu runner (tap the checkout locally, `brew style`, `brew audit --strict`, `brew install`, `brew test`, `brew linkage`).
- S8 (derived, not a user quote): docs say the truth: README Install table (Homebrew: macOS cask and Linux formula; Windows no), docs/es+en/install.md, docs/RELEASING.md.

## Tasks
- [x] T1 (S4) [M, high risk item 5] Release workflow: build the Linux assets on an older glibc baseline, assert in the build the maximum GLIBC symbol version of `ceibo-app` (`objdump -T`) and fail above the chosen baseline; keep all job and artifact names. Route: writer. Outcome: `build-linux` runs on `ubuntu-22.04` (glibc 2.35) with `CEIBO_GLIBC_MAX: "2.35"`; `Builds/linux/build.sh` fails when `ceibo-app` needs a newer `GLIBC_x.y` (only reports when the variable is unset, so CI's `rust (ubuntu-latest)` package step keeps passing); extraction tested in `Builds/release/test-release-scripts.sh`. Hardened after native review: the gate is `check_glibc` (test hook `--check-glibc <binary>`); unset baseline, a missing/failing `objdump` only prints a notice; set, a missing/failing `objdump` or no GLIBC symbol fails closed; `--glibc-above` validates its arguments (usage, exit 2); all branches tested with a stub `objdump`. Not yet run on a real Linux runner. commit: fc98e83e (the hardening follows in a second commit)
- [ ] T2 (S3,S5) [M] `Formula/ceibo-cap.rb` (Linux only, x86_64, `depends_on :linux`), `ceibo-gnome-extension` helper script (idempotent, polite on non-GNOME, never writes in $HOME at install time), caveats, test. Route: writer. commit: _pending_
- [ ] T3 (S6) [M, high risk item 5] Extract the cask update logic into a script under `Builds/release/` (bash AND `zsh -n` safe, because CI runs `zsh -n Builds/release/*.sh`), add the formula update, generic bot PR title `chore(brew): ceibo-cap <v>`, skip the formula (not the cask) when Linux assets are missing, extend the version-already-current check to both files, and tests in `Builds/release/test-release-scripts.sh`. Route: writer. commit: _pending_
- [ ] T4 (S7) [M] New non-required CI job for the formula. Route: writer. commit: _pending_
- [ ] T5 (S8) [S] Docs. Route: writer. commit: _pending_
- [~] T6 (optional, not planned) aarch64 Linux build and `on_arm`. Dropped: not requested.

Order: T1 first (decide the glibc baseline); then T2 and T3 in parallel; T4 after T2; T5 last. Nothing runs on a real Linux machine here: the first real Linux release with the formula needs a test on a real GNOME/X11 machine.

## Log
- L1: "me gustaria implementar hombrew para linux y su extension gnome"
- L2: "Honebrew no sirve para Linux, y GNOME tambien?"
- L3: User chose «Mismo nombre: ceibo-cap (Recomendado)» (formula name) and «Compilar en un Ubuntu más viejo (Recomendado)» (Linux build baseline).
- L4: reconciled with main, 2026-12-02: not started, no task done.
