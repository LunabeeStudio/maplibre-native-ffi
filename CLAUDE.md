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
   Maven repository that `build.gradle.kts` takes from the environment, the
   Claude Code setup, and the track layer (`cumbly/`).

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

### The track layer (`cumbly/`)

`cumbly/` is a Cargo workspace of the fork's own Rust code. It is not a member
of any upstream workspace and depends on `third_party/mln-rs` by path.

- `track-layer/` (`cumbly-track-layer`): the layer plugin `studio.lunabee.track`
  on `mln_plugin`, which draws a flight track at altitude and a glider on it.
  Its render tests (`render-tests/`, run by `tests/render_tests.rs` through
  mln-rs's render-test harness on headless WebGPU) are the proof of its look and
  of its depth test against the relief:
  `cd cumbly && mise exec -- cargo test -p cumbly-track-layer`.
- `web-package/` (`cumbly-web-package`): the cdylib `cumbly_web`, mln-rs's C
  library plus the track layer. Its package files keep mln-rs's names
  (`maplibre_native_c.js`, `maplibre_native_c_bg.wasm`): the build script binds
  a copy of the module as `maplibre_native_c.wasm`, since the lib name
  `maplibre_native_c` is mln-rs-c's own. It exports `mlnCumblyRegistry()`, which
  builds a registry of the built-in layer types and the track layer, and returns
  its `mln_registry` handle. Each call builds a registry of its own, because the
  C API cannot hand out a second reference to one. Its `tile_worker.js` is
  upstream's, with the panic hook installed after `init` and that handle passed
  to `mlnWebServeTileWorker`, so that a tile worker's wasm instance knows the
  same layer types.
- `scripts/cumbly-web-build.sh` builds the package in place of mln-rs's
  `c-web/build`; `cmake/mln_ffi_web.cmake` runs it for the `webgpu` preset only,
  and watches `cumbly/`. The `webgl` package is upstream's.

Cumbly takes the registry with `cumblyRegistry()` (the binding's web source set,
`org.maplibre.nativeffi`), which adopts the handle with `RegistryHandle.adopt`
and returns it, passes it as `RuntimeOptions.registry`, then drives the layer
through the style API only: `addStyleLayerJson`, then `setStyleLayerProperty`.
`cumblyRegistry()` fails on the `webgl` runtime. Its tests are in
`bindings/kotlin/src/webgpuTest`, which only a WebGPU test run compiles. Run
them with `mise -E web run //bindings/kotlin:test:web web-wasm32-webgpu`.

The property table and the packed format of `track-points` are in the wiki page
`.lunabee/agents/wiki/track-layer.md`.

### Publishing the browser package

```bash
scripts/publish-cumbly.sh local          # into ~/.m2/repository, to try a change in Cumbly
scripts/publish-cumbly.sh artifactory    # into Lunabee's Artifactory (maplibre-native-local), for teammates and CI
scripts/publish-cumbly.sh --print-version
```

- Builds the `web-wasm32-webgpu` preset, then publishes the `wasmJs` (Cumbly's)
  and `js` targets of `org.maplibre.nativeffi:maplibre-native-ffi` (the binding)
  and `org.maplibre.nativeffi:maplibre-native-ffi-runtime-webgpu` (the browser
  package of `cumbly/web-package`, with the track layer).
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

The `web-native` and `web-spec-lookup` skills ship as the `mln-web` plugin in
`tools/claude-plugins/mln-web/`, listed by the `lunabee-maplibre-ffi`
marketplace (`.claude-plugin/marketplace.json`). `.claude/settings.json`
declares that marketplace (GitHub source, `ref: cumbly`, `autoUpdate: true`), so
a change reaches everyone once it is merged into `cumbly`; Cumbly can declare it
too. Plugin and marketplace carry no `version`: each install follows the commit.
Skills take the plugin prefix: `mln-web:web-native`.

- Load `mln-web:web-native` for the browser stack: the web build, WebGPU (engine
  backend and the browser's API), the Kotlin/Wasm and Kotlin/JS binding and
  runtimes, the TypeScript browser module, browser tests, and publishing.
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
  `.github/pull_request_template.md`, `.github/workflows/cumbly-ci.yml`,
  `scripts/publish-cumbly.sh`, `cumbly/`, `scripts/cumbly-web-build.sh`), so
  upstream merges stay clean. Two accepted exceptions sit in upstream-owned
  dirs: `cumblyRegistry()` in
  `bindings/kotlin/src/webMain/.../CumblyRegistry.web.kt` and the browser tests
  in `bindings/kotlin/src/webgpuTest/` (see the wiki's `cumbly-fork`).
- CI is `Cumbly CI` (`.github/workflows/cumbly-ci.yml`), on GitHub-hosted
  runners: hygiene, the track layer, and the `web-wasm32-webgpu` target. It
  gates the merge of a pull request into `cumbly`. Upstream's workflows (`CI`,
  `CI retry`, the release and snapshot ones, the Blacksmith testboxes) need
  Blacksmith runners that the fork does not have, and are disabled in the
  repository's settings: `gh workflow list --all` shows them. Rubberstamp does
  not run on the fork, so its labels and CI units do not apply here.
- Run `gh repo set-default LunabeeStudio/maplibre-native-ffi` once per clone.
  Otherwise `gh` and the board CLI resolve this fork to upstream.

<!-- lb-board -->

## Board

Tickets live on a Plane board. Before you work on a ticket or open a pull
request, read [.lunabee/board/BOARD.md](.lunabee/board/BOARD.md) and follow it:
name the ticket key (`CUM-12`) in the branch or PR title, claim the ticket
before changing it, never move a card yourself.
<!-- /lb-board -->
