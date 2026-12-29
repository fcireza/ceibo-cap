# gnome-store: make the GNOME extension ready for extensions.gnome.org
Prepare `Extensions/GNOME` for the review rules of extensions.gnome.org (https://gjs.guide/extensions/review-guidelines/review-guidelines.html).

## Specs
- S1: "vamos con 2 y 3" — items 2 and 3 of the agent's plan: (2) resolve Wayland: "captura por portal, o al menos avisar claramente en la extensión"; (3) "Ajustar la licencia y pasar ESLint con las reglas de GNOME".
- S2: Licensing rule of the store: extensions "MUST be distributed under compatible terms (eg. GPL-2.0-or-later, GPL-3.0-or-later)"; the repo stays MIT, the extension folder becomes GPL-2.0-or-later (SPDX headers + LICENSE inside `Extensions/GNOME`, attribution kept).
- S3: ESLint with the rules GNOME Shell uses (https://gitlab.gnome.org/GNOME/gnome-shell-extensions/tree/main/lint), fixed to zero errors, and run in the `gnome-extension` CI job without renaming that job.
- S4: Wayland: today recording uses `x11grab`, so on a Wayland session the extension cannot record. Until a real capture path exists, the extension must detect a Wayland session and say so clearly (no silent failure, no recording items that cannot work). A feasibility study decides if portal/PipeWire capture is implemented.
- S5: Store rule "Extensions must not be AI-generated": the owner must be able to explain the code; the code must be clean, with no unnecessary code, and the review checklist in `Extensions/GNOME/README.md` says so.

## Tasks
- [x] T1 (commit: e0d9ffd) (S2,S3,S5) License change and ESLint, plus the review checklist. Surface: Extensions/GNOME/**, .github/workflows/ci.yml, odd/tasks/gnome-store.md.
- [x] T2 (commit: e0d9ffd) (S4) Wayland detection and a clear message in the extension (same files as T1, same writer).
- [x] T3 (`docs/wayland-capture-design.md`) (S4) Feasibility study for real Wayland capture (read-only research): ffmpeg `pipewiregrab`, xdg-desktop-portal ScreenCast + PipeWire, GNOME Shell's own screencast service; recommendation with unknowns.
- [x] T4 (decided: implemented behind the `experimental` flag, off by default; `experimental-parity.md`, PR #98) Decide with the user whether to implement Wayland capture untested, only warn, or wait for a real GNOME machine.

## Log
- L1: "ok, el proyecto ya podria aparecer en Extensiosn GNOME?" then, after the agent listed blockers and a plan: "vamos con 2 y 3".
- L2: Facts from the review guidelines: no binaries inside the zip (ceibo-app and ffmpeg are external: "strongly discouraged", judged case by case); extensions "fundamentally broken" are rejected; GSettings ids must start with org.gnome.shell.extensions; `shell-version` only stable releases plus at most one development release.
- L3: checkboxes reconciled against main, 2026-12-01. Evidence: Extensions/GNOME/LICENSE (GPL-2.0), Extensions/GNOME/README.md:90 checklist, Extensions/GNOME/eslint.config.mjs and .github/workflows/ci.yml:127-136 ESLint step; Extensions/GNOME/lib.js:108-109 recordingSupport and extension.js:236-247 Wayland notice. T3/T4 and the owner's read-through stay open (research and a user decision).
- L4: checkboxes reconciled against main, 2026-12-29: T3 and T4 closed. The owner's read-through before submitting to the store stays open.
