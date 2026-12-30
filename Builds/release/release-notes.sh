#!/bin/bash
# Prints the release notes (Markdown, Spanish) of <version>: every commit since the previous vX.Y.Z tag
# (the greatest tag below <version>; none = whole history) grouped by Conventional Commit type, each line
# with the subject and the 7-character SHA, plus a link to the compare view. Release commits
# ("chore(release): ...") and merge commits are left out. The output depends only on the history.
#   Novedades: feat   Arreglos: fix, perf, revert   Otros cambios: refactor and non-conventional subjects
# Left out (they do not matter to a user): types docs, ci, test, style, chore, build and any scope odd,
# design (the automatic "chore(release): ..." commits are skipped separately; feat(release) and fix(release)
# are shown like any other change), unless the release has nothing else (then they are listed under Otros cambios, so the
# note is never empty). A breaking change ("!" or BREAKING CHANGE footer) is always kept.
# "@name", "#N", "GH-N" (any case) in subjects are backslash-escaped so GitHub pings and links nothing.
# Usage: release-notes.sh <version X.Y.Z[-pre]> [repo-dir] [rev]     (defaults: current directory, HEAD)
# Env: REPO (owner/name for the link, default fcireza/ceibo-cap)
set -euo pipefail
version="${1:?usage: release-notes.sh <version> [repo-dir] [rev]}"
repo="${2:-.}"
rev="${3:-HEAD}"
slug="${REPO:-fcireza/ceibo-cap}"
printf '%s' "$version" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$' || { echo "Invalid version: $version (expected X.Y.Z or X.Y.Z-pre)" >&2; exit 1; }
g() { git -C "$repo" "$@"; }
g rev-parse -q --verify "$rev^{commit}" >/dev/null || { echo "Unknown commit in $repo: $rev" >&2; exit 1; }

prev=""
while IFS= read -r t; do
  [ "$t" != "v$version" ] && [ "$(printf '%s\n%s\n' "${t#v}" "$version" | sort -V | tail -n 1)" = "$version" ] && prev="$t"
done < <(g tag --list 'v*' | grep -E '^v[0-9]+\.[0-9]+\.[0-9]+$' | sort -V)
range="$rev"
[ -z "$prev" ] || range="$prev..$rev"

news=""; fixes=""; others=""; hidden=""
re='^([A-Za-z]+)(\([^)]*\))?(!)?: '
while IFS= read -r sha; do
  [ -n "$sha" ] || continue
  subject="$(g log -1 --format=%s "$sha")"
  case "$subject" in "chore(release): "*) continue ;; esac
  type=""; breaking=0
  if [[ "$subject" =~ $re ]]; then
    type="$(printf '%s' "${BASH_REMATCH[1]}" | tr 'A-Z' 'a-z')"
    [ -z "${BASH_REMATCH[3]}" ] || breaking=1
  elif [[ "$subject" == 'Revert "'* ]]; then
    type=revert
  fi
  g log -1 --format=%b "$sha" | grep -Eq '^BREAKING[ -]CHANGE: ' && breaking=1
  scope=""
  [[ "$subject" =~ $re ]] && scope="${BASH_REMATCH[2]}"
  scope="$(printf '%s' "$scope" | tr 'A-Z' 'a-z')"
  safe="${subject//\\/\\\\}"; safe="${safe//@/\\@}"; safe="${safe//#/\\#}"; safe="$(printf '%s' "$safe" | sed -E 's/([Gg][Hh])-/\1\\-/g')"
  line="- $safe (\`${sha:0:7}\`)"
  [ "$breaking" = 0 ] || line="$line — **cambio incompatible**"
  quiet=0
  case "$type" in docs|ci|test|style|chore|build) quiet=1 ;; esac
  case "$scope" in "(odd)"|"(design)") quiet=1 ;; esac
  if [ "$quiet" = 1 ] && [ "$breaking" = 0 ]; then hidden="$hidden$line"$'\n'; continue; fi
  case "$type" in
    feat) news="$news$line"$'\n' ;;
    fix|perf|revert) fixes="$fixes$line"$'\n' ;;
    *) others="$others$line"$'\n' ;;
  esac
done < <(g log --no-merges --format=%H "$range")

[ -n "$news$fixes$others" ] || others="$hidden"
if [ -z "$news$fixes$others" ]; then
  echo "Sin cambios nuevos."
else
  first=1
  section() {
    [ -n "$2" ] || return 0
    [ "$first" = 1 ] || echo
    first=0
    echo "## $1"; echo; printf '%s' "$2"
  }
  section "Novedades" "$news"
  section "Arreglos" "$fixes"
  section "Otros cambios" "$others"
fi
echo
if [ -n "$prev" ]; then
  echo "**Todos los cambios**: https://github.com/$slug/compare/$prev...v$version"
else
  echo "**Todos los cambios**: https://github.com/$slug/commits/v$version"
fi
