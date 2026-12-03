#!/bin/bash
# Points the Homebrew files of this tap at the newest stable release (see update-cask.yml):
#   Casks/ceibo-cap.rb    (macOS): version + sha256 of CeiboCap-<v>.dmg
#   Formula/ceibo-cap.rb  (Linux, only if the file exists): url + sha256 of ceibo-<v>-linux-x86_64.tar.gz
#                         and, inside `resource "gnome-extension"`, url + sha256 of ceibo-<v>-gnome-extension.zip
#                         (no version line: the version is read from the class-level url)
#                         and, inside `  on_linux do` > `    on_arm do`, url + sha256 of ceibo-<v>-linux-aarch64.tar.gz
#                         (ARM Linux, BUILD_LINUX_ARM). Without that block, the first release that ships the aarch64
#                         asset ADDS it after `  depends_on :linux` and drops `  depends_on arch: :x86_64`. With the
#                         block, a release without the aarch64 asset skips the whole formula (both arches always
#                         point at the same release).
# A file is only updated when it is behind (never moved backwards). The formula is skipped (the cask is
# not), with a ::warning::, when its Linux assets are missing from SHA256SUMS or the file breaks the contract below.
# Subcommands (all but `run` are offline and used by test-release-scripts.sh):
#   validate-version <v>             exit 0 if <v> is X.Y.Z
#   is-newer <current> <candidate>   exit 0 if candidate is strictly newer
#   sha <SHA256SUMS file> <asset>    print the asset's SHA-256 (exact name match), exit 1 if absent
#   apply <v> <SHA256SUMS file> <root>
#                                    edit the files under <root>; prints "updated: <files>" or "nothing to do",
#                                    then "skipped: Formula/ceibo-cap.rb (<why>)" when the formula was skipped
#   run                              CI: latest release via gh, apply, then branch + PR (env: REPO, GH_TOKEN)
set -euo pipefail

cask_file="Casks/ceibo-cap.rb"
formula_file="Formula/ceibo-cap.rb"

die() { echo "$*" >&2; exit 1; }

validate_version() {
  printf '%s' "$1" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$'
}

is_newer() {
  [ "$1" != "$2" ] && [ "$(printf '%s\n%s\n' "$1" "$2" | sort -V | tail -n 1)" = "$2" ]
}

# sha_of <sums file> <asset>: SHA256SUMS lines are "<64 hex><2 spaces><name>".
sha_of() {
  local s
  s="$(awk -v n="$2" 'substr($0, 67) == n { print substr($0, 1, 64) }' "$1" | head -n 1)"
  printf '%s' "$s" | grep -Eq '^[0-9a-f]{64}$' || return 1
  printf '%s\n' "$s"
}

# cask_version <file>: checks the cask contract (one `  version "X.Y.Z"`, one `  sha256 "<64 hex>"`, no
# other line starting with those words at that indent) and prints X.Y.Z; dies otherwise (hard error).
cask_version() {
  local f="$1" v
  [ "$(grep -c '^  version ' "$f" || true)" = 1 ] \
    && v="$(sed -n -E 's/^  version "([0-9]+[.][0-9]+[.][0-9]+)"$/\1/p' "$f")" && [ -n "$v" ] \
    || die "$f: expected one class-level version \"X.Y.Z\" line"
  [ "$(grep -c '^  sha256 ' "$f" || true)" = 1 ] && grep -Eq '^  sha256 "[0-9a-f]{64}"$' "$f" \
    || die "$f: expected one class-level sha256 line with 64 hex characters"
  echo "$v"
}

# replace_in <file> <awk program> [awk -v args...]: rewrite through a temp file next to the target.
replace_in() {
  local file="$1" prog="$2"; shift 2
  awk "$@" "$prog" "$file" > "$file.tmp" && mv "$file.tmp" "$file"
}

edit_cask() { # <file> <version> <sha>
  replace_in "$1" '
    /^  version ".*"$/ { print "  version \"" v "\""; next }
    /^  sha256 ".*"$/  { print "  sha256 \"" s "\""; next }
    { print }' -v v="$2" -v s="$3"
}

# Formula contract (no `version` line; the version lives in the url lines):
#   class level:  `  url "<rel>/vX.Y.Z/ceibo-X.Y.Z-linux-x86_64.tar.gz"` and `  sha256 "<hex>"`, once each
#   in `  resource "gnome-extension" do … end`:
#                 `    url "<rel>/vX.Y.Z/ceibo-X.Y.Z-gnome-extension.zip"` and `    sha256 "<hex>"`, once each
rel_base="https://github.com/fcireza/ceibo-cap/releases/download"

#   optional ARM Linux block (exact shape, after `  depends_on :linux`; never with a `  depends_on arch:` line):
#                 `  on_linux do` / `    on_arm do` / `      url "<rel>/vX.Y.Z/ceibo-X.Y.Z-linux-aarch64.tar.gz"` /
#                 `      sha256 "<hex>"` / `    end` / `  end`   (brew style rejects url/sha256 directly in on_arm)

# formula_count <file> <class|res> <ERE> [length]: lines matching <ERE> (and exactly [length] chars, when
# given: mawk-safe stand-in for {64}) outside or inside the gnome-extension resource.
formula_count() {
  awk -v where="$2" -v pat="$3" -v len="${4:-0}" '
    /^  resource "gnome-extension" do$/ { r = 1; next }
    r && /^  end$/ { r = 0; next }
    ((where == "res") == (r == 1)) && $0 ~ pat && (len == 0 || length($0) == len) { c++ }
    END { print c + 0 }' "$1"
}

# formula_eq <file> <class|res> <line>: lines equal to <line> (literal: no regex, no backslash escapes).
formula_eq() {
  awk -v where="$2" -v want="$3" '
    /^  resource "gnome-extension" do$/ { r = 1; next }
    r && /^  end$/ { r = 0; next }
    ((where == "res") == (r == 1)) && $0 == want { c++ }
    END { print c + 0 }' "$1"
}

# formula_version <file>: checks the contract and prints X.Y.Z; otherwise prints what is wrong and returns 1.
formula_version() {
  local f="$1" n v ve
  [ "$(grep -c '^ *version ' "$f" || true)" = 0 ] || { echo "unexpected version line (the version lives in the url lines)"; return 1; }
  n="$(formula_count "$f" class '^  url "')"
  v="$(sed -n -E 's#^  url "'"$rel_base"'/v([0-9]+\.[0-9]+\.[0-9]+)/ceibo-([0-9]+\.[0-9]+\.[0-9]+)-linux-x86_64\.tar\.gz"$#\1 \2#p' "$f")"
  set -- $v
  { [ "$n" = 1 ] && [ $# = 2 ] && [ "$1" = "$2" ]; } \
    || { echo "expected one class-level url \"$rel_base/vX.Y.Z/ceibo-X.Y.Z-linux-x86_64.tar.gz\""; return 1; }
  ve="$1"
  # 75 = length of `  sha256 "` + 64 hex + `"`; 77 with the 4-space indent.
  n="$(formula_count "$f" class '^  sha256 "' )"
  [ "$n" = 1 ] && [ "$(formula_count "$f" class '^  sha256 "[0-9a-f]+"$' 75)" = 1 ] \
    || { echo "expected one class-level sha256 line with 64 hex characters"; return 1; }
  n="$(formula_count "$f" res '^    sha256 "')"
  [ "$n" = 1 ] && [ "$(formula_count "$f" res '^    sha256 "[0-9a-f]+"$' 77)" = 1 ] \
    || { echo "expected one sha256 line inside resource \"gnome-extension\" with 64 hex characters"; return 1; }
  n="$(formula_count "$f" res '^    url "')"
  [ "$n" = 1 ] && [ "$(formula_eq "$f" res "    url \"$rel_base/v$ve/ceibo-$ve-gnome-extension.zip\"")" = 1 ] \
    || { echo "expected one gnome-extension url \"$rel_base/v$ve/ceibo-$ve-gnome-extension.zip\" inside resource \"gnome-extension\""; return 1; }
  echo "$ve"
}

# formula_arm <file> <X.Y.Z>: prints "none" (no arm block) or "present" (block matches the contract for that
# version); otherwise prints what is wrong and returns 1.
formula_arm() {
  local f="$1" ve="$2" n want
  n="$(grep -c '^ *on_arm' "$f" || true)"
  if [ "$n" = 0 ]; then echo none; return 0; fi
  want="      url \"$rel_base/v$ve/ceibo-$ve-linux-aarch64.tar.gz\""
  # The six lines of the block, in order, exactly once; the sha256 line is checked for 64 hex below.
  n="$(awk -v u="$want" '
    { l[NR] = $0 }
    END {
      for (i = 1; i <= NR; i++)
        if (l[i] == "  on_linux do" && l[i + 1] == "    on_arm do" && l[i + 2] == u \
            && l[i + 3] ~ /^      sha256 "[0-9a-f]+"$/ && length(l[i + 3]) == 79 && l[i + 4] == "    end" && l[i + 5] == "  end") c++
      print c + 0
    }' "$f")"
  { [ "$n" = 1 ] && [ "$(grep -c '^ *on_arm' "$f")" = 1 ]; } \
    || { echo "expected the on_arm block (on_linux > on_arm with url \"$rel_base/v$ve/ceibo-$ve-linux-aarch64.tar.gz\" and a 64-hex sha256), once"; return 1; }
  [ "$(grep -c '^ *depends_on arch:' "$f" || true)" = 0 ] \
    || { echo "unexpected depends_on arch line next to the on_arm block"; return 1; }
  echo present
}

# formula_can_add_arm <file>: the anchor and the x86_64-only line the arm block replaces; prints why not, returns 1.
formula_can_add_arm() {
  [ "$(grep -c '^  depends_on :linux$' "$1" || true)" = 1 ] \
    || { echo "cannot add the on_arm block: expected one \"  depends_on :linux\" line"; return 1; }
  [ "$(grep -c '^ *depends_on arch:' "$1" || true)" = "$(grep -c '^  depends_on arch: :x86_64$' "$1" || true)" ] \
    && [ "$(grep -c '^  depends_on arch: :x86_64$' "$1" || true)" -le 1 ] \
    || { echo "cannot add the on_arm block: unexpected depends_on arch line"; return 1; }
}

# edit_formula <file> <version> <tarball sha> <zip sha> [<aarch64 sha> <none|present>]: with an aarch64 sha,
# updates the arm block (present) or adds it (none).
edit_formula() {
  replace_in "$1" '
    add && /^  depends_on arch: :x86_64$/ { next }
    add && /^  depends_on :linux$/ {
      print; print ""; print "  on_linux do"; print "    on_arm do"
      print "      url \"" b "/v" v "/ceibo-" v "-linux-aarch64.tar.gz\""; print "      sha256 \"" a "\""
      print "    end"; print "  end"; next
    }
    /^    on_arm do$/ { m = 1; print; next }
    m && /^    end$/ { m = 0; print; next }
    m && /^      url "/    { print "      url \"" b "/v" v "/ceibo-" v "-linux-aarch64.tar.gz\""; next }
    m && /^      sha256 "/ { print "      sha256 \"" a "\""; next }
    /^  resource "gnome-extension" do$/ { r = 1; print; next }
    r && /^  end$/ { r = 0; print; next }
    r && /^    url "/    { print "    url \"" b "/v" v "/ceibo-" v "-gnome-extension.zip\""; next }
    r && /^    sha256 "/ { print "    sha256 \"" z "\""; next }
    !r && /^  url "/      { print "  url \"" b "/v" v "/ceibo-" v "-linux-x86_64.tar.gz\""; next }
    !r && /^  sha256 "/   { print "  sha256 \"" t "\""; next }
    { print }' -v b="$rel_base" -v v="$2" -v t="$3" -v z="$4" -v a="${5:-}" -v add="$([ -n "${5:-}" ] && [ "${6:-}" = none ] && echo 1 || echo 0)"
}

# apply <version> <sums file> <root>: every lookup happens before any edit.
apply() {
  local version="$1" sums="$2" root="$3" cur cask_sha="" tar_sha="" zip_sha="" updated=""
  local do_cask=0 do_formula=0 skipped="" arm="" arm_sha="" why
  validate_version "$version" || die "Unexpected version: $version"
  cur="$(cask_version "$root/$cask_file")" || exit 1
  if is_newer "$cur" "$version"; then
    cask_sha="$(sha_of "$sums" "CeiboCap-$version.dmg")" || die "No SHA-256 for CeiboCap-$version.dmg in SHA256SUMS"
    do_cask=1
  else
    echo "Cask at $cur: not behind $version." >&2
  fi
  # The formula never blocks the cask: anything wrong with it (or its assets) skips it with a warning.
  if [ -f "$root/$formula_file" ]; then
    if ! cur="$(formula_version "$root/$formula_file")"; then
      skipped="$cur"
    elif ! arm="$(formula_arm "$root/$formula_file" "$cur")"; then
      skipped="$arm"
    elif ! is_newer "$cur" "$version"; then
      echo "Formula at $cur: not behind $version." >&2
    elif ! { tar_sha="$(sha_of "$sums" "ceibo-$version-linux-x86_64.tar.gz")" \
             && zip_sha="$(sha_of "$sums" "ceibo-$version-gnome-extension.zip")"; }; then
      skipped="Linux assets of $version missing from SHA256SUMS"
    elif arm_sha="$(sha_of "$sums" "ceibo-$version-linux-aarch64.tar.gz")"; then
      # aarch64 asset present: update the arm block, or add it the first time.
      if [ "$arm" = none ] && ! why="$(formula_can_add_arm "$root/$formula_file")"; then skipped="$why"; else do_formula=1; fi
    elif [ "$arm" = present ]; then
      # Never move x86_64 alone: the arm lines would stay on an older release than the rest of the formula.
      skipped="aarch64 asset of $version missing from SHA256SUMS (the on_arm block would be left on $cur)"
    else
      arm_sha=""; do_formula=1   # no arm block, no aarch64 asset: x86_64 + extension, as before ARM Linux
    fi
    # On stdout: GitHub Actions reads workflow commands there (run() echoes apply's output).
    [ -z "$skipped" ] || echo "::warning::$formula_file skipped: $skipped"
  fi
  if [ "$do_cask" = 1 ]; then edit_cask "$root/$cask_file" "$version" "$cask_sha"; updated="$cask_file"; fi
  if [ "$do_formula" = 1 ]; then
    edit_formula "$root/$formula_file" "$version" "$tar_sha" "$zip_sha" "$arm_sha" "$arm"
    updated="${updated:+$updated }$formula_file"
  fi
  if [ -n "$updated" ]; then echo "updated: $updated"; else echo "nothing to do"; fi
  [ -z "$skipped" ] || echo "skipped: $formula_file ($skipped)"
}

# spent <branch>: exit 0 if the branch was already used, 1 if it is a leftover of a failed run. main is
# squash-only, so ancestry cannot tell: a merged PR from that head is the signal; GitHub compare
# (`behind`/`identical`) is only a secondary one. A failed lookup is a hard error, never "not merged".
spent() {
  local prs st
  prs="$(gh pr list --head "$1" --state merged --json number --jq '.[].number')" \
    || die "Could not check whether $1 was merged (gh pr list failed): stopping."
  [ -z "$prs" ] || return 0
  st="$(gh api "repos/$REPO/compare/main...$1" --jq '.status')" \
    || die "Could not check whether $1 was merged (gh api compare failed): stopping."
  case "$st" in behind|identical) return 0 ;; *) return 1 ;; esac
}

run() {
  : "${REPO:?REPO is required}"
  local tag version sums out files skip base branch n open title body held
  tag="$(gh api "repos/$REPO/releases/latest" --jq '.tag_name')"   # newest published, non-prerelease
  version="${tag#v}"
  validate_version "$version" || die "Unexpected tag: $tag"
  sums="$(mktemp)"
  gh release download "$tag" --repo "$REPO" --pattern SHA256SUMS --output "$sums" --clobber
  base="brew/ceibo-cap-$version"
  title="chore(brew): ceibo-cap $version"
  # Any open PR for this version (brew/ceibo-cap-<v>, a follow-up -<n>, or the pre-rename cask/ceibo-cap-<v>)
  # ends the job: a later run, after it is merged, opens the follow-up (for example the formula once the
  # Linux assets land). An explicit --limit: gh's default (30) could hide the brew PR behind other ones.
  open="$(gh pr list --state open --limit 1000 --json headRefName --jq '.[].headRefName')" \
    || die "Could not list open PRs (gh pr list failed): stopping."
  for b in $open; do
    case "$b" in "$base"|"$base"-[0-9]*|"cask/ceibo-cap-$version") echo "A PR for $b is already open."; exit 0 ;; esac
  done
  out="$(apply "$version" "$sums" .)"
  echo "$out"
  files="$(printf '%s\n' "$out" | sed -n 's/^updated: //p')"
  [ -n "$files" ] || exit 0
  skip="$(printf '%s\n' "$out" | sed -n 's/^skipped: //p')"
  body="Points the Homebrew files ($files) at $tag (SHA-256 from the release's SHA256SUMS).${skip:+ Skipped: $skip.} Checks do not run on bot PRs: merge with your admin bypass."
  # A spent branch (merged PR, see spent()) is skipped: the follow-up uses <base>-2, -3, ... A branch that
  # exists with no open and no merged PR is a run whose PR creation failed (retry-safe): open its PR.
  branch="$base"; n=1
  while git ls-remote --exit-code --heads origin "$branch" >/dev/null 2>&1; do
    if ! spent "$branch"; then
      # The body lists what the leftover branch holds against main, not what this run computed
      # (--paginate: GitHub pages the compare file list).
      held="$(gh api --paginate "repos/$REPO/compare/main...$branch?per_page=100" --jq '.files[].filename')" \
        || die "Could not list the files of $branch (gh api compare failed): stopping."
      held="$(printf '%s\n' "$held" | grep -xF -e "$cask_file" -e "$formula_file" | tr '\n' ' ' | sed 's/ $//')" || true
      [ -n "$held" ] || die "$branch holds no Homebrew file changes against main: stopping (delete it by hand)."
      body="Points the Homebrew files ($held) at $tag (SHA-256 from the release's SHA256SUMS). Checks do not run on bot PRs: merge with your admin bypass."
      gh pr create --base main --head "$branch" --title "$title" --body "$body"
      exit 0
    fi
    n=$((n + 1)); branch="$base-$n"
  done
  git config user.name "github-actions[bot]"
  git config user.email "41898282+github-actions[bot]@users.noreply.github.com"
  git checkout -b "$branch"
  # shellcheck disable=SC2086 # $files is a space-separated list of fixed paths
  git commit -m "$title" -- $files
  git push origin "$branch"
  gh pr create --base main --head "$branch" --title "$title" --body "$body"
}

cmd="${1:-}"; [ $# -eq 0 ] || shift
case "$cmd" in
  validate-version) [ $# -eq 1 ] || die "usage: update-brew.sh validate-version <v>"; validate_version "$1" ;;
  is-newer) [ $# -eq 2 ] || die "usage: update-brew.sh is-newer <current> <candidate>"; is_newer "$1" "$2" ;;
  sha) [ $# -eq 2 ] || die "usage: update-brew.sh sha <SHA256SUMS> <asset>"; sha_of "$1" "$2" || die "No SHA-256 for $2 in $1" ;;
  apply) [ $# -eq 3 ] || die "usage: update-brew.sh apply <version> <SHA256SUMS> <root>"; apply "$1" "$2" "$3" ;;
  run) run ;;
  *) die "usage: update-brew.sh validate-version|is-newer|sha|apply|run ..." ;;
esac
