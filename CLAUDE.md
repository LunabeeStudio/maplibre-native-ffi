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
   (`git log --no-merges <last merged tag>..cumbly`): the publish script, and
   the C API Cumbly needs (`mln_map_set_center_clamped_to_ground`, the
   renderer's terrain heights forwarded to the map, the engine's Adaptive tile
   LOD mode mapped back to the default).

### The engine

The branch is at `v0.202611.0`, the last upstream release on MapLibre Native
(C++). Its engine submodule `third_party/maplibre-native` pins
`LunabeeStudio/maplibre-native`, branch `cumbly-ffi`: the commit Cumbly's
Android and iOS apps pin (terrain-3d work, custom layers) plus one
`ffi patch NNNN` commit per former FFI engine patch, so the three platforms
render with one engine. `patches/` keeps only the vendor patches, which edit
nested submodules.

Upstream then replaced the engine with
[mln-rs](https://github.com/maplibre/mln-rs), its Rust port
(`third_party/mln-rs`, a wasm-bindgen package on `wasm32-unknown-unknown` with
wgpu in the browser, presets `web-wasm32-webgpu|webgl`, tools under
`mise -E web`). `cumbly` follows: the next sync moves it to mln-rs. The Cumbly C
API changes above live in code upstream deleted; they move to mln-rs (upstream
PR, or a Lunabee fork of mln-rs). Until that sync lands, answer engine questions
from `third_party/maplibre-native`; after it, from `third_party/mln-rs`. Update
this section when it lands.

### Publishing the browser package

```bash
scripts/publish-cumbly.sh local          # into ~/.m2/repository, to try a change in Cumbly
scripts/publish-cumbly.sh artifactory    # into Lunabee's Artifactory (maplibre-native-local), for teammates and CI
scripts/publish-cumbly.sh --print-version
```

- Publishes the `wasmJs` targets of `org.maplibre.nativeffi:maplibre-native-ffi`
  (the binding) and `org.maplibre.nativeffi:maplibre-native-ffi-runtime-webgpu`
  (the `.wasm` and `.mjs`).
- Version
  `<ffi_version>-<engine commit time, Unix seconds>-cumbly-<short engine sha>-ffi-<short FFI sha>`,
  e.g. `0.202611.0-1796135031-cumbly-cd8e7d6-ffi-9f0283b`. Keep that shape: the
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
- Pull requests target `cumbly` on `LunabeeStudio/maplibre-native-ffi`. Open one
  against `maplibre/maplibre-native-ffi` only for a change meant for upstream,
  cut from `main`.
- Keep fork-only files in paths upstream does not use (`CLAUDE.md`, `.claude/`,
  `.claude-plugin/`, `tools/claude-plugins/`, `scripts/publish-cumbly.sh`), so
  upstream merges stay clean.
