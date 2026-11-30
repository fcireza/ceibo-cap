# Development

## Repository layout

```
Source/macOS/         macOS app (Swift: menu bar, Settings, recording) with its Package.swift,
                      Info.plist, Resources/, Sources/ceibo/ and Tests/ceiboTests/ (tests need the full Xcode)
Source/Desktop/       Rust workspace: shared core and `ceibo-app` tray app (Windows and Linux)
Extensions/GNOME/     GNOME Shell extension
brand/                logo and assets generated from a single geometry
docs/                 documentation (es and en), releases, platforms and screenshots
design/ceibo-cap/     design: Settings, menu, per-system demos and the logo
Builds/               scripts: macos/ (build, install, dmg, signing), linux/, windows/, release/ (checksums, gate, appcast)
Builds/out/           git-ignored results: macos/ (CeiboCap.app, .dmg, .dSYM), dist/ (release assets), gnome/ (extension zip)
.github/workflows/    CI, release and scans
odd/tasks/            project specs and tasks
```

Build results go under `Builds/out/` (git-ignored): `Builds/out/macos/` holds `CeiboCap.app`, the `.dmg` and the `.dSYM`; `Builds/out/dist/` holds the release assets (packages, `.dSYM.zip`); `Builds/out/gnome/` holds the extension zip.

## Shared contract

`Source/contract/ceibo-contract.json` holds the values mirrored across platforms (presets, hint texts, alert thresholds, setting defaults, appearance). The Swift tests, the Rust tests in `ceibo-core` and `logic.test.js` all read it, so a value changed on one side fails the others. See `Source/contract/README.md`.

## Build and test

```sh
swift build --package-path Source/macOS -c release   # macOS app
swift test --package-path Source/macOS              # only with the full Xcode (CI runs it)
cd Source/Desktop && cargo fmt --all --check
cd Source/Desktop && cargo clippy --workspace --all-targets --locked -- -D warnings
cd Source/Desktop && cargo test --workspace --locked
node Source/Desktop/crates/ceibo-app/ui/logic.test.js     # Settings window logic
cd Extensions/GNOME && node --test lib.test.mjs  # pure functions of the extension
```

The Xcode command line tools do not ship the swift-testing macro plugin: `swift test` only runs with the full Xcode. On the development machine the Swift tests are run by CI.

## Continuous integration

It runs on every pull request and on demand (`workflow_dispatch`). The checks:

| Check | What it does |
| --- | --- |
| `macos` | Builds, runs `swift test`, builds `CeiboCap.app` and the `.dmg`. |
| `rust (ubuntu-latest)` and `rust (windows-2025)` | Format, `clippy`, tests and packaging. |
| `gnome-extension` | Syntax, schema, pure-function tests and packaging. |
| `workflows-lint` | Audits the workflows with zizmor. |
| `secrets-scan` | Scans the whole history for secrets with gitleaks. |

Actions are pinned by commit SHA, default permissions are read-only and the release workflow publishes on merges to `main` (version from Conventional Commits) and creates **drafts** for manual runs and tags.

## Releasing

See [Releasing](../RELEASING.md): every merge to `main` with a `feat`, `fix`, `perf` or breaking commit builds the packages, writes `SHA256SUMS`, tags the version and publishes the release. A manual run with a version, or a pushed `vX.Y.Z` tag, creates a draft to publish by hand.

## Brand

The logo comes from a single geometry. To regenerate every file (Google Chrome is required):

```sh
python3 brand/gen_assets.py     # brand/svg and brand/png
./Builds/macos/make-icns.sh          # macOS resources
```

## Design

The mockups live in `design/ceibo-cap/` (Settings and the bar menu) and the functional per-system demos are generated with:

```sh
python3 design/ceibo-cap/gen_demos.py
```

`Source/macOS/.build/release/ceibo --snapshot <folder>` renders the real macOS Settings view to PNG without opening any window. See [design/ceibo-cap/README.md](../../design/ceibo-cap/README.md).

## Sparkle offline builds

The macOS app embeds Sparkle through SwiftPM. With only the Command Line Tools or without network, SwiftPM cannot fetch Sparkle's binary artifact. For those builds only, download `Sparkle-for-Swift-Package-Manager.zip` from the [Sparkle 2.10.1 release](https://github.com/sparkle-project/Sparkle/releases/tag/2.10.1), extract it and point `CEIBO_SPARKLE_XCFRAMEWORK` at the extracted `Sparkle.xcframework` before `swift build` / `Builds/macos/build.sh`. CI and normal builds leave it unset and use the remote package.

## Conventions

- English commits using **Conventional Commits** (`feat:`, `fix:`, `docs:`, `ci:`…), small, with tests and documentation alongside the change.
- Risky changes (CI, delivery, signing, concurrency) are reviewed before merging; review is done in small slices.
- The main branch is `main`; work goes on branches and is merged through a pull request.
- User-facing text is in Spanish; code, commits and delivery technical documents are in English.
