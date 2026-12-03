#!/usr/bin/env bash
# upstream-sync skill: keep LunabeeStudio/maplibre-native-ffi in step with upstream maplibre/maplibre-native-ffi.
#
#   sync.sh [--ref REF]         fast-forward origin main to upstream main, then merge the latest upstream
#                               release tag (v*), or REF, into cumbly on a sync/<tag> branch and open a PR
#   sync.sh --finish [--notes FILE]
#                               after resolving merge conflicts and committing the merge on the sync branch:
#                               push it and open the PR, appending FILE (markdown, e.g. a conflict report) to its body
#   sync.sh --engine MLN_RS_REF [--branch NAME]
#                               engine-only bump: move third_party/mln-rs to MLN_RS_REF (a sha, tag or branch of
#                               maplibre/mln-rs) in one commit, on a branch off cumbly (default sync/mln-rs-<short sha>,
#                               or NAME). When NAME is the branch already checked out, commit on it. It neither
#                               regenerates headers and bindings nor opens a PR: the skill does, afterwards.
#   sync.sh --report [MLN_RS_REF]
#                               print the mln-rs report and nothing else (no fetch, no branch, no push): the commits
#                               between the pin on HEAD and MLN_RS_REF, or, without it, what mln-rs main has beyond the pin
#
# Every run that looks at upstream prints an mln-rs report: the commits between the old and the new pin, or, when the
# pin does not change, how far mln-rs main is beyond it. It comes from GitHub's compare API, so it needs `gh`.
# The sync paths set ffi_version in scripts/publish-cumbly.sh to the merged tag, in a commit of their own.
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
MLN_RS=maplibre/mln-rs
MLN_PATH=third_party/mln-rs
# What the report flags: the C headers, the web build and the WebGPU backend, under both mln-rs layouts
# (crates/mln_* before #1307, ffi/ and crates/backends/ after).
HEADER_PATHS=(ffi/c/include crates/mln_c/include)
WEB_PATHS=(.config/mise/tasks/c-web .config/mise/tasks/web tools/web-build.sh
  ffi/c/web-package ffi/c/web-check ffi/c/src/web.rs ffi/web-shaper
  crates/mln_c/web-package crates/mln_c/web-check crates/mln_web_shaper)
WEBGPU_PATHS=(crates/backends/webgpu crates/mln_webgpu ffi/runtime/src/web)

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

require_idle() {
  git rev-parse -q --verify MERGE_HEAD >/dev/null && die "a merge is in progress"
  if [ -d "$(git rev-parse --git-path rebase-merge)" ] || [ -d "$(git rev-parse --git-path rebase-apply)" ]; then
    die "a rebase is in progress"
  fi
  return 0
}

# The mln-rs commit that tree-ish $1 pins.
pin_of() { git ls-tree "$1" "$MLN_PATH" | awk '{print $3}'; }

# The mln-rs report: the commits between pins $1 and $2 (a ref of mln-rs), flagged when they are breaking
# (`!:` in the subject, BREAKING in the message) or touch the C headers, the web build or the WebGPU backend.
# With $3 = flagged, lists only the flagged ones and ends with a verdict on following mln-rs main.
# Needs one compare call, one call per flagged path, nothing per commit. Never fails the run: the report is news.
# Returns 1 when it listed no range (same commit, $2 behind $1, no GitHub), so the caller can report main instead.
engine_report() { # old, new, [flagged]
  local tmp rc=0
  tmp=$(mktemp -d)
  engine_report_in "$tmp" "$@" || rc=$?
  rm -rf "$tmp"
  return "$rc"
}

engine_report_in() { # tmpdir, old, new, [flagged]
  local tmp=$1 old=$2 new=$3 only=${4:-} meta status ahead behind since total p short_old n_break n_hdr n_web n_gpu
  short_old=${old:0:7}
  if ! meta=$(gh api "repos/$MLN_RS/compare/$old...$new?per_page=1" --jq \
    '[.status, .ahead_by, .behind_by, (.merge_base_commit.commit.committer.date | fromdateiso8601 - 86400 | todateiso8601)] | @tsv' 2>"$tmp/err"); then
    echo "  warning: no mln-rs report, GitHub compare $short_old...$new failed: $(head -n 1 "$tmp/err")"
    return 1
  fi
  IFS=$'\t' read -r status ahead behind since <<<"$meta"
  case "$status" in
    identical) echo "  mln-rs pin $short_old and $new are the same commit"; return 1 ;;
    behind) echo "  mln-rs $new is $behind commits behind the pin $short_old"; return 1 ;;
    diverged) echo "  warning: mln-rs $new and the pin $short_old diverged ($ahead commits only on $new, $behind only on the pin)" ;;
  esac

  gh api --paginate "repos/$MLN_RS/compare/$old...$new?per_page=100" --jq '.commits[] | [
      .sha,
      (.commit.message | split("\n")[0]),
      ((.commit.message | split("\n")[0] | test("^[A-Za-z]+(\\([^)]*\\))?!:")) or (.commit.message | test("BREAKING")))
    ] | @tsv' >"$tmp/commits" || { echo "  warning: no mln-rs report, listing the commits failed"; return 1; }
  total=$(wc -l <"$tmp/commits" | tr -d ' ')

  touch "$tmp/headers" "$tmp/web" "$tmp/webgpu"
  for p in "${HEADER_PATHS[@]}"; do path_commits "$new" "$p" "$since" >>"$tmp/headers" || touch "$tmp/incomplete"; done
  for p in "${WEB_PATHS[@]}"; do path_commits "$new" "$p" "$since" >>"$tmp/web" || touch "$tmp/incomplete"; done
  for p in "${WEBGPU_PATHS[@]}"; do path_commits "$new" "$p" "$since" >>"$tmp/webgpu" || touch "$tmp/incomplete"; done

  awk -F'\t' -v dir="$tmp" -v only="$only" '
    function load(f, a,   l) { while ((getline l < (dir "/" f)) > 0) a[l] = 1; close(dir "/" f) }
    BEGIN { load("headers", H); load("web", W); load("webgpu", G) }
    {
      flags = ""
      if ($3 == "true") { flags = flags ", breaking"; b++ }
      if ($1 in H) { flags = flags ", C headers"; h++ }
      if ($1 in W) { flags = flags ", web build"; w++ }
      if ($1 in G) { flags = flags ", WebGPU"; g++ }
      if (only == "" || flags != "") printf "  %s %s%s\n", substr($1, 1, 7), $2, (flags == "" ? "" : "  [" substr(flags, 3) "]")
    }
    END { printf "%d\t%d\t%d\t%d\n", b, h, w, g > (dir "/counts") }
  ' "$tmp/commits"
  IFS=$'\t' read -r n_break n_hdr n_web n_gpu <"$tmp/counts"
  echo "  $total commits; flagged: $n_break breaking, $n_hdr touch the C headers, $n_web the web build, $n_gpu the WebGPU backend"
  if [ -e "$tmp/incomplete" ]; then
    echo "  warning: a GitHub path query failed, so some commits may lack their flags; the counts above are a minimum"
  fi
  if [ "$only" = flagged ]; then
    if [ -e "$tmp/incomplete" ]; then
      echo "  Following mln-rs main: no verdict, because the flags are incomplete; read the commits."
    elif [ "$n_break" -gt 0 ] || [ "$n_hdr" -gt 0 ]; then
      echo "  Following mln-rs main: only for a need. It changes the C API or breaks, so headers and bindings change too; upstream brings it with its next release."
    elif [ "$n_web" -gt 0 ] || [ "$n_gpu" -gt 0 ]; then
      echo "  Following mln-rs main: the C API holds, but the web build or WebGPU changed. Worth it for a web fix; build the web preset after."
    else
      echo "  Following mln-rs main: nothing flagged, so it is cheap, but nothing here is needed either."
    fi
  fi
  return 0
}

# Shas of the commits of mln-rs reachable from $1 that touch path $2 since $3.
# Fails when the query does, so the report can say its flags are incomplete.
path_commits() { # new, path, since
  gh api --paginate "repos/$MLN_RS/commits?sha=$1&path=$2&since=$3&per_page=100" --jq '.[].sha' 2>/dev/null
}

# Without a pin change: how far mln-rs main is beyond the pin $1.
engine_main_report() { # pin
  say "mln-rs main beyond the pin ${1:0:7}"
  engine_report "$1" main flagged || true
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

mode=sync ref="" engine="" branch="" notes="" report_ref=""
set_mode() { # mode
  [ "$mode" = sync ] || die "--finish, --engine and --report exclude each other"
  mode=$1
}
while [ $# -gt 0 ]; do
  case $1 in
    --finish) set_mode finish; shift ;;
    --notes) notes=${2:?--notes needs a file}; shift 2 ;;
    --ref) ref=${2:?--ref needs a ref}; shift 2 ;;
    --engine) engine=${2:?--engine needs an mln-rs ref}; set_mode engine; shift 2 ;;
    --branch) branch=${2:?--branch needs a name}; shift 2 ;;
    --report)
      set_mode report; shift
      case ${1:-} in ''|--*) ;; *) report_ref=$1; shift ;; esac
      ;;
    *) die "unknown arguments: $*" ;;
  esac
done
[ -z "$notes" ] || [ "$mode" = finish ] || die "--notes goes with --finish"
[ -z "$branch" ] || [ "$mode" = engine ] || die "--branch goes with --engine"
[ -z "$ref" ] || [ "$mode" = sync ] || die "--ref goes with a plain run"

if [ "$mode" = report ]; then
  pin=$(pin_of HEAD)
  [ -n "$pin" ] || die "HEAD has no $MLN_PATH"
  if [ -n "$report_ref" ]; then
    say "mln-rs ${pin:0:7}..$report_ref"
    engine_report "$pin" "$report_ref" || true
  else
    engine_main_report "$pin"
  fi
  exit 0
fi

if [ "$mode" = engine ]; then
  require_clean
  require_idle
  git remote get-url origin >/dev/null 2>&1 || die "no 'origin' remote"
  git fetch --prune origin
  sha=$(gh api "repos/$MLN_RS/commits/$engine" --jq .sha) || die "no commit '$engine' in $MLN_RS"
  br=${branch:-sync/mln-rs-${sha:0:7}}
  case "$br" in "$TARGET"|main) die "refusing to commit on $br; use a branch of its own" ;; esac
  current=$(git branch --show-current)
  if [ "$br" = "$current" ]; then
    base=HEAD
    git merge-base --is-ancestor "origin/$TARGET" HEAD \
      || echo "  warning: $br does not contain origin/$TARGET"
  else
    base="origin/$TARGET"
    if git ls-remote -q --exit-code --heads origin "$br" >/dev/null; then
      echo "  $br already pushed:"
      gh pr list --repo "$FORK" --head "$br" --state all --json url,state --jq '.[] | "  \(.state) \(.url)"'
      exit 0
    fi
    git show-ref -q --verify "refs/heads/$br" && die "local branch $br exists; delete it or pass it as the checked-out branch"
  fi
  old=$(pin_of "$base")
  if [ "$old" = "$sha" ]; then
    echo "  $MLN_PATH is already at ${sha:0:7} on $base"
    exit 0
  fi

  say "mln-rs ${old:0:7}..${sha:0:7}"
  engine_report "$old" "$sha" || true

  if [ "$base" != HEAD ]; then
    git switch --no-track -c "$br" "$base"
  else
    echo "  committing on the checked-out branch $br"
  fi
  # A gitlink moves without a checkout; tools/deps/sync-submodules (mise deps) then fetches the commit.
  git update-index --add --cacheinfo "160000,$sha,$MLN_PATH"
  case "$sha" in "$engine"*) refnote="" ;; *) refnote=" ($engine)" ;; esac
  git commit -q -m "build: bump mln-rs to ${sha:0:7}" \
    -m "Moves $MLN_PATH from ${old:0:7} to ${sha:0:7}$refnote."
  echo "  $MLN_PATH: ${old:0:7} -> ${sha:0:7}, on $br"
  tools/deps/sync-submodules || echo "  warning: the submodule checkout failed; run 'mise deps'"
  echo
  echo "Next: mise run sync-c-headers, mise run bindings:generate, commit what they change, then open the PR."
  exit 0
fi

if [ "$mode" = finish ]; then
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

git remote get-url upstream >/dev/null 2>&1 \
  || die "no 'upstream' remote; add it: git remote add upstream $UPSTREAM_URL"
require_clean
require_idle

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
cur_pin=$(pin_of "origin/$TARGET")
if [ "$new" -eq 0 ]; then
  [ -z "$cur_pin" ] || engine_main_report "$cur_pin"
  exit 0
fi

git log --first-parent --format='  %h %s' "origin/$TARGET..$name^{commit}"
say "of which touch the library, its C headers or the submodules"
git log --first-parent --format='  %h %s' "origin/$TARGET..$name^{commit}" -- .gitmodules third_party include patches

new_pin=$(pin_of "$name^{commit}")
if [ -n "$cur_pin" ] && [ -n "$new_pin" ] && [ "$cur_pin" != "$new_pin" ]; then
  say "mln-rs pin ${cur_pin:0:7} -> ${new_pin:0:7}"
  engine_report "$cur_pin" "$new_pin" || engine_main_report "$cur_pin"
elif [ -n "$cur_pin" ]; then
  engine_main_report "$cur_pin"
fi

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
