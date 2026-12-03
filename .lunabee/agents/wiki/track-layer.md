# Track layer

Layer plugin `studio.lunabee.track`: draws Cumbly's flight track as 3D line at
altitude, plus glider disc on it. Web replay of Android's native `TrackLayer`
(Vulkan) and iOS's Metal copy. Ticket CUM-124; Cumbly side CUM-118.

## Where it lives

- Fork-only Cargo workspace `cumbly/`, outside upstream's workspaces.
  - `cumbly/track-layer/`: crate `cumbly-track-layer`, on mln-rs plugin SDK
    (`mln_plugin`), built like mln-rs's `location-puck`. WGSL only. No unsafe.
  - `cumbly/web-package/`: crate `cumbly-web-package`, cdylib
    `maplibre_native_c` (same file names as mln-rs's package). Exports
    `mlnCumblyRegistry()`. Ships own `tile_worker.js`.
- `scripts/cumbly-web-build.sh` builds package for `web-wasm32-webgpu`;
  `cmake/mln_ffi_web.cmake` calls it instead of mln-rs's `c-web/build`.
  `web-wasm32-webgl` unchanged: upstream package, no track layer.

## Registry

Default registry (null handle) = built-ins + location-puck, hard-wired in
mln-rs. Track layer needs own registry:

- `mlnCumblyRegistry()` builds one (built-ins, location-puck, track layer) and
  returns `mln_registry` handle. New registry every call: C API has no retain,
  caller owns only reference.
- Tile workers = separate wasm instances: our `tile_worker.js` passes registry
  to `mlnWebServeTileWorker(port, registry)`, one per worker.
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

## How it draws

- Line: screen-space strip, mitre joins (floored 0.4), butt ends, `fwidth`
  feather, Android's "tube" light, premultiplied alpha. Ported from
  `track_layer_vulkan.cpp` (`LunabeeStudio/maplibre-native`, `cumbly-ffi`).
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
- Long tracks split into meshes of 16 384 points (u16 indexes, four vertices per
  segment) sharing joining point: no gap.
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

- `cargo test --workspace --features cumbly-web-package/webgpu` in `cumbly/`:
  unit tests + render tests (mln-rs harness, headless WebGPU,
  `track-layer/render-tests/`). No regenerate flag: missing `expected.png` →
  copy `cumbly/target/tmp/track_layer_render_tests/<id>/actual.png`, look at it.
- Browser: `TrackLayerTest` in `bindings/kotlin/src/webgpuTest/`, compiled only
  in WebGPU run (`maplibre.wasm.renderBackend=webgpu`).

Related: [[web-stack]], [[cumbly-fork]], [[glossary]].
