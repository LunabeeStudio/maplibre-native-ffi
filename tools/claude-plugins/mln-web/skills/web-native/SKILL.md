---
name: web-native
description:
  Map, rules and proof steps for the browser stack of maplibre-native-ffi
  (branch cumbly), which ships the Cumbly web map as a Kotlin/Wasm package on
  WebGPU. Load before changing, reviewing or debugging the web presets
  (web-wasm32-webgpu, Emscripten or wasm-bindgen builds, link flags, the
  .wasm/.mjs package), WebGPU or WGSL, the browser thread and run-loop model,
  the Kotlin/Wasm and Kotlin/JS binding (src/webMain, src/wasmJsMain) and its
  runtimes, the TypeScript browser module, the browser test suites or
  scripts/publish-cumbly.sh, and when the web map renders wrong, hangs or loses
  its WebGPU device in a browser.
---

# Web native

A browser change is done when the narrowest browser suite that covers it passes
in headless Chromium with WebGPU, with no uncaptured WebGPU error and no device
loss in its log, and, for a rendering change, the frame is right. Paths are
relative to the maplibre-native-ffi root (`MLN_FFI_REPO` when it is elsewhere).
Read `docs/src/content/docs/development/guidelines.mdx` before you change the C
API or a binding's API.

Browser code that compiles is routinely wrong: webgpu.h, Emscripten, wgpu and
Kotlin/Wasm interop all changed shape in the last two years, and recall mixes
their versions. What runs is the pinned source, then the official source
(`web-spec-lookup` for both), then the browser suites, then the page's console.
A name none of them has does not exist.

## Where to look

| You need                                                                                                          | Read                                                                |
| ----------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------- |
| Which engine this checkout runs                                                                                   | `git config -f .gitmodules --get-regexp path` (below)               |
| Where presets, the WebGPU backend, threads, Kotlin targets and test tasks live (mln-rs, current)                  | `references/mln-rs-map.md`                                          |
| The same for an old commit or a published `cumbly-web-0.202611.0-*` (C++ engine, Emscripten)                      | `references/cpp-era-map.md`                                         |
| A WebGPU/WGSL rule, a webgpu.h or Emscripten name, a wgpu or wasm-bindgen change, `js()` interop, pinned versions | the `web-spec-lookup` skill, including its "Facts models get wrong" |
| Repo rules: binding priorities, what to test where, Rubberstamp                                                   | `AGENTS.md` (already loaded through `CLAUDE.md`)                    |
| Publishing to Cumbly                                                                                              | the `cumbly` section of `CLAUDE.md`                                 |

## Which engine is pinned

- `third_party/mln-rs` (`cumbly` from `v0.202612.1`, current):
  [mln-rs](https://github.com/maplibre/mln-rs), MapLibre Native's Rust port.
  `ffi/c` there defines and implements the C API; `include/` copies its headers
  (`mise run sync-c-headers`).
- `third_party/maplibre-native` (C++ era, up to `v0.202611.0`).

A change to the engine is made in the engine's repository, never in the
submodule's worktree: `mise run`, `mise exec` and the commit hooks reset it.

## Rules that bite here

Facts about the APIs themselves (presentation, stale heap views, cross-origin
isolation, WGSL layout, `js()` rules) are in `web-spec-lookup`. These are this
repo's:

- **Main thread.** mln-rs never blocks the thread that loads it: await
  completions, they arrive in later tasks. In the C++ era a blocking call on the
  browser main thread deadlocks (a pthread from an empty pool waits for the main
  thread to yield): the library returns `MLN_STATUS_WRONG_THREAD` or detaches
  instead. Keep it that way.
- **Heap.** JS reads the Wasm heap through `mlnKwHeap` (C++ era) or the
  package's accessor, never a view cached at startup.
- **WebGPU objects belong to the JS realm that made them.** No device shared
  across workers.
- **Device loss** is an event to handle, not a crash. Headless Chromium loses
  every WebGPU device on a page once a WebGPU canvas renders, so canvas tests
  run alone (`CanvasSurfaceTest`).
- **Safari** has no JSPI (Safari 26): no JSPI or ASYNCIFY in the shipped
  library.
- **Generated files** (`bindings/generated-files.json`) come from
  `tools/bindgen`: change the generator or the header, then
  `mise run bindings:generate`, never the output.

## Prove it

- Kotlin/JS and Kotlin/Wasm:
  `mise -E web run //bindings/kotlin:test:web web-wasm32-webgpu`. TypeScript:
  `mise -E web run //bindings/typescript:test web-wasm32-webgpu`. Engine:
  `mise run web:check` in mln-rs compares the browser build with native renders.
  C++-era commands are in `references/cpp-era-map.md`.
- When a suite cannot show it, read the browser console (uncaptured WebGPU
  errors, device lost, aborts) on the live demo in `examples/browser`.
- Rubberstamp's `web` CI unit runs the browser suites, but it does not trigger
  on `bindings/kotlin/runtimes/**` or `scripts/run-browser-test.mjs`: say so
  when a change touches only those.
- For anything Cumbly sees, `scripts/publish-cumbly.sh local` publishes to Maven
  Local: name the version it printed. Never run
  `scripts/publish-cumbly.sh artifactory` unless the user asked.

Report what you ran and what it printed. If a step could not run (no SDK, no
browser with WebGPU), say which one and what remains unverified.
