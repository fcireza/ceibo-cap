#!/bin/bash
# Tests for release-notes.sh (throwaway git repos in a temp dir; no network).
# Usage: Builds/release/test-release-notes.sh
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@example.com GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@example.com
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null
export REPO=acme/widget

fail() { echo "FAIL $*" >&2; exit 1; }
has() { printf '%s\n' "$notes" | grep -Fxq -- "$1" || { printf '%s\n' "$notes" >&2; fail "$name: missing line: $1"; }; }
hasnt() { ! printf '%s\n' "$notes" | grep -Fq -- "$1" || { printf '%s\n' "$notes" >&2; fail "$name: unexpected: $1"; }; }
sha() { git -C "$repo" rev-parse --short=7 HEAD; }

repo="$tmp/r"; git init -q "$repo"
c() { git -C "$repo" commit -q --allow-empty "$@"; }
c -m "chore: init"; git -C "$repo" tag -a v1.0.0 -m v1.0.0
c -m "docs: before the tag, no: after it"; s_docs="$(sha)"
c -m "feat(ui): add dark mode"; s_feat="$(sha)"
c -m "fix: crash on start"; s_fix="$(sha)"
c -m "perf(core): faster blur"; s_perf="$(sha)"
c -m 'Revert "feat: x"'; s_rev="$(sha)"
c -m "ci: cache cargo"; s_ci="$(sha)"
c -m "test: more cases"; c -m "style: fmt"; c -m "chore(deps): bump serde"; c -m "build: tweak flags"
c -m "docs(odd): plan the feature"; c -m "feat(design): new mockup"; c -m "chore(release): tidy"
c -m "docs!: drop the old guide" -m "BREAKING CHANGE: the guide moved"; s_docsbrk="$(sha)"
c -m "refactor(ui): split the panel"; s_ref="$(sha)"
c -m "fix: thanks @octocat for #12 (GH-3, gh-9, Gh-1, org/repo#4)"; s_ping="$(sha)"
c -m "chore(release): v1.1.0"
c -m "feat(release): publish with notes"; s_frel="$(sha)"; c -m "fix(release): retry once"; s_xrel="$(sha)"
c -m "feat!: new config" -m "BREAKING CHANGE: the format changed"; s_brk="$(sha)"
c -m "just a sentence"; s_plain="$(sha)"
git -C "$repo" checkout -q -b topic; c -m "fix: on a branch"; s_br="$(sha)"; git -C "$repo" checkout -q -
git -C "$repo" merge -q --no-ff topic -m "Merge pull request #7 from x/topic"

name="full"
notes="$("$here/release-notes.sh" 1.1.0 "$repo")"
again="$("$here/release-notes.sh" 1.1.0 "$repo")"
[ "$notes" = "$again" ] || fail "$name: not deterministic"
has "## Novedades"
has "- feat(ui): add dark mode (\`$s_feat\`)"
has "- feat!: new config (\`$s_brk\`) — **cambio incompatible**"
has "## Arreglos"
has "- fix: crash on start (\`$s_fix\`)"
has "- perf(core): faster blur (\`$s_perf\`)"
has "- Revert \"feat: x\" (\`$s_rev\`)"
has "- fix: on a branch (\`$s_br\`)"
has "## Otros cambios"
has "- refactor(ui): split the panel (\`$s_ref\`)"
has "- docs!: drop the old guide (\`$s_docsbrk\`) — **cambio incompatible**"
# Noise a user does not care about is left out while something else remains.
for noise in "docs: before the tag" "ci: cache cargo" "test: more cases" "style: fmt" "chore(deps)" "build: tweak" "docs(odd)" "feat(design)"; do hasnt "$noise"; done
# Mentions and issue references ping and link nothing.
has "- fix: thanks \\@octocat for \\#12 (GH\\-3, gh\\-9, Gh\\-1, org/repo\\#4) (\`$s_ping\`)"
has "- just a sentence (\`$s_plain\`)"
has "- feat(release): publish with notes (\`$s_frel\`)"
has "- fix(release): retry once (\`$s_xrel\`)"
has "**Todos los cambios**: https://github.com/acme/widget/compare/v1.0.0...v1.1.0"
hasnt "chore(release)"
hasnt "Merge pull request"
hasnt "chore: init"
# Order: sections Novedades, Arreglos, Otros cambios; newest first inside a section.
order="$(printf '%s\n' "$notes" | grep -E '^## ' | tr '\n' '|')"
[ "$order" = "## Novedades|## Arreglos|## Otros cambios|" ] || fail "$name: section order: $order"
echo "  ok: full"

name="only noise: the old behavior, the note is never empty"
r5="$tmp/r5"; git init -q "$r5"; repo="$r5"
c -m "chore: init"; git -C "$repo" tag -a v1.0.0 -m x
c -m "docs: a guide"; sd="$(sha)"; c -m "ci(odd): cache"; si="$(sha)"; c -m "chore(release): v1.0.1"
notes="$("$here/release-notes.sh" 1.0.1 "$repo")"
has "## Otros cambios"
has "- docs: a guide (\`$sd\`)"
has "- ci(odd): cache (\`$si\`)"
hasnt "chore(release)"; hasnt "Sin cambios"
echo "  ok: $name"

name="only fixes: no empty sections"
r2="$tmp/r2"; git init -q "$r2"; repo="$r2"
c -m "chore: init"; git -C "$repo" tag -a v0.1.0 -m x; c -m "fix: one"
notes="$("$here/release-notes.sh" 0.1.1 "$repo")"
has "## Arreglos"; hasnt "## Novedades"; hasnt "## Otros cambios"
has "**Todos los cambios**: https://github.com/acme/widget/compare/v0.1.0...v0.1.1"
echo "  ok: $name"

name="tag for this version already exists: previous tag is the one before"
git -C "$repo" tag -a v0.1.1 -m x
notes="$("$here/release-notes.sh" 0.1.1 "$repo")"
has "## Arreglos"; has "**Todos los cambios**: https://github.com/acme/widget/compare/v0.1.0...v0.1.1"
echo "  ok: $name"

name="no previous tag"
r3="$tmp/r3"; git init -q "$r3"; repo="$r3"
c -m "feat: first"; s1="$(sha)"
notes="$("$here/release-notes.sh" 0.1.0 "$repo")"
has "- feat: first (\`$s1\`)"
has "**Todos los cambios**: https://github.com/acme/widget/commits/v0.1.0"
echo "  ok: $name"

name="no changes"
r4="$tmp/r4"; git init -q "$r4"; repo="$r4"
c -m "chore: init"; git -C "$repo" tag -a v1.0.0 -m x; c -m "chore(release): v1.0.1"
notes="$("$here/release-notes.sh" 1.0.1 "$repo")"
has "Sin cambios nuevos."
echo "  ok: $name"

name="pre-release version (manual drafts)"
repo="$r2"
notes="$("$here/release-notes.sh" 0.2.0-rc.1 "$repo")"
has "**Todos los cambios**: https://github.com/acme/widget/compare/v0.1.1...v0.2.0-rc.1"
echo "  ok: $name"

name="bad version"
if "$here/release-notes.sh" 1.2 "$repo" >/dev/null 2>&1; then fail "$name: accepted 1.2"; fi
echo "  ok: $name"
name="unknown commit"
if "$here/release-notes.sh" 1.0.1 "$r2" nope >/dev/null 2>&1; then fail "$name: accepted"; fi
echo "  ok: $name"
echo "release-notes tests passed."
