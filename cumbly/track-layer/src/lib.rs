//! The `studio.lunabee.track` layer plugin: a layer without a source that draws
//! a flight track as a line at the altitude of its points, and a glider, a disc
//! showing a position on it.
//!
//! Built solely on [`mln_plugin`], [`TrackLayerPlugin`] registers identically on
//! an in-process `mln_engine::RegistryBuilder` (`add_layer_plugin`) and on a C
//! Plugin ABI host (`mln_plugin_c::RegistryBuilder::register_layer`).

#![forbid(unsafe_code)]

mod anchor;
mod glider;
mod layer;
mod points;
mod program;
mod wgsl;

pub use layer::{LAYER_TYPE, TrackLayerInstance, TrackLayerPlugin};
