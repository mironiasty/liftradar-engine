package eu.liftradar.trailrider.engine

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import androidx.annotation.StringRes
import eu.liftradar.trailrider.BuildConfig
import eu.liftradar.trailrider.R
import eu.liftradar.trailrider.core.CoreException
import eu.liftradar.trailrider.core.DayLoader
import eu.liftradar.trailrider.core.Scene
import eu.liftradar.trailrider.core.Whereabout
import eu.liftradar.trailrider.core.World
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withPermit
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.nio.ByteBuffer
import java.time.ZoneId

/** Why a day couldn't be made into a scene. */
sealed class LoadError(message: String) : Exception(message) {
    class Unreadable(message: String) : LoadError(message)
    class NoRuns : LoadError("no runs")
    class Tiles(message: String) : LoadError(message)
}

/**
 * A day ready to play, the resort it was at, if any, and the credit its maps need, shown over the
 * day: the terrain's, with the lifts' and pistes' OpenSkiData or the ride's OpenStreetMap tiles.
 */
class LoadedDay(
    val scene: Scene,
    val resort: String?,
    @param:StringRes val credit: Int? = null,
    private val loader: DayLoader? = null,
    private val world: World = World.CARTOON,
) {
    /** The lifts and pistes the day was on, for the chip that names where the rider is. */
    val places: List<Whereabout> = scene.whereabouts()

    /** The same day again, playing on its own from the start: for a video, beside the preview. */
    fun anotherScene(): Scene = checkNotNull(loader) { "a day without its loader" }.scene(world)
}

/**
 * The platform's half of loading a day: the core says what to fetch, this fetches it (and decodes
 * the PNGs) and hands it back, as web/src/core/ski/index.ts and web/src/animation/terrain.ts do.
 * Only the tiles' numbers leave the phone, never the route. `progress` hears how much is done, 0 to 1.
 */
object DayLoading {
    private const val SKI_TIMEOUT_MS = 5_000
    private const val TILE_TIMEOUT_MS = 15_000

    suspend fun load(gpx: ByteArray, fileName: String, activity: String, world: World, progress: (Double) -> Unit): LoadedDay =
        withContext(Dispatchers.IO) {
            val loader = try {
                DayLoader(gpx, fileName, activity, ZoneId.systemDefault().id)
            } catch (e: CoreException) {
                throw LoadError.Unreadable(e.toString())
            }
            progress(0.05)
            val (resort, skiData) = recogniseSki(loader)
            progress(0.15)
            fetchHeights(loader) { progress(0.15 + 0.6 * it) }
            val streetMap = fetchStreetMap(loader) { progress(0.75 + 0.2 * it) }
            val scene = try {
                loader.scene(world)
            } catch (e: CoreException) {
                throw LoadError.Unreadable(e.toString())
            }
            progress(1.0)
            LoadedDay(scene, resort, if (streetMap) R.string.map_credit else if (skiData) R.string.ski_credit else R.string.terrain_credit, loader, world)
        }

    /**
     * The resort a day was at, looked up on liftradar.eu's ski tiles as soon as the file is open,
     * before a sport is settled on: a ski day's, whichever of ski or board it ends up as. None when
     * it wasn't at one, or offline.
     */
    suspend fun resort(gpx: ByteArray, fileName: String): String? = withContext(Dispatchers.IO) {
        val loader = try {
            DayLoader(gpx, fileName, "ski", ZoneId.systemDefault().id)
        } catch (_: CoreException) {
            return@withContext null
        }
        try {
            recogniseSki(loader).first
        } finally {
            loader.close()
        }
    }

    /**
     * A ski day's lifts and pistes, and whether they came from liftradar.eu's tiles (OpenSkiData's,
     * to be credited); offline or with liftradar.eu down, the day plays without them.
     */
    private suspend fun recogniseSki(loader: DayLoader): Pair<String?, Boolean> {
        val metaUrl = loader.skiMetaUrl() ?: return null to false
        return try {
            val meta = JSONObject(text(metaUrl, SKI_TIMEOUT_MS) ?: return null to false)
            val urls = loader.skiTileUrls(meta.getString("build"))
            val tiles = coroutineScope { urls.map { async { text(it, SKI_TIMEOUT_MS) ?: "" } }.awaitAll() }
            val lookup = loader.recogniseSki(meta.optString("attribution"), tiles)
            val name = lookup?.let { url -> runCatching { text(url, SKI_TIMEOUT_MS)?.let { JSONObject(it).optString("name") } }.getOrNull() }
            loader.finishSki(name?.takeIf { it.isNotEmpty() }) to true
        } catch (_: IOException) {
            null to false
        } catch (_: org.json.JSONException) {
            null to false
        }
    }

    /** OpenStreetMap asks apps to say who they are (https://operations.osmfoundation.org/policies/tiles/). */
    private const val USER_AGENT = "TrailRider/${BuildConfig.VERSION_NAME} (Android)"

    /** OpenStreetMap's tiles are fetched a few at a time, as its policy asks. */
    private const val MAP_PARALLEL = 2

    /**
     * A ride's street map: its OpenStreetMap tiles fetched, put together in one picture where the
     * core says and handed back to be repainted. Offline, the ride plays on plain ground.
     */
    private suspend fun fetchStreetMap(loader: DayLoader, progress: (Double) -> Unit): Boolean {
        val wanted = loader.streetMap() ?: return false
        val gate = Semaphore(MAP_PARALLEL)
        var done = 0
        val tiles = coroutineScope {
            wanted.tiles.map { tile ->
                async {
                    gate.withPermit {
                        mapTile(tile.url).also {
                            synchronized(this@DayLoading) { done++ }
                            progress(done.toDouble() / wanted.tiles.size)
                        }
                    }
                }
            }.awaitAll()
        }
        if (tiles.any { it == null }) {
            tiles.forEach { it?.recycle() }
            return false
        }
        val size = wanted.size.toInt()
        val picture = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(picture)
        canvas.drawColor(wanted.background.toInt())
        val paint = Paint(Paint.FILTER_BITMAP_FLAG)
        wanted.tiles.zip(tiles).forEach { (tile, bitmap) ->
            val (left, top, side) = Triple(tile.left.toFloat(), tile.top.toFloat(), tile.size.toFloat())
            canvas.drawBitmap(bitmap!!, null, RectF(left, top, left + side, top + side), paint)
            bitmap.recycle()
        }
        // The picture is opaque, so its premultiplied pixels are as they are: R, G, B, A in memory.
        val buffer = ByteBuffer.allocate(picture.byteCount)
        picture.copyPixelsToBuffer(buffer)
        picture.recycle()
        return try {
            loader.provideStreetMap(buffer.array())
            true
        } catch (_: CoreException) {
            false
        }
    }

    /** An OpenStreetMap tile, decoded; null when it couldn't be had. */
    private fun mapTile(url: String): Bitmap? = try {
        val connection = open(url, TILE_TIMEOUT_MS).apply { setRequestProperty("User-Agent", USER_AGENT) }
        try {
            if (connection.responseCode !in 200..299) {
                null
            } else {
                connection.inputStream.use { BitmapFactory.decodeStream(it) }
            }
        } finally {
            connection.disconnect()
        }
    } catch (_: IOException) {
        null
    }

    /** The elevation tiles, round after round until the core wants no more. */
    /** The elevation tiles, round after round until the core wants no more (the engine's Tiles). */
    private suspend fun fetchHeights(loader: DayLoader, progress: (Double) -> Unit) {
        try {
            Tiles.heights(
                wanted = {
                    try {
                        loader.heightTiles()
                    } catch (_: CoreException) {
                        throw LoadError.NoRuns()
                    }
                },
                provide = { tile, rgba -> loader.provideHeight(tile.zoom, tile.x, tile.y, rgba) },
                progress = progress,
            )
        } catch (e: Tiles.Missing) {
            throw LoadError.Tiles(e.url)
        }
    }

    private fun open(url: String, timeoutMs: Int): HttpURLConnection = (URL(url).openConnection() as HttpURLConnection).apply {
        connectTimeout = timeoutMs
        readTimeout = timeoutMs
    }

    /** A JSON file's text; null for a 404 (nothing there). */
    private fun text(url: String, timeoutMs: Int): String? = Tiles.text(url, timeoutMs)
}
