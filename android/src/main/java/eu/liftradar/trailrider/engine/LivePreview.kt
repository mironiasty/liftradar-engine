package eu.liftradar.trailrider.engine

import android.opengl.GLSurfaceView
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import eu.liftradar.trailrider.core.Frame
import eu.liftradar.trailrider.core.Scene

/** Where the replay is, as the controls around the preview show it. */
@Immutable
data class Playhead(
    val clipS: Double = 0.0,
    val totalS: Double = 0.0,
    val doneFraction: Double = 0.0,
    val playing: Boolean = true,
    /** The lift or piste on the chip, in [LoadedDay.places]; -1 for none. */
    val whereabout: Int = -1,
) {
    val fraction: Double get() = if (totalS > 0) (clipS / totalS).coerceIn(0.0, 1.0) else 0.0
}

/**
 * The day playing live, drawn by the phone's GPU as the frames come. `onPlayhead` hears where it
 * is on the main thread, up to PLAYHEAD_HZ times a second while it moves.
 */
@Composable
fun LivePreview(
    scene: Scene,
    modifier: Modifier = Modifier,
    /** Hears a picture of the day once its panorama is on, for Biblioteka's card, on the GL thread. */
    onPicture: ((android.graphics.Bitmap) -> Unit)? = null,
    onPlayhead: (Playhead) -> Unit,
) {
    val density = LocalDensity.current.density
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    val view = remember(scene) { arrayOfNulls<GLSurfaceView>(1) }
    // A view of its own for each scene: the renderer is made with the view, so a day made again
    // (another map or sport, picked on Gotowe) would otherwise go on playing the one before.
    key(scene) {
        AndroidView(
            modifier = modifier,
            factory = { context ->
                GLSurfaceView(context).apply {
                    setEGLContextClientVersion(3)
                    preserveEGLContextOnPause = true
                    val surface = this
                    // The controls redraw the whole screen around the preview, so they hear of it
                    // only when it changed, and moving, at most PLAYHEAD_HZ times a second.
                    var told: Playhead? = null
                    var toldAt = 0L
                    val renderer = DayRenderer(scene, density) { frame: Frame ->
                        val head = Playhead(frame.clipS, frame.totalS, frame.doneFraction, frame.playing, frame.whereabout)
                        val now = System.nanoTime()
                        val last = told
                        val due = last == null || last.playing != head.playing || last.totalS != head.totalS ||
                            last.whereabout != head.whereabout ||
                            (last != head && now - toldAt >= 1_000_000_000L / PLAYHEAD_HZ)
                        if (due) {
                            told = head
                            toldAt = now
                            surface.post { onPlayhead(head) }
                        }
                    }
                    renderer.onPicture = onPicture
                    setRenderer(renderer)
                    renderMode = GLSurfaceView.RENDERMODE_CONTINUOUSLY
                    view[0] = this
                }
            },
        )
    }
    DisposableEffect(lifecycle, scene) {
        val observer = LifecycleEventObserver { _, event ->
            when (event) {
                Lifecycle.Event.ON_PAUSE -> view[0]?.onPause()
                Lifecycle.Event.ON_RESUME -> view[0]?.onResume()
                else -> {}
            }
        }
        lifecycle.addObserver(observer)
        onDispose {
            lifecycle.removeObserver(observer)
            view[0]?.onPause()
        }
    }
}

private const val PLAYHEAD_HZ = 15
