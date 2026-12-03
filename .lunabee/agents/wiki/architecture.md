# Architecture

How repo fits together. Source of truth: `AGENTS.md`,
`docs/src/content/docs/development/overview.mdx`. This page = map.

## Layers

1. **Engine: mln-rs** (`third_party/mln-rs`, submodule). Rust port of MapLibre
   Native. `ffi/c` crate defines + implements C API (headers in `ffi/c/include`;
   `crates/mln_c` before mln-rs#1307). Preset build runs Cargo on it into
   `build/cargo`. Never edit here: change mln-rs, then bump pin.
2. **C headers copy** (`include/`). `mise run sync-c-headers` refreshes from
   mln-rs. Preset configure fails while two differ.
3. **Generator** (`tools/bindgen/`, Python). Reads C headers (`frontend.py`,
   `compiler.py`, `semantic.py`, `model.py`), writes each language's native
   declarations + public API via `emitters/<lang>*.py`. Run:
   `mise run bindings:generate`. `bindings/generated-files.json` lists outputs.
   Never hand-edit generated files. Subset:
   `-- --language kotlin --language typescript …` (others keep their files).
   Skips `native_only` declarations (plugin layer SDK). Handle field of a
   record = optional unless `required=true`.
4. **Bindings** (`bindings/<lang>/`): dart, dotnet, go, gobject, kotlin, python,
   swift, typescript, zig. Each = generated code + handwritten runtime. Low
   level, mirrors C API + other bindings.
5. **Examples** (`examples/`): browser, compose, swiftui, react-native, sdl,
   gtk, wpf, arkui.
6. **Docs site** (`docs/`, Astro/Starlight). Guides, per-language API reference,
   support matrix.

## Build model

- Everything runs via **mise** (`.config/mise*.toml`, per-binding `mise.toml`,
  `.mise/tasks/`). `mise tasks --all` lists tasks.
- **Presets** in `CMakePresets.json` name target (`macos-arm64`,
  `linux-gnu-x64`, `web-wasm32-webgpu`…). `mise run build [preset]` builds +
  installs native lib under `build/<preset>/install`.
- `mise run //bindings/<lang>:test [preset] [backend]` builds + tests one
  binding against that install.
- Env overlays: `mise -E web`, `-E android`, `-E ohos`, `-E msvc` bring target
  tools.
- `mise run check` / `mise run fix`: hk linters (`.config/hk.pkl`), also
  pre-commit hook.

## Tests

mln-rs tests native behavior (ABI suite `tools/c-abi-test`). Binding suite tests
only what binding adds: runtime, generated code, platform integration
(`AGENTS.md` → _Tests_). `tools/lint/check-test-hygiene.py` enforces hygiene
with per-file baseline that only shrinks.

Related: [[web-stack]], [[cumbly-fork]].
