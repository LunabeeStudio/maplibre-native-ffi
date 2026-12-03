package org.maplibre.nativeffi.browser

import kotlin.io.encoding.Base64
import kotlin.io.encoding.ExperimentalEncodingApi
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue
import kotlinx.coroutines.CompletableDeferred
import org.maplibre.nativeffi.LogHandler
import org.maplibre.nativeffi.MapMode
import org.maplibre.nativeffi.RegistryHandle
import org.maplibre.nativeffi.RuntimeOptions
import org.maplibre.nativeffi.Status
import org.maplibre.nativeffi.assertFailsWithStatus
import org.maplibre.nativeffi.awaitWithin
import org.maplibre.nativeffi.clearLogCallback
import org.maplibre.nativeffi.cumblyRegistry
import org.maplibre.nativeffi.render.RenderSessionFixture
import org.maplibre.nativeffi.render.withOffscreenSession
import org.maplibre.nativeffi.runSuspendTest
import org.maplibre.nativeffi.setLogCallback

/**
 * The `studio.lunabee.track` layer of the WebGPU package, through the registry that the package
 * exports.
 */
class TrackLayerTest {
  @Test
  fun aTrackDrawsInThePointsColor() = runSuspendTest {
    val registry = cumblyRegistry()
    try {
      withTrackSession(registry) {
        addTrackLayer(mapOf("track-points" to quoted(track(RED)), "track-width" to "8"))
        assertPixel(RED, "the track through the center")
      }
    } finally {
      registry.release()
    }
  }

  @Test
  fun aGliderDrawsInItsColorWhereverTheTrackIs() = runSuspendTest {
    val registry = cumblyRegistry()
    try {
      withTrackSession(registry) {
        addTrackLayer(
          mapOf(
            "track-visible" to "false",
            "glider-visible" to "true",
            "glider-position" to "[0, 0]",
            "glider-color" to "\"#00ff00\"",
          ),
        )
        assertPixel(GREEN, "the glider at the center")
      }
    } finally {
      registry.release()
    }
  }

  @Test
  fun aRegistryAdoptedAfterAReleaseStillRegistersTheLayer() = runSuspendTest {
    val first = cumblyRegistry()
    first.release()
    assertTrue(first.isClosed)
    val second = cumblyRegistry()
    try {
      withTrackSession(second) {
        // The runtime keeps its own reference to the registry.
        second.release()
        addTrackLayer(mapOf("track-points" to quoted(track(RED)), "track-width" to "8"))
        assertPixel(RED, "the track of a runtime whose registry was released")
      }
    } finally {
      if (!second.isClosed) second.release()
    }
  }

  @Test
  fun everyCallReturnsARegistryOfItsOwn() = runSuspendTest {
    val first = cumblyRegistry()
    val second = cumblyRegistry()
    try {
      assertTrue(first.id != second.id)
    } finally {
      first.release()
      second.release()
    }
  }

  @Test
  fun theLayerTypeIsUnknownToARuntimeWithoutTheRegistry() = runSuspendTest {
    withTrackSession(registry = null) {
      val failure =
        assertFailsWithStatus(Status.INVALID_ARGUMENT) {
          complete(mapFixture.map.addStyleLayerJson(TRACK_LAYER), "the layer")
        }
      assertTrue("studio.lunabee.track" in failure.message.orEmpty(), failure.message)
    }
  }

  @Test
  fun aTrackThatIsNotBase64ReachesTheLogCallback() = runSuspendTest {
    val registry = cumblyRegistry()
    val logged = CompletableDeferred<String>()
    try {
      setLogCallback(
        LogHandler { _, _, _, message -> if ("track-points" in message) logged.complete(message) },
      )
      withTrackSession(registry) {
        addTrackLayer(mapOf("track-points" to quoted("not base64!")))
        renderStill()
      }
      val message = logged.awaitWithin("the log message")
      assertTrue("not valid base64" in message, message)
    } finally {
      clearLogCallback()
      registry.release()
    }
  }
}

private val RED = intArrayOf(255, 0, 0)
private val GREEN = intArrayOf(0, 255, 0)

private const val TRACK_LAYER = """{"id":"track","type":"studio.lunabee.track"}"""

// A background that no color of the tests is close to, over the map's center.
private const val STYLE =
  """{"version":8,"center":[0,0],"zoom":12,"sources":{},"layers":[""" +
    """{"id":"bg","type":"background","paint":{"background-color":"#202040"}}]}"""

private suspend fun withTrackSession(
  registry: RegistryHandle?,
  block: suspend RenderSessionFixture.() -> Unit,
) =
  withOffscreenSession(
    width = 64,
    height = 64,
    mapMode = MapMode.STATIC,
    runtimeOptions = RuntimeOptions(registry = registry),
  ) {
    setStyle(STYLE)
    block()
  }

private suspend fun RenderSessionFixture.addTrackLayer(paint: Map<String, String>) {
  val map = mapFixture.map
  complete(map.addStyleLayerJson(TRACK_LAYER), "the track layer")
  for ((name, value) in paint) {
    complete(map.setStyleLayerProperty("track", name, value), "the $name property")
  }
}

/** Renders the map and expects its center pixel to be [color], within the light's tolerance. */
private suspend fun RenderSessionFixture.assertPixel(color: IntArray, what: String) {
  renderStill()
  val pixel = assertNotNull(canvas?.centerPixel, "the canvas's center pixel")
  val close = (0..2).all { kotlin.math.abs(pixel[it] - color[it]) <= 40 }
  assertEquals(255, pixel[3], "the alpha of $what")
  assertTrue(close, "$what is ${pixel.take(3)}, not ${color.toList()}")
}

private fun quoted(text: String) = "\"$text\""

/** The packed points of a short track through the map's center, all of [color]. */
@OptIn(ExperimentalEncodingApi::class)
private fun track(color: IntArray): String {
  val points = listOf(-0.01 to 0.0, 0.0 to 0.0, 0.01 to 0.0)
  val bytes = ByteArray(points.size * 24)
  points.forEachIndexed { index, (longitude, latitude) ->
    val at = index * 24
    longitude.toRawBits().toLittleEndian(bytes, at)
    latitude.toRawBits().toLittleEndian(bytes, at + 8)
    (300f).toRawBits().toLong().toLittleEndian(bytes, at + 16, size = 4)
    color.forEachIndexed { channel, value -> bytes[at + 20 + channel] = value.toByte() }
    bytes[at + 23] = 255.toByte()
  }
  return Base64.encode(bytes)
}

private fun Long.toLittleEndian(into: ByteArray, at: Int, size: Int = 8) {
  for (i in 0 until size) into[at + i] = (this shr (8 * i)).toByte()
}
