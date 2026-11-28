# Releasing Ceibo

1. Make sure `main` is green (CI → `macos` and `workflows-lint`).
2. Actions → **Release** → *Run workflow* on `main`, with the version (for example `1.2.0`).
   Or push an annotated tag: `git tag -a v1.2.0 -m "Ceibo 1.2.0" && git push origin v1.2.0`.
3. The pipeline builds every enabled platform, writes `SHA256SUMS` and creates a **draft** release.
4. Review the draft (notes, files, checksums) and publish it by hand.

## Artifacts

| Platform | File | Status |
|---|---|---|
| macOS (Apple Silicon, macOS 15+) | `Ceibo-<version>.dmg` | Ad-hoc signed; first open needs right click → Open |
| Linux | `linux/build.sh` → `dist/*` | Not written yet; set repo variable `BUILD_LINUX=true` when it exists |
| Windows | `windows/build.ps1` → `dist/*` | Not written yet; set repo variable `BUILD_WINDOWS=true` when it exists |

A new platform only needs a job that uploads an artifact named `dist-<platform>`; the publish job
collects every `dist-*` automatically.

## macOS signing and notarization (not enabled)

Without an Apple Developer ID the app is ad-hoc signed, so Gatekeeper warns on other Macs and
macOS asks for the permissions again after each update. With a Developer ID, store the certificate
and notarization credentials as **environment secrets** of a protected `release` environment and
extend `build-macos` with `codesign --options runtime` plus `xcrun notarytool submit --wait`.
