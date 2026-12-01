#!/usr/bin/env bash
# Publishes this fork's Kotlin/Wasm browser package (the binding and its WebGPU runtime) for the Cumbly app.
#
#   scripts/publish-cumbly.sh local         # into ~/.m2/repository (Maven Local)
#   scripts/publish-cumbly.sh artifactory   # into Lunabee's Artifactory, maplibre-native-local
#
# Options:
#   --print-version   print the version a local publish would get, and exit
#
# It builds the native emscripten-wasm32-webgpu preset and the Kotlin/Wasm module on top of it, then
# publishes, with the FFI's own Gradle publishing, the wasmJs targets of:
#   org.maplibre.nativeffi:maplibre-native-ffi                (the binding; KLIB artifact maplibre-native-ffi-wasm-js)
#   org.maplibre.nativeffi:maplibre-native-ffi-runtime-webgpu (the .wasm and .mjs; KLIB artifact ...-wasm-js)
#
# The version is `<FFI version>-<engine commit time, Unix seconds>-cumbly-<short engine sha>-ffi-<short FFI sha>`,
# e.g. `0.202611.0-1796135031-cumbly-cd8e7d6-ffi-9f0283b`: the engine is the third_party/maplibre-native
# submodule and the FFI sha is this checkout's HEAD, so every version maps to one engine commit and one FFI
# commit. Versions of one FFI version sort by engine commit time, above the plain release of that number
# under both Gradle and Maven ordering (the 10-digit time segment comes first). A local build of a tree with
# uncommitted changes gets a `-dirty` suffix; an Artifactory build refuses one, and refuses a version
# already there.
#
# An Artifactory publish also pushes the tag `cumbly-web-<version>` on HEAD: it refuses a HEAD that is not
# on origin/cumbly, or a tag that exists.
#
# Artifactory credentials: ARTIFACTORY_DEPLOYER_USERNAME and ARTIFACTORY_DEPLOYER_API_KEY when set,
# otherwise `artifactory_deployer_release_username` and `artifactory_deployer_release_api_key`
# from ~/.gradle/gradle.properties (the ones Lunabee's library projects publish with).
set -euo pipefail

# The upstream release this branch is cut from; raise it when the branch moves to a newer tag.
ffi_version="0.202611.0"
preset="emscripten-wasm32-webgpu"
engine="third_party/maplibre-native"

usage() {
    awk 'NR > 1 { if (!/^#/) exit; sub(/^# ?/, ""); print }' "$0"
    exit "${1:-0}"
}

target=""
print_version=false
while [[ $# -gt 0 ]]; do
    case "$1" in
        local | artifactory) target="$1" ;;
        --print-version) print_version=true ;;
        -h | --help) usage 0 ;;
        *) echo "unknown argument: $1" >&2; usage 1 ;;
    esac
    shift
done
[[ -n "$target" || "$print_version" == true ]] || usage 1

# A key's value in ~/.gradle/gradle.properties (or $GRADLE_USER_HOME's), empty when absent.
gradle_property() {
    local file="${GRADLE_USER_HOME:-$HOME/.gradle}/gradle.properties"
    [[ -f "$file" ]] || return 0
    sed -n "s/^[[:space:]]*$1[[:space:]]*[=:][[:space:]]*//p" "$file" | head -n 1 | tr -d '\r'
}

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

engine_commit="$(git -C "$engine" rev-parse HEAD 2> /dev/null || true)"
if [[ -z "$engine_commit" ]]; then
    echo "the engine submodule is not checked out: run mise deps" >&2
    exit 1
fi
if [[ "$engine_commit" != "$(git rev-parse "HEAD:${engine}")" ]]; then
    echo "${engine} is not at the commit this branch pins: run mise deps" >&2
    exit 1
fi
sha="$(git -C "$engine" rev-parse --short=7 HEAD)"
# Committer time, not author time: a rebase keeps the author time but gives each commit a new
# committer time, so a rebased commit still sorts after everything published before it.
timestamp="$(git -C "$engine" log -1 --format=%ct HEAD)"
ffi_sha="$(git rev-parse --short=7 HEAD)"
version="${ffi_version}-${timestamp}-cumbly-${sha}-ffi-${ffi_sha}"
if [[ -n "$(git --no-optional-locks status --porcelain --untracked-files=no)" ]]; then
    if [[ "$target" == "artifactory" ]]; then
        echo "uncommitted changes: commit them first, so the published version maps to a commit" >&2
        exit 1
    fi
    version="${version}-dirty"
fi
if [[ "$print_version" == true ]]; then
    echo "$version"
    exit 0
fi
tag="cumbly-web-${version}"
group="org.maplibre.nativeffi"
binding="maplibre-native-ffi"
runtime="maplibre-native-ffi-runtime-webgpu"

case "$target" in
    local)
        publish_to="MavenLocal"
        unset MAVEN_REPOSITORY_URL MAVEN_REPOSITORY_USERNAME MAVEN_REPOSITORY_PASSWORD
        ;;
    artifactory)
        publish_to="CumblyRemoteRepository"
        unset MAVEN_REPOSITORY_URL MAVEN_REPOSITORY_USERNAME MAVEN_REPOSITORY_PASSWORD
        MAVEN_REPOSITORY_URL="https://artifactory.lunabee.studio/artifactory/maplibre-native-local"
        MAVEN_REPOSITORY_USERNAME="${ARTIFACTORY_DEPLOYER_USERNAME:-$(gradle_property artifactory_deployer_release_username)}"
        MAVEN_REPOSITORY_PASSWORD="${ARTIFACTORY_DEPLOYER_API_KEY:-$(gradle_property artifactory_deployer_release_api_key)}"
        if [[ -z "$MAVEN_REPOSITORY_USERNAME" || -z "$MAVEN_REPOSITORY_PASSWORD" ]]; then
            echo "no Artifactory deployer credentials: set artifactory_deployer_release_username and" >&2
            echo "artifactory_deployer_release_api_key in ~/.gradle/gradle.properties" >&2
            exit 1
        fi
        git fetch --quiet origin cumbly
        if ! git merge-base --is-ancestor HEAD origin/cumbly; then
            echo "HEAD $(git rev-parse --short=7 HEAD) is not on origin/cumbly: merge it first" >&2
            exit 1
        fi
        if ! remote_tag="$(git ls-remote --tags origin "refs/tags/${tag}")"; then
            echo "cannot check whether ${tag} exists on origin" >&2
            exit 1
        elif [[ -n "$remote_tag" ]]; then
            echo "${tag} already exists on origin: commit something new to publish again" >&2
            exit 1
        fi
        pom="${MAVEN_REPOSITORY_URL}/${group//.//}/${binding}/${version}/${binding}-${version}.pom"
        # -K - keeps the credentials off the command line.
        status="$(curl -s -o /dev/null -w '%{http_code}' -K - "$pom" <<< "user = \"${MAVEN_REPOSITORY_USERNAME}:${MAVEN_REPOSITORY_PASSWORD}\"")"
        case "$status" in
            200) echo "${version} is already on Artifactory: commit something new to publish again" >&2; exit 1 ;;
            404) ;;
            *) echo "Artifactory answered HTTP ${status} for ${pom}: check the credentials" >&2; exit 1 ;;
        esac
        ;;
esac

echo "publishing ${group}:{${binding},${runtime}}:${version} (wasmJs) to ${MAVEN_REPOSITORY_URL:-Maven Local}"

# The Emscripten SDK is opt-in. mise.emscripten.lock pins emsdk's launcher by checksum, but the launcher
# is a tarball of emsdk's moving main branch, so a stale lock must not stop an install.
if ! mise -E emscripten where emsdk > /dev/null 2>&1; then
    MISE_LOCKFILE=0 mise -E emscripten install emsdk
fi

mise -E emscripten run //:build "$preset"

# The Kotlin/Wasm module links the native build's archives into the .mjs and .wasm the runtime ships.
build_root="${root}/build"
install_dir="${build_root}/${preset}/install"
module_dir="${install_dir}/share/maplibre-native-kotlin"
rm -rf "$module_dir"
mise -E emscripten exec -- cmake -S bindings/kotlin/wasm --preset "$preset" \
    -B "${build_root}/${preset}/module" \
    -DMLN_FFI_NATIVE_PREFIX="$install_dir" \
    -DCMAKE_INSTALL_PREFIX="$module_dir"
mise -E emscripten exec -- cmake --build "${build_root}/${preset}/module" \
    --target maplibre_native_kotlin --config Release --parallel
mise -E emscripten exec -- cmake --install "${build_root}/${preset}/module" \
    --component maplibre_native_kotlin --config Release

# Credentials stay shell variables until here: only the Gradle build reads them (build.gradle.kts), through
# its environment and never the command line, so the native build and the SDK install never see them.
tasks=()
for project in :bindings:kotlin :bindings:kotlin:runtimes:webgpu; do
    for publication in KotlinMultiplatform WasmJs; do
        tasks+=("${project}:publish${publication}PublicationTo${publish_to}")
    done
done
# The Kotlin tasks run on the JDK that bindings/kotlin/mise.toml pins, which the Gradle build needs.
(
    if [[ "$target" == "artifactory" ]]; then
        export MAVEN_REPOSITORY_URL MAVEN_REPOSITORY_USERNAME MAVEN_REPOSITORY_PASSWORD
    fi
    cd bindings/kotlin
    mise -E emscripten exec -- "${root}/gradlew" -p "$root" --console=plain \
        "-Pmaplibre.maven.version=${version}" \
        "-Pmaplibre.localBuild=${install_dir}" \
        "${tasks[@]}"
)

if [[ "$target" == "artifactory" ]]; then
    git tag -f "$tag" HEAD > /dev/null
    if ! git push --quiet origin "refs/tags/${tag}"; then
        echo "published, but pushing ${tag} failed: git push origin refs/tags/${tag}" >&2
        exit 1
    fi
    echo "tagged ${tag}"
fi

echo
echo "published ${version}:"
echo "  ${group}:${binding}:${version}"
echo "  ${group}:${runtime}:${version}"
