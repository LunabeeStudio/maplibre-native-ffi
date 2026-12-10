# mln-rs map (`third_party/mln-rs`, the current engine)

Paths are relative to the maplibre-native-ffi root. Read
`third_party/mln-rs/AGENTS.md` and `ffi/c/README.md` there before you touch
mln-rs or the C API.

| Area    | Where                                                                                                                                                                                                                                                                                                                  |
| ------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Presets | `web-wasm32-webgpu`, `web-wasm32-webgl`: a wasm-bindgen package for `wasm32-unknown-unknown`, built by mln-rs's `c-web:build` task (`cmake/mln_ffi_web.cmake`), installed under `share/maplibre-native-c/web`. Tools: `mise -E web` (`.config/mise.web.toml`: wasm-bindgen must equal mln-rs's `Cargo.lock`, binaryen) |
| WebGPU  | wgpu with its `webgpu` feature (the browser's `navigator.gpu`), backend `crates/backends/webgpu/` in mln-rs                                                                                                                                                                                                            |
| Threads | None of its own: the module runs on the thread that loads it, never blocks it, needs no cross-origin isolation, and starts Web Workers for tile work. Completions arrive in later tasks                                                                                                                                |
| Kotlin  | `js` (ES modules) and `wasmJs` targets sharing `src/webMain`; `src/webTest`; the runtime package `runtimes/common/src/webMain/resources`                                                                                                                                                                               |
| Tests   | `mise -E web run //bindings/kotlin:test:web <preset>` (Kotlin/JS and Kotlin/Wasm), `mise -E web run //bindings/typescript:test <preset>`; in mln-rs: `mise run web:check` compares the browser build with native renders                                                                                               |
