package eu.liftradar.trailrider.engine

import android.opengl.GLES30.glFinish
import android.util.Log
import eu.liftradar.engine.BuildConfig

/**
 * Debug builds' frame timing, logged under `TrailPerf` every 2 seconds: the interval between
 * frames (what the eye sees), the core's `scene.frame` and the whole of `onDrawFrame` on the CPU.
 *
 * `adb shell setprop debug.trailrider.perf <words>` steers it while the app runs:
 * `finish` waits for the GPU at the end of each frame (so `draw` includes the GPU's time), and
 * the names of passes (`tracks shadow terrain models cables trails figures`) leave them out, and
 * `allstrips` draws the whole light map every frame (what a sun that moves costs at most).
 */
class Perf {
    private val enabled = BuildConfig.DEBUG
    private var props = emptySet<String>()
    private var frames = 0
    private var windowStart = 0L
    private var lastStart = 0L
    private val intervals = ArrayList<Float>(256)
    private val cores = ArrayList<Float>(256)
    private val draws = ArrayList<Float>(256)
    private var frameStart = 0L
    private var coreStart = 0L

    fun skip(pass: String) = enabled && pass in props

    fun begin() {
        if (!enabled) return
        frameStart = System.nanoTime()
        if (lastStart != 0L) intervals += (frameStart - lastStart) / 1e6f
        lastStart = frameStart
        if (windowStart == 0L) {
            windowStart = frameStart
            props = read()
        }
    }

    fun coreBegin() { if (enabled) coreStart = System.nanoTime() }
    fun coreEnd() { if (enabled) cores += (System.nanoTime() - coreStart) / 1e6f }

    fun end(width: Int, height: Int) {
        if (!enabled) return
        if ("finish" in props) glFinish()
        val now = System.nanoTime()
        draws += (now - frameStart) / 1e6f
        frames++
        if (now - windowStart < 2_000_000_000L) return
        val fps = frames / ((now - windowStart) / 1e9f)
        Log.i(TAG, "%dx%d fps %.1f | interval p50 %.1f p90 %.1f | core p50 %.2f p90 %.2f | draw p50 %.1f p90 %.1f ms | %s".format(
            width, height, fps, p(intervals, .5f), p(intervals, .9f), p(cores, .5f), p(cores, .9f), p(draws, .5f), p(draws, .9f),
            props.joinToString(" ").ifEmpty { "-" },
        ))
        frames = 0
        windowStart = now
        intervals.clear(); cores.clear(); draws.clear()
        props = read()
    }

    private fun p(list: List<Float>, q: Float): Float = if (list.isEmpty()) 0f else list.sorted()[((list.size - 1) * q).toInt()]

    private fun read(): Set<String> = try {
        val get = Class.forName("android.os.SystemProperties").getMethod("get", String::class.java)
        (get.invoke(null, "debug.trailrider.perf") as String).split(' ', ',').filter { it.isNotBlank() }.toSet()
    } catch (_: Throwable) {
        emptySet()
    }

    private companion object {
        const val TAG = "TrailPerf"
    }
}
