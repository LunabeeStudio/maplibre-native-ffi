#!/usr/bin/env bash
# upstream-sync skill: keep LunabeeStudio/maplibre-native-ffi in step with upstream maplibre/maplibre-native-ffi.
#
#   sync.sh [--ref REF]         fast-forward origin main to upstream main, then merge the latest upstream
#                               release tag (v*), or REF, into cumbly on a sync/<tag> branch and open a PR
#   sync.sh --finish [--notes FILE]
#                               after resolving merge conflicts and committing the merge on the sync branch:
#                               push it and open the PR, appending FILE (markdown, e.g. a conflict report) to its body
#
# Both paths set ffi_version in scripts/publish-cumbly.sh to the merged tag, in a commit of their own.
# SYNC_MODEL (e.g. anthropic/claude-opus-5-5) names the model in the PR's AI disclosure line.
#
# Exit codes: 0 done or nothing to do, 1 error, 2 merge stopped on conflicts (resolve, commit, then --finish).
set -euo pipefail

# Bash reads a script while it runs, and this one switches branches in the repo that holds it.
# Run from a temp copy so a checkout never rewrites the file under it.
if [ -z "${MLN_SYNC_COPY:-}" ]; then
  MLN_FFI_REPO=${MLN_FFI_REPO:-$(git -C "$(dirname "$0")" rev-parse --show-toplevel)}
  export MLN_FFI_REPO
  copy=$(mktemp)
  cp "$0" "$copy"
  MLN_SYNC_COPY=$copy exec bash "$copy" "$@"
fi
trap 'rm -f "$MLN_SYNC_COPY"' EXIT

REPO=$MLN_FFI_REPO
FORK=LunabeeStudio/maplibre-native-ffi
UPSTREAM_URL=https://github.com/maplibre/maplibre-native-ffi.git
FF_BRANCHES=(main)
TARGET=cumbly
PUBLISH=scripts/publish-cumbly.sh

die() { echo "sync.sh: $*" >&2; exit 1; }
say() { printf '\n== %s\n' "$*"; }

cd "$REPO"

require_clean() {
  git diff --quiet && git diff --cached --quiet || die "tracked changes in $REPO; commit or stash them first"
}

# Commits of $1..$2 as a fenced list (fenced so "#1234" does not link to the fork's issues).
commit_list() {
  echo '```'
  git log --first-parent --format='%h %s' "$1..$2"
  echo '```'
}

# The ref to merge, from a sync/<name> branch name: a tag, else a commit.
base_of() { echo "${1#sync/}"; }

# Points publish-cumbly.sh's ffi_version at the merged tag, in a commit of its own.
bump_ffi_version() { # base
  local base=$1 version
  git show-ref -q --verify "refs/tags/$base" || return 0
  version=${base#v}
  [ -f "$PUBLISH" ] || return 0
  grep -q "^ffi_version=\"$version\"$" "$PUBLISH" && return 0
  sed -i.bak "s/^ffi_version=\".*\"$/ffi_version=\"$version\"/" "$PUBLISH"
  rm -f "$PUBLISH.bak"
  git add "$PUBLISH"
  git commit -q -m "build: publish the cumbly web package as $version" \
    -m "The branch now holds upstream $base."
  echo "  $PUBLISH: ffi_version=$version"
}

# Warns when publish-cumbly.sh names a preset or an engine submodule that the branch no longer has.
check_publish_script() {
  local preset engine
  [ -f "$PUBLISH" ] || return 0
  preset=$(sed -n 's/^preset="\(.*\)"$/\1/p' "$PUBLISH")
  engine=$(sed -n 's/^engine="\(.*\)"$/\1/p' "$PUBLISH")
  if [ -n "$preset" ] && ! grep -q "\"name\": \"$preset\"" CMakePresets.json; then
    echo "  warning: $PUBLISH builds preset '$preset', which CMakePresets.json no longer defines"
  fi
  if [ -n "$engine" ] && [ -z "$(git ls-tree HEAD "$engine")" ]; then
    echo "  warning: $PUBLISH versions from submodule '$engine', which the branch no longer has"
  fi
}

open_pr() { # branch, notes file (optional)
  local br=$1 notes=${2:-} base sha body
  base=$(base_of "$br")
  sha=$(git rev-parse --short=12 "$base^{commit}")
  body=$(mktemp)
  {
    echo "Merges upstream \`$base\` (\`$sha\`) into \`$TARGET\`."
    echo
    echo "Upstream commits brought in (first parent):"
    echo
    commit_list "origin/$TARGET" "$base^{commit}"
    if [ -n "$notes" ]; then echo; cat "$notes"; fi
    echo
    echo "*AI-assisted — Tool: Claude Code (upstream-sync skill); model: ${SYNC_MODEL:-anthropic/claude}*"
  } >"$body"
  git push -u origin "$br"
  gh pr create --repo "$FORK" --base "$TARGET" --head "$br" \
    --title "chore: merge upstream $base into $TARGET" --body-file "$body"
  rm -f "$body"
}

if [ "${1:-}" = "--finish" ]; then
  notes=""
  [ "${2:-}" = "--notes" ] && notes=${3:?--notes needs a file}
  br=$(git branch --show-current)
  case "$br" in sync/*) ;; *) die "--finish must run on a sync/* branch (on '$br')" ;; esac
  git rev-parse -q --verify MERGE_HEAD >/dev/null && die "merge still in progress; resolve and commit it first"
  base=$(base_of "$br")
  git merge-base --is-ancestor "$base^{commit}" HEAD || die "HEAD does not contain $base; merge not committed?"
  require_clean
  bump_ffi_version "$base"
  check_publish_script
  open_pr "$br" "$notes"
  exit 0
fi

ref=""
if [ "${1:-}" = "--ref" ]; then
  ref=${2:?--ref needs a ref}
  shift 2
fi
[ $# -eq 0 ] || die "unknown arguments: $*"
git remote get-url upstream >/dev/null 2>&1 \
  || die "no 'upstream' remote; add it: git remote add upstream $UPSTREAM_URL"
require_clean
git rev-parse -q --verify MERGE_HEAD >/dev/null && die "a merge is in progress"
[ -d "$(git rev-parse --git-path rebase-merge)" ] || [ -d "$(git rev-parse --git-path rebase-apply)" ] \
  && die "a rebase is in progress"

say "fetch"
git fetch --prune --tags upstream
git fetch --prune origin

current=$(git branch --show-current)

for b in "${FF_BRANCHES[@]}"; do
  ahead=$(git rev-list --count "upstream/$b..origin/$b")
  behind=$(git rev-list --count "origin/$b..upstream/$b")
  say "$b: origin is $behind behind, $ahead ahead of upstream"
  [ "$ahead" -eq 0 ] || die "origin/$b has $ahead commits not in upstream/$b; refusing to fast-forward"
  if [ "$behind" -gt 0 ]; then
    git push origin "refs/remotes/upstream/$b:refs/heads/$b"
  fi
  # Fast-forward the local branch too, when it exists and has nothing of its own.
  if git show-ref -q --verify "refs/heads/$b"; then
    if [ "$current" = "$b" ]; then
      git merge --ff-only "upstream/$b"
    elif git merge-base --is-ancestor "$b" "upstream/$b"; then
      # update-ref, not 'branch -f': that would re-point the branch's tracking to upstream.
      git update-ref "refs/heads/$b" "upstream/$b" "$(git rev-parse "$b")"
    else
      echo "  warning: local $b has commits not in upstream; left as is"
    fi
  fi
done

if [ -z "$ref" ]; then
  ref=$(git tag -l 'v[0-9]*' --merged upstream/main --sort=-v:refname | head -n 1)
  [ -n "$ref" ] || die "no v* release tag on upstream/main"
fi
git rev-parse -q --verify "$ref^{commit}" >/dev/null || die "unknown ref '$ref'"
if git show-ref -q --verify "refs/tags/$ref"; then
  name=$ref
else
  name=$(git rev-parse --short=12 "$ref^{commit}")
fi

if git show-ref -q --verify "refs/heads/$TARGET" \
  && [ "$(git rev-list --count "origin/$TARGET..$TARGET")" -gt 0 ]; then
  echo "  warning: local $TARGET has unpushed commits; the sync branch starts from origin/$TARGET without them"
fi

new=$(git rev-list --count "origin/$TARGET..$name^{commit}")
say "$TARGET: $new commits of upstream $name not merged yet"
[ "$new" -gt 0 ] || exit 0

git log --first-parent --format='  %h %s' "origin/$TARGET..$name^{commit}"
say "of which touch the library, its C headers or the submodules"
git log --first-parent --format='  %h %s' "origin/$TARGET..$name^{commit}" -- .gitmodules third_party include patches

br="sync/$name"
if git ls-remote -q --exit-code --heads origin "$br" >/dev/null; then
  echo "  $br already pushed:"
  gh pr list --repo "$FORK" --head "$br" --state all --json url,state --jq '.[] | "  \(.state) \(.url)"'
  exit 0
fi
git show-ref -q --verify "refs/heads/$br" && die "local branch $br exists; delete it or finish it with --finish"

git switch --no-track -c "$br" "origin/$TARGET"

if git merge --no-ff --no-edit -m "chore: merge upstream $name into $TARGET" "$name^{commit}"; then
  bump_ffi_version "$name"
  check_publish_script
  open_pr "$br"
else
  say "merge stopped on conflicts (on $br):"
  git diff --name-only --diff-filter=U | sed 's/^/  /'
  echo
  echo "Resolve, 'git commit --no-edit', then: .claude/skills/upstream-sync/sync.sh --finish [--notes conflicts.md]"
  exit 2
fi
