# Web stack

Browser build `cumbly` ships to Cumbly web map. Specialist agent:
`mln-web:web-native-engineer`.

## Engine in the browser

- Presets `web-wasm32-webgpu` (Cumbly's) and `web-wasm32-webgl`: one backend
  each, so page downloads only what it draws with.
- Output: mln-rs's wasm-bindgen package for `wasm32-unknown-unknown`, wgpu on
  browser WebGPU, built by mln-rs's `c-web:build` task.
- `mise -E web run build web-wasm32-webgpu` installs it under
  `build/web-wasm32-webgpu/install/share/maplibre-native-c/web`.
- Runs on thread that loads it. No own threads, no cross-origin isolation.
  Starts Web Workers for tile work.

## Kotlin binding (Cumbly's consumer)

- `bindings/kotlin/`: Kotlin Multiplatform. Browser source sets: `webMain`,
  `jsMain`, `wasmJsMain`, tests in `webTest`.
- `bindings/kotlin/runtimes/webgpu` (and `webgl`): runtime artifact carrying
  browser package, published as
  `org.maplibre.nativeffi:maplibre-native-ffi-runtime-webgpu`.
- Test: `mise -E web run //bindings/kotlin:test:web web-wasm32-webgpu` runs
  Kotlin/JS and Kotlin/Wasm suites in headless Chromium (Karma,
  `karma.config.d/`).

## TypeScript browser module

- `bindings/typescript/web/`: compiles binding's Node-API C with library into
  own browser module, over Node-API implemented in Rust.
- Test: `mise -E web run //bindings/typescript:test web-wasm32-webgpu` (headless
  Chromium).
- `examples/browser` loads these modules. Is docs site's live demo.

## Publishing

`scripts/publish-cumbly.sh` builds preset and publishes `wasmJs` and `js`
targets of binding and WebGPU runtime: see [[cumbly-fork]].

Related: [[architecture]].
