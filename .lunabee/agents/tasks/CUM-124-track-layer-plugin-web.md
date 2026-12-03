---
issue: CUM-124
phase:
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
  instance.
- The package ships its own `tile_worker.js`: upstream's script, with that
  handle passed to `mlnWebServeTileWorker(port, registry)`. A tile worker is a
  separate wasm instance and must know the same layer types.
- Cumbly passes the handle in the runtime options (`registry`) when it creates
  the runtime. A small fork-only Kotlin helper in the WebGPU runtime artifact
  returns it in the binding's own type.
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
  `bindings/kotlin/runtimes/webgpu`, in a new file. The browser test sits in
  `bindings/kotlin/src/webTest/…/browser/`.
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
