package eu.liftradar.trailrider.engine

import android.annotation.SuppressLint
import android.opengl.GLSurfaceView
import android.view.GestureDetector
import android.view.MotionEvent
import android.view.ScaleGestureDetector
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import eu.liftradar.trailrider.core.GroundName
import eu.liftradar.trailrider.core.LabelKind
import eu.liftradar.trailrider.core.Picked
import eu.liftradar.trailrider.core.Scene
import eu.liftradar.trailrider.core.ScreenLabel
import eu.liftradar.trailrider.core.YouOnScreen
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.hypot

/**
 * A scene with an orbit camera (a resort on its own, ResortLoader's), drawn live by the phone's GPU, handled as
 * Apple's Maps handles its 3D map: one finger moves the land; two pinch closer or further and twist it round, both
 * round the point between them, and moved up or down together they tip the view; a double tap glides closer
 * there, a two-finger tap further. The core keeps the camera (Scene's orbit_* calls); this only hands it the
 * fingers, in density-independent pixels. A tap asks the core what is under it (Scene's pick: a lift or a piste,
 * or nothing) and tells `onPick` on the main thread (the core marks it, and unmarks it on a tap on nothing). The
 * names each frame has (Frame's labels: places', and lifts' and pistes' as Scene.setLabels says) are written over
 * the land, and over them the phone's dot where Scene.setYou says it is (Frame's you), as a map draws it.
 */
@SuppressLint("ClickableViewAccessibility")
@Composable
fun OrbitPreview(
    scene: Scene,
    modifier: Modifier = Modifier,
    /** Once the first frame is on screen, on the main thread: until then the GPU is still getting it ready. */
    onDrawn: (() -> Unit)? = null,
    /** When a finger starts moving the camera (a drag, a pinch or a twist; not a tap), on the main thread. */
    onMove: (() -> Unit)? = null,
    onPick: ((Picked?) -> Unit)? = null,
) {
    val density = LocalDensity.current.density
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    val view = remember(scene) { arrayOfNulls<GLSurfaceView>(1) }
    var labels by remember(scene) { mutableStateOf(emptyList<ScreenLabel>()) }
    var groundNames by remember(scene) { mutableStateOf(emptyList<GroundName>()) }
    // The pistes' names' characters measured once, in the font they're written on the snow in.
    remember(scene) {
        val characters = scene.pisteNameCharacters()
        val ems = characters.map { GROUND_PAINT.measureText(it.toString()) / GROUND_PAINT.textSize }
        scene.setGlyphAdvances(characters, ems)
    }
    var you by remember(scene) { mutableStateOf<YouOnScreen?>(null) }
    Box(modifier) {
        key(scene) {
            AndroidView(
                modifier = Modifier.fillMaxSize(),
                factory = { context ->
                    GLSurfaceView(context).apply {
                        setEGLContextClientVersion(3)
                        preserveEGLContextOnPause = true
                        var drawn = false
                        val surface = this
                        var shown = emptyList<ScreenLabel>()
                        var shownGround = emptyList<GroundName>()
                        var shownYou: YouOnScreen? = null
                        val redraw = Runnable { requestRender() }
                        setRenderer(DayRenderer(scene, density) { f ->
                            // Drawn again at once while the camera moves; while it stands still only the chairs
                            // go round, STILL_MS later is smooth enough for them (Frame's still), till a finger moves it.
                            if (f.still) {
                                surface.removeCallbacks(redraw)
                                surface.postDelayed(redraw, STILL_MS)
                            } else {
                                surface.requestRender()
                            }
                            if (f.labels != shown) {
                                shown = f.labels
                                val now = shown
                                surface.post { labels = now }
                            }
                            if (f.groundNames != shownGround) {
                                shownGround = f.groundNames
                                val now = shownGround
                                surface.post { groundNames = now }
                            }
                            if (f.you != shownYou) {
                                shownYou = f.you
                                val now = shownYou
                                surface.post { you = now }
                            }
                            if (!drawn) {
                                drawn = true
                                surface.post { onDrawn?.invoke() }
                            }
                        })
                        renderMode = GLSurfaceView.RENDERMODE_WHEN_DIRTY
                        val touches = OrbitTouches(scene, density, context, { onMove }) { onPick }
                        setOnTouchListener { v, e ->
                            requestRender()
                            touches.onTouch(v, e)
                        }
                        view[0] = this
                    }
                },
            )
        }
        GroundNames(groundNames)
        StationMarks(labels)
        PlaceLabels(labels)
        you?.let { YouDot(it) }
    }
    DisposableEffect(lifecycle, scene) {
        val observer = LifecycleEventObserver { _, event ->
            when (event) {
                Lifecycle.Event.ON_PAUSE -> view[0]?.onPause()
                // Drawing again, which keeps itself going (STILL_MS).
                Lifecycle.Event.ON_RESUME -> view[0]?.run { onResume(); requestRender() }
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

/** The font the pistes' names are written on the snow in, at a size it's drawn at and scaled from. */
private val GROUND_PAINT = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply {
    typeface = android.graphics.Typeface.create(android.graphics.Typeface.DEFAULT, android.graphics.Typeface.BOLD)
    textSize = 64f
}

/**
 * The pistes' names on the snow (Frame's groundNames), under the other names: each glyph drawn in the frame the core
 * gives it (an em along the piste, an em up across it, as the picture shows them there), so it lies on the slope,
 * white on an edge in its piste's colour on the signs, as a sign's.
 */
@Composable
private fun GroundNames(names: List<GroundName>) {
    if (names.isEmpty()) return
    val density = LocalDensity.current.density
    val fill = remember { android.graphics.Paint(GROUND_PAINT).apply { color = android.graphics.Color.WHITE } }
    val edge = remember {
        android.graphics.Paint(GROUND_PAINT).apply {
            style = android.graphics.Paint.Style.STROKE
            strokeJoin = android.graphics.Paint.Join.ROUND
            strokeWidth = GROUND_PAINT.textSize * 0.16f
        }
    }
    val matrix = remember { android.graphics.Matrix() }
    val values = remember { FloatArray(9) }
    Canvas(Modifier.fillMaxSize()) {
        drawIntoCanvas { canvas ->
            val c = canvas.nativeCanvas
            val k = density / GROUND_PAINT.textSize
            for (name in names) {
                edge.color = pisteSignColor(name.colour).toArgb()
                for (g in name.glyphs) {
                    // A point (u, v) of the glyph, v down in the font's pixels, at middle + u·along − v·up.
                    values[0] = g.alongX * k; values[1] = -g.upX * k; values[2] = g.x * density
                    values[3] = g.alongY * k; values[4] = -g.upY * k; values[5] = g.y * density
                    values[6] = 0f; values[7] = 0f; values[8] = 1f
                    matrix.setValues(values)
                    c.save()
                    c.concat(matrix)
                    // Its middle at the origin: half its advance left, the baseline a third of an em below.
                    val x = -fill.measureText(g.text) / 2f
                    val y = GROUND_PAINT.textSize * 0.35f
                    c.drawText(g.text, x, y, edge)
                    c.drawText(g.text, x, y, fill)
                    c.restore()
                }
            }
        }
    }
}

/** While the camera stands still, a frame this often (20 a second, as the web's resort view). */
private const val STILL_MS = 50L

/**
 * The names over the land, each in a pale pill centred where the core says (density-independent pixels): a
 * place's (larger for a village or bigger), a lift's after a small gondola, a piste's after a dot in its colour on
 * the signs (as liftradar.eu's 3D page writes them).
 */
@Composable
private fun PlaceLabels(labels: List<ScreenLabel>) {
    for (label in labels) {
        if (label.kind == LabelKind.STATION) continue
        key(label.kind, label.name) {
            val place = label.kind == LabelKind.PLACE
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(4.dp),
                modifier = Modifier
                    .layout { measurable, _ ->
                        val placeable = measurable.measure(Constraints())
                        layout(placeable.width, placeable.height) {
                            placeable.place(label.x.dp.roundToPx() - placeable.width / 2, label.y.dp.roundToPx() - placeable.height / 2)
                        }
                    }
                    .background(Color.White.copy(alpha = 0.82f), CircleShape)
                    .padding(start = if (place) 7.dp else 5.dp, end = 7.dp, top = 2.dp, bottom = 2.dp),
            ) {
                when (label.kind) {
                    LabelKind.LIFT -> LiftMark(13.dp, LABEL_INK)
                    LabelKind.PISTE -> Box(
                        Modifier
                            .size(8.dp)
                            .background(Color.White.copy(alpha = 0.9f), CircleShape)
                            .padding(0.5.dp)
                            .background(pisteSignColor(label.colour), CircleShape),
                    )
                    LabelKind.PLACE, LabelKind.STATION -> {}
                }
                BasicText(
                    label.name,
                    style = TextStyle(
                        fontSize = if (place && label.major) 13.sp else 11.sp,
                        fontWeight = if (label.major) FontWeight.SemiBold else FontWeight.Medium,
                        color = LABEL_INK,
                    ),
                    maxLines = 1,
                )
            }
        }
    }
}

private val LABEL_INK = Color(0xFF1A1A1A)

/**
 * Each lift station's status where the core gives one (Frame's labels of kind STATION), under the names: a green
 * dot on a white edge where its lift runs, a red ring with × on pale red where it doesn't, 12 dp across, as
 * liftradar's 2D map marks them.
 */
@Composable
private fun StationMarks(labels: List<ScreenLabel>) {
    val marks = labels.filter { it.kind == LabelKind.STATION }
    if (marks.isEmpty()) return
    Canvas(Modifier.fillMaxSize()) {
        val r = 5.dp.toPx()
        val edge = 2.dp.toPx()
        val cross = 2.dp.toPx()
        for (mark in marks) {
            val c = Offset(mark.x.dp.toPx(), mark.y.dp.toPx())
            if (mark.open == true) {
                drawCircle(MARK_SHADE, r + edge / 2 + 0.5.dp.toPx(), c)
                drawCircle(Color.White, r + edge / 2, c)
                drawCircle(STATION_OPEN, r - edge / 2, c)
            } else {
                drawCircle(STATION_CLOSED_FILL, r, c)
                drawCircle(STATION_CLOSED, r, c, style = Stroke(edge))
                drawLine(STATION_CLOSED, c + Offset(-cross, -cross), c + Offset(cross, cross), 1.6.dp.toPx(), StrokeCap.Round)
                drawLine(STATION_CLOSED, c + Offset(cross, -cross), c + Offset(-cross, cross), 1.6.dp.toPx(), StrokeCap.Round)
            }
        }
    }
}

/**
 * The phone's dot where the core says it is (Frame's you), over the names: blue on a white edge, in a pale blue
 * ring as wide as its location may be off, as a map draws it; faded behind a hill. Nothing off the land or the
 * picture.
 */
@Composable
private fun YouDot(you: YouOnScreen) {
    if (!you.onLand || !you.inView) return
    Canvas(Modifier.fillMaxSize()) {
        val c = Offset(you.x.dp.toPx(), you.y.dp.toPx())
        val dot = 6.dp.toPx()
        val edge = 2.5.dp.toPx()
        val ring = you.radius.dp.toPx().coerceAtMost(size.maxDimension)
        val alpha = if (you.hidden) 0.45f else 1f
        if (ring > dot + edge) {
            drawCircle(YOU_BLUE.copy(alpha = 0.15f * alpha), ring, c)
            drawCircle(YOU_BLUE.copy(alpha = 0.35f * alpha), ring, c, style = Stroke(1.dp.toPx()))
        }
        drawCircle(MARK_SHADE.copy(alpha = 0.25f * alpha), dot + edge + 1.dp.toPx(), c)
        drawCircle(Color.White.copy(alpha = alpha), dot + edge, c)
        drawCircle(YOU_BLUE.copy(alpha = alpha), dot, c)
    }
}

/** The phone's dot's blue, as the 2D map's. */
private val YOU_BLUE = Color(0xFF1A73E8)

/** liftradar's 2D map's station colours (its ski style's station-open, station-closed, station-closed-fill). */
private val STATION_OPEN = Color(0xFF15803D)
private val STATION_CLOSED = Color(0xFFB91C1C)
private val STATION_CLOSED_FILL = Color(0xFFFEE2E2)
private val MARK_SHADE = Color(0x40000000)

/** A piste's colour on the signs (green, blue, red, black, orange), as the names over the land show it; black for none. */
fun pisteSignColor(colour: String?): Color = when (colour) {
    "green" -> Color(0xFF2E9E3F)
    "blue" -> Color(0xFF1F6FD1)
    "red" -> Color(0xFFD62828)
    "orange" -> Color(0xFFEF8A00)
    else -> Color(0xFF111111)
}

/** A lift's mark before its name: a small gondola on its cable, as liftradar.eu's (its LIFT_MARK, drawn on 24 × 24). */
@Composable
fun LiftMark(size: Dp, color: Color) {
    Canvas(Modifier.size(size)) {
        val k = this.size.minDimension / 24f
        val stroke = Stroke(width = 2f * k, cap = StrokeCap.Round, join = StrokeJoin.Round)
        drawLine(color, Offset(2f * k, 6f * k), Offset(22f * k, 3f * k), 2f * k, StrokeCap.Round)
        drawLine(color, Offset(12f * k, 4.5f * k), Offset(12f * k, 8f * k), 2f * k, StrokeCap.Round)
        drawRoundRect(color, Offset(6.5f * k, 8f * k), Size(11f * k, 12f * k), CornerRadius(2.5f * k), style = stroke)
        drawRect(color, Offset(9.3f * k, 10.8f * k), Size(5.4f * k, 3.4f * k))
    }
}

/** The fingers on the view, handed to the scene's orbit in density-independent pixels. */
private class OrbitTouches(
    private val scene: Scene,
    private val density: Float,
    context: android.content.Context,
    private val onMove: () -> (() -> Unit)?,
    private val onPick: () -> ((Picked?) -> Unit)?,
) : android.view.View.OnTouchListener {
    /** What two fingers are doing, once they've moved enough to tell: tipping the view (both up or down, side by
     *  side, as far apart as they were), or moving, pinching and twisting the map. */
    private enum class Two { UNDECIDED, TILT, MOVE }

    private var width = 1f
    private var height = 1f
    private var lastX = 0f
    private var lastY = 0f
    private var lastCount = 0
    private var lastAngle = 0.0
    private var two = Two.UNDECIDED
    private var twoStart: FloatArray? = null
    /** How far the two fingers have twisted since they went down: a twist alone tells a move from a tilt too. */
    private var twisted = 0.0
    /** A two-finger tap: when the second finger went down, and whether the fingers then moved or pinched. */
    private var twoDownAt = 0L
    private var twoMoved = false
    /** Where the first finger went down, and whether the fingers have since moved the camera (told once to onMove). */
    private var downX = 0f
    private var downY = 0f
    private var moving = false
    private val slop = android.view.ViewConfiguration.get(context).scaledTouchSlop

    private val pinch = ScaleGestureDetector(context, object : ScaleGestureDetector.SimpleOnScaleGestureListener() {
        override fun onScale(detector: ScaleGestureDetector): Boolean {
            if (abs(detector.scaleFactor - 1f) > 0.01f) twoMoved = true
            if (two != Two.TILT) {
                scene.orbitZoomAt(detector.scaleFactor.toDouble(), dp(detector.focusX), dp(detector.focusY), dp(width), dp(height))
            }
            return true
        }
    })

    private val taps = GestureDetector(context, object : GestureDetector.SimpleOnGestureListener() {
        // A tap is a pick only once it isn't the first of a double tap.
        override fun onSingleTapConfirmed(e: MotionEvent): Boolean {
            val pick = onPick() ?: return false
            pick(scene.pick(dp(e.x), dp(e.y), dp(width), dp(height)))
            return true
        }

        override fun onDoubleTap(e: MotionEvent): Boolean {
            scene.orbitZoomGlide(2.0, dp(e.x), dp(e.y), dp(width), dp(height))
            return true
        }
    })

    private fun dp(px: Float) = (px / density).toDouble()

    override fun onTouch(v: android.view.View, e: MotionEvent): Boolean {
        width = v.width.toFloat()
        height = v.height.toFloat()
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
        val angle = if (count >= 2) atan2((e.getY(1) - e.getY(0)).toDouble(), (e.getX(1) - e.getX(0)).toDouble()) else 0.0
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                downX = x
                downY = y
                moving = false
                twoMoved = false
            }
            MotionEvent.ACTION_POINTER_DOWN -> if (count == 2) {
                two = Two.UNDECIDED
                twoStart = floatArrayOf(e.getX(0), e.getY(0), e.getX(1), e.getY(1))
                twoDownAt = e.eventTime
                twoMoved = false
                twisted = 0.0
            }
            MotionEvent.ACTION_POINTER_UP -> if (count == 2) {
                // Two fingers down and up again, without moving: further, gliding, round where they were.
                if (!twoMoved && e.eventTime - twoDownAt < 300) scene.orbitZoomGlide(0.5, dp(x), dp(y), dp(width), dp(height))
            }
            MotionEvent.ACTION_MOVE -> if (count == lastCount) {
                val (dx, dy) = dp(x - lastX) to dp(y - lastY)
                if (count == 1) {
                    scene.orbitPan(dx, dy, dp(height))
                } else {
                    // The twist since the last move, the shorter way round.
                    var turn = angle - lastAngle
                    if (turn > Math.PI) turn -= 2 * Math.PI
                    if (turn < -Math.PI) turn += 2 * Math.PI
                    twisted += turn
                    val start = twoStart
                    if (two == Two.UNDECIDED && start != null) {
                        val mx = x - (start[0] + start[2]) / 2
                        val my = y - (start[1] + start[3]) / 2
                        if (abs(twisted) > 0.15 || hypot(mx, my) > 10 * density) {
                            twoMoved = true
                            val apart = hypot(start[0] - start[2], start[1] - start[3])
                            val nowApart = hypot(e.getX(0) - e.getX(1), e.getY(0) - e.getY(1))
                            val sideBySide = abs(start[1] - start[3]) < abs(start[0] - start[2])
                            two = if (abs(my) > 2 * abs(mx) && abs(nowApart - apart) < apart * 0.15f && sideBySide) Two.TILT else Two.MOVE
                        }
                    }
                    when (two) {
                        Two.TILT -> scene.orbitTilt(dy)
                        Two.MOVE -> {
                            scene.orbitPan(dx, dy, dp(height))
                            scene.orbitRotateAt(turn, dp(x), dp(y), dp(width), dp(height))
                        }
                        Two.UNDECIDED -> {}
                    }
                }
            }
        }
        if (!moving && e.actionMasked == MotionEvent.ACTION_MOVE &&
            (twoMoved || (count == 1 && hypot(x - downX, y - downY) > slop))
        ) {
            moving = true
            onMove()?.invoke()
        }
        // A finger more or less moves the middle: start again from where it now is, so the land doesn't jump.
        lastX = x
        lastY = y
        lastAngle = angle
        lastCount = if (e.actionMasked == MotionEvent.ACTION_POINTER_UP || e.actionMasked == MotionEvent.ACTION_UP) -1 else count
        return true
    }
}
