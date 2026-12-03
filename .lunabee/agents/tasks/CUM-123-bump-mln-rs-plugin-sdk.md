---
issue: CUM-123
phase: validated
type: refactor
wiki:
note:
  Split from CUM-122 (canceled). CUM-124 (track layer plugin on web) is blocked
  by this ticket. Sprint full-web-app; this repository has no sprint branch, so
  the branch forks from cumbly.
created: 2026-12-03
---

## Context / Decisions

Source: CUM-122 grill and CUM-123 grill, 2026-12-03.

### Why

- CUM-118 (Cumbly) needs the web replay to draw the flight track as a 3D line at
  the flight's altitude.
- Upstream mln-rs removed `mln_map_add_custom_layer` on 2026-12-02
  (maplibre/mln-rs#1279). Its replacement is the plugin layer SDK (`mln_plugin`,
  #1291, #1295, #1296).
- CUM-124 builds the track layer on that SDK. `cumbly` must first run an mln-rs
  that has it.
- Upstream maplibre-native-ffi main still pins mln-rs `8bff004`, which is before
  the SDK. No upstream PR moves it.

### Decisions

- **Stay aligned with upstream.** The fork uses upstream's replacement API, not
  the removed one. No fork of mln-rs: `third_party/mln-rs` stays an upstream
  commit.
- **Bump now, ahead of upstream FFI.** `third_party/mln-rs` moves from `8bff004`
  to the head of mln-rs `main` on the day of coding. That commit must contain
  #1291, #1295 and #1296. At grill time main was `61f1f93` (2026-12-03), 51
  commits after `8bff004`.
- **Bindings scope: Kotlin and web only.**
  - `mise run sync-c-headers`, then `mise run bindings:generate`, rewrite the
    headers and the generated files of every binding.
  - Hand-written files are fixed only where the web presets and the Kotlin
    binding build and test.
  - The hand-written tests, doc snippets and the network guide of the other
    bindings still call the removed API. They are left as they are and listed in
    the PR as known broken. Upstream's own bump will replace them.
- **bindgen skips `native_only` declarations.** `plugin_layer.h` marks every
  declaration `MLN_BINDING("native_only=true")`, and bindgen rejects the unknown
  key today (`tools/bindgen/schema.py`). bindgen accepts the key and leaves
  those declarations out of every binding. Upstream's header says native
  bindings (Zig, Swift) expose them: not done here, no binding of the fork needs
  it.
- **`upstream-sync` skill gains three things.**
  1. `sync.sh --engine <mln-rs ref>`: an engine-only bump. It creates a branch
     off `cumbly` (default `sync/mln-rs-<short sha>`, `--branch <name>`
     overrides it), moves the submodule and commits. The skill then runs
     `sync-c-headers` and `bindings:generate`, and opens the PR.
  2. An mln-rs report on every run. With a pin change: the commits between the
     old and the new pin, with the breaking ones and those that touch the C
     headers, the web build or the WebGPU backend. Without one: what mln-rs
     `main` has beyond the pin, and whether following it makes sense. The list
     comes from GitHub's compare API, because the submodule clone is shallow.
  3. A new rule for a conflict on `third_party/mln-rs`: keep the pin that
     descends from the other. When neither does, stop and ask the user. Today's
     rule takes upstream's side, which would put the pin back on an older mln-rs
     at the next FFI tag.
- **This ticket's bump is the first run of the engine mode**, on the ticket
  branch (`--branch feature/CUM-123-bump-mln-rs-plugin-sdk`), so one PR holds
  the skill change and the bump.
- **No Artifactory publish here.** CUM-124 publishes the package Cumbly takes.
  This ticket proves a local publish only.
- **No Cumbly check here.** Cumbly `develop` still pins the C++ engine package
  (`0.202611.0-…`). Moving Cumbly to the mln-rs binding is CUM-118's work.

### What the bump breaks (read from code, nothing built)

mln-rs moved its crates (#1307): `crates/mln_c` is now `ffi/c`,
`crates/mln_runtime` is `ffi/runtime`, `crates/mln_web_shaper` is
`ffi/web-shaper`. Cargo package names did not change.

- `cmake/mln_ffi_mln_rs.cmake:30,60,693`: header directory and cargo-about
  manifest under `crates/mln_c`. Every preset fails at configure.
- `.mise/tasks/sync-c-headers:16`: source directory `crates/mln_c/include`.
- `bindings/typescript/web/Cargo.toml:31,33`: crate paths. Its `Cargo.lock` is
  built with `--locked` and probably needs regenerating.
- `tools/release/sbom.py:143`: default manifest path.
- Dependency globs that no longer see the engine's C crate:
  `cmake/mln_ffi_mln_rs.cmake:508-511`, `cmake/mln_ffi_web.cmake:77-81`,
  `bindings/typescript/native/web.cmake:85-87`.
- Kotlin hand-written tests on the removed API:
  `bindings/kotlin/src/commonTest/…/render/RenderSessionTest.kt`
  (`aCustomSourceAnswersThroughTheMapItBorrows`),
  `src/jvmTest/java/…/docsnippets/NetworkTest.java`,
  `src/threadedTest/…/docsnippets/Network.kt`. They are ported to the plugin
  source API (`plugin_source.h`) when the regenerated binding exposes it,
  removed otherwise. The PR says which.
- Docs that name the old paths: `AGENTS.md:30`, `CLAUDE.md` (the `cumbly`
  section), `docs/src/content/docs/development/overview.mdx:50`,
  `guidelines.mdx:33`,
  `tools/claude-plugins/mln-web/agents/web-native-engineer.md:56,70,75`.

Still valid at mln-rs main: `.config/mise/tasks/c-web/build`,
`tools/web-build.sh`, the output directory `c-web/<backend>`,
`scripts/publish-cumbly.sh` (no mln-rs subpath).

Unchanged for Cumbly: `map.h` and `camera.h` are byte-identical
(`center_clamped_to_ground`, terrain options). `addStyleLayerJson`,
`addStyleSourceJson`, `setGeoJsonSourceData`, `setStyleLayerProperty` keep their
names. Creating a runtime needs no registry: a null `registry` in
`mln_runtime_options` means the default one.

### To verify while coding

- bindgen lowers `plugin_source.h` and `registry.h` once `native_only` is
  handled (owned handle in a callback, `consumes=always`, a handle field in
  `mln_runtime_options`).
- `tools/lint/check-exports.py` expects every `MLN_API` of `include/` in the web
  `.wasm`, the 159 `native_only` plugin functions included. Either the wasm
  exports them or the check learns `native_only`.
- The web package's `index.js` now loads the shaper with a dynamic `import()`
  (#1276). Check it under the Kotlin/Wasm bundler.

### Where it lives

- Engine pin: `third_party/mln-rs` (submodule).
- Build: `cmake/`, `.mise/tasks/sync-c-headers`,
  `bindings/typescript/web/Cargo.toml` and `Cargo.lock`,
  `tools/release/sbom.py`.
- Generator: `tools/bindgen/` (`schema.py` key sets, the model filter), with its
  tests in `tests/bindgen/`.
- Generated: `include/`, and every file listed in
  `bindings/generated-files.json`. Never edited by hand.
- Skill: `.claude/skills/upstream-sync/SKILL.md` and `sync.sh`.
- Docs: the files listed above.

## Acceptance criteria

- [ ] `git ls-tree HEAD third_party/mln-rs` shows an upstream mln-rs `main`
      commit that contains #1291, #1295 and #1296, and the PR names it.
- [ ] `mise run sync-c-headers` then `mise run bindings:generate` succeed and
      leave no diff when run a second time.
- [ ] `include/maplibre_native_c/` holds `plugin_layer.h`, `plugin_source.h` and
      `registry.h`, and `style.h` no longer declares `mln_map_add_custom_layer`.
- [ ] No generated Kotlin file names `addCustomLayer` or `CustomLayerHost`, and
      none names a `mln_plugin_*` symbol of `plugin_layer.h`.
- [ ] `mise run bindings:test-generator` passes, with a test for a `native_only`
      declaration being left out.
- [ ] `mise -E web run build web-wasm32-webgpu` succeeds, `check-exports`
      included.
- [ ] `mise -E web run //bindings/kotlin:test:web web-wasm32-webgpu` passes in
      headless Chromium.
- [ ] `scripts/publish-cumbly.sh local` publishes
      `0.202612.1-<mln-rs time>-cumbly-<mln-rs sha>-ffi-<ffi sha>` into Maven
      Local, with the new mln-rs time and sha.
- [ ] `sync.sh --engine <ref> --branch <name>` on a clean tree creates the
      branch, moves the submodule to that ref and prints the mln-rs commits
      between the two pins, with breaking, header, web and WebGPU commits
      flagged.
- [ ] A plain `sync.sh` run with nothing to merge prints how many commits mln-rs
      `main` has beyond the pin and the flagged ones.
- [ ] `SKILL.md` describes the engine mode, the mln-rs report and the new
      submodule conflict rule (keep the descendant pin, ask when neither
      descends).
- [ ] `CLAUDE.md`, `AGENTS.md`, the two docs pages and the `web-native-engineer`
      agent name the new mln-rs paths (`ffi/c`).
- [ ] The PR lists, under "Not verified", every hand-written file of the other
      bindings that still calls the removed API.

## Implementation

Pin: mln-rs `3f1dd02` (main, 2026-12-03), from `8bff004`. It holds #1291, #1295
and #1296.

- **upstream-sync**: `sync.sh --engine <ref> [--branch <name>]` bumps the pin
  and commits. `sync.sh --report [<ref>]` prints the mln-rs report with no side
  effect. Every run prints the report. `SKILL.md` has the engine mode and the
  pin conflict rule: compare the two pins, keep the descendant, ask when they
  diverge. The bump commit came from the engine mode.
- **Crate move**: `cmake/mln_ffi_mln_rs.cmake`, `cmake/mln_ffi_web.cmake`,
  `bindings/typescript/native/web.cmake`, `.mise/tasks/sync-c-headers`,
  `tools/release/sbom.py` and the web `Cargo.toml` point at `ffi/c` and
  `ffi/runtime`. The dependency globs add `ffi/`. The web `Cargo.lock` was
  regenerated.
- **bindgen**:
  - `model.without_native_only` drops `native_only` declarations before
    validation. A kept declaration that uses one fails with a diagnostic.
  - `required=true` is accepted on a union tag.
  - A handle field of a record is optional unless it says `required=true`, as
    the mln-rs C guide defines. `RuntimeOptions.registry` is optional in Kotlin
    (`RegistryHandle? = null`) and Swift. The mln-rs header stays unchanged.
  - New flag `--language` (repeatable), so one can regenerate only some
    languages.
  - Kotlin writes a handle field as 64 bits. It wrote an address before, which
    is 32 bits on wasm32 and cut the handle.
  - The TypeScript generator imports the type of a handle field.
- **Kotlin runtime**: `argument(owner, state)` moved from `NativeCall` to
  `NativeArena`, because the generated codec of a record with a handle field
  calls it.
- **Regenerated**: kotlin, typescript, swift, zig. Dart, dotnet, go, gobject and
  python keep their old generated files. Their emitters can't lower a handle
  field in a record (`mln_runtime_options.registry`).
- **Kotlin tests**: the custom source test is now
  `aPluginSourceAnswersThroughTheRegistryTheRuntimeUses`, built on
  `registerSourceType`. The `custom-source` snippet region in `Network.kt` and
  `NetworkTest.java` shows the registry. The old check that a borrowed map
  refuses `dispose()` is gone: plugin source callbacks don't borrow the map.
- **check-exports**: unchanged. The wasm exports the `native_only` functions
  too.
- **Docs**: `AGENTS.md`, `CLAUDE.md`, `overview.mdx`, `guidelines.mdx` and the
  `web-native-engineer` agent name `ffi/c` and `crates/backends/webgpu`.

Known gaps, left for upstream's own bump:

- The dart, dotnet, go, gobject and python generated files are stale. Their
  hand-written tests, and every other binding's `network` snippet, still call
  the removed custom layer and source API.
  `docs/src/content/docs/guides/network.mdx` still describes it.
- TypeScript reads `registry` as a bigint in the addon C. Passing a
  `RegistryHandle` there fails at runtime. Omitting it works.
- `bindings:test-generator`: 171 tests, 2 fail. The Go emitter fails on
  `mln_registry`. `test_python_sys` fails because the Python sys crate is stale.
- Gradle needs Java 25: `JAVA_HOME` of mise's `zulu-25`.

## Review

### validation (2026-12-03)

Verifier, with the `mln-web:web-native-engineer` specialist reviewer. Lenses:
style, elegance, structure, correctness, web. Verdict: clean after one autofix
round. 7 findings fixed, none withdrawn or disputed.

- 🔴 Swift wrote `GpuDeviceHandle??` for a nullable handle parameter: fixed in
  `swift_operations.py`. Compiling Swift then showed that a handle field of a
  record used a missing `nativeValue()`: fixed in `swift_dynamic_values.py`,
  which now encodes it with `arena.use(x.handle)`.
  `swift build --target MaplibreNativeFFI` passes.
- 🟡 `sync.sh`: a failed GitHub path query now warns that the counts are a
  minimum, and the report gives no verdict.
- 🟡 `sync.sh`: `--finish`, `--engine` and `--report` exclude each other.
- 🟡 `NetworkTest.java`: `network()` no longer takes an unused `map`.
- 🟡 `RenderSessionTest.kt`: dropped an `isClosed` assertion that could never
  fail.
- 🟡 `NativeArena.kt`: member order follows the file.
- 🟡 `cmake/mln_ffi_mln_rs.cmake`: header comment re-wrapped.

Tools: `hk check --all` shows 27 errors, none in a file of this diff. The
TypeScript tests on the removed custom source API are on the known-broken list.
The docs type errors come from `//docs:install`, which failed on a sigstore
network error.

Accepted by the user: the criterion "`bindings:test-generator` passes" is not
met. 2 of 171 tests fail (Go emitter on `mln_registry`, stale Python sys crate),
because only four languages are regenerated.

## Verification

Manual validation: not run by agent.

- `bindings:generate -- --language kotlin --language typescript --language swift --language zig`
  run twice leaves no diff.
- `mise -E web run build web-wasm32-webgpu` passes, `check-exports` included
  (369 symbols).
- `mise -E web run //bindings/kotlin:test:web web-wasm32-webgpu`: wasmJs 60/60,
  js 60/60, headless Chromium.
- `:bindings:kotlin:jvmTestClasses` compiles. The JVM tests were not run.
- `scripts/publish-cumbly.sh local` published
  `0.202612.1-1796299183-cumbly-3f1dd02-ffi-40a9077-dirty` (dirty tree before
  the commit).
- `sync.sh --engine 3f1dd02 --branch feature/CUM-123-bump-mln-rs-plugin-sdk`
  committed the bump on the branch. `sync.sh --report` printed 53 commits: 3
  breaking, 8 C headers, 5 web, 2 WebGPU.
- Not run: Swift and Zig compiles, and text shaping through the lazy `import()`
  of the shaper in a bundled Kotlin/Wasm app.

## Feedback
