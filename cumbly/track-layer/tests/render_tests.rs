//! The layer plugin's render tests (render-tests/), through tools/render-test's
//! runner with the built-in types and `TrackLayerPlugin`.

#[test]
fn render_tests() {
    let (built, tmp) = (env!("CARGO_MANIFEST_DIR"), env!("CARGO_TARGET_TMPDIR"));
    for (name, tile_worker_codec) in [
        ("track_layer_render_tests", 0),
        ("track_layer_render_tests_through_the_codec", 2),
    ] {
        assert!(
            render_test::crate_tests_pass(built, tmp, name, tile_worker_codec, |builder| {
                builder.add_layer_plugin(cumbly_track_layer::TrackLayerPlugin::new())
            }),
            "track layer render tests failed (tile_worker_codec={tile_worker_codec})"
        );
    }
}
