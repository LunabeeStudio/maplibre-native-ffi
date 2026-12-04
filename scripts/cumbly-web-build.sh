#!/usr/bin/env bash
# Builds Cumbly's browser package, in place of mln-rs's c-web:build for the WebGPU preset
# (cmake/mln_ffi_web.cmake): the same package, with the files and the build arguments of
# third_party/mln-rs/.config/mise/tasks/c-web/build, but with its maplibre_native_c module
# built from cumbly/web-package, which links mln-rs's C library and registers the
# studio.lunabee.track layer (mlnCumblyRegistry), and its own tile_worker.js, which passes that
# registry to the tile workers. mln-rs's index.js and font-face shaper module are the package's
# as they are.
#
# Reads what the task script reads: usage_profile (default release) and usage_backend (webgpu),
# and CARGO_TARGET_DIR (default build/cargo). Writes <target dir>/c-web/<backend>.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
mln_rs="$root/third_party/mln-rs"
profile="${usage_profile:-release}"
backend="${usage_backend:-webgpu}"
if [[ "$backend" != webgpu ]]; then
    echo "error: Cumbly's browser package has the webgpu backend only, not $backend" >&2
    exit 1
fi
target="${CARGO_TARGET_DIR:-$root/build/cargo}"
pkg="$target/c-web/$backend"

# shellcheck source=../third_party/mln-rs/tools/web-build.sh
source "$mln_rs/tools/web-build.sh"

# web_build's own flags and release settings, for the packages of two workspaces. The package has
# a target directory of its own: the WebGL build shares build/cargo with it, and the two builds of
# mln-rs-c, one per backend, would take turns rebuilding it there.
build() {
    local manifest="$1" target="$2"
    shift 2
    if [[ "$profile" == release ]]; then
        command -v wasm-opt > /dev/null ||
            { echo "error: wasm-opt not found: put binaryen's wasm-opt on the PATH" >&2; return 1; }
        local -x CARGO_PROFILE_RELEASE_OPT_LEVEL=s
    fi
    cargo build --profile "$profile" --target wasm32-unknown-unknown "$@" \
        --manifest-path "$manifest" --target-dir "$target"
}

build "$root/cumbly/Cargo.toml" "$target/cumbly" -p cumbly-web-package --no-default-features --features webgpu
build "$mln_rs/Cargo.toml" "$target" -p mln-rs-web-shaper
rm -rf "$pkg"
# wasm-bindgen names its files after the module: bind a copy under mln-rs's package name, which
# index.js, the tile workers and the Kotlin loader use.
dir=$([[ "$profile" == dev ]] && echo debug || echo "$profile")
bind="$target/cumbly-bind"
rm -rf "$bind"
mkdir -p "$bind/wasm32-unknown-unknown/$dir"
cp "$target/cumbly/wasm32-unknown-unknown/$dir/cumbly_web.wasm" "$bind/wasm32-unknown-unknown/$dir/maplibre_native_c.wasm"
web_bind "$bind" "$profile" maplibre_native_c "$pkg" --strip-debug
web_bind "$target" "$profile" mln_web_shaper "$pkg" --strip-debug
cp "$mln_rs/ffi/c/web-package/index.js" "$root/cumbly/web-package/tile_worker.js" "$pkg/"
