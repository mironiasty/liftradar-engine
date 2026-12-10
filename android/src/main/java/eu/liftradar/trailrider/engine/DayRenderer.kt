package eu.liftradar.trailrider.engine

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.opengl.GLES30.*
import android.opengl.GLSurfaceView
import android.opengl.GLUtils
import androidx.compose.ui.graphics.Color
import eu.liftradar.trailrider.Look
import eu.liftradar.trailrider.core.Frame
import eu.liftradar.trailrider.core.Ground
import eu.liftradar.trailrider.core.PisteShape
import eu.liftradar.trailrider.core.Scene
import eu.liftradar.trailrider.core.Sizing
import eu.liftradar.trailrider.core.World
import eu.liftradar.trailrider.core.detailTile
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.FloatBuffer
import javax.microedition.khronos.egl.EGLConfig
import javax.microedition.khronos.opengles.GL10

/**
 * Draws a Scene from the core with OpenGL ES 3.0, a frame at a time, as the web engine does
 * (web/src/animation/scene.ts): the grooves skied so far into a texture over the land, the
 * mountains' shadows into a light map, then the land, the trees and houses, the lifts and their
 * cables, a ride's trail, the chairs and the figures. All of it into a 4× multisampled picture,
 * resolved onto the screen; on the fantasy map through its finish (sepia, grain, burnt edges), on
 * the realistic map through its vignette, its land lit in linear light under a sky of its own.
 *
 * `density` turns the view's pixels into the look's (density-independent) ones.
 */
class DayRenderer(
    private val scene: Scene,
    private val density: Float,
    private val onFrame: (Frame) -> Unit,
) : GLSurfaceView.Renderer {
    private val fantasy = scene.world() == World.FANTASY

    /** Hears a picture of the day once the panorama is on ([PICTURE_AT_S] in), for Biblioteka's card; then let go. */
    @Volatile
    var onPicture: ((Bitmap) -> Unit)? = null
    /** The realistic map (docs/realistic-plan.md): its land, sky, model light and finish. */
    private val realistic = scene.world() == World.REALISTIC
    private val snow = scene.ground() == Ground.SNOW
    private val sampleS = scene.sampleS()
    private val runs = scene.runs()
    private val maxCount = runs.maxOfOrNull { it.count.toInt() } ?: 0
    private val longestRun = scene.longestRun().toInt()

    private lateinit var shadow: Program
    private val shadowParams = GeneratedShaders.Shadow.ShadowParams()
    private lateinit var shadowBuffer: UniformBuffer
    private lateinit var terrain: Program
    private val landParams = GeneratedShaders.Terrain.TerrainParams()
    private val realParams = GeneratedShaders.Terrain.RealParams()
    private lateinit var landBuffer: UniformBuffer
    private lateinit var realBuffer: UniformBuffer
    private lateinit var groove: Program
    private lateinit var trail: Program
    private lateinit var cable: Program
    private val grooveParams = GeneratedShaders.Groove.GrooveParams()
    private val trailParams = GeneratedShaders.Lines.TrailParams()
    private val cableParams = GeneratedShaders.Lines.CableParams()
    private lateinit var grooveBuffer: UniformBuffer
    private val modelParams = GeneratedShaders.Models.ModelParams()
    private lateinit var modelBuffer: UniformBuffer
    private val finishParams = GeneratedShaders.Finish.FinishParams()
    private lateinit var finishBuffer: UniformBuffer
    private lateinit var trailBuffer: UniformBuffer
    private lateinit var cableBuffer: UniformBuffer
    private lateinit var model: Program
    private lateinit var figure: Program
    private lateinit var finish: Program
    private lateinit var skyProgram: Program

    private var empty = 0 // a vertex array with nothing in it, for shaders that make their own vertices
    private var heights = 0
    /** A resort's pistes' names on the snow (SnowNames); none on a day. */
    private var snowNames: SnowNames? = null
    /** The highest height in the grid, above which the shadows' rays can stop. */
    private var topHeight = 0f
    private var n = 0
    private var spacing = 0f
    private var gridIndices = 0
    private var light = 0
    private var lightFb = 0
    private var lightSize = 0
    private var tracks = 0
    private var tracksFb = 0
    private var map = 0
    /** What a tap picked, marked (Scene.pickedCables, pickedPiste): its cables, its piste's mask; and the
     * Frame's `marked` they're of, -1 till the first frame fetches them. */
    private var picked = 0
    private var pickedCables: Cables? = null
    private var marked = -1L
    private var look = 0
    private var detail = 0
    private var detailCells = 1f
    private var detailGain = 1f
    // How much of each piste is tinted: none on a day, a resort on its own sets it (Scene.pisteFill).
    private var pisteFill = 0f
    private var detailSide = 1f
    private val invViewProj = FloatArray(16)
    private var points = 0
    private var runData = 0

    private class Mesh(val vao: Int, val instances: Int, val count: Int, val bound: Bound)
    /** How far a model reaches from where it stands, in model units: around, down when stretched, and its outline. */
    private class Bound(val radius: Float, val stretch: Float, val outward: Float)
    /**
     * A mesh's instances, of which those in view are drawn: near, or with less detail (`far`)
     * where they're small on screen.
     */
    private open class Instances(val near: Mesh, val far: Mesh, var instances: FloatArray) {
        var count = instances.size / INSTANCE_FLOATS
        var nearOut: FloatBuffer = floats(instances.size)
        var farOut: FloatBuffer = floats(instances.size)
    }
    /** A mesh that stands still. */
    private class Layer(near: Mesh, far: Mesh, val sizing: Sizing, instances: FloatArray) : Instances(near, far, instances)
    /** A mesh that moves (the chairs): this frame's instances, in arrays kept from frame to frame. */
    private class Moving(near: Mesh, far: Mesh) : Instances(near, far, FloatArray(0)) {
        private var bytes: ByteBuffer = ByteBuffer.allocateDirect(0).order(ByteOrder.nativeOrder())
        fun take(data: ByteArray) {
            if (bytes.capacity() < data.size) {
                bytes = ByteBuffer.allocateDirect(data.size).order(ByteOrder.nativeOrder())
                instances = FloatArray(data.size / 4)
                nearOut = floats(data.size / 4)
                farOut = floats(data.size / 4)
            }
            bytes.clear()
            bytes.put(data).flip()
            bytes.asFloatBuffer().get(instances, 0, data.size / 4)
            count = data.size / INSTANCE_BYTES
        }
    }
    private val moving = HashMap<String, Moving>()
    private val planes = FloatArray(24)

    /** The sun each strip of the light map was last drawn under, and the strip to draw next. */
    private val lightSun = Array(SHADOW_STRIPS) { FloatArray(3) { Float.NaN } }
    private var nextStrip = 0
    private val meshes = HashMap<String, Mesh>()
    private val farMeshes = HashMap<String, Mesh>()
    private val layers = ArrayList<Layer>()
    private var cables: Cables? = null
    private lateinit var figureMesh: Mesh
    private var figureBones = 0
    private var bonesTexture = 0
    private var figureHeight = 0f
    private var figureUnit = 0f
    private var figureScale = 0f
    private var liftUnit = 0f
    private var cableColor = FloatArray(3)

    // The picture: multisampled color and depth, and where it's resolved for the fantasy finish.
    private var width = 0
    private var height = 0
    private var msaaFb = 0
    private var msaaColor = 0
    private var msaaDepth = 0
    private var resolved = 0
    private var resolvedFb = 0

    private var last = 0L
    private val perf = Perf()

    override fun onSurfaceCreated(gl: GL10?, config: EGLConfig?) {
        shadow = Program(GeneratedShaders.Shadow.FULL_SCREEN, GeneratedShaders.Shadow.SHADOW_FRAGMENT)
        shadowBuffer = UniformBuffer(shadowParams.floats.size)
        // The land and the realistic map's sky, from shared/shaders/terrain.wgsl: a fragment shader a style.
        val style = when {
            !snow -> if (fantasy) GeneratedShaders.Terrain.FANTASY_STREET_FRAGMENT else GeneratedShaders.Terrain.STREET_FRAGMENT
            fantasy -> GeneratedShaders.Terrain.FANTASY_SNOW_FRAGMENT
            realistic -> GeneratedShaders.Terrain.REAL_SNOW_FRAGMENT
            else -> GeneratedShaders.Terrain.TOON_FRAGMENT
        }
        terrain = Program(GeneratedShaders.Terrain.TERRAIN_VERTEX, style)
        landBuffer = UniformBuffer(landParams.floats.size)
        realBuffer = UniformBuffer(realParams.floats.size)
        // The grooves, from shared/shaders/groove.wgsl; the trails and cables, from lines.wgsl.
        groove = Program(GeneratedShaders.Groove.GROOVE_VERTEX, GeneratedShaders.Groove.GROOVE_FRAGMENT)
        grooveBuffer = UniformBuffer(grooveParams.floats.size)
        trail = Program(GeneratedShaders.Lines.TRAIL_VERTEX, GeneratedShaders.Lines.TRAIL_FRAGMENT)
        cable = Program(GeneratedShaders.Lines.CABLE_VERTEX, GeneratedShaders.Lines.CABLE_FRAGMENT)
        trailBuffer = UniformBuffer(trailParams.floats.size)
        cableBuffer = UniformBuffer(cableParams.floats.size)
        // The models and figures, from shared/shaders/models.wgsl; the fantasy and realistic finish, from finish.wgsl.
        model = Program(GeneratedShaders.Models.MESH_VERTEX, GeneratedShaders.Models.MODEL_FRAGMENT)
        figure = Program(GeneratedShaders.Models.FIGURE_VERTEX, GeneratedShaders.Models.MODEL_FRAGMENT)
        modelBuffer = UniformBuffer(modelParams.floats.size)
        finish = Program(
            GeneratedShaders.Finish.FULL_SCREEN,
            if (realistic) GeneratedShaders.Finish.REAL_FINISH_FRAGMENT else GeneratedShaders.Finish.FINISH_FRAGMENT,
        )
        finishBuffer = UniformBuffer(finishParams.floats.size)
        skyProgram = Program(GeneratedShaders.Terrain.SKY_VERTEX, GeneratedShaders.Terrain.SKY_FRAGMENT)
        empty = newVertexArray()

        // The land, and its light map at twice the grid's resolution.
        val land = scene.terrain()
        n = land.n.toInt()
        spacing = land.spacing
        heights = floatTexture(n, n, 1, direct(land.heights))
        topHeight = direct(land.heights).order(ByteOrder.LITTLE_ENDIAN).asFloatBuffer().let { b -> (0 until b.limit()).maxOfOrNull { b[it] } ?: 0f }
        gridIndices = gridIndices(n)
        snowNames = SnowNames.of(scene)
        lightSize = 2 * (n - 1)
        lightSun.forEach { it.fill(Float.NaN) }
        nextStrip = 0
        light = colorTexture(lightSize, lightSize)
        lightFb = framebufferFor(light)
        tracks = colorTexture(TRACKS_SIZE, TRACKS_SIZE)
        tracksFb = framebufferFor(tracks)
        map = mapTexture()
        // A fresh surface: what's marked is fetched again with the first frame.
        picked = colorTexture(1, 1, black())
        pickedCables = null
        marked = -1L
        // The realistic map's: the core's texture over the land, and its repeating detail tile, mipmapped.
        val lookBytes = scene.terrainLook()
        look = if (lookBytes != null) colorTexture(n, n, direct(lookBytes)) else colorTexture(1, 1, direct(byteArrayOf(-1, -128, -128, 0)))
        if (realistic) {
            val tile = detailTile()
            val side = tile.side.toInt()
            detail = colorTexture(side, side, direct(tile.rgba))
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_REPEAT)
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_REPEAT)
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR_MIPMAP_LINEAR)
            glGenerateMipmap(GL_TEXTURE_2D)
            detailCells = tile.cells.toFloat()
            detailGain = tile.slopeGain.toFloat()
            pisteFill = scene.pisteFill()
            detailSide = side.toFloat()
        } else {
            detail = colorTexture(1, 1, direct(byteArrayOf(-128, -128, -128, 0)))
        }

        points = dataTexture(scene.points())
        val runBytes = ByteBuffer.allocate(maxOf(1, runs.size) * 16).order(ByteOrder.LITTLE_ENDIAN)
        runs.forEach { runBytes.putFloat(it.offset.toFloat()).putFloat(it.count.toFloat()).putFloat(it.start).putFloat(0f) }
        runData = dataTexture(runBytes.array())

        liftUnit = scene.liftUnit()
        for (layer in scene.layers()) {
            val mesh = meshOf(layer.mesh)
            val far = farMeshOf(layer.mesh)
            // Kept here: each frame uploads those in view (drawLayer).
            val floats = direct(layer.instances).asFloatBuffer().let { b -> FloatArray(b.remaining()).also { b.get(it) } }
            layers += Layer(mesh, far, layer.sizing, floats)
        }
        scene.chairMeshes().forEach { meshOf(it); farMeshOf(it) }
        cables = cableMesh(scene.cables())
        cableColor = scene.cableColor().toFloatArray()

        val info = scene.figure()
        figureMesh = upload(info.mesh)
        figureBones = info.bones.toInt()
        figureHeight = info.height
        figureUnit = info.unit
        figureScale = info.scale
        bonesTexture = newTexture()
        last = 0L
    }

    override fun onSurfaceChanged(gl: GL10?, w: Int, h: Int) {
        width = w
        height = h
        if (msaaFb != 0) {
            glDeleteFramebuffers(2, intArrayOf(msaaFb, resolvedFb), 0)
            glDeleteRenderbuffers(2, intArrayOf(msaaColor, msaaDepth), 0)
            glDeleteTextures(1, intArrayOf(resolved), 0)
        }
        val rb = IntArray(2).also { glGenRenderbuffers(2, it, 0) }
        msaaColor = rb[0]
        msaaDepth = rb[1]
        val samples = minOf(SAMPLES, IntArray(1).also { glGetIntegerv(GL_MAX_SAMPLES, it, 0) }[0])
        glBindRenderbuffer(GL_RENDERBUFFER, msaaColor)
        glRenderbufferStorageMultisample(GL_RENDERBUFFER, samples, GL_RGBA8, w, h)
        glBindRenderbuffer(GL_RENDERBUFFER, msaaDepth)
        glRenderbufferStorageMultisample(GL_RENDERBUFFER, samples, GL_DEPTH_COMPONENT24, w, h)
        msaaFb = newFramebuffer()
        glBindFramebuffer(GL_FRAMEBUFFER, msaaFb)
        glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_RENDERBUFFER, msaaColor)
        glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_DEPTH_ATTACHMENT, GL_RENDERBUFFER, msaaDepth)
        check(glCheckFramebufferStatus(GL_FRAMEBUFFER) == GL_FRAMEBUFFER_COMPLETE) { "picture framebuffer incomplete" }
        resolved = colorTexture(w, h)
        resolvedFb = framebufferFor(resolved)
        glBindFramebuffer(GL_FRAMEBUFFER, 0)
    }

    override fun onDrawFrame(gl: GL10?) {
        perf.begin()
        val now = System.nanoTime()
        val dt = if (last == 0L) 0.0 else (now - last) / 1e9
        last = now
        val wDp = width / density
        val hDp = height / density
        perf.coreBegin()
        val f = scene.frame(dt, wDp.toDouble(), hDp.toDouble())
        perf.coreEnd()
        onFrame(f)
        draw(f, (now / 1e9 % 10_000).toFloat())
        onPicture?.let { hear ->
            if (f.clipS >= PICTURE_AT_S && width > 0 && height > 0) {
                onPicture = null
                hear(picture())
            }
        }
        perf.end(width, height)
    }

    /** The frame just drawn on the screen, in the card's shape, from its middle, small (web preview.ts keepPicture). */
    private fun picture(): Bitmap {
        val pixels = ByteBuffer.allocateDirect(width * height * 4).order(ByteOrder.nativeOrder())
        glReadPixels(0, 0, width, height, GL_RGBA, GL_UNSIGNED_BYTE, pixels)
        val frame = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888).apply { copyPixelsFromBuffer(pixels.rewind()) }
        // GL's rows go up from the bottom: the middle cut out in the card's shape, turned the right way up.
        val scale = minOf(width.toFloat() / PICTURE_W, height.toFloat() / PICTURE_H)
        val (w, h) = (PICTURE_W * scale).toInt() to (PICTURE_H * scale).toInt()
        val flip = android.graphics.Matrix().apply {
            postScale(PICTURE_W.toFloat() / w, -PICTURE_H.toFloat() / h)
        }
        val picture = Bitmap.createBitmap(frame, (width - w) / 2, (height - h) / 2, w, h, flip, true)
        frame.recycle()
        return picture
    }

    /**
     * Draws a frame onto the framebuffer bound as 0: the screen, or a video's (VideoRecorder).
     * `timeS` is the clock the land's shimmer runs on, in seconds.
     */
    fun draw(f: Frame, timeS: Float) {
        if (f.marked.toLong() != marked) mark(f.marked.toLong())
        val wDp = width / density
        val hDp = height / density
        val viewProj = f.viewProj.toFloatArray()
        val eye = f.eye.toFloatArray()
        val sunDir = f.sunDir.toFloatArray()
        val sunColor = f.sunColor.toFloatArray()
        val halfSize = (n - 1) * spacing * 0.5f

        glDisable(GL_CULL_FACE)
        glDisable(GL_DEPTH_TEST)
        glBindVertexArray(empty)

        // The grooves skied so far, max-blended so crossing tracks don't dig deeper than one.
        glBindFramebuffer(GL_FRAMEBUFFER, tracksFb)
        glViewport(0, 0, TRACKS_SIZE, TRACKS_SIZE)
        glClearColor(0f, 0f, 0f, 0f)
        glClear(GL_COLOR_BUFFER_BIT)
        if (!perf.skip("tracks") && snow && f.grooveHalfM > 0 && maxCount > 0) {
            glEnable(GL_BLEND)
            glBlendEquation(GL_MAX)
            glBlendFunc(GL_ONE, GL_ONE)
            grooveParams.time = f.time
            grooveParams.stagger = 1f
            grooveParams.sampleS = sampleS
            grooveParams.halfSize = halfSize
            grooveParams.maxCount = maxCount
            grooveParams.halfM = f.grooveHalfM
            grooveBuffer.write(grooveParams.floats)
            groove.use()
            groove.block(GeneratedShaders.Groove.BLOCK_GROOVE, 0, grooveBuffer)
            groove.texture(GeneratedShaders.Groove.TEXTURE_POINTS, 0, points)
            groove.texture(GeneratedShaders.Groove.TEXTURE_RUNS, 1, runData)
            glDrawArraysInstanced(GL_TRIANGLES, 0, 6, runs.size * maxCount)
            glBlendEquation(GL_FUNC_ADD)
            glDisable(GL_BLEND)
        }

        if (!perf.skip("shadow")) drawShadows(sunDir)

        // The picture.
        glBindFramebuffer(GL_FRAMEBUFFER, msaaFb)
        glViewport(0, 0, width, height)
        val sky = if (fantasy) Look.FantasyMap.sky.floats() else SKY
        glClearColor(sky[0], sky[1], sky[2], 1f)
        glClearDepthf(1f)
        glClear(GL_COLOR_BUFFER_BIT or GL_DEPTH_BUFFER_BIT)
        glEnable(GL_DEPTH_TEST)
        glDepthMask(true)
        glDepthFunc(GL_LESS)
        landParams.viewProj(viewProj)
        landParams.eye(eye)
        landParams.spacing = spacing
        landParams.sunDir(sunDir)
        landParams.fogNear = f.fogNear
        landParams.sunColor(sunColor)
        landParams.fogFar = f.fogFar
        landParams.time = timeS
        landParams.trackStep = 1.5f / TRACKS_SIZE
        landParams.n = n
        landBuffer.write(landParams.floats)
        if (realistic) {
            android.opengl.Matrix.invertM(invViewProj, 0, viewProj, 0)
            writeReal(invViewProj)
            realBuffer.write(realParams.floats)
        }
        terrain.use()
        bindLand(terrain)
        terrain.texture(GeneratedShaders.Terrain.TEXTURE_LIGHT, 1, light)
        terrain.texture(GeneratedShaders.Terrain.TEXTURE_TRACKS, 2, tracks)
        terrain.texture(GeneratedShaders.Terrain.TEXTURE_MAP, 3, map)
        terrain.texture(GeneratedShaders.Terrain.TEXTURE_LOOK, 4, look)
        terrain.texture(GeneratedShaders.Terrain.TEXTURE_DETAIL, 5, detail)
        terrain.texture(GeneratedShaders.Terrain.TEXTURE_PICKED, 6, picked)
        glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, gridIndices)
        if (!perf.skip("terrain")) glDrawElements(GL_TRIANGLES, (n - 1) * (n - 1) * 6, GL_UNSIGNED_INT, 0)
        glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, 0)
        // The realistic map's sky, on the far plane: only where the land left the depth clear.
        if (realistic) {
            glDepthFunc(GL_LEQUAL)
            glDepthMask(false)
            skyProgram.use()
            bindLand(skyProgram)
            glBindVertexArray(empty)
            glDrawArrays(GL_TRIANGLES, 0, 3)
            glDepthMask(true)
        }
        // The pistes' names on the snow, over the land and under what stands on it.
        if (!perf.skip("names")) snowNames?.draw(f.groundEms, f.groundFades, f.groundKinds, viewProj, eye, f.fogNear, f.fogFar, heights, n, spacing)

        glDepthFunc(GL_LEQUAL)
        val t = Look.Realistic.Tuning
        modelParams.viewProj(viewProj)
        modelParams.sunDir(sunDir)
        modelParams.sunColor(sunColor)
        modelParams.realistic = if (realistic) 1 else 0
        modelParams.exposure = t.exposure.toFloat()
        modelParams.tonemap = t.tonemap.toFloat()
        modelParams.sunStrength = t.sunStrength.toFloat()
        modelParams.skyStrength = t.skyStrength.toFloat()
        modelParams.pxPerUnitDepth = PX_PER_UNIT_DEPTH
        // What pulses (a station in preparation), on the land's clock.
        modelParams.seconds = timeS % 3600f
        // For the models that keep a size on screen (a station's status ball), as the figures.
        modelParams.viewPxY = hDp
        model.use()
        // Trees and houses, then the lifts that stand still: those in view.
        frustum(viewProj)
        for (layer in layers) if (layer.sizing == Sizing.PROP) drawLayer(layer, f.propUnit, viewProj)
        for (layer in layers) if (layer.sizing == Sizing.LIFT) drawLayer(layer, liftUnit, viewProj)
        if (!perf.skip("cables")) drawCables(viewProj, wDp, hDp)
        if (f.trailCount > 0u && !perf.skip("trails")) drawTrails(f, viewProj, wDp, hDp)

        // What moves: the chairs, then the figures.
        model.use()
        for (chairs in f.chairs) {
            val layer = moving.getOrPut(chairs.mesh) { Moving(meshOf(chairs.mesh), farMeshOf(chairs.mesh)) }
            layer.take(chairs.instances)
            drawLayer(layer, liftUnit, viewProj)
        }
        if (!perf.skip("figures")) drawFigures(f, viewProj, sunDir, sunColor, wDp, hDp)

        // Onto the screen: straight, or through the fantasy or realistic map's finish. Always resolved into an
        // RGBA8 texture first: GLES 3 only blits from a multisampled buffer into one of the same
        // format, and the window's (RGB888 where there's no alpha, as on the emulator) may differ.
        glDisable(GL_DEPTH_TEST)
        glDisable(GL_CULL_FACE)
        glBindFramebuffer(GL_READ_FRAMEBUFFER, msaaFb)
        glBindFramebuffer(GL_DRAW_FRAMEBUFFER, resolvedFb)
        glBlitFramebuffer(0, 0, width, height, 0, 0, width, height, GL_COLOR_BUFFER_BIT, GL_NEAREST)
        if (!fantasy && !realistic) {
            glBindFramebuffer(GL_READ_FRAMEBUFFER, resolvedFb)
            glBindFramebuffer(GL_DRAW_FRAMEBUFFER, 0)
            glBlitFramebuffer(0, 0, width, height, 0, 0, width, height, GL_COLOR_BUFFER_BIT, GL_NEAREST)
        } else {
            glBindFramebuffer(GL_FRAMEBUFFER, 0)
            glViewport(0, 0, width, height)
            glBindVertexArray(empty)
            finishParams.vignette = Look.Realistic.Tuning.vignette.toFloat()
            finishBuffer.write(finishParams.floats)
            finish.use()
            finish.block(GeneratedShaders.Finish.BLOCK_FINISH, 0, finishBuffer)
            finish.texture(GeneratedShaders.Finish.TEXTURE_FRAME, 0, resolved)
            glDrawArrays(GL_TRIANGLES, 0, 3)
        }
        glBindFramebuffer(GL_FRAMEBUFFER, 0)
    }

    /**
     * The mountains' shadows under the sun, a strip of the light map a frame: the sun moves a
     * fraction of a degree a frame, so a strip a frame keeps up, at an eighth of the cost. A
     * strip already drawn under this sun is left; the first frame draws them all, and so does one
     * whose sun jumped (a seek), so the strips never show.
     */
    private fun drawShadows(sunDir: FloatArray) {
        val all = perf.skip("allstrips") || lightSun.any { it[0].isNaN() || it[0] * sunDir[0] + it[1] * sunDir[1] + it[2] * sunDir[2] < SUN_JUMP }
        var drawn = 0
        for (step in 0 until SHADOW_STRIPS) {
            if (!all && drawn == 1) break
            val strip = (nextStrip + step) % SHADOW_STRIPS
            if (!perf.skip("allstrips") && lightSun[strip].contentEquals(sunDir)) continue
            if (drawn == 0) {
                glBindFramebuffer(GL_FRAMEBUFFER, lightFb)
                glViewport(0, 0, lightSize, lightSize)
                glEnable(GL_SCISSOR_TEST)
                shadow.use()
                shadowParams.sunDir(sunDir)
                shadowParams.spacing = spacing
                shadowParams.lightSize = lightSize.toFloat()
                shadowParams.top = topHeight
                shadowParams.n = n
                shadowBuffer.write(shadowParams.floats)
                shadow.block(GeneratedShaders.Shadow.BLOCK_SHADOW, 0, shadowBuffer)
                shadow.texture(GeneratedShaders.Shadow.TEXTURE_HEIGHTS, 0, heights)
            }
            val from = lightSize * strip / SHADOW_STRIPS
            val to = lightSize * (strip + 1) / SHADOW_STRIPS
            glScissor(0, from, lightSize, to - from)
            glDrawArrays(GL_TRIANGLES, 0, 3)
            sunDir.copyInto(lightSun[strip])
            nextStrip = (strip + 1) % SHADOW_STRIPS
            drawn++
        }
        if (drawn > 0) glDisable(GL_SCISSOR_TEST)
    }

    /** Two triangles a cell of the n×n grid, as indices of its points (row-major). */
    private fun gridIndices(n: Int): Int {
        val cells = n - 1
        val indices = ByteBuffer.allocateDirect(cells * cells * 6 * 4).order(ByteOrder.nativeOrder()).asIntBuffer()
        for (row in 0 until cells) {
            for (col in 0 until cells) {
                val a = row * n + col
                indices.put(a).put(a + 1).put(a + n).put(a + n).put(a + 1).put(a + n + 1)
            }
        }
        indices.flip()
        val buffer = newBuffer()
        glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, buffer)
        glBufferData(GL_ELEMENT_ARRAY_BUFFER, cells * cells * 6 * 4, indices, GL_STATIC_DRAW)
        glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, 0)
        return buffer
    }

    /** The terrain program's uniforms and heights, for the land and the sky. */
    private fun bindLand(program: Program) {
        program.block(GeneratedShaders.Terrain.BLOCK_LAND, 0, landBuffer)
        program.block(GeneratedShaders.Terrain.BLOCK_REAL, 1, realBuffer)
        program.texture(GeneratedShaders.Terrain.TEXTURE_HEIGHTS, 0, heights)
    }

    /** The realistic map's numbers (look.json realistic.tuning), its sky's ray and its detail tile's frame. */
    private fun writeReal(invViewProj: FloatArray) {
        val t = Look.Realistic.Tuning
        realParams.invViewProj(invViewProj)
        realParams.exposure = t.exposure.toFloat()
        realParams.tonemap = t.tonemap.toFloat()
        realParams.sunStrength = t.sunStrength.toFloat()
        realParams.skyStrength = t.skyStrength.toFloat()
        realParams.wrap = t.wrap.toFloat()
        realParams.aoStrength = t.aoStrength.toFloat()
        realParams.rockFrom = t.rockFrom.toFloat()
        realParams.rockTo = t.rockTo.toFloat()
        realParams.gullySnow = t.gullySnow.toFloat()
        realParams.northSnow = t.northSnow.toFloat()
        realParams.forest = t.forest.toFloat()
        realParams.detail = t.detail.toFloat()
        realParams.haze = t.haze.toFloat()
        realParams.sparkle = t.sparkle.toFloat()
        realParams.pisteAccent = t.pisteAccent.toFloat()
        realParams.pisteFill = pisteFill
        realParams.groomed = t.groomed.toFloat()
        realParams.sunDisc = t.sunDisc.toFloat()
        realParams.detailCells = detailCells
        realParams.detailGain = detailGain
        realParams.detailSide = detailSide
    }

    /** The clip space's six planes, `a, b, c, d` each, from a column-major matrix: inside where all are ≥ 0. */
    private fun frustum(m: FloatArray) {
        for (k in 0 until 6) {
            val row = k / 2
            val sign = if (k % 2 == 0) 1f else -1f
            for (c in 0 until 4) planes[k * 4 + c] = m[c * 4 + 3] + sign * m[c * 4 + row]
        }
    }

    /** A layer's instances whose bounding sphere is in view, uploaded and drawn. */
    private fun drawLayer(layer: Instances, unit: Float, viewProj: FloatArray) {
        val bound = layer.near.bound
        val grow = INK_WIDTH + HALO_WIDTH
        val all = layer.instances
        val near = layer.nearOut
        val far = layer.farOut
        near.clear()
        far.clear()
        // A sphere's radius on screen, in pixels, is its radius times `focal` over its depth (w).
        val m = viewProj
        val focal = kotlin.math.sqrt(m[1] * m[1] + m[5] * m[5] + m[9] * m[9]) * height / 2
        val farBelow = farBelowPx(height)
        for (i in 0 until layer.count) {
            val o = i * INSTANCE_FLOATS
            val x = all[o]; val y = all[o + 1]; val z = all[o + 2]
            val radius = (bound.radius + bound.stretch * kotlin.math.abs(all[o + 5]) + bound.outward * grow) * all[o + 6] * unit
            var inside = true
            for (k in 0 until 6) {
                val a = planes[k * 4]; val b = planes[k * 4 + 1]; val c = planes[k * 4 + 2]
                val d = a * x + b * y + c * z + planes[k * 4 + 3]
                if (d < -radius * kotlin.math.sqrt(a * a + b * b + c * c)) { inside = false; break }
            }
            if (!inside) continue
            val w = m[3] * x + m[7] * y + m[11] * z + m[15]
            if (w > 0 && radius * focal < farBelow * w) far.put(all, o, INSTANCE_FLOATS) else near.put(all, o, INSTANCE_FLOATS)
        }
        near.flip()
        far.flip()
        drawInstances(layer.near, near, layer.count, unit)
        drawInstances(layer.far, far, layer.count, unit)
    }

    /** Draws `mesh` at the instances in `chosen`, of `most` it can have. */
    private fun drawInstances(mesh: Mesh, chosen: FloatBuffer, most: Int, unit: Float) {
        val count = chosen.limit() / INSTANCE_FLOATS
        if (count == 0) return
        glBindBuffer(GL_ARRAY_BUFFER, mesh.instances)
        glBufferData(GL_ARRAY_BUFFER, most * INSTANCE_BYTES, null, GL_DYNAMIC_DRAW) // a fresh buffer: no wait on the last frame's
        glBufferSubData(GL_ARRAY_BUFFER, 0, count * INSTANCE_BYTES, chosen)
        drawModel(mesh, count, unit)
    }

    /**
     * Below how many of the picture's pixels a model's bounding sphere's radius is drawn far, in
     * a picture `height` pixels tall: the look's size is in the wide view's pixels.
     */
    private fun farBelowPx(height: Int): Float = when {
        perf.skip("allfar") -> Float.MAX_VALUE
        perf.skip("allnear") -> 0f
        else -> (Look.Lift3d.farBelowPx * height / Look.wideViewPx).toFloat()
    }

    /** A model pass's outline: `color` null for the body, else pushed out `grow` model units (a figure's at least `px`). */
    private fun outline(color: FloatArray?, grow: Float, px: Float) {
        modelParams.flat = if (color != null) 1 else 0
        color?.let { modelParams.flatColor(it) }
        modelParams.grow = grow
        modelParams.inkPx = px
    }

    /** The halo first, leaving no depth, then the body, then the ink outline (meshes.ts). */
    private fun drawModel(mesh: Mesh, count: Int, unit: Float) {
        if (count == 0 || perf.skip("models")) return
        glBindVertexArray(mesh.vao)
        modelParams.unit = unit
        glEnable(GL_CULL_FACE)
        // On the realistic map, no outline: only the body.
        for (pass in if (realistic) 1..1 else 0..2) {
            when (pass) {
                0 -> { glCullFace(GL_FRONT); glDepthMask(false); outline(HALO, INK_WIDTH + HALO_WIDTH, 0f) }
                1 -> { glCullFace(GL_BACK); glDepthMask(true); outline(null, 0f, 0f) }
                else -> { glCullFace(GL_FRONT); outline(INK, INK_WIDTH, 0f) }
            }
            modelBuffer.write(modelParams.floats)
            model.block(GeneratedShaders.Models.BLOCK_MODEL, 0, modelBuffer)
            glDrawArraysInstanced(GL_TRIANGLES, 0, mesh.count, count)
        }
        glDisable(GL_CULL_FACE)
        glDepthMask(true)
    }

    private fun drawFigures(f: Frame, viewProj: FloatArray, sunDir: FloatArray, sunColor: FloatArray, wDp: Float, hDp: Float) {
        val count = f.figures.size / INSTANCE_BYTES
        if (count == 0) return
        glBindBuffer(GL_ARRAY_BUFFER, figureMesh.instances)
        glBufferData(GL_ARRAY_BUFFER, f.figures.size, direct(f.figures), GL_STREAM_DRAW)
        floatTexture(figureBones * 4, count, 4, direct(f.bones), bonesTexture)
        figure.use()
        figure.texture(GeneratedShaders.Models.TEXTURE_BONES, 0, bonesTexture)
        modelParams.unit = figureUnit
        modelParams.viewPxY = hDp
        modelParams.height = figureHeight
        glBindVertexArray(figureMesh.vao)
        glEnable(GL_CULL_FACE)
        val inkPx = Look.SkierMesh.inkMinPx.toFloat()
        val haloPx = (Look.SkierMesh.inkMinPx + Look.SkierMesh.haloMinPx).toFloat()
        for (pass in if (realistic) 1..1 else 0..2) {
            when (pass) {
                0 -> { glCullFace(GL_FRONT); glDepthMask(false); outline(HALO, INK_WIDTH + HALO_WIDTH, haloPx) }
                1 -> { glCullFace(GL_BACK); glDepthMask(true); outline(null, 0f, 0f) }
                else -> { glCullFace(GL_FRONT); outline(INK, INK_WIDTH, inkPx) }
            }
            modelBuffer.write(modelParams.floats)
            figure.block(GeneratedShaders.Models.BLOCK_MODEL, 0, modelBuffer)
            glDrawArraysInstanced(GL_TRIANGLES, 0, figureMesh.count, count)
        }
        glDisable(GL_CULL_FACE)
        glDepthMask(true)
    }

    /** The cables, then a picked lift's over them, wider and amber on a dark edge (web scene.ts setPickedCables). */
    private fun drawCables(viewProj: FloatArray, wDp: Float, hDp: Float) {
        if (cables == null && pickedCables == null) return
        cable.use()
        glEnable(GL_BLEND)
        glBlendFuncSeparate(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA, GL_ONE, GL_ONE_MINUS_SRC_ALPHA)
        glDepthMask(false)
        glBindVertexArray(empty)
        fun lines(pieces: Cables, halfPx: Float, rgb: FloatArray, alpha: Float) {
            cableParams.viewProj(viewProj)
            cableParams.viewPx(floatArrayOf(wDp, hDp))
            cableParams.halfPx = halfPx
            cableParams.color(floatArrayOf(rgb[0], rgb[1], rgb[2], alpha))
            cableBuffer.write(cableParams.floats)
            cable.block(GeneratedShaders.Lines.BLOCK_CABLE, 0, cableBuffer)
            cable.texture(GeneratedShaders.Lines.TEXTURE_ENDS, 0, pieces.texture)
            glDrawArraysInstanced(GL_TRIANGLES, 0, 6, pieces.count)
        }
        cables?.let { lines(it, 1.1f, cableColor, 0.9f) }
        pickedCables?.let {
            lines(it, 3.2f, PICKED_EDGE, 1f)
            lines(it, 2f, PICKED_CABLE, 1f)
        }
        glDepthMask(true)
        glDisable(GL_BLEND)
    }

    /** What's marked changed (Frame's `marked`): the picked lift's cables and the picked piste's mask, fetched again. */
    private fun mark(now: Long) {
        marked = now
        pickedCables?.let { glDeleteTextures(1, intArrayOf(it.texture), 0) }
        pickedCables = cableMesh(scene.pickedCables())
        val mask = scene.pickedPiste()
        if (mask == null) {
            colorTexture(1, 1, black(), picked)
            return
        }
        val bitmap = paint(mask.size.toInt(), android.graphics.Color.BLACK, mask.shapes)
        glBindTexture(GL_TEXTURE_2D, picked)
        GLUtils.texImage2D(GL_TEXTURE_2D, 0, bitmap, 0)
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR)
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR)
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE)
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE)
        bitmap.recycle()
    }

    private fun black(): ByteBuffer = ByteBuffer.allocateDirect(4).put(byteArrayOf(0, 0, 0, -1)).flip() as ByteBuffer

    private fun drawTrails(f: Frame, viewProj: FloatArray, wDp: Float, hDp: Float) {
        val colors = if (fantasy) Look.FantasyMap.trail else Look.Trail.speedColors
        val ramp = FloatArray(24)
        colors.forEachIndexed { i, c -> c.floats().copyInto(ramp, i * 4); ramp[i * 4 + 3] = Look.Trail.speedStops[i].toFloat() }
        trailParams.viewProj(viewProj)
        trailParams.viewPx(floatArrayOf(wDp, hDp))
        trailParams.time = f.time
        trailParams.stagger = 1f
        trailParams.sampleS = sampleS
        trailParams.trailCount = longestRun
        trailParams.fadePower = Look.Trail.fadePower.toFloat()
        trailParams.minAlpha = Look.Trail.minAlpha.toFloat()
        trailParams.trailWidthPx = Look.Rides.trailWidthPx.toFloat()
        trailParams.outlined = 1
        trailParams.runCount = runs.size
        trailParams.outline(if (fantasy) Look.FantasyMap.trailOutline.floats() else HALO)
        trailParams.ramp(ramp)
        trailBuffer.write(trailParams.floats)
        trail.use()
        trail.block(GeneratedShaders.Lines.BLOCK_TRAIL, 0, trailBuffer)
        trail.texture(GeneratedShaders.Lines.TEXTURE_POINTS, 0, points)
        trail.texture(GeneratedShaders.Lines.TEXTURE_RUNS, 1, runData)
        glEnable(GL_BLEND)
        glBlendFunc(GL_ONE, GL_ONE_MINUS_SRC_ALPHA) // premultiplied "over"
        glDepthMask(false)
        glBindVertexArray(empty)
        glDrawArraysInstanced(GL_TRIANGLES, 0, 6, runs.size * (longestRun + 1) * 2)
        glDepthMask(true)
        glDisable(GL_BLEND)
    }

    /** A model's vertices and a buffer for its instances, uploaded once. */
    private fun meshOf(name: String): Mesh = meshes.getOrPut(name) { upload(scene.mesh(name)) }

    /** The same with less detail, for where it's small on screen. */
    private fun farMeshOf(name: String): Mesh = farMeshes.getOrPut(name) { upload(scene.farMesh(name)) }

    private fun upload(vertices: ByteArray): Mesh {
        val vao = newVertexArray()
        val vbo = newBuffer()
        val instances = newBuffer()
        glBindVertexArray(vao)
        glBindBuffer(GL_ARRAY_BUFFER, vbo)
        glBufferData(GL_ARRAY_BUFFER, vertices.size, direct(vertices), GL_STATIC_DRAW)
        for (k in 0 until 4) {
            glEnableVertexAttribArray(k)
            glVertexAttribPointer(k, 4, GL_FLOAT, false, VERTEX_BYTES, k * 16)
        }
        glBindBuffer(GL_ARRAY_BUFFER, instances)
        for (k in 0 until 2) {
            glEnableVertexAttribArray(4 + k)
            glVertexAttribPointer(4 + k, 4, GL_FLOAT, false, INSTANCE_BYTES, k * 16)
            glVertexAttribDivisor(4 + k, 1)
        }
        glBindVertexArray(0)
        return Mesh(vao, instances, vertices.size / VERTEX_BYTES, boundOf(vertices))
    }

    private fun boundOf(vertices: ByteArray): Bound {
        val v = direct(vertices).asFloatBuffer()
        var radius = 0f; var stretch = 0f; var outward = 0f
        for (k in 0 until v.remaining() / VERTEX_FLOATS) {
            val o = k * VERTEX_FLOATS
            val x = v[o]; val y = v[o + 1]; val z = v[o + 2]
            radius = maxOf(radius, kotlin.math.sqrt(x * x + y * y + z * z))
            stretch = maxOf(stretch, kotlin.math.abs(v[o + 3]))
            val ox = v[o + 12]; val oy = v[o + 13]; val oz = v[o + 14]
            outward = maxOf(outward, kotlin.math.sqrt(ox * ox + oy * oy + oz * oz))
        }
        return Bound(radius, stretch, outward)
    }

    /** A lift's cables: their straight pieces, two (x, y, z, 0) each, as a data texture (shared/shaders/lines.wgsl). */
    private class Cables(val texture: Int, val count: Int)

    private fun cableMesh(segments: ByteArray): Cables? {
        val count = segments.size / 32
        if (count == 0) return null
        return Cables(dataTexture(segments), count)
    }

    /**
     * What tints the land: a ski day's pistes painted as the core lays them out (pistes.ts), white
     * where there are none; a ride's street map as the core repainted it, its alpha the water, or
     * without one its ground color, as land.
     */
    private fun mapTexture(): Int {
        scene.streetMap()?.let { street ->
            val size = street.size.toInt()
            return colorTexture(size, size, ByteBuffer.allocateDirect(street.rgba.size).put(street.rgba).flip() as ByteBuffer)
        }
        val pistes = scene.pistes()
        if (!snow || pistes == null) {
            val c = if (snow) Color.White else Look.Rides.Land.ground
            val pixel = ByteBuffer.allocateDirect(4).put(byteArrayOf(c.byte(c.red), c.byte(c.green), c.byte(c.blue), if (snow) -1 else 0)).flip() as ByteBuffer
            return colorTexture(1, 1, pixel)
        }
        val bitmap = paint(pistes.size.toInt(), android.graphics.Color.WHITE, pistes.shapes)
        val texture = newTexture()
        glBindTexture(GL_TEXTURE_2D, texture)
        GLUtils.texImage2D(GL_TEXTURE_2D, 0, bitmap, 0)
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR)
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR)
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE)
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE)
        bitmap.recycle()
        return texture
    }

    /** The core's shapes painted on `background`, `size` pixels a side: an area filled then edged, a line edge then fill. */
    private fun paint(size: Int, background: Int, shapes: List<PisteShape>): Bitmap {
        val bitmap = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bitmap)
        canvas.drawColor(background)
        val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            strokeJoin = Paint.Join.ROUND
            strokeCap = Paint.Cap.ROUND
        }
        for (shape in shapes) {
            val path = Path()
            val p = shape.points
            for (k in 0 until p.size / 2) {
                if (k == 0) path.moveTo(p[0], p[1]) else path.lineTo(p[k * 2], p[k * 2 + 1])
            }
            if (shape.area) {
                path.close()
                paint.style = Paint.Style.FILL
                paint.color = shape.fill.toInt()
                canvas.drawPath(path, paint)
                paint.style = Paint.Style.STROKE
                paint.color = shape.edge.toInt()
                paint.strokeWidth = shape.edgeWidth
                canvas.drawPath(path, paint)
            } else {
                paint.style = Paint.Style.STROKE
                paint.color = shape.edge.toInt()
                paint.strokeWidth = shape.edgeWidth
                canvas.drawPath(path, paint)
                paint.color = shape.fill.toInt()
                paint.strokeWidth = shape.fillWidth
                canvas.drawPath(path, paint)
            }
        }
        return bitmap
    }

    private companion object {
        /** A picked lift's cable: amber, on a dark edge, so it shows on snow, rock and the pistes' colours alike. */
        val PICKED_CABLE = floatArrayOf(1f, 0xB4 / 255f, 0f)
        val PICKED_EDGE = floatArrayOf(0x1A / 255f, 0x1A / 255f, 0x1A / 255f)
        /** When the card's picture is taken: the opening panorama, once its first frames are drawn (web preview.ts). */
        const val PICTURE_AT_S = 0.5
        /** The card's picture, in its card's shape (web preview.ts PICTURE_W, PICTURE_H). */
        const val PICTURE_W = 480
        const val PICTURE_H = 270
        const val SAMPLES = 4
        const val SHADOW_STRIPS = 8
        val SUN_JUMP = kotlin.math.cos(Math.toRadians(1.0)).toFloat() // further than this, all strips at once
        const val TRACKS_SIZE = 2048
        const val VERTEX_BYTES = 64 // 16 floats: MESH_FLOATS
        const val INSTANCE_BYTES = 32 // 8 floats
        const val INSTANCE_FLOATS = 8
        const val VERTEX_FLOATS = 16
        val SKY = Look.Shading.sky.map { it.toFloat() }.toFloatArray()
        val INK = Look.Toon.ink.floats()
        val HALO = floatArrayOf(1f, 1f, 1f)
        /** Pixels per unit at clip w 1, over the view's height: 0.5 / tan(fovy / 2), fovy 45°. */
        val PX_PER_UNIT_DEPTH = (0.5 / kotlin.math.tan(Math.PI / 8)).toFloat()
        val INK_WIDTH = Look.Lift3d.inkWidth.toFloat()
        val HALO_WIDTH = Look.Lift3d.haloWidth.toFloat()

        fun Color.floats() = floatArrayOf(red, green, blue)
        fun Color.byte(v: Float): Byte = (v * 255 + 0.5f).toInt().toByte()
    }
}
