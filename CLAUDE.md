# CLAUDE.md

@AGENTS.md

## The `cumbly` branch

`cumbly` is Lunabee's fork branch (`origin` =
`LunabeeStudio/maplibre-native-ffi`, `upstream` =
`maplibre/maplibre-native-ffi`) that builds the browser package of the
[Cumbly](https://github.com/LunabeeStudio/Cumbly) web map: the Kotlin/Wasm
binding and its WebGPU runtime. It is the fork's default branch on GitHub.
`main` mirrors upstream.

It is built from two layers:

1. **An upstream release tag**, merged in. The branch follows upstream: the
   `upstream-sync` skill (`.claude/skills/upstream-sync/`) merges the latest
   `v*` tag through a `sync/<tag>` PR and sets `ffi_version` in
   `scripts/publish-cumbly.sh` to it.
2. **Cumbly changes**, one commit each
   (`git log --no-merges <last merged tag>..cumbly`): the publish script, the
   Maven repository that `build.gradle.kts` takes from the environment, and the
   Claude Code setup.

### The engine

The engine is [mln-rs](https://github.com/maplibre/mln-rs), MapLibre Native's
Rust port, at the commit the merged upstream tag pins (`third_party/mln-rs`).
Answer engine and C API questions from it: its `ffi/c` defines the C API, and
`include/` copies its headers (`mise run sync-c-headers`). In the browser it is
a wasm-bindgen package for `wasm32-unknown-unknown` with wgpu on the browser's
WebGPU, built by the `web-wasm32-webgpu` preset with the tools of `mise -E web`.
It runs on the thread that loads it and needs no cross-origin isolation. Make an
engine change in mln-rs, upstream or in a Lunabee fork, and update the pin.

Cumbly's web map bets on mln-rs (product owner, 2026-12-03). Going back to the
C++ engine through the frozen `v0.202611.0` and MapLibre GL JS were both
rejected. Cumbly's Android and iOS apps stay on MapLibre Native (C++): they use
MapLibre's own Android and iOS SDKs, built from `LunabeeStudio/maplibre-native`,
branch `cumbly`, not this FFI.

Up to `v0.202611.0`, this branch ran MapLibre Native (C++) too: its submodule
`third_party/maplibre-native` pinned `LunabeeStudio/maplibre-native`, branch
`cumbly-ffi`, the FFI patches rebased on the commit of that fork's `cumbly`
branch that the apps used. The sync to `v0.202612.1` dropped it. Its C API
additions are covered by mln-rs: `mln_map_set_center_clamped_to_ground` is the
viewport option `center_clamped_to_ground`, and mln-rs keeps the camera above
the terrain in its engine.

### Publishing the browser package

```bash
scripts/publish-cumbly.sh local          # into ~/.m2/repository, to try a change in Cumbly
scripts/publish-cumbly.sh artifactory    # into Lunabee's Artifactory (maplibre-native-local), for teammates and CI
scripts/publish-cumbly.sh --print-version
```

- Builds the `web-wasm32-webgpu` preset, then publishes the `wasmJs` (Cumbly's)
  and `js` targets of `org.maplibre.nativeffi:maplibre-native-ffi` (the binding)
  and `org.maplibre.nativeffi:maplibre-native-ffi-runtime-webgpu` (mln-rs's
  browser package).
- Version
  `<ffi_version>-<mln-rs commit time, Unix seconds>-cumbly-<short mln-rs sha>-ffi-<short FFI sha>`,
  e.g. `0.202612.1-1796195377-cumbly-8bff004-ffi-0df3ad4`. Keep that shape: the
  10-digit time segment sorts it above the plain upstream release under Gradle
  and Maven ordering, like the Android and iOS fork versions. A local build of a
  dirty tree gets `-dirty`; `artifactory` refuses one, and a version already
  published.
- `artifactory` pushes the tag `cumbly-web-<version>` on HEAD, and refuses a
  HEAD not on `origin/cumbly`. Publish from a merged `cumbly` commit.
- Credentials: `ARTIFACTORY_DEPLOYER_USERNAME` / `ARTIFACTORY_DEPLOYER_API_KEY`,
  else `artifactory_deployer_release_username` /
  `artifactory_deployer_release_api_key` in `~/.gradle/gradle.properties`. Only
  the Gradle build sees them.

## Claude Code plugin (`mln-web`)

The `web-native-engineer` agent ships as the `mln-web` plugin in
`tools/claude-plugins/mln-web/`, listed by the `lunabee-maplibre-ffi`
marketplace (`.claude-plugin/marketplace.json`). `.claude/settings.json`
declares that marketplace (GitHub source, `ref: cumbly`, `autoUpdate: true`), so
a change reaches everyone once it is merged into `cumbly`; Cumbly can declare it
too. Plugin and marketplace carry no `version`: each install follows the commit.
The agent takes the plugin prefix: `mln-web:web-native-engineer`.

- Use it for the browser stack: the web build, WebGPU (engine backend and the
  browser's API), the Kotlin/Wasm and Kotlin/JS binding and runtimes, the
  TypeScript browser module, browser tests, and publishing.
- Try an unmerged change: `claude --plugin-dir tools/claude-plugins/mln-web`.
- Check the manifests: `claude plugin validate .` and
  `claude plugin validate tools/claude-plugins/mln-web`.

## Conventions on this branch

- Follow `AGENTS.md`: Conventional Commits titles, the AI disclosure line, and
  Rubberstamp labels.
- Merge a `sync/<tag>` PR with a merge commit, never squash or rebase: `cumbly`
  must keep the upstream tag as a parent, or the next sync replays every
  upstream commit. Squash-merge the other PRs.
- Pull requests target `cumbly` on `LunabeeStudio/maplibre-native-ffi`. Open one
  against `maplibre/maplibre-native-ffi` only for a change meant for upstream,
  cut from `main`.
- Keep fork-only files in paths upstream does not use (`CLAUDE.md`, `.claude/`,
  `.claude-plugin/`, `tools/claude-plugins/`, `.lunabee/`,
  `.github/pull_request_template.md`, `scripts/publish-cumbly.sh`), so upstream
  merges stay clean.
- Run `gh repo set-default LunabeeStudio/maplibre-native-ffi` once per clone.
  Otherwise `gh` and the board CLI resolve this fork to upstream.

<!-- lb-board -->

## Board

Tickets live on a Plane board. Before you work on a ticket or open a pull
request, read [.lunabee/board/BOARD.md](.lunabee/board/BOARD.md) and follow it:
name the ticket key (`CUM-12`) in the branch or PR title, claim the ticket
before changing it, never move a card yourself.
<!-- /lb-board -->
