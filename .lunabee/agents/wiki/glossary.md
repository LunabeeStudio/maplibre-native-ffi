# Glossary

One word per thing, same word everywhere: UI, code, tasks, PRs, wiki. For whole
team — agents read it too.

## Rules

- **One thing, one term.** Thing listed → use its term. Never a word from its
  `Never` column.
- **Code** = its name in source. New type, file or variable for it → that name.
  Existing code named otherwise → not renamed unasked.
- **Means** = one line, ≤ 12 words. More → link a wiki page.
- **New thing** → add a row. Agents propose rows, write them only on a yes.
- Short list: what users see or team argues about. Not a dictionary.

## Concepts

Product objects and notions users see: entities, states, roles, plans.

| Term            | Never                          | Code                            | Means                                                 |
| --------------- | ------------------------------ | ------------------------------- | ----------------------------------------------------- |
| Engine          | renderer core, MapLibre Native | `third_party/mln-rs`            | mln-rs, the Rust port implementing the C API          |
| Preset          | target, config                 | `CMakePresets.json`             | named build target: platform, arch, backend set       |
| Backend         | renderer, graphics API         | preset arg (`webgpu`, `metal`…) | GPU API the engine draws with                         |
| Binding         | wrapper, SDK                   | `bindings/<lang>/`              | generated code + handwritten runtime for one language |
| Runtime         | native lib, AAR                | `bindings/kotlin/runtimes/*`    | artifact carrying the engine for a binding            |
| Browser package | wasm build, web lib            | `share/maplibre-native-c/web`   | mln-rs's wasm-bindgen module for a web preset         |
| Sync            | rebase, upstream merge         | `sync/<tag>`                    | merging an upstream release tag into `cumbly`         |
| Track layer     | ribbon, 3D line layer          | `studio.lunabee.track`          | plugin layer drawing a flight track at altitude       |
| Glider          | cursor, puck, marker           | `glider-*`                      | disc showing the replay position on the track         |
