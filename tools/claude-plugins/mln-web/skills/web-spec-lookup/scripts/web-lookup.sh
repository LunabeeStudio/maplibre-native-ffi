#!/usr/bin/env bash
# web-lookup.sh: evidence for the browser stack of maplibre-native-ffi, from the pinned tools and the official sources.
#
#   web-lookup.sh versions                  the versions this checkout pins (engine, emsdk, emdawnwebgpu, wgpu,
#                                           wasm-bindgen, Kotlin) and those installed
#   web-lookup.sh sources                   the sources it can search, and their URLs
#   web-lookup.sh <source> <regex> [N]      grep a source (case-insensitive, N lines of context, default 3)
#   web-lookup.sh <source> --path           print the cached file's path, to read a section in full
#
# Official sources are downloaded once into ${XDG_CACHE_HOME:-~/.cache}/mln-web and refreshed when older than a day
# (MLN_WEB_REFRESH=1 forces it). They follow upstream's main branch, so a fact about a pinned version must also be
# checked in `versions` and in the pinned sources (the emdawnwebgpu port, the engine submodule, Cargo.lock).
set -euo pipefail

cache="${XDG_CACHE_HOME:-$HOME/.cache}/mln-web"
repo="${MLN_FFI_REPO:-$(git rev-parse --show-toplevel 2>/dev/null || echo "$HOME/dev/maplibre-native-ffi")}"

url_of() {
  case "$1" in
    webgpu) echo "https://raw.githubusercontent.com/gpuweb/gpuweb/main/spec/index.bs" ;;
    wgsl) echo "https://raw.githubusercontent.com/gpuweb/gpuweb/main/wgsl/index.bs" ;;
    webgpu-h) echo "https://raw.githubusercontent.com/webgpu-native/webgpu-headers/main/webgpu.h" ;;
    emscripten-changelog) echo "https://raw.githubusercontent.com/emscripten-core/emscripten/main/ChangeLog.md" ;;
    emscripten-settings) echo "https://raw.githubusercontent.com/emscripten-core/emscripten/main/src/settings.js" ;;
    emdawnwebgpu) echo "https://raw.githubusercontent.com/google/dawn/main/src/emdawnwebgpu/pkg/README.md" ;;
    wgpu-changelog) echo "https://raw.githubusercontent.com/gfx-rs/wgpu/trunk/CHANGELOG.md" ;;
    wasm-bindgen-changelog) echo "https://raw.githubusercontent.com/wasm-bindgen/wasm-bindgen/main/CHANGELOG.md" ;;
    kotlin-wasm-interop) echo "https://kotlinlang.org/docs/_llms/wasm-js-interop.txt" ;;
    wasm-features) echo "https://raw.githubusercontent.com/WebAssembly/website/main/features.json" ;;
    *) return 1 ;;
  esac
}
SOURCES=(webgpu wgsl webgpu-h emscripten-changelog emscripten-settings emdawnwebgpu wgpu-changelog
  wasm-bindgen-changelog kotlin-wasm-interop wasm-features)

fetch() { # source -> cached path
  local src=$1 url file
  url=$(url_of "$src") || { echo "unknown source '$src'; see: $0 sources" >&2; exit 1; }
  file="$cache/$src.${url##*.}"
  mkdir -p "$cache"
  if [[ ! -s "$file" || -n "${MLN_WEB_REFRESH:-}" || -n "$(find "$file" -mtime +0 2>/dev/null)" ]]; then
    curl -fsSL --retry 2 -o "$file.tmp" "$url" && mv "$file.tmp" "$file" \
      || { rm -f "$file.tmp"; [[ -s "$file" ]] || { echo "cannot download $url" >&2; exit 1; }; echo "(offline: stale cache)" >&2; }
  fi
  echo "$file"
}

toml_value() { # file key -> first value of `key = "..."` or `key = { version = "..." }`
  [[ -f "$1" ]] || return 0
  awk -v k="$2" '{
    i = index($0, "="); if (!i) next
    key = substr($0, 1, i - 1); gsub(/[ \t"]/, "", key); if (key != k) next
    rest = substr($0, i + 1)
    if (match(rest, /version[ \t]*=[ \t]*"[^"]+"/)) rest = substr(rest, RSTART, RLENGTH)
    if (match(rest, /"[^"]+"/)) { print substr(rest, RSTART + 1, RLENGTH - 2); exit }
  }' "$1"
}

lock_version() { # Cargo.lock package
  [[ -f "$1" ]] || return 0
  awk -v p="$2" '$0 == "name = \"" p "\"" { getline; gsub(/version = |"/, ""); print; exit }' "$1"
}

versions() {
  cd "$repo"
  echo "repo: $repo ($(git branch --show-current 2>/dev/null) @ $(git rev-parse --short HEAD))"
  local engine
  engine=$(git config -f .gitmodules --get-regexp '^submodule\..*\.path$' | awk '{print $2}' \
    | grep -E 'third_party/(mln-rs|maplibre-native)$' | head -n 1)
  echo "engine: ${engine:-none} @ $(git ls-tree HEAD "$engine" 2>/dev/null | awk '{print substr($3,1,12)}')" \
    "($(git -C "$engine" rev-parse --short=12 HEAD 2>/dev/null || echo 'not checked out: mise deps'))"
  echo "kotlin: $(toml_value gradle/libs.versions.toml kotlin)"
  if [[ "$engine" == third_party/mln-rs ]]; then
    echo "web tools (.config/mise.web.toml): wasm-bindgen $(toml_value .config/mise.web.toml 'github:wasm-bindgen/wasm-bindgen'), binaryen $(toml_value .config/mise.web.toml 'aqua:WebAssembly/binaryen')"
    local wgpu src
    wgpu=$(lock_version "$engine/Cargo.lock" wgpu)
    echo "mln-rs Cargo.lock: wgpu $wgpu, naga $(lock_version "$engine/Cargo.lock" naga), wasm-bindgen $(lock_version "$engine/Cargo.lock" wasm-bindgen), web-sys $(lock_version "$engine/Cargo.lock" web-sys)"
    src=$(ls -d "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/"wgpu-$wgpu" 2>/dev/null | head -n 1 || true)
    echo "pinned wgpu source: ${src:-not in the cargo registry yet (build once)}"
  else
    local emsdk port
    emsdk=$(toml_value .config/mise.emscripten.toml emsdk)
    echo "emsdk (.config/mise.emscripten.toml): $emsdk"
    port="$(mise -E emscripten where emsdk 2>/dev/null || true)/upstream/emscripten/tools/ports/emdawnwebgpu.py"
    if [[ -f "$port" ]]; then
      echo "emdawnwebgpu (port $port): $(grep -o -E 'v20[0-9]{6}\.[0-9]+' "$port" | head -n 1)"
      local pkg="${port%/tools/ports/emdawnwebgpu.py}/cache/ports/emdawnwebgpu/emdawnwebgpu_pkg/webgpu"
      if [[ -d "$pkg" ]]; then
        echo "pinned webgpu.h: $pkg/include/webgpu/webgpu.h"
        echo "pinned JS glue: $pkg/src/library_webgpu.js"
      else
        echo "pinned webgpu.h: not unpacked yet (build an emscripten-wasm32-webgpu preset once)"
      fi
    else
      echo "emdawnwebgpu: emsdk not installed (MISE_LOCKFILE=0 mise -E emscripten install emsdk)"
    fi
    echo "engine webgpu impl flags: $(grep -h -o -E 'MLN_WEBGPU_[A-Z_]+' cmake/mln_ffi_options.cmake cmake/mln_ffi_emscripten.cmake 2>/dev/null | sort -u | tr '\n' ' ')"
  fi
  command -v emcc >/dev/null && echo "emcc on PATH: $(emcc --version 2>/dev/null | head -n 1)"
  command -v wasm-bindgen >/dev/null && echo "wasm-bindgen on PATH: $(wasm-bindgen --version)"
  return 0
}

case "${1:-}" in
  versions) versions ;;
  sources)
    for s in "${SOURCES[@]}"; do printf '%-24s %s\n' "$s" "$(url_of "$s")"; done ;;
  "" | -h | --help) awk 'NR > 1 { if (!/^#/) exit; sub(/^# ?/, ""); print }' "$0" ;;
  *)
    file=$(fetch "$1")
    [[ "${2:-}" == --path ]] && { echo "$file"; exit 0; }
    [[ -n "${2:-}" ]] || { echo "usage: $0 $1 <regex> [context]" >&2; exit 1; }
    grep -n -i -E -C "${3:-3}" -- "$2" "$file" | head -n 400 || { echo "no match for /$2/ in $1"; exit 1; } ;;
esac
