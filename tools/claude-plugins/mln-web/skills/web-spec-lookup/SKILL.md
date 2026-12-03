---
name: web-spec-lookup
description:
  Looks up the browser stack's facts in its pinned tools and official sources
  instead of recall - the WebGPU and WGSL specs, webgpu.h, emdawnwebgpu,
  Emscripten's ChangeLog and settings, wgpu and wasm-bindgen changelogs,
  Kotlin/Wasm JS interop, and browser Wasm feature support - and prints the
  versions this checkout pins. Use before writing or reviewing any WebGPU, WGSL,
  webgpu.h, Emscripten flag, wgpu, wasm-bindgen or Kotlin/Wasm interop code that
  is not already used nearby, and whenever a version or browser support question
  comes up.
---

# Web spec lookup

`${CLAUDE_SKILL_DIR}/scripts/web-lookup.sh` answers from evidence. Run it from
the maplibre-native-ffi checkout (`MLN_FFI_REPO` points elsewhere).

```bash
web-lookup.sh versions                    # what this checkout pins, and where the pinned sources are
web-lookup.sh sources                     # the searchable sources and their URLs
web-lookup.sh webgpu-h 'RequestAdapterCallbackInfo' 4
web-lookup.sh emscripten-settings 'PTHREAD_POOL_SIZE'
web-lookup.sh wgsl --path                 # the cached file, to read a whole section
```

## Which source settles what

| Question                                                                        | Source, in order                                                                                |
| ------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------- |
| A webgpu.h name, struct field, callback shape (C++ engine era)                  | The pinned `webgpu.h` that `versions` prints, then `webgpu-h` (upstream main, may be newer)     |
| What the browser really does for a webgpu.h call                                | The pinned `library_webgpu.js` that `versions` prints                                           |
| A WebGPU API rule, limit, validation error                                      | `webgpu` (spec source, Bikeshed); cite `https://gpuweb.github.io/gpuweb/#<anchor>`              |
| A WGSL rule (uniformity, layout, alignment)                                     | `wgsl`; cite `https://gpuweb.github.io/gpuweb/wgsl/#<anchor>`                                   |
| An Emscripten `-s` setting, its default, whether it was removed                 | `emscripten-settings`, then `emscripten-changelog`                                              |
| emdawnwebgpu usage and limits                                                   | `emdawnwebgpu`, then the pinned port and package                                                |
| A wgpu or wasm-bindgen API change (mln-rs era)                                  | The pinned crate source that `versions` prints, then `wgpu-changelog`, `wasm-bindgen-changelog` |
| What crosses the Kotlin/Wasm boundary, `js()` rules                             | `kotlin-wasm-interop`                                                                           |
| Whether a browser supports a Wasm feature (threads, JSPI, exceptions, memory64) | `wasm-features`; WebGPU support: <https://github.com/gpuweb/gpuweb/wiki/Implementation-Status>  |

A name that neither the pinned source nor the official source has does not
exist. Say which source and version a fact came from. When the pinned version
and upstream main differ, the pinned one is what runs.

## Facts models get wrong (checked 2026-12)

- webgpu.h: strings are `WGPUStringView` (`WGPU_STRLEN` = NUL-terminated; output
  strings are not NUL-terminated). Async calls take a `*CallbackInfo` (mode,
  `userdata1`, `userdata2`) and return a `WGPUFuture`; initialise it with its
  `*_INIT` macro, as mode 0 with a callback is invalid. Device-lost and
  uncaptured-error callbacks go in `WGPUDeviceDescriptor`. Every callback can
  get a `CallbackCancelled` status.
- emdawnwebgpu replaced `-sUSE_WEBGPU` (removed in Emscripten 4.0.18):
  `--use-port=emdawnwebgpu` at compile and link. `wgpuSurfacePresent` aborts
  there: the browser presents when control returns to the event loop. A timed
  `wgpuInstanceWaitAny` needs ASYNCIFY or JSPI; without them use
  `AllowSpontaneous` or `AllowProcessEvents`.
- Emscripten 6: `-pthread`, not `-sUSE_PTHREADS`; `-m64`, not `-sMEMORY64`.
  `HEAP*` views are not exported by default (4.0.7+). With
  `ALLOW_MEMORY_GROWTH`, a cached heap view goes stale when the heap grows.
- Threads need a cross-origin isolated page (COOP `same-origin`, COEP
  `require-corp` or `credentialless`), and then every cross-origin tile, glyph
  and sprite response needs CORS or CORP.
- WebGPU: one device per adapter; a second `requestDevice` rejects. Requesting a
  limit above the adapter's rejects. `textureSample` in non-uniform control flow
  does not compile. WGSL uniform arrays need a 16-byte stride unless
  `uniform_buffer_standard_layout` is available.
- Kotlin/Wasm: `js("…")` takes a literal and must be the whole body of a
  top-level function with an explicit return type. Boundary types are
  primitives, `String`, function types, `JsAny` and its subtypes, and
  `JsReference`; no `dynamic`. JS interop is outside Kotlin/Wasm's Stable
  status.
