# Contributing to Ceibo Cap

Thanks for your interest. Ceibo Cap is a small project: one-click screen recording for macOS (Swift),
Windows and Linux (Rust + Tauri) and GNOME (a Shell extension).

## Before you start
- Open an issue for anything bigger than a typo or a small fix, so we agree on the approach first.
- User-facing text is in Spanish; code, comments, commit messages and docs for developers are in English.
- The layout is `Source/macOS`, `Source/Desktop`, `Extensions/GNOME` and `Builds/`; see
  [Development](docs/en/development.md) for how to build and test each part.

## Pull requests
- Branch from `main`. `main` is protected: squash merges only, and every required CI check must pass (they are listed in
  `.github/rulesets/protect-main.json`).
- Use [Conventional Commits](https://www.conventionalcommits.org/) for the PR title (it becomes the squash
  message and decides the release): `feat:` bumps the minor version, `fix:`/`perf:` the patch, and
  `docs:`, `chore:`, `ci:`, `refactor:` and `test:` do not release.
- Keep a change focused and small enough to review in one sitting (a few hundred changed lines at most:
  big diffs hide mistakes), and put tests and docs next to the behavior.
- Shared values (presets, hint texts, thresholds) live in `Source/contract/ceibo-contract.json`; change them
  together with the Swift, Rust and JS tests that read it.

## Reporting bugs
Use the issue templates. For security problems, see [SECURITY.md](SECURITY.md); do not open a public issue.
