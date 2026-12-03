---
issue: CUM-124
phase: review
type: feature
wiki: web-stack, cumbly-fork, glossary, track-layer (new)
note:
  Blocked by CUM-123 (mln-rs pin with the plugin SDK). CUM-118 (Cumbly) is
  blocked by this ticket. Sprint full-web-app; this repository has no sprint
  branch, so the branch forks from cumbly. Rebase onto cumbly once CUM-123 is
  merged, before coding.
created: 2026-12-03
---

## Context / Decisions

Source: CUM-122 grill (card description) and CUM-124 grill, 2026-12-03.

### Why

- CUM-118 (Cumbly) needs the web replay to draw the flight track as a 3D line at
  the flight's altitude, with the glider on it, when the map is tilted. Today
  the web track lies on the relief.
- Android draws it with the fork's native `TrackLayer` (maplibre-native, Vulkan
  only). iOS has its own Metal copy in the app.
- mln-rs removed raw custom layers. Its replacement is the plugin layer SDK
  (`mln_plugin`), which CUM-123 brings into `cumbly`.

### Decided before this grill (CUM-122)

- The layer is a Rust layer plugin on `mln_plugin`, built like upstream's
  `org.maplibre.location-puck`. Its type is `studio.lunabee.track`.
- It lives in this repository. mln-rs stays an untouched upstream submodule.
- Cumbly drives it through the style API only: `addStyleLayerJson`, then
  `setStyleLayerProperty`.

### What the SDK allows (read from mln-rs `61f1f93`)

- No raw GPU access on WebGPU (`Draws::lend` is unsupported there,
  maplibre/mln-rs#263). The layer draws with the SDK's mesh, program and draw
  group API, with WGSL shaders.
- Property types are Float, Bool, Color, Vec2, LatLng, Rotation, String and
  Enum. There is no array or binary type, and no 3D position type.
- A sourceless layer (`LayerInput::Frame`) cannot read a style source.
- A mesh index is `u16`: one mesh holds at most 65 535 vertices.
- The default registry (null handle) is hard-wired to the built-ins and
  location-puck. Nothing lets another crate add to it.
- `mln-rs-c`, `mln-rs-plugin-c` and `mln-rs-render-test` are not published. They
  are path dependencies into `third_party/mln-rs`.

### Decisions

**Registration: the package exports its registry.**

- The cdylib exports one wasm-bindgen function, `mlnCumblyRegistry()`. It builds
  a registry with the built-ins and the track layer through
  `mln_plugin_c::RegistryBuilder` (the C ABI inside the same wasm module), and
  returns its `mln_registry` handle. It builds the registry once per wasm
  instance (changed in brick 5: it builds a new registry on every call, because
  the C API has no registry retain, so the caller owns the only reference).
- The package ships its own `tile_worker.js`: upstream's script, with that
  handle passed to `mlnWebServeTileWorker(port, registry)`. A tile worker is a
  separate wasm instance and must know the same layer types.
- Cumbly passes the handle in the runtime options (`registry`) when it creates
  the runtime. A small fork-only Kotlin helper in the WebGPU runtime artifact
  returns it in the binding's own type (changed in brick 5: the helper,
  `cumblyRegistry()`, sits in the binding's web source set, because
  `runtimes/webgpu` has no dependency on the binding).
- Rejected: registering from Kotlin (`plugin_layer.h` is `native_only`, the
  Kotlin binding skips it), and patching mln-rs's default registry (the pin
  stays an upstream commit).

**Relief: a real depth test.**

- The line and the glider draw with `DepthMode::Volume { write: false }`: tested
  per pixel against the relief, never written. This is Android's state
  (`LessOrEqual`, no depth write).
- The depth test is on only when the frame has terrain, as on Android.
- No upstream plugin uses `Volume`. The first thing coded is a render test with
  a hill that proves it.
- If the engine does not deliver it, the ticket stops `BLOCKED` with an upstream
  mln-rs issue. The implementer does not fall back to location-puck's per-vertex
  `ground_visibility` fade on its own.

**The track: one string property, `track-points`.**

- Base64 of little-endian 24-byte records, no header. Point count = bytes / 24.

  | Offset | Type | Field                            |
  | ------ | ---- | -------------------------------- |
  | 0      | f64  | longitude, degrees               |
  | 8      | f64  | latitude, degrees                |
  | 16     | f32  | altitude, metres above sea level |
  | 20     | u8   | red                              |
  | 21     | u8   | green                            |
  | 22     | u8   | blue                             |
  | 23     | u8   | alpha                            |

- This is the data Android's `setTrack(double[], int[])` takes. The plugin
  projects to Web Mercator in doubles and subtracts the first point, like the
  native layer.
- An empty string means no track. A string that is not valid base64, or whose
  length is not a multiple of 24 bytes, draws no line and logs one error.
- The caller filters points without altitude (NaN), as on Android.
- The plugin parses the string only when it changes, not every frame.
- Rejected: a JSON array in a string (2 to 3 times larger, escaping), and
  pre-projected f32 offsets (moves the projection into Cumbly).

**Properties: Android's setters, plus the fade.** All are constant paint
properties. `<name>-transition` comes from the engine.

| Property                | Type   | Default   | Meaning                                          |
| ----------------------- | ------ | --------- | ------------------------------------------------ |
| `track-points`          | String | `""`      | the packed points                                |
| `track-visible`         | Bool   | `true`    | shows the line; the glider does not depend on it |
| `track-width`           | Float  | `3`       | line width, CSS px                               |
| `track-altitude-scale`  | Float  | `1`       | altitude factor; `0` lays everything at z = 0    |
| `track-progress`        | Float  | `1`       | flown fraction of the line's length, 0 to 1      |
| `track-unflown-opacity` | Float  | `0.4`     | alpha factor of the line past the progress       |
| `glider-visible`        | Bool   | `false`   | shows the glider                                 |
| `glider-position`       | LatLng | `[0, 0]`  | `[lng, lat]`                                     |
| `glider-altitude`       | Float  | `0`       | metres, multiplied by `track-altitude-scale`     |
| `glider-diameter`       | Float  | `12`      | fill diameter, CSS px                            |
| `glider-outline-width`  | Float  | `2`       | outline width outside the fill, CSS px           |
| `glider-color`          | Color  | `#FFFFFF` | fill colour                                      |
| `glider-outline-color`  | Color  | `#13355E` | outline colour                                   |

- Rejected: a glider placed by the plugin at `track-progress` (replay runs on
  time, progress is a length), and constants instead of style properties (a look
  change would need a new package).

**What it draws: what Android's `TrackLayer` draws.**

- Line: one screen-space strip over all points, 2 vertices per point. Mitre
  joins with the mitre floored at 0.4, butt ends. Edges are feathered with
  `fwidth`. The colour is the point's colour with the "tube" light of the native
  shader (`track_layer_vulkan.cpp`, fragment shader). Blending is premultiplied.
- Fade: each vertex carries its fraction of the line's length (running Web
  Mercator length over the total, computed by the plugin). A pixel whose
  fraction is above `track-progress` gets its alpha multiplied by
  `track-unflown-opacity`. The cut is per pixel, as on iOS, not per vertex.
- Glider: a flat disc drawn after the line, in screen space, with its outline
  outside the fill. It has its own origin, so it does not jitter. It is depth
  tested like the line and hidden when behind the camera.
- Sizes are CSS px: the plugin multiplies them by the frame's pixel ratio.
- Tracks longer than one mesh are cut into several meshes that share their
  joining point, so the line has no gap.

**Out of scope.**

- Globe projection: the layer draws nothing under it. Cumbly's map is Mercator.
- MSL and GLSL shaders, hit testing, the wind particles (Android's second
  `TrackLayer` use), a ground shadow or drop line.
- `examples/browser`: an upstream TypeScript page, not our Kotlin package.
- Cumbly itself: CUM-118 moves the `maplibreWeb` pin, passes the registry and
  adds the layer.

**Proof without Cumbly.**

- Render tests of the plugin crate with mln-rs's harness
  (`render_test::crate_tests_pass`, headless WebGPU, one `style.json` and
  `expected.png` per case).
- One Kotlin/Wasm test in headless Chromium that goes through the real package:
  registry export, tile worker script, style API.

**Publish.**

- The PR proves `scripts/publish-cumbly.sh local` only.
- `publish-cumbly.sh artifactory` refuses a HEAD that is not on `origin/cumbly`.
  It runs after the squash merge, at the close step, on the user's yes. The
  published version is then written as a comment on CUM-118.

**Registry handle in Kotlin (decided 2026-12-03, after brick 5 blocked).**

- The Kotlin generator (`tools/bindgen`) gives `RegistryHandle` a public
  function that adopts a raw handle created outside Kotlin. The binding is
  regenerated. A host that builds its registry outside Kotlin needs it, so the
  change is a candidate for upstream.
- `runtime.mjs` forwards `mlnCumblyRegistry` to Kotlin.
- Rejected: friend-paths from `runtimes/webgpu` to the binding (unofficial flag
  for klib targets, the test could not cover the helper), and a change in the
  mln-rs fork.

### Note for CUM-118

- Cumbly's web map keeps the relief on at every pitch. With relief on,
  `track-altitude-scale: 0` puts the line and the glider at sea level, under the
  ground, and the depth test hides them. On web the flat map should keep the
  scale at 1 (seen from above, altitude does not move the glider), or use its
  own flat layers.

### Where it lives

A fork-only Cargo workspace, outside upstream's root workspace:

```
cumbly/
  Cargo.toml              workspace; profile.release = mln-rs's
  Cargo.lock
  track-layer/            crate cumbly-track-layer
    Cargo.toml            deps: mln_plugin (path), bytemuck, glam
    src/                  lib.rs layer.rs points.rs program.rs wgsl.rs
    tests/render_tests.rs
    render-tests/         manifest.json, tests/<case>/style.json + expected.png
  web-package/            crate cumbly-web-package, cdylib `maplibre_native_c`
    Cargo.toml            deps: mln-rs-c, mln-rs-plugin-c, cumbly-track-layer
    src/lib.rs            mlnCumblyRegistry()
    tile_worker.js        upstream's script + the registry handle
scripts/cumbly-web-build.sh
```

- The plugin crate depends on `mln_plugin` only at run time, like location-puck,
  and forbids unsafe code. `points.rs` (decoding, projection, fractions, mesh
  cuts) has unit tests.
- The cdylib keeps the lib name `maplibre_native_c`, so the package's file names
  and the Kotlin loader do not change. It follows the pattern of
  `bindings/typescript/web/Cargo.toml` (path dependencies into the submodule,
  the `wasm-bindgen` version mln-rs locks).
- `cmake/mln_ffi_web.cmake` (upstream file) gets one small change: the `webgpu`
  web preset runs `scripts/cumbly-web-build.sh` instead of mln-rs's
  `c-web/build`, and its dependency globs also watch `cumbly/`. The script
  sources mln-rs's `tools/web-build.sh` and uses its `web_bind`, so the package
  is bound and optimised the way upstream does it. The `webgl` preset is not
  touched.
- Kotlin: the helper that returns the registry sits in
  `bindings/kotlin/runtimes/webgpu`, in a new file (changed in brick 5: in
  `bindings/kotlin/src/webMain/…/CumblyRegistry.web.kt`, since the runtime
  module cannot see the binding's `RegistryHandle`). The browser test sits in
  `bindings/kotlin/src/webTest/…/browser/` (changed in brick 5: in
  `bindings/kotlin/src/webgpuTest/`, added only for the WebGPU build).
- Docs: `CLAUDE.md` (the `cumbly` section), wiki `web-stack` and `cumbly-fork`,
  and a new wiki page `track-layer` with the property table and the packed
  format.

Glossary: + `Track layer` | never: ribbon, 3D line layer | code
`studio.lunabee.track` | plugin layer drawing a flight track at altitude

Glossary: + `Glider` | never: cursor, puck, marker | code `glider-*` | disc
showing the replay position on the track

### To verify while coding

- `DepthMode::Volume` from a plugin tests against the relief on WebGPU (first
  render test). Also which `terrain_mode` and `is_volume` the descriptor needs:
  `is_volume` changes how layers above are tested and routed.
- The `#[no_mangle]` `mln_*` functions and the wasm-bindgen exports of the
  `mln-rs-c` rlib are exported by our cdylib. `tools/lint/check-exports.py`
  checks the `mln_*` ones.
- The regenerated Kotlin binding (after CUM-123) exposes a registry handle and
  the `registry` field of the runtime options. If it does not, stop and ask.
- The Kotlin runtime artifact ships our `tile_worker.js`, and the engine's
  `index.js` still finds it by relative URL.
- Cost of setting one paint property per frame while `track-points` holds a
  large string: the engine copies the layer's property values on write. If a
  replay frame becomes measurably slower with a 10 000-point track, stop and
  ask.
- The license notices and the SBOM of the package (`cargo-about`,
  `tools/release/sbom.py`) cover the new crates and their dependencies.

## Acceptance criteria

- [ ] `cargo test -p cumbly-track-layer` (in `cumbly/`) passes: unit tests of
      the decoding and the render tests below, on headless WebGPU.
- [ ] Render test, flat map, no relief: the track is drawn 3 px wide in each
      point's colour, with mitre joins.
- [ ] Render test, tilted map with relief: the track stands above the ground at
      the points' altitudes.
- [ ] Render test with a hill between the camera and the track: the part of the
      line behind the hill is cut along the ridge, pixel by pixel, and a glider
      placed behind the hill is not drawn.
- [ ] Render test with `track-progress` 0.5: the first half of the line's length
      is drawn at full colour and the rest at 40 % alpha, with the cut inside a
      segment, not on a vertex.
- [ ] Render test with `track-visible` false and `glider-visible` true: no line,
      and a white disc 12 px across with a 2 px `#13355E` outline at
      `glider-position` and `glider-altitude`.
- [ ] Render test with `track-altitude-scale` 0 and no relief: the line and the
      glider lie at z = 0.
- [ ] Render test with a 40 000-point track: the whole line is drawn, with no
      gap where the meshes meet.
- [ ] A `track-points` value that is not valid base64, or not a multiple of 24
      bytes, draws no line, logs one error and does not crash. A unit test
      covers both.
- [ ] `mise -E web run build web-wasm32-webgpu` succeeds, `check-exports`
      included, and the installed package holds `maplibre_native_c.js`,
      `maplibre_native_c_bg.wasm` and our `tile_worker.js`.
- [ ] `mise -E web run //bindings/kotlin:test:web web-wasm32-webgpu` passes,
      with a new test that: takes the registry from the package, creates a
      runtime with it, adds a `studio.lunabee.track` layer with
      `addStyleLayerJson`, sets `track-points` and the glider properties with
      `setStyleLayerProperty`, renders a frame, and reads pixels of the track's
      colour.
- [ ] In that test, adding the layer on a runtime created without the registry
      fails with an unknown layer type error.
- [ ] `mise -E web run build web-wasm32-webgl` still succeeds.
- [ ] `scripts/publish-cumbly.sh local` publishes the binding and the WebGPU
      runtime into Maven Local, and the runtime's package contains the track
      layer (the browser test above runs against the same build).
- [ ] `mise run check` passes.
- [ ] `CLAUDE.md` and the wiki describe the `cumbly/` workspace, the registry
      export, the property table and the packed format.
- [ ] After the merge: `scripts/publish-cumbly.sh artifactory` has published the
      version from the merged commit, and CUM-118 has a comment naming it.

## Implementation

### Brick 1: workspace, crate skeleton, depth test (autopilot)

- Files: `cumbly/{Cargo.toml,Cargo.lock,clippy.toml}`,
  `cumbly/track-layer/{Cargo.toml,src/{lib,layer,points,program,wgsl}.rs,tests/render_tests.rs}`,
  `cumbly/track-layer/render-tests/` (cases `static/terrain/behind-the-ridge`,
  `static/flat/mitre-joins`, DEM tiles `assets/tiles/ridge-north/`).
- Proof: `cargo test -p cumbly-track-layer` passes (15 unit tests, 1 render test
  over tile-worker codecs 0 and 2). `cargo clippy -D warnings` and
  `cargo fmt --check` pass. `hk check --all` passes except `vp-check`, which
  fails on TypeScript and docs files this task does not touch. `mise run check`
  stops at `//docs:install` on a network error.
- The engine runs a per-pixel depth test for a plugin
  `DepthMode::Volume { write: false }` draw on WebGPU: the ridge cuts the line
  along its crest. A render with `DepthMode::Off` drew the line through the
  ridge.
- Descriptor: `terrain_mode: TerrainMode::Flat`, `is_volume: true`. The depth
  test is on when `frame.info().terrain` is true, else `DepthMode::Off`.
- The engine scales ground heights by `terrain.exaggeration`, which the SDK does
  not expose. CUM-118 passes the exaggeration through `track-altitude-scale`.
- Errors are logged with `tracing::error!`, which the C plugin host forwards to
  its log callback. This adds the run-time dependency `tracing` (same version as
  mln-rs). `mln_plugin` has no logging API.
- Delegated: `mln-web:web-native-engineer` wrote the brick; the implementer
  reviewed it and re-ran the checks.
- Warnings: none.

### Brick 2: track line (autopilot)

- Files: `cumbly/track-layer/src/{points,program,wgsl,layer}.rs`; render cases
  `static/flat/{mitre-joins,progress-half,altitude-scale-0,altitude-0,track-visible-false,two-meshes}`,
  `static/terrain/{behind-the-ridge,above-the-ground}`; asset
  `assets/tiles/sea-level.terrain.png`.
- Proof: `cargo test -p cumbly-track-layer` passes (22 unit tests, 8 render
  cases over codecs 0 and 2). Clippy and fmt pass.
- The tube light and the `fwidth` feather are ported from Android's
  `track_layer_vulkan.cpp` (`LunabeeStudio/maplibre-native`, branch
  `cumbly-ffi`). The near plane is clipped in the shader, where Android
  discards.
- Render cases use pixel ratio 2. At ratio 1 the feather makes a 3 px line look
  like a hairline, as on Android.
- Tracks are cut into meshes of at most 32 767 points. Each mesh starts at the
  previous mesh's last point. Removing that shared point made a segment vanish
  in `two-meshes`, so the case catches a gap.
- `two-meshes/style.json` holds the 40 000 points inline (1.28 MB).
- Delegated: `mln-web:web-native-engineer`.
- Warnings: none.

### Brick 3: glider (autopilot)

- Files: new `cumbly/track-layer/src/{anchor,glider}.rs`; changed
  `src/{layer,program,wgsl,points,lib}.rs`; render cases
  `static/flat/{glider-only,glider-on-the-line}`,
  `static/terrain/{glider-behind-the-ridge,glider-above-the-ridge,glider-cut-by-the-crest}`,
  regenerated `static/flat/{altitude-scale-0,altitude-0}` with a glider.
- Proof: `cargo test -p cumbly-track-layer` passes (33 unit tests, 13 render
  cases over codecs 0 and 2). Clippy, fmt and dprint pass.
- The glider is a second draw in the line's group, at order 1, with its own
  small program. It draws when the track is empty or hidden.
- The engine writes a group's per-draw storage buffer with the stride of the
  first program drawn. Both programs declare a stride of 64 bytes, and a unit
  test keeps both draw blocks within it.
- The glider's edge is anti-aliased in device pixels, not with `fwidth`. The
  line keeps `fwidth`, as on Android.
- `two-meshes/style.json` stays at 40 000 points: the harness reads styles from
  files, so the points cannot be generated at test time.
- Delegated: `mln-web:web-native-engineer`.
- Warnings: none.

### Brick 4: web package (autopilot)

- Files: new `cumbly/web-package/{Cargo.toml,src/lib.rs,tile_worker.js}`,
  `scripts/cumbly-web-build.sh`; changed `cumbly/{Cargo.toml,Cargo.lock}`,
  `cmake/mln_ffi_web.cmake` (+14/-1, webgpu branch only).
- Proof: `mise -E web run build web-wasm32-webgpu` passes. `check-exports` finds
  the 369 public C API symbols. The installed package holds
  `maplibre_native_c.js` (with `mlnCumblyRegistry`), `maplibre_native_c_bg.wasm`
  and our `tile_worker.js`. `mise -E web run build web-wasm32-webgl` passes with
  the upstream `tile_worker.js`. `cargo test`, workspace clippy and fmt pass.
- `mlnCumblyRegistry()` builds the registry once per wasm instance through the
  safe `mln_plugin_c::RegistryBuilder`: built-ins, location-puck and the track
  layer. It returns the `mln_registry` handle as a BigInt.
- `use mln_c as _;` is enough for the cdylib to export every `mln_*` function
  and the wasm-bindgen exports of `mln-rs-c`.
- The build script keeps the env contract of mln-rs's `c-web/build` and writes
  `<target>/c-web/webgpu`. It reproduces `web_build`'s flags, since that
  function only builds `-p mln-rs-c`.
- SBOM and license notices are unchanged. They walk `mln-rs-c`'s graph, and the
  package adds only first-party crates and `mln-rs-plugin-c`, which mln-rs's
  notice covers.
- Delegated: `mln-web:web-native-engineer`. The two web builds were run by the
  specialist only.
- Warnings: none new.

### Brick 5: blocked (autopilot)

- Kotlin cannot turn the handle from `mlnCumblyRegistry()` into the binding's
  `RegistryHandle`. Its only factory, `RegistryHandle.wrap`, is `internal`, and
  `bindings/kotlin/runtimes/webgpu` does not depend on the binding.
- Kotlin cannot register the layer itself: `RegistryBuilderHandle` has no layer
  registration, because `plugin_layer.h` is `native_only` in the Kotlin binding.
- `bindings/kotlin/runtimes/common/src/webMain/resources/runtime.mjs` copies
  only `mln_*` and a fixed list of `mlnWeb*` exports, so Kotlin cannot call
  `mlnCumblyRegistry` today. Every option adds one line there.
- Open question: how does Kotlin adopt the package's registry handle?
  Recommended: a public adopt function for `RegistryHandle` in the Kotlin
  emitter of `tools/bindgen`. A host that builds its registry outside Kotlin is
  a real low-level need, so this is a candidate for upstream.
- Not done: Kotlin helper, browser test, `publish-cumbly.sh local`, `CLAUDE.md`.

### Brick 5: Kotlin, browser tests, publish (autopilot, option A)

- Files: `tools/bindgen/emitters/kotlin_owners.py`,
  `tests/bindgen/{test_kotlin_emitter,test_protocol_names}.py`, regenerated
  `bindings/kotlin/src/commonMain/kotlin/org/maplibre/nativeffi/RegistryHandle.kt`,
  `bindings/kotlin/runtimes/common/src/webMain/resources/runtime.mjs`,
  `bindings/kotlin/build.gradle.kts`, new
  `bindings/kotlin/src/webMain/kotlin/org/maplibre/nativeffi/CumblyRegistry.web.kt`
  and
  `bindings/kotlin/src/webgpuTest/kotlin/org/maplibre/nativeffi/browser/TrackLayerTest.kt`,
  `CLAUDE.md`, `scripts/cumbly-web-build.sh`, `cumbly/web-package/`.
- API: `RegistryHandle.adopt(handle: Long)` (generated, registry only) and
  `cumblyRegistry(): RegistryHandle` in the binding's web source set. Without
  the export, as on WebGL, `cumblyRegistry()` throws `IllegalStateException`.
- The helper sits in the binding, not in `runtimes/webgpu`. The runtime module
  has no dependency on the binding and no test setup, so a helper there could
  not be tested.
- The C API has no registry retain. `mlnCumblyRegistry()` builds a new registry
  on every call, so the caller owns the only reference. Each extra registry
  leaks about 12.6 KB in the engine. The tile worker builds one per worker.
- The browser tests run only in the WebGPU build: `build.gradle.kts` adds
  `src/webgpuTest/kotlin` when `maplibre.wasm.renderBackend` is `webgpu`.
- Fixed: the build script shared the cargo target dir with the WebGL build, so
  the WebGPU package could ship the WebGL backend. It now builds under
  `$target/cumbly`.
- Proof: `mise -E web run //bindings/kotlin:test:web web-wasm32-webgpu` passes
  (66 tests per target, 6 new in `TrackLayerTest`), the WebGL run passes (60).
  `scripts/publish-cumbly.sh local` published
  `0.202612.1-1796299183-cumbly-3f1dd02-ffi-66ba86e-dirty`; its runtime holds
  `mlnCumblyRegistry`, our `tile_worker.js` and `studio.lunabee.track`. An
  invalid `track-points` reaches the log callback.
- Pre-existing since CUM-123: `mise run bindings:generate` fails with
  `Unsupported: Go: mln_registry: missing native input conversion`, and 2
  generator tests fail. Kotlin was regenerated alone.
- Delegated: `mln-web:web-native-engineer`.
- Warnings: none new.

### Brick 6: near plane (autopilot)

- Files: `cumbly/track-layer/src/{wgsl,program,layer}.rs`; new render case
  `static/flat/behind-the-camera` (`style.json`, `expected.png`).
- A shared per-point vertex cannot cut a segment at the near plane. A point
  behind the camera between two points in front serves two segments, but the
  shader clipped it toward one neighbour only: the other segment ended at the
  wrong crossing. A segment with both points behind, each with a neighbour in
  front, became a streak between the two crossings.
- Now each segment has four vertices of its own (two at each end), and a vertex
  carries `end` (0: the segment's other end is `next`, 1: it is `previous`). The
  shader cuts the segment toward its other end where the plane crosses it, drops
  the segment when both ends are behind, and takes the neighbour beyond the end
  only for the join. A cut end gets `z = 0` exactly, so rounding cannot clip it.
  The glider already hid itself when its center is behind the plane.
- `MESH_POINTS` is 16 384 (four vertices per segment, `u16` indexes). Meshes
  still share the point where they meet. Unit tests for the vertices, indexes
  and mesh limit follow the new layout.
- Render case: pitch 80, a track whose points alternate in front of and behind
  the camera, with a lone point behind between two in front, and two points
  behind in a row (one raised to 5 600 m so its crossing falls beside the map).
  The image shows each cut line ending at the screen edge, no line across the
  map between the crossings. Checked by eye, then accepted as `expected.png`.
- Proof: `cargo test -p cumbly-track-layer` passes (38 unit tests, 14 render
  cases over codecs 0 and 2); the 13 earlier images are unchanged. Clippy
  `-D warnings` and `cargo fmt --check` pass.
  `mise -E web run build web-wasm32-webgpu` passes. `hk check --all` passes
  except `vp-check` (as before); `mise run check` stops at `npm:wrangler`
  install on a network error.
- Validation autofix: a cut end now butts (the neighbour beyond it is dropped
  from the join) and takes the colour and the fraction at the crossing, from
  `partner_color` and `partner_fraction` on each vertex. `behind-the-camera`'s
  `expected.png` was regenerated: it differs from the first image by a few
  pixels of colour only.
- Cost of one paint property per frame with a 10 000-point `track-points`
  (render-test harness, native WebGPU, continuous map, 256 px, temporary cases
  removed afterwards): 3 000 `glider-position` writes with one frame at the end
  took 138–148 ms with a 2-point track and 165–167 ms with 10 000 points, so
  about 8 µs more per write (that also holds the first draw of the long track).
  300 writes each followed by a 16 ms frame took 418–435 ms with 2 points and
  572–594 ms with 10 000 points: about 1.4 ms against 1.9 ms per frame, the
  difference being the drawing of the long line. No write cost to stop for.
- Not run: the case against the old shader, to see the streak. The sandwiched
  segment's end differs by construction.
- Warnings: none new. Pre-existing: `mln-rs-c` dead-code warning on
  `Target::Borrowed` (third_party), and cargo's "output filename collision" for
  `maplibre_native_c.wasm` in the web build.

## Verification

No app to drive (`verify.mode: off`): builds and tests are the proof.

- `cargo test --workspace` in `cumbly/` passes: 38 unit tests, 14 render cases
  over tile-worker codecs 0 and 2, the web-package test.
- `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass.
- `mise -E web run build web-wasm32-webgpu` passes, `check-exports` included
  (369 symbols). `mise -E web run build web-wasm32-webgl` passes.
- `mise -E web run //bindings/kotlin:test:web web-wasm32-webgpu` passes on the
  final code (re-run after the near-plane change and autofix), with the 6 tests
  of `TrackLayerTest`.
- `scripts/publish-cumbly.sh local` published
  `0.202612.1-1796299183-cumbly-3f1dd02-ffi-66ba86e-dirty` on the final code.
  Its WebGPU runtime holds our `tile_worker.js`, and its `.wasm` names
  `studio.lunabee.track`.
- `hk check --all` passes except `vp-check`, which fails on TypeScript and docs
  files this task does not touch. `mise run check` stops at the `npm:wrangler`
  and `//docs:install` steps on network errors: not proven.
- Not run: `publish-cumbly.sh artifactory`, which runs after the merge.

## Review

### validation (autopilot)

- Lenses: style ✓ · elegance ✓ · structure ✓ · correctness ✓.
- Round 1: 9 minor findings, all confirmed and fixed by autofix:
  - Near-plane cut end now butts and takes the colour and fraction at the
    crossing (`wgsl.rs`, `program.rs`, `layer.rs`; `behind-the-camera` image
    regenerated).
  - Per-frame property cost with a 10 000-point track measured (Brick 6): about
    8 µs more per write, no reason to stop.
  - Docs: `CLAUDE.md` fork-only list, wiki `cumbly-fork` exceptions, wiki
    `track-layer` depth wording, Decisions lines updated to the shipped design.
  - Test renamed in `web-package`, tests use the `base64` crate, `clippy.toml`
    trimmed to what the crates use.
- Round 2: all 9 fixed, nothing new. Verdict clean on the four lenses.
- **Open:** the mandatory `mln-web:web-native-engineer` specialist review
  (config: "Web specialist — mandatory") did not run: the agent is not installed
  in this session. The verifier reviewed the WGSL, wasm package and Kotlin/Wasm
  parts itself. Install `mln-web@lunabee-maplibre-ffi`, restart, then
  `/wa-validate CUM-124`.
