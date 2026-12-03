@file:OptIn(ExperimentalWasmJsInterop::class)

package org.maplibre.nativeffi

import org.maplibre.nativeffi.internal.c.long
import org.maplibre.nativeffi.internal.loader.ensureNativeLibrary

/**
 * A new registry of the loaded browser module, which holds the built-in layer types and the
 * `studio.lunabee.track` layer, for [RuntimeOptions.registry]. The caller owns the registry:
 * release it when no runtime needs it. Runtimes created with it keep running after the release.
 * Every call returns a registry of its own.
 *
 * Call [loadWasmModule] first. Fails with an [IllegalStateException] when the module is not loaded,
 * or when it is the package of a runtime that has no such layer, such as
 * `maplibre-native-ffi-runtime-webgl`.
 */
public fun cumblyRegistry(): RegistryHandle {
  ensureNativeLibrary()
  check(hasCumblyRegistry()) {
    "the loaded browser module has no Cumbly registry; use maplibre-native-ffi-runtime-webgpu"
  }
  return RegistryHandle.adopt(long(newCumblyRegistry()))
}

private fun hasCumblyRegistry(): Boolean =
  js("typeof globalThis[Symbol.for('org.maplibre.nativeffi.c')].mlnCumblyRegistry === 'function'")

private fun newCumblyRegistry(): JsBigInt =
  js("globalThis[Symbol.for('org.maplibre.nativeffi.c')].mlnCumblyRegistry()")
