# Cumbly fork

`cumbly` = Lunabee's branch of `LunabeeStudio/maplibre-native-ffi` (GitHub
default branch). `main` mirrors upstream `maplibre/maplibre-native-ffi`. Full
rules: `CLAUDE.md`.

## Two layers

1. **Upstream release tag**, merged by `upstream-sync` skill via `sync/<tag>`
   PR. Merge that PR with merge commit, never squash: `cumbly` must keep tag as
   parent, else next sync replays every upstream commit.
2. **Cumbly commits**, one each: publish script, Maven repo from env in
   `build.gradle.kts`, Claude Code setup, board, track layer ([[track-layer]]).
   List: `git log --no-merges <last merged tag>..cumbly`.

## Rules that bite

- Put fork-only files in paths upstream not use (`CLAUDE.md`, `.claude/`,
  `.claude-plugin/`, `tools/claude-plugins/`, `.lunabee/`,
  `.github/pull_request_template.md`, `scripts/publish-cumbly.sh`, `cumbly/`,
  `scripts/cumbly-web-build.sh`), so syncs stay clean. Track layer touches few
  upstream files: `cmake/mln_ffi_web.cmake` (webgpu branch), `runtime.mjs` (one
  line), bindgen Kotlin emitter (`RegistryHandle.adopt`),
  `bindings/kotlin/build.gradle.kts` (`webgpuTest`). Two accepted exceptions,
  fork-only files inside upstream-owned dirs: `cumblyRegistry()` in
  `bindings/kotlin/src/webMain/kotlin/org/maplibre/nativeffi/CumblyRegistry.web.kt`
  and the browser tests in `bindings/kotlin/src/webgpuTest/`. They sit in the
  binding because `runtimes/webgpu` has no dependency on it and no test setup
  (brick 5), so the helper there could not be tested.
- Ticket PRs target `cumbly`, squash-merged. Cut upstream PRs from `main`.
- Engine change needed → first look for FFI-side fix (bindgen, runtime) the
  mln-rs C contract (`ffi/c/README.md`) allows. Unavoidable → Lunabee fork of
  mln-rs (LunabeeStudio org), never PR to upstream mln-rs. Then move pin.
- **Engine-only bump**, ahead of upstream FFI:
  `.claude/skills/upstream-sync/sync.sh --engine <mln-rs ref> [--branch <name>]`
  (default branch `sync/mln-rs-<sha>`), then `sync-c-headers` +
  `bindings:generate`, PR. `sync.sh --report [<ref>]` lists mln-rs commits
  between pins, flags breaking / C header / web / WebGPU. Pin conflict at a
  sync: keep pin descending from other, ask when diverged.
- Cumbly ahead of upstream (CUM-123, mln-rs `3f1dd02`): only kotlin, typescript,
  swift, zig regenerated; dart, dotnet, go, gobject, python stale until
  upstream's own bump.
- History: up to `v0.202611.0` engine was MapLibre Native C++
  (`LunabeeStudio/maplibre-native`, branch `cumbly-ffi`: FFI patches rebased on
  the apps' commit of the fork's `cumbly`). Sync to `v0.202612.1` dropped it.
  `mln_map_set_center_clamped_to_ground` became mln-rs viewport option
  `center_clamped_to_ground`.

## Engine choice

- Decided 2026-12-03 by product owner: Cumbly web bets on mln-rs. Upstream
  maintains it, it is MapLibre Native's future, and Cumbly's track layer is a
  Rust plugin (CUM-124) instead of C++ custom layer.
- Rejected: back to C++ through frozen `v0.202611.0` (fork alone to maintain),
  MapLibre GL JS.
- Android and iOS stay on C++: MapLibre's own SDKs, built from
  `LunabeeStudio/maplibre-native` branch `cumbly`, never this FFI. So web and
  phones run two engines; fork-only C++ features (track layer, sky, labels
  behind relief) get rewritten for web.
- Cumbly side, reasons and costs: Cumbly wiki `compose-multiplatform-web.md`.

## Release

`scripts/publish-cumbly.sh local | artifactory | --print-version` (`CLAUDE.md` →
_Publishing the browser package_):

- Version
  `<ffi_version>-<mln-rs commit time>-cumbly-<mln-rs sha>-ffi-<FFI sha>`.
  10-digit time segment sorts it above plain upstream release.
- `artifactory` refuses dirty tree, published version, or HEAD not on
  `origin/cumbly`. Pushes tag `cumbly-web-<version>`.

## Tooling

- Board: Plane project `CUM` via lb-board (`.lunabee/board/BOARD.md`). Agents:
  whackagent (`.lunabee/agents/config.md`).
- Claude plugin `mln-web` (`tools/claude-plugins/mln-web/`) ships skills
  `web-native` and `web-spec-lookup`.

Related: [[architecture]], [[web-stack]].
