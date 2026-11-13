package eu.liftradar.trailrider.engine

import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaCodecList
import android.media.MediaFormat
import android.media.MediaMuxer
import android.opengl.EGL14
import android.opengl.EGLConfig
import android.opengl.EGLContext
import android.opengl.EGLDisplay
import android.opengl.EGLExt
import android.opengl.EGLSurface
import android.opengl.GLES30.*
import android.opengl.GLUtils
import eu.liftradar.trailrider.core.Frame
import eu.liftradar.trailrider.core.PaceSetting
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.withContext
import java.io.File
import java.util.concurrent.Executors
import kotlinx.coroutines.currentCoroutineContext
import kotlin.math.roundToInt

/** Why a video couldn't be made. */
sealed class VideoError(message: String) : Exception(message) {
    /** No encoder on this phone takes an H.264 video this size. */
    class Unsupported(message: String) : VideoError(message)
    class Failed(message: String, cause: Throwable? = null) : VideoError(message) {
        init {
            cause?.let(::initCause)
        }
    }
}

/**
 * Makes a day into an H.264 MP4, as web/src/preview/video.ts does in the browser: the day played
 * from its start by a scene of its own, a 30th of a second a frame, drawn at the video's size by
 * the preview's renderer (laid out at half its pixels, as the preview on a 2× screen), the chips
 * over it, straight into the encoder's input surface. Not in real time: each frame as soon as the
 * encoder takes it.
 */
object VideoRecorder {
    const val FPS = 30

    /** Bits a second for a 1080p picture at 30 frames, scaled with the picture's size. */
    private const val BITRATE_1080P = 12_000_000

    /** Laid out at half the video's pixels, as the preview is on a 2× screen. */
    private const val LAYOUT_SCALE = 2f

    /**
     * Records `day` at `width` × `height` into `out`. `chips` says what the chips say on a frame;
     * `progress` hears how much is done, 0 to 1, on the recorder's thread. Cancelling the caller's
     * coroutine stops it, and leaves no file.
     */
    suspend fun record(
        day: LoadedDay,
        pace: PaceSetting,
        width: Int,
        height: Int,
        overlay: VideoOverlay,
        chips: (Frame) -> List<OverlayChip>,
        out: File,
        progress: (Double) -> Unit,
    ) {
        val format = MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, width, height).apply {
            setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatSurface)
            setInteger(MediaFormat.KEY_BIT_RATE, (BITRATE_1080P * (width.toLong() * height) / (1920 * 1080)).toInt())
            setInteger(MediaFormat.KEY_FRAME_RATE, FPS)
            setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 1)
        }
        val encoderName = MediaCodecList(MediaCodecList.REGULAR_CODECS).findEncoderForFormat(format)
            ?: throw VideoError.Unsupported("no H.264 encoder for $width×$height")
        // GL and the encoder from one thread of their own, the EGL context current on it throughout.
        val thread = Executors.newSingleThreadExecutor { Thread(it, "TrailRider video") }
        try {
            withContext(thread.asCoroutineDispatcher()) {
                Session(encoderName, format, out).use { session ->
                    val scene = day.anotherScene()
                    try {
                        scene.setPace(pace)
                        val renderer = DayRenderer(scene, LAYOUT_SCALE) {}
                        renderer.onSurfaceCreated(null, null)
                        renderer.onSurfaceChanged(null, width, height)
                        val layer = OverlayLayer(overlay)
                        val (w, h) = width / LAYOUT_SCALE to height / LAYOUT_SCALE
                        var f = scene.frame(0.0, w.toDouble(), h.toDouble())
                        val count = maxOf(1, (f.totalS * FPS).roundToInt())
                        for (i in 0 until count) {
                            currentCoroutineContext().ensureActive()
                            if (i > 0) f = scene.frame(1.0 / FPS, w.toDouble(), h.toDouble())
                            renderer.draw(f, i.toFloat() / FPS)
                            layer.draw(chips(f), width, height)
                            session.present(i * 1_000_000_000L / FPS)
                            progress((i + 1).toDouble() / count)
                        }
                        session.finish()
                    } finally {
                        scene.close()
                    }
                }
            }
        } catch (e: Exception) {
            out.delete()
            throw when (e) {
                is VideoError, is kotlinx.coroutines.CancellationException -> e
                else -> VideoError.Failed(e.toString(), e)
            }
        } finally {
            thread.shutdown()
        }
    }

    /** The encoder, its input surface as the EGL window drawn into, and the MP4 its frames go to. */
    private class Session(encoderName: String, format: MediaFormat, out: File) : AutoCloseable {
        private val codec = MediaCodec.createByCodecName(encoderName)
        private val muxer: MediaMuxer
        private val display: EGLDisplay
        private val context: EGLContext
        private val surface: EGLSurface
        private val input: android.view.Surface
        private var track = -1
        private var started = false
        private val info = MediaCodec.BufferInfo()

        init {
            codec.configure(format, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
            input = codec.createInputSurface()
            codec.start()
            muxer = MediaMuxer(out.path, MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4)
            display = EGL14.eglGetDisplay(EGL14.EGL_DEFAULT_DISPLAY)
            val version = IntArray(2)
            check(EGL14.eglInitialize(display, version, 0, version, 1)) { "eglInitialize" }
            val configs = arrayOfNulls<EGLConfig>(1)
            val found = IntArray(1)
            val wanted = intArrayOf(
                EGL14.EGL_RED_SIZE, 8, EGL14.EGL_GREEN_SIZE, 8, EGL14.EGL_BLUE_SIZE, 8, EGL14.EGL_ALPHA_SIZE, 8,
                EGL14.EGL_RENDERABLE_TYPE, EGLExt.EGL_OPENGL_ES3_BIT_KHR,
                EGL_RECORDABLE_ANDROID, 1,
                EGL14.EGL_NONE,
            )
            check(EGL14.eglChooseConfig(display, wanted, 0, configs, 0, 1, found, 0) && found[0] > 0) { "no EGL config to record with" }
            context = EGL14.eglCreateContext(display, configs[0], EGL14.EGL_NO_CONTEXT, intArrayOf(EGL14.EGL_CONTEXT_CLIENT_VERSION, 3, EGL14.EGL_NONE), 0)
            check(context != EGL14.EGL_NO_CONTEXT) { "eglCreateContext" }
            surface = EGL14.eglCreateWindowSurface(display, configs[0], input, intArrayOf(EGL14.EGL_NONE), 0)
            check(EGL14.eglMakeCurrent(display, surface, surface, context)) { "eglMakeCurrent" }
        }

        /** Hands the frame drawn to the encoder, at `nanos` into the video, and writes what it has encoded. */
        fun present(nanos: Long) {
            EGLExt.eglPresentationTimeANDROID(display, surface, nanos)
            check(EGL14.eglSwapBuffers(display, surface)) { "eglSwapBuffers ${EGL14.eglGetError()}" }
            drain(end = false)
        }

        /** The last frames out of the encoder, and the MP4 closed. */
        fun finish() {
            codec.signalEndOfInputStream()
            drain(end = true)
            muxer.stop()
            started = false
        }

        private fun drain(end: Boolean) {
            while (true) {
                val index = codec.dequeueOutputBuffer(info, if (end) 10_000 else 0)
                when {
                    index == MediaCodec.INFO_TRY_AGAIN_LATER -> if (!end) return
                    index == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED -> {
                        track = muxer.addTrack(codec.outputFormat)
                        muxer.start()
                        started = true
                    }
                    index >= 0 -> {
                        val data = checkNotNull(codec.getOutputBuffer(index))
                        if (info.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG != 0) info.size = 0
                        if (info.size > 0 && started) {
                            data.position(info.offset)
                            data.limit(info.offset + info.size)
                            muxer.writeSampleData(track, data, info)
                        }
                        codec.releaseOutputBuffer(index, false)
                        if (info.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM != 0) return
                    }
                }
            }
        }

        override fun close() {
            EGL14.eglMakeCurrent(display, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_CONTEXT)
            EGL14.eglDestroySurface(display, surface)
            EGL14.eglDestroyContext(display, context)
            EGL14.eglTerminate(display)
            runCatching { codec.stop() }
            codec.release()
            input.release()
            if (started) runCatching { muxer.stop() }
            runCatching { muxer.release() }
        }

        private companion object {
            const val EGL_RECORDABLE_ANDROID = 0x3142
        }
    }

    /** The overlay's picture as a texture, drawn over each frame where it's see-through. */
    private class OverlayLayer(private val overlay: VideoOverlay) {
        private val program = Program(Shaders.FULL_SCREEN_VERTEX, OVERLAY_FRAGMENT)
        private val texture = newTexture()
        private val empty = newVertexArray()

        init {
            glBindTexture(GL_TEXTURE_2D, texture)
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST)
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_NEAREST)
            GLUtils.texImage2D(GL_TEXTURE_2D, 0, overlay.bitmap, 0)
        }

        fun draw(chips: List<OverlayChip>, width: Int, height: Int) {
            if (overlay.draw(chips)) {
                glBindTexture(GL_TEXTURE_2D, texture)
                GLUtils.texSubImage2D(GL_TEXTURE_2D, 0, 0, 0, overlay.bitmap)
            }
            glBindFramebuffer(GL_FRAMEBUFFER, 0)
            glViewport(0, 0, width, height)
            glDisable(GL_DEPTH_TEST)
            glEnable(GL_BLEND)
            // The bitmap's colours are premultiplied by their alpha.
            glBlendFunc(GL_ONE, GL_ONE_MINUS_SRC_ALPHA)
            glBindVertexArray(empty)
            program.use()
            program.texture("u_overlay", 0, texture)
            program.vec2("u_size", width.toFloat(), height.toFloat())
            glDrawArrays(GL_TRIANGLES, 0, 3)
            glDisable(GL_BLEND)
        }

        private companion object {
            // The bitmap's first row is its top; the framebuffer's, its bottom.
            const val OVERLAY_FRAGMENT = HEADER + """
uniform sampler2D u_overlay;
uniform vec2 u_size;
out vec4 color;
void main() {
  vec2 uv = gl_FragCoord.xy / u_size;
  color = texture(u_overlay, vec2(uv.x, 1.0 - uv.y));
}
"""
        }
    }
}
