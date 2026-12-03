# Track layer

Layer plugin `studio.lunabee.track`: draws Cumbly's flight track as 3D line at
altitude, plus glider disc on it. Web replay of Android's native `TrackLayer`
(Vulkan) and iOS's Metal copy. Ticket CUM-124; Cumbly side CUM-118.

## Where it lives

- Fork-only Cargo workspace `cumbly/`, outside upstream's workspaces.
  - `cumbly/track-layer/`: crate `cumbly-track-layer`, on mln-rs plugin SDK
    (`mln_plugin`), built like mln-rs's `location-puck`. WGSL only. No unsafe.
  - `cumbly/web-package/`: crate `cumbly-web-package`, cdylib `cumbly_web`.
    Exports `mlnCumblyRegistry()`. Ships own `tile_worker.js`.
- `scripts/cumbly-web-build.sh` builds package for `web-wasm32-webgpu`;
  `cmake/mln_ffi_web.cmake` calls it instead of mln-rs's `c-web/build`. It binds
  a copy of `cumbly_web.wasm` named `maplibre_native_c.wasm`, so package files
  keep mln-rs's names (`maplibre_native_c.js`, `maplibre_native_c_bg.wasm`) and
  `index.js`, tile workers, Kotlin loader unchanged. Lib not named
  `maplibre_native_c`: mln-rs-c's own cdylib has that name, two lib targets
  write same `deps/maplibre_native_c.wasm` (cargo output filename collision,
  cargo#6313). `web-wasm32-webgl` unchanged: upstream package, no track layer.

## Registry

Default registry (null handle) = built-ins + location-puck, hard-wired in
mln-rs. Track layer needs own registry:

- `mlnCumblyRegistry()` builds one (built-ins, location-puck, track layer) and
  returns `mln_registry` handle. New registry every call: C API has no retain,
  caller owns only reference.
- Tile workers = separate wasm instances: our `tile_worker.js` installs panic
  hook after `init`, then passes registry to
  `mlnWebServeTileWorker(port, registry)`, one per worker.
- Kotlin: `cumblyRegistry()` (binding web source set) wraps handle with
  `RegistryHandle.adopt`. Pass it in `RuntimeOptions(registry = …)`. Throws
  `IllegalStateException` on webgl package (no export).
- Runtime without registry → adding layer fails, unknown layer type.

## Style API

Cumbly drives it through style API only: `addStyleLayerJson`, then
`setStyleLayerProperty`. All paint properties, constant. `<name>-transition`
from engine.

| Property                | Type   | Default   | Meaning                                    |
| ----------------------- | ------ | --------- | ------------------------------------------ |
| `track-points`          | String | `""`      | packed points (below)                      |
| `track-visible`         | Bool   | `true`    | shows line; glider independent             |
| `track-width`           | Float  | `3`       | line width, CSS px                         |
| `track-altitude-scale`  | Float  | `1`       | altitude factor; `0` = everything at z = 0 |
| `track-progress`        | Float  | `1`       | flown fraction of line length, 0 to 1      |
| `track-unflown-opacity` | Float  | `0.4`     | alpha factor past progress                 |
| `glider-visible`        | Bool   | `false`   | shows glider                               |
| `glider-position`       | LatLng | `[0, 0]`  | `[lng, lat]`                               |
| `glider-altitude`       | Float  | `0`       | metres, × `track-altitude-scale`           |
| `glider-diameter`       | Float  | `12`      | fill diameter, CSS px                      |
| `glider-outline-width`  | Float  | `2`       | outline outside fill, CSS px               |
| `glider-color`          | Color  | `#FFFFFF` | fill colour                                |
| `glider-outline-color`  | Color  | `#13355E` | outline colour                             |

## Packed format (`track-points`)

Base64 of little-endian 24-byte records, no header. Points = bytes / 24. Same
data as Android's `setTrack(double[], int[])`.

| Offset | Type | Field                            |
| ------ | ---- | -------------------------------- |
| 0      | f64  | longitude, degrees               |
| 8      | f64  | latitude, degrees                |
| 16     | f32  | altitude, metres above sea level |
| 20     | u8   | red                              |
| 21     | u8   | green                            |
| 22     | u8   | blue                             |
| 23     | u8   | alpha                            |

- Empty string = no track. Invalid base64 or length not multiple of 24 → no
  line, one error on log callback (`tracing::error!`).
- Caller drops points without altitude (NaN).
- Parsed only when string changes.
- Point at same position as the one before it is dropped (stationary fixes: no
  direction, joins would butt). Its altitude and colour go with it.

## How it draws

- Line: screen-space strip, mitre joins (floored 0.4), butt ends, Android's
  "tube" light, premultiplied alpha. Strip reaches 1 device px past nominal
  edge; fragment fades 1 device px centred on edge (nominal width kept at pixel
  ratio 1, as glider). The across-distance is interpolated `linear`, not with
  perspective: the strip is built on screen, and the two ends of a segment
  differ in depth. Ported from `track_layer_vulkan.cpp`
  (`LunabeeStudio/maplibre-native`, `cumbly-ffi`), but feather there is `fwidth`
  inside the edge (looks like hairline at ratio 1).
- Fade: per-vertex fraction of line length; pixel past `track-progress` gets
  alpha × `track-unflown-opacity`. Cut per pixel, inside segment.
- Glider: flat disc after line, outline outside fill, own origin (no jitter).
- Relief: `is_volume: true` always; `DepthMode::Volume { write: false }` when
  the frame has terrain, else `DepthMode::Off` → tested per pixel against
  relief, never written (Android's `LessOrEqual`).
- Near plane: each segment has four vertices of its own (two per end) with an
  `end` flag and its other end's colour and fraction. The shader cuts a segment
  where it crosses the plane (butt end, colour and fraction interpolated) and
  drops one with both ends behind; the glider hides when its center is behind.
- Long tracks split into meshes sharing joining point: no gap. Mesh holds at
  most 16 384 points (u16 indexes, four vertices per segment) and ends before
  first point more than `MESH_REACH` (2^-12 world units, ~10 km at equator) from
  its first. Each mesh has own origin (its first point) and own draw: f32
  offsets and engine matrix keep precision (from first point of a 100 km track
  the line shimmered ~0.45 px at zoom 22; Cumbly web allows zoom 22, engine
  default max). Cost: a 300 km track = about 44 meshes, up to 3 world copies
  each, one `tile_projection` per draw. Native release, render-test harness, 300
  frames with a 10 800-point track: about 0.3 ms more per frame than one mesh
  (0.63 s against 0.55 s over 300 frames). No view culling: the SDK has no
  bounds test, only `project_tile_point`, which would need frustum, altitude and
  terrain handling.
- Globe: draws nothing. Sizes = CSS px × pixel ratio.

## Gotchas

- Altitude metres above sea level; engine scales ground by
  `terrain.exaggeration`, SDK doesn't expose it → pass exaggeration through
  `track-altitude-scale`.
- Relief on + `track-altitude-scale: 0` → line at sea level, under ground,
  hidden by depth test. Flat map keeps scale 1.
- One draw group, two programs (line, glider): engine writes per-draw storage
  with first program's stride → both declare 64 bytes.

## Tests

- `cargo test --workspace` in `cumbly/`: unit tests + render tests (mln-rs
  harness, headless WebGPU, `track-layer/render-tests/`). No regenerate flag:
  missing `expected.png` → copy
  `cumbly/target/tmp/track_layer_render_tests/<id>/actual.png`, look at it.
- Browser: `TrackLayerTest` in `bindings/kotlin/src/webgpuTest/`, compiled only
  in WebGPU run (`maplibre.wasm.renderBackend=webgpu`).

Related: [[web-stack]], [[cumbly-fork]], [[glossary]].
