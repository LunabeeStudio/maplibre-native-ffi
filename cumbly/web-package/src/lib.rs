//! Cumbly's browser package: mln-rs's C library with the `studio.lunabee.track`
//! layer, whose registries the module builds.
//!
//! A host takes a registry from `mlnCumblyRegistry()` and passes it in the
//! runtime options, so that its maps know the track layer beside the built-in
//! types. The tile workers' script (`tile_worker.js`) passes one to
//! `mlnWebServeTileWorker`, so that a tile worker's instance knows the same
//! layer types.

// The C library, whose `mln_*` exports the package keeps: Rust links a crate
// only when code names it.
use mln_c as _;
use mln_plugin_c::mln_plugin::Result;
use mln_plugin_c::{Registry, RegistryBuilder};
use wasm_bindgen::prelude::*;

/// A new `mln_registry` handle: the built-in types, the bundled plugin layers
/// and the track layer. Each call builds a registry of its own, whose one
/// reference belongs to the caller, who releases it with `mln_registry_release`
/// or lets a binding's owner do it; a registry keeps working for the runtimes
/// that took it once released. The C API has no way to hand out a second
/// reference to a registry, so each call registers the layer again, which
/// costs about 12 KB that live as long as the instance.
#[wasm_bindgen(js_name = mlnCumblyRegistry)]
pub fn registry() -> std::result::Result<u64, JsValue> {
    let registry = build().map_err(|error| JsValue::from_str(&error.to_string()))?;
    let handle = registry.raw();
    core::mem::forget(registry);
    Ok(handle)
}

fn build() -> Result<Registry> {
    let mut builder = RegistryBuilder::new()?;
    builder
        .register_builtins()?
        .register_layer(cumbly_track_layer::TrackLayerPlugin::new())?;
    builder.build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_build_returns_a_registry_of_its_own() {
        let first = build().unwrap();
        let second = build().unwrap();
        assert_ne!(0, first.raw());
        assert_ne!(first.raw(), second.raw());
        drop(first);
        let third = build().unwrap();
        assert_ne!(0, third.raw());
        assert_ne!(second.raw(), third.raw());
    }
}
