package eu.liftradar.trailrider.engine

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import eu.liftradar.trailrider.core.TileRequest
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withPermit
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.nio.ByteBuffer

/** The tiles the core asks for, fetched and decoded for it (as web/src/animation/terrain.ts does): the elevation
 *  tiles' PNGs as RGBA, the ski tiles' JSON as text. Only the tiles' numbers leave the phone. */
object Tiles {
    const val TILE_TIMEOUT_MS = 15_000
    private const val PARALLEL = 6

    /** Where the elevation tiles are kept once fetched, if an app sets it (LiftRadar does, its cache folder):
     *  they never change, and a big resort needs a couple of hundred of them. Null: fetched each time. */
    @Volatile var cacheDir: java.io.File? = null

    /** An elevation tile couldn't be had: the land can't be made. */
    class Missing(val url: String) : IOException("no tile $url")

    /** The elevation tiles, round after round until the core wants no more: `wanted` asks the loader (DayLoader's
     *  or ResortLoader's heightTiles), `provide` hands each back. `progress` follows the first round. Call it off
     *  the main thread. */
    suspend fun heights(wanted: () -> List<TileRequest>, provide: (TileRequest, ByteArray) -> Unit, progress: (Double) -> Unit = {}) {
        val gate = Semaphore(PARALLEL)
        var round = 0
        while (true) {
            val tiles = wanted()
            if (tiles.isEmpty()) return
            var done = 0
            coroutineScope {
                tiles.map { tile ->
                    async {
                        gate.withPermit {
                            val rgba = png(tile.url) ?: throw Missing(tile.url)
                            provide(tile, rgba)
                            synchronized(this@Tiles) { done++ }
                            if (round == 0) progress(done.toDouble() / tiles.size)
                        }
                    }
                }.awaitAll()
            }
            round++
        }
    }

    private fun open(url: String, timeoutMs: Int): HttpURLConnection = (URL(url).openConnection() as HttpURLConnection).apply {
        connectTimeout = timeoutMs
        readTimeout = timeoutMs
    }

    /** A JSON file's text; null for a 404 (nothing there). */
    fun text(url: String, timeoutMs: Int): String? {
        val connection = open(url, timeoutMs)
        try {
            if (connection.responseCode == HttpURLConnection.HTTP_NOT_FOUND) return null
            if (connection.responseCode !in 200..299) throw IOException("$url: ${connection.responseCode}")
            return connection.inputStream.use { it.readBytes().decodeToString() }
        } finally {
            connection.disconnect()
        }
    }

    /** A PNG's pixels as RGBA, untouched by color management or premultiplying; from `cacheDir` when it's there. */
    fun png(url: String): ByteArray? {
        val kept = cacheDir?.let { java.io.File(it, url.substringAfter("://").replace('/', '_')) }
        val bytes = kept?.takeIf { it.exists() }?.readBytes() ?: try {
            val connection = open(url, TILE_TIMEOUT_MS)
            try {
                if (connection.responseCode !in 200..299) return null
                connection.inputStream.use { it.readBytes() }
            } finally {
                connection.disconnect()
            }
        } catch (_: IOException) {
            return null
        }.also { fetched ->
            kept?.let { file ->
                runCatching {
                    file.parentFile?.mkdirs()
                    val tmp = java.io.File(file.path + ".tmp")
                    tmp.writeBytes(fetched)
                    tmp.renameTo(file)
                }
            }
        }
        val options = BitmapFactory.Options().apply {
            inPreferredConfig = Bitmap.Config.ARGB_8888
            inPremultiplied = false
            inScaled = false
        }
        val bitmap = BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options) ?: return null
        val buffer = ByteBuffer.allocate(bitmap.byteCount)
        bitmap.copyPixelsToBuffer(buffer) // ARGB_8888 is laid out R, G, B, A in memory
        bitmap.recycle()
        return buffer.array()
    }
}
