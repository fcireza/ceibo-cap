# architecture-cleanup: split main.swift, shared contract tests, drop the CLI
Work from the architecture assessment (2026-11-30): split the 653-line main.swift, stop contract drift between Swift, Rust and JS, and remove the `ceibo` CLI crate.

## Specs
- S1: "Vamos con: 1-3, y 8" — items of the assessment: (1) extract the `RecApp` pieces from `main.swift` into separate files (Prefs/Settings, Presets, notifier and monitor): a pure move, low risk, existing Swift tests keep covering it; (2) a shared drift test for presets, hint texts and thresholds that Swift, Rust and JS all read (it also fixes the already drifted "Alta" hint: `logic.js:15` says "El que más pesa", `main.swift:87` says "En una grabación medida… ≈10 GB por hora"); (3) a contract test for the outputs the GNOME extension parses; (8) unify the settings schema across platforms.
- S2: "El CLI podemos quitarlo, no se usaria"
- S3: Decision "Quitar el CLI; la extensión usa ceibo-app": delete the `ceibo-cli` crate; `ceibo-app` gains the minimal subcommands the GNOME extension spawns today (`record`, `settings get|set`, `update --json`; derive the exact list and output formats from `gnome-extension/extension.js` and `lib.js`); `linux/build.sh`, `windows/build.ps1`, CI, the release gate, `docs/*/cli.md`, READMEs and `docs/RELEASING.md` no longer mention or package a `ceibo` CLI.
- S4: Decision "Un schema JSON compartido + tests": one JSON file (presets and their values, hint texts, alert thresholds, setting keys and defaults) that the Swift tests, the Rust tests and the JS tests all read. Each platform keeps its own storage; there is NO data migration and no on-disk format change.
- S5: Item 3 of S1 is re-targeted by S2/S3: the contract test covers the `ceibo-app` subcommand outputs that the GNOME extension parses (for example the `Archivo:|Grabación guardada:` lines and the `update --json` shape), using the existing fake-ffmpeg style harness.

## Tasks
- [x] T1 (S1.1, PR #15 merged) Swift: split `Sources/ceibo/main.swift` into files, no behavior change; tests green; snapshot unchanged. Surface: Sources/ceibo/**, Tests/ceiboTests/**.
- [x] T3 (S2,S3, PR #16) Rust/GNOME/packaging: remove `rust/crates/ceibo-cli`, add the subcommands to `ceibo-app`, point the GNOME extension at them, update scripts, CI, gate, docs. Surface: rust/**, gnome-extension/**, linux/**, windows/**, scripts/check-release-assets.sh, scripts/test-release-scripts.sh, docs/**, README*.md, .github/workflows/**.
- [ ] T2 (S1.2,S1.8,S4) Shared contract file and tests in Swift, Rust and JS; fix the "Alta" hint drift. Needs T1 (new file layout) and T3 (JS/Rust layout).
- [~] T5 (code done and reviewed; still to prove: a DRAFT release run from main after the merge) (layout, agreed with the user: "No podemos hacer un Source y luego dividirlo por sistmea + Extencions? Los builds, los encapsulas en builds/") `Source/macOS` (Swift, Package.swift moves there), `Source/Desktop` (Rust workspace, Windows and Linux share it), `Extensions/GNOME`, `Builds/{macos,linux,windows,release}` for scripts plus `Builds/out/` (git-ignored) for results; `Casks/` stays at the repo root because a Homebrew tap only scans `Casks/`; update workflows, gate, docs, install.sh, Casks; test the release as a DRAFT before merging.
- [ ] T4 (S1.3,S5) Contract test for the `ceibo-app` outputs the GNOME extension parses. Needs T3.

## Log
- L1: "Vamos con: 1-3, y 8" and "El CLI podemos quitarlo, no se usaria" (after the assessment that listed items 1-8).
- L2: user chose "Quitar el CLI; la extensión usa ceibo-app" and "Un schema JSON compartido + tests" when asked about GNOME and the settings source of truth.
- L3: Baseline facts from the assessment: Swift app ~1140 prod lines, `main.swift` 653 (RecApp ~430 lines with menu, hotkey, ScreenCaptureKit capture, notifications, disk monitoring, Sparkle delegate); settings stores differ (Swift `UserDefaults` ~15 keys vs Rust camelCase JSON `Settings`); mirrors only by comments plus `quality.rs:204 presets_have_swift_values`; GNOME depends on CLI stdout formats (`lib.js:20`) with no contract test.
- L4: user: "si" to the layout proposal (Source/ + Extensions/ + Builds/, scripts and build outputs unified in Builds/) to be done after #14, #15 and #16 merge.
