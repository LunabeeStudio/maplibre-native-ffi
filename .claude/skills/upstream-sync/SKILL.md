---
name: upstream-sync
description:
  Sync the LunabeeStudio/maplibre-native-ffi fork with upstream
  maplibre/maplibre-native-ffi, then merge the latest upstream release tag into
  cumbly through a PR, resolving merge conflicts and reporting them in the PR.
  Use when asked to check upstream news, sync or update the fork, pull upstream,
  bring main up to date, move cumbly to a newer upstream release or engine
  (mln-rs), or run the upstream-sync script.
---

# Upstream sync for the cumbly fork

Remotes: `origin` = `LunabeeStudio/maplibre-native-ffi` (the fork), `upstream` =
`maplibre/maplibre-native-ffi`.

| Branch                                | Policy                                                                                                                                                                                                                                                                                                              |
| ------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `main`                                | Mirrors upstream. The script fast-forwards origin without asking and stops if origin has commits of its own.                                                                                                                                                                                                        |
| `cumbly`                              | Lunabee's branch, the fork's default. It follows upstream: it takes the latest upstream release tag (`v*`) by **merge** (never rebase, never force-push), on a `sync/<tag>` branch, through a PR into `cumbly`. `--ref <ref>` merges another upstream ref instead, e.g. `upstream/main` for a fix not released yet. |
| Others (`cumbly-center-clamped`, ...) | Ignore.                                                                                                                                                                                                                                                                                                             |

`cumbly` follows upstream's engine too. Since `v0.202612.1` it runs
[mln-rs](https://github.com/maplibre/mln-rs), MapLibre Native's Rust port
(`third_party/mln-rs`), at the commit the merged tag pins.

The script is `sync.sh` next to this file. It re-runs itself from a temp copy,
because it switches branches in the repo that holds it. This skill exists only
on `cumbly` and branches made from it.

## Steps

1. From the repo root, with no tracked changes, run
   `SYNC_MODEL=<provider>/<your model id> .claude/skills/upstream-sync/sync.sh`.
   Print what it reports as upstream news: the commits brought in, and those
   that touch the library, the C headers or the submodules. Upstream marks
   breaking changes with `!` in the subject (`feat!:`).
2. Act on its exit code:
   - **0**: done. Either nothing new, a branch already pushed (it prints the
     PR), or a clean merge with its PR opened. Go to step 5.
   - **1**: an error, e.g. a dirty tree, no `upstream` remote, or origin `main`
     ahead of upstream. Report it. Do not work around it.
   - **2**: the merge stopped on conflicts, on the `sync/<tag>` branch. Go to
     step 3.
3. Resolve each conflicted file (`git diff --name-only --diff-filter=U`). Let
   `base` be the merged tag:
   - Find each side's intent. `mb=$(git merge-base origin/cumbly $base)`, then
     `git log --oneline $mb..origin/cumbly -- <file>` and
     `git log --oneline $mb..$base -- <file>`.
   - Default: take upstream's version and reapply the Cumbly change on top. List
     the Cumbly changes with `git log --oneline --no-merges $mb..origin/cumbly`.
   - Submodules and `.gitmodules`: take upstream's (`git checkout --theirs`,
     `git rm` for a submodule upstream deleted). Then `mise deps`.
   - Generated files (listed in `bindings/generated-files.json`) and `include/`:
     never merge by hand. Take upstream's, reapply the Cumbly change in its
     source (the C header, the generator), then regenerate:
     `mise run sync-c-headers` when `include/` mirrors mln-rs's headers, then
     `mise run bindings:generate`.
   - A Cumbly change whose code upstream deleted, e.g. a C API function or fix
     implemented in the C++ `src/` or in the old engine, cannot be reapplied
     here: it belongs in mln-rs now. Stop and ask the user. Do not drop it
     silently, and do not restore the deleted code.
   - Check: `git diff $base -- <file>` must show only Cumbly's own changes, and
     no conflict marker is left.
   - Then check the whole tree: `git diff --cached $base --stat` must list only
     files Cumbly changes on purpose. Files git merged cleanly can still carry a
     Cumbly change that upstream's side no longer supports, e.g. generated
     bindings of a C API function that upstream removed.
   - When a side's intent is unclear, or both sides changed behaviour in ways
     that do not combine, stop and ask the user. Do not guess.
   - Then `git add` the files and run `git commit --no-edit`.
4. Write the conflict report to a file in the scratchpad and run
   `SYNC_MODEL=<provider>/<your model id> .claude/skills/upstream-sync/sync.sh --finish --notes <file>`.
   It pushes the branch and opens the PR, with the upstream commit list followed
   by the notes and the AI disclosure line. The notes use this shape:

   ```markdown
   ## Conflicts

   <N> file(s). <Other files changed on both sides, auto-merged: list, or "No other file was changed on both sides.">

   ### `<path>`

   - Upstream (`<sha>`, #<pr>): <what it changed>.
   - `cumbly` (`<sha>`): <what it changed>.
   - Resolution: <what was kept>. Compared with `<tag>`, the file now differs
     only by <the Cumbly changes>.

   ## Cumbly changes not carried

   - <change, its commit, where it must go now (mln-rs), or "None.">

   ## Not verified

   - <builds and tests not run after the merge>
   ```

   To list the files changed on both sides:
   `comm -12 <(git diff --name-only $mb origin/cumbly | sort) <(git diff --name-only $mb $base | sort)`.

5. Both paths set `ffi_version` in `scripts/publish-cumbly.sh` to the tag, in a
   commit of their own. When the script warns that `publish-cumbly.sh` names a
   preset or an engine submodule the branch no longer has, update the script on
   the sync branch (the upstream web preset, the build commands of
   `docs/src/content/docs/development/overview.mdx`, the engine path in the
   version), commit and push. Update the `cumbly` section of `CLAUDE.md` when
   the engine, the preset or the package changes.
6. Before you report, check `git diff origin/cumbly...HEAD --stat`: a stale
   submodule checkout staged by `git add -A` shows up there as a pin change.
7. Report to the user:
   - the number of upstream commits brought in, and the breaking ones;
   - the conflicts and how each was resolved;
   - the Cumbly changes not carried;
   - the PR link;
   - what was not built. Name the Kotlin/Wasm browser package that
     `scripts/publish-cumbly.sh` publishes.

   The repo is left on the sync branch. Say so.

## Rules

- Do not merge the PR. The user reviews it, and merges it with a merge commit,
  never squash or rebase, so that `cumbly` keeps the tag as a parent. Say so in
  the report.
- Do not push to `cumbly` directly, and do not force-push any branch.
- Do not publish (`scripts/publish-cumbly.sh artifactory`) from a sync branch.
- If any merged upstream commit touches a Cumbly area (the web build, the WebGPU
  backend, the Kotlin/Wasm binding or its runtime, the camera and terrain APIs
  Cumbly added, publishing), list it under "Not verified" even when git merged
  it cleanly.
