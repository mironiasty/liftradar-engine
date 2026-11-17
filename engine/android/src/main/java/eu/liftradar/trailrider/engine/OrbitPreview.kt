package eu.liftradar.trailrider.engine

import android.annotation.SuppressLint
import android.opengl.GLSurfaceView
import android.view.GestureDetector
import android.view.MotionEvent
import android.view.ScaleGestureDetector
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import eu.liftradar.trailrider.core.Picked
import eu.liftradar.trailrider.core.Scene

/**
 * A scene with an orbit camera (a resort on its own, ResortLoader's), drawn live by the phone's GPU: one finger
 * turns the camera round and tips it, two move it over the land, a pinch comes closer. The core keeps the camera
 * (Scene's orbitTurn, orbitPan, orbitZoom); this only hands it the fingers, in density-independent pixels. A tap
 * asks the core what is under it (Scene's pick: a lift or a piste, or nothing) and tells `onPick` on the main thread.
 */
@SuppressLint("ClickableViewAccessibility")
@Composable
fun OrbitPreview(scene: Scene, modifier: Modifier = Modifier, onPick: ((Picked?) -> Unit)? = null) {
    val density = LocalDensity.current.density
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    val view = remember(scene) { arrayOfNulls<GLSurfaceView>(1) }
    key(scene) {
        AndroidView(
            modifier = modifier,
            factory = { context ->
                GLSurfaceView(context).apply {
                    setEGLContextClientVersion(3)
                    preserveEGLContextOnPause = true
                    setRenderer(DayRenderer(scene, density) {})
                    renderMode = GLSurfaceView.RENDERMODE_CONTINUOUSLY
                    val pinch = ScaleGestureDetector(context, object : ScaleGestureDetector.SimpleOnScaleGestureListener() {
                        override fun onScale(detector: ScaleGestureDetector): Boolean {
                            scene.orbitZoom(detector.scaleFactor.toDouble())
                            return true
                        }
                    })
                    val taps = GestureDetector(context, object : GestureDetector.SimpleOnGestureListener() {
                        override fun onSingleTapUp(e: MotionEvent): Boolean {
                            val pick = onPick ?: return false
                            pick(scene.pick((e.x / density).toDouble(), (e.y / density).toDouble(), (width / density).toDouble(), (height / density).toDouble()))
                            return true
                        }
                    })
                    // The fingers' middle at the last move, and how many there were.
                    var lastX = 0f
                    var lastY = 0f
                    var lastCount = 0
                    setOnTouchListener { v, e ->
                        pinch.onTouchEvent(e)
                        taps.onTouchEvent(e)
                        val count = e.pointerCount
                        var x = 0f
                        var y = 0f
                        for (i in 0 until count) {
                            x += e.getX(i)
                            y += e.getY(i)
                        }
                        x /= count
                        y /= count
                        when (e.actionMasked) {
                            MotionEvent.ACTION_MOVE -> if (count == lastCount) {
                                val dx = ((x - lastX) / density).toDouble()
                                val dy = ((y - lastY) / density).toDouble()
                                if (count >= 2) scene.orbitPan(dx, dy, (v.height / density).toDouble()) else scene.orbitTurn(dx, dy)
                            }
                        }
                        // A finger more or less moves the middle: start again from where it now is.
                        lastX = x
                        lastY = y
                        lastCount = if (e.actionMasked == MotionEvent.ACTION_POINTER_UP) -1 else count
                        true
                    }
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
