# Releasing Ceibo Cap

## Automatic: every merge to `main`

A push to `main` runs the **Release** workflow. It looks at the Conventional Commit subjects since the
last stable `v*` tag and picks the next version:

| Commits since the last tag | Bump |
|---|---|
| `type!:` or a `BREAKING CHANGE:` body | major (before 1.0: minor) |
| `feat:` | minor |
| `fix:` or `perf:` | patch |
| only `docs`, `chore`, `ci`, `refactor`, `test`, `build`, `style` | no release |

The first release is `0.1.0`. When there is something to release, the workflow builds every enabled
platform, writes `SHA256SUMS`, creates the tag and **publishes** the release (no draft). Squash merges
use the PR title as the commit subject, so write PR titles as Conventional Commits.
The tag is created with the workflow token, so it does not trigger a second run.

## Manual: draft release

1. Make sure `main` is green (CI → `macos`, `workflows-lint`, `secrets-scan`, `rust (ubuntu-latest)`, `rust (windows-2025)` and `gnome-extension`).
2. Actions → **Release** → *Run workflow* on `main`, with the version (for example `1.2.0`).
   Or push an annotated tag: `git tag -a v1.2.0 -m "Ceibo Cap 1.2.0" && git push origin v1.2.0`.
3. The pipeline builds every enabled platform, writes `SHA256SUMS` and creates a **draft** release.
4. Review the draft (notes, files, checksums) and publish it by hand.

## Artifacts

| Platform | File | Status |
|---|---|---|
| macOS (Apple Silicon and Intel, macOS 15+) | `CeiboCap-<version>.dmg` | Ad-hoc signed, not notarized; first open needs System Settings → Privacy & Security → Open Anyway (see [Installation](es/install.md)) |
| Linux | `ceibo-<version>-linux-x86_64.tar.gz` (`ceibo-app` tray app) and `ceibo-<version>-gnome-extension.zip` (GNOME extension) | Script written, set repo variable `BUILD_LINUX=true` to include it; untested on a real machine |
| Linux ARM (aarch64) | `ceibo-<version>-linux-aarch64.tar.gz` (same package, built on an arm64 runner; the GNOME extension zip comes from the x86_64 job) | Job `build-linux-arm`, off by default: set repo variable `BUILD_LINUX_ARM=true` (see [ARM Linux](#arm-linux-aarch64)); never run on GitHub nor on a real ARM machine |
| Windows | `ceibo-<version>-windows-<arch>.zip` (`ceibo-app.exe` tray app) | Script written, set repo variable `BUILD_WINDOWS=true` to include it; untested on a real machine |

A new platform only needs a job that uploads an artifact named `dist-<platform>`; the publish job
collects every `dist-*` automatically.

## ARM Linux (aarch64)

Enable it with the repository variable `BUILD_LINUX_ARM=true` (Settings → Secrets and variables → Actions →
Variables). The `build-linux-arm` job then runs `Builds/linux/build.sh` on an arm64 runner (the package name
comes from `uname -m`, `aarch64`; the job fails first if the runner is not aarch64) and uploads
`dist-linux-arm`; `publish` passes `--linux-arm` to the asset gate, so a missing
`ceibo-<v>-linux-aarch64.tar.gz` fails the release like the other platforms. Off (the default), the job is
skipped and `publish` does not wait for it. `.sha256` and the `SHA256SUMS` line come from
`release-checksums.sh` like every `dist-*` file.

Optional variables: `LINUX_ARM_RUNNER` (runner label, default `ubuntu-22.04-arm`, GitHub's hosted arm64 runner
for public repositories) and `LINUX_ARM_GLIBC_MAX` (glibc baseline for the gate in `build.sh`, default `2.35`,
Ubuntu 22.04's glibc). Unverified: the job has never run, so the label, the image's glibc and whether the
image ships `rustup` (the job stops with an error if not) are taken from GitHub's documentation, not observed;
the aarch64 binary has never run on a real ARM Linux machine.

Homebrew: `Formula/ceibo-cap.rb` stays x86_64-only (`depends_on arch: :x86_64`, so `brew install` on ARM
fails with Homebrew's architecture message) until a release ships the aarch64 asset. The first such release
makes `update-brew.sh` add, after `depends_on :linux`, the block

```ruby
  on_linux do
    on_arm do
      url "https://github.com/fcireza/ceibo-cap/releases/download/v<v>/ceibo-<v>-linux-aarch64.tar.gz"
      sha256 "<64 hex>"
    end
  end
```

and drop `depends_on arch: :x86_64` (the `url`/`sha256` sit inside `on_linux` because `brew style` rejects them
directly in `on_arm`). From then on every update moves that block together with the x86_64 url. If a later
release lacks the aarch64 asset (variable turned off), the whole formula is skipped with the usual
`::warning::` and the cask still updates: the formula never points its two architectures at different
releases. To publish x86_64 again without ARM, remove the block and restore `depends_on arch: :x86_64` by hand.

## Runner shortages and flakes

When no hosted runner (usually macOS) becomes free, GitHub cancels the waiting job after about
15 minutes, whatever its `timeout-minutes`: the job shows `cancelled` and no runner name. The
**Rerun runner-starved jobs** workflow (`.github/workflows/rerun-failed-runner-jobs.yml`) watches
failed **CI** and **Release** runs from this repository (`push` or `pull_request`, never forks) and
reruns their failed jobs only when every failed or cancelled job never got a runner. It retries at
most twice (attempts 1 and 2; attempt 3 is left alone). Real failures (tests, build, lint) and runs
that mix a real failure with a starved job are never rerun. The rules live in
`Builds/release/should-rerun-failed.sh` and are tested by `Builds/release/test-release-scripts.sh`.

The macOS `swift build` (CI `Build` step and `Builds/macos/build.sh`) retries once after 20 s, because
SwiftPM sometimes fails to download the Sparkle binary artifact; a second failure still fails the job.
The CI step mirrors the `retry` helper in `build.sh` (pause `CEIBO_RETRY_PAUSE`, default 20 s), which
`test-release-scripts.sh` tests. Accepted cost: a real compile error also gets one extra attempt (a pause of
up to 20 s plus a second build) before the job fails.

Apt steps (CI `rust` Linux, `gnome-extension`, `brew-formula`; Release `build-linux`, `build-linux-arm`) are bounded in the
update and download (`--download-only`) phases: 5 min per attempt (`timeout -k 10 300`), 3 attempts with
10 s/20 s pauses. The install phase is local (from the cache) and unbounded by design: killing dpkg
mid-unpack would leave the package database broken for every retry.

A job cancelled by its own `timeout-minutes` (for example a hung apt mirror) HAD a runner, so it is a
real failure: the automation deliberately does not rerun it. Recover with `gh run rerun <run-id> --failed`
once (at most twice). The `publish` asset gate fails when a build is missing, so no broken release ships
(release run 47016953868, v0.9.14).

To rerun by hand: `gh run rerun <run-id> --failed`. To check what the automation would decide for a
run without changing anything:

```sh
gh api "repos/fcireza/ceibo-cap/actions/runs/<run-id>/attempts/<attempt>/jobs?per_page=100" \
  | RUN_ATTEMPT=<attempt> ./Builds/release/should-rerun-failed.sh
```

## Homebrew cask and formula update

After every successful Release run (or by hand: `gh workflow run "Update cask"`), the **Update cask**
workflow runs `Builds/release/update-brew.sh run`. It reads the latest stable release and opens one bot
PR, branch `brew/ceibo-cap-<v>`, title `chore(brew): ceibo-cap <v>`, that updates:

- `Casks/ceibo-cap.rb` (macOS): version and the SHA-256 of `CeiboCap-<v>.dmg`;
- `Formula/ceibo-cap.rb` (Linux), only when the file exists: the url and SHA-256 of
  `ceibo-<v>-linux-x86_64.tar.gz` and, in the `gnome-extension` resource, of `ceibo-<v>-gnome-extension.zip`;
  plus the ARM block (url and SHA-256 of `ceibo-<v>-linux-aarch64.tar.gz`), added the first time that asset
  exists (see [ARM Linux](#arm-linux-aarch64)); a malformed ARM block or, once the block exists, a missing
  aarch64 asset skips the formula with a `::warning::`.
  The formula has no `version` line: its version is read from the class-level url (`/v<v>/ceibo-<v>-…`), and a
  formula that does not follow that shape (both urls on the same literal version, one 64-hex sha256 each), or
  whose Linux assets are not in the release's `SHA256SUMS`, is left untouched and skipped with a `::warning::`;
  the cask still updates and the PR body says the formula was skipped and why. macOS never waits on the formula.

The cask must have exactly one `version "X.Y.Z"` and one 64-hex `sha256` line at class level; otherwise the
run fails and edits nothing (it is the macOS channel).

While a PR for the version is open (`brew/ceibo-cap-<v>`, a follow-up, or one from the pre-rename branch
`cask/ceibo-cap-<v>`; all open PRs are listed with `--limit 1000`, not gh's default 30), the run does nothing: the formula
follows on a later run once that PR is merged. If the version's branch already exists and was merged (main is squash-only, so this
is decided by the branch having a merged PR, with GitHub's compare `behind`/`identical` as a secondary
signal; for example the cask went first and the Linux assets landed later), the follow-up goes on a fresh
branch `brew/ceibo-cap-<v>-2` (then `-3`, ...). A branch that exists with no open and no merged PR (none, or
only closed unmerged ones) is a run whose PR creation failed: the run opens its PR, reusing the branch content as is; the PR body
lists the Homebrew files that branch actually changes against main (GitHub compare), which may be fewer
than this run would update (a later run follows up with the rest). A leftover branch that changes no Homebrew
file against main stops the run with "<branch> holds no Homebrew file changes against main: stopping
(delete it by hand)": opening a PR from it would publish an empty or unrelated change, and deleting a
remote branch is left to a human rather than automated. Delete that branch, then re-run the workflow. If GitHub cannot answer
those lookups the run fails instead of guessing. Re-run the workflow by hand
(`gh workflow run "Update cask"`) to pick up a skipped formula.

Each file is updated only when it is behind; neither is ever moved backwards, and nothing happens when
both are current. Checksums come from `SHA256SUMS`. Checks do not run on bot PRs: merge with your admin
bypass. To preview offline: `./Builds/release/update-brew.sh apply <v> <SHA256SUMS file> <checkout>`
(it edits the files under `<checkout>`).

## Release notes

The publish job writes the notes with `Builds/release/release-notes.sh <version>` (same format as Ceibo Shot):
the commits since the previous tag under «Novedades» (`feat`), «Arreglos» (`fix`, `perf`, `revert`) and «Otros
cambios», then the compare link and a short note per system. `docs`, `ci`, `test`, `style`, `chore` and `build`
commits, and the scopes `odd` and `design`, are left out unless there is nothing else. The note per system is in
the «Release notes» step of `release.yml`: update it when a platform is tried on a real machine. Squash merges make the PR title the line users read: write it
for them. Tests: `Builds/release/test-release-notes.sh`.

## Signed checksums (Windows and Linux updates)

The publish job signs `SHA256SUMS` with `Builds/release/sign-checksums.sh` and publishes `SHA256SUMS.sig`
(base64 Ed25519). It uses the Sparkle key pair: the `SPARKLE_ED_PRIVATE_KEY` secret and `SUPublicEDKey` in
`Source/macOS/Info.plist`, which the updater carries as `RELEASE_PUBLIC_KEY`
(`Source/Desktop/crates/ceibo-core/src/updater.rs`; a test keeps both equal). The Windows and Linux updater
installs nothing from a release whose signature is missing or invalid, so:

- the release fails if the signature does not verify against the public key;
- never edit `SHA256SUMS` of a published release by hand: publish a new version instead;
- losing or replacing the private key cuts off updates on **every** platform: installed copies only trust the
  old key and need a manual install. Keep the backup safe.

## Appcast gate (Sparkle updates, offline)

The publish job runs `Builds/release/check-appcast.sh <appcast.xml> <dmg> <public-key> <previous-build|->`
right after the asset gate, so a broken update feed is never published. It checks that the appcast is
well-formed XML with exactly one `<item>`; that the item has `sparkle:version`, `sparkle:shortVersionString`
and an enclosure with `url`, `length` and `sparkle:edSignature`; that `sparkle:version` (the CI run number)
is an integer above the previous release's; that the url is
`https://github.com/fcireza/ceibo-cap/releases/download/v<version>/CeiboCap-<version>.dmg`; that `length`
is the dmg size; and that the Ed25519 signature of the dmg verifies against `SUPublicEDKey` from
`Source/macOS/Info.plist` (public key only, verified with `node`). The previous build number comes from
`appcast.xml` of the newest published release; with no previous release (or one without an appcast)
the ordering check is skipped with a visible notice. To check a published release by hand:
`gh release download v<version> -p appcast.xml -p 'CeiboCap-*.dmg'` and run the script on them.

The gate proves the feed is sound, not that an update works on a Mac. Before relying on a release,
a human still does the smoke test: install the previous release, see the update dialog, download,
relaunch, check the screen/audio permissions survive, and check that an update arriving during a
recording is postponed until the recording ends.

## Keeping macOS permissions across updates

macOS identifies an app by its code signature. An ad-hoc signature changes with every build, so the
screen/audio permission prompt comes back after each update. To avoid it, sign every build with the
same self-signed identity (once, in your own terminal; agents must not touch your keychains):

1. `./Builds/macos/setup-signing.sh` creates the identity in its own keychain and prints that keychain's path.
2. For local builds: `CEIBO_SIGN_IDENTITY='Ceibo Local Signing' CEIBO_KEYCHAIN=<that path> ./Builds/macos/install.sh`.
3. For the CI releases: `CEIBO_KEYCHAIN=<that path> ./Builds/macos/export-signing-secret.sh` stores the identity as the
   `CEIBO_SIGN_P12` and `CEIBO_SIGN_P12_PASSWORD` repository secrets; the Release workflow then signs the `.dmg` with it.

The first install after switching identity asks for the permissions one last time. A self-signed
identity does not remove the Gatekeeper warning on other Macs; that needs an Apple Developer ID.

## macOS signing and notarization (not enabled)

Without an Apple Developer ID the app is ad-hoc signed, so Gatekeeper warns on other Macs and
macOS asks for the permissions again after each update. With a Developer ID, store the certificate
and notarization credentials as **environment secrets** of a protected `release` environment and
extend `build-macos` with `codesign --options runtime` plus `xcrun notarytool submit --wait`.
