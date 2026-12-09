package eu.liftradar.trailrider.engine

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Typeface
import android.opengl.GLES30.GL_ARRAY_BUFFER
import android.opengl.GLES30.GL_BLEND
import android.opengl.GLES30.GL_FLOAT
import android.opengl.GLES30.GL_LINEAR
import android.opengl.GLES30.GL_LINEAR_MIPMAP_LINEAR
import android.opengl.GLES30.GL_ONE
import android.opengl.GLES30.GL_ONE_MINUS_SRC_ALPHA
import android.opengl.GLES30.GL_SRC_ALPHA
import android.opengl.GLES30.GL_STATIC_DRAW
import android.opengl.GLES30.GL_TEXTURE_2D
import android.opengl.GLES30.GL_TEXTURE_MAG_FILTER
import android.opengl.GLES30.GL_TEXTURE_MIN_FILTER
import android.opengl.GLES30.GL_TRIANGLES
import android.opengl.GLES30.glBindBuffer
import android.opengl.GLES30.glBindTexture
import android.opengl.GLES30.glBindVertexArray
import android.opengl.GLES30.glBlendFuncSeparate
import android.opengl.GLES30.glBufferData
import android.opengl.GLES30.glDepthMask
import android.opengl.GLES30.glDisable
import android.opengl.GLES30.glDrawArraysInstanced
import android.opengl.GLES30.glEnable
import android.opengl.GLES30.glEnableVertexAttribArray
import android.opengl.GLES30.glGenerateMipmap
import android.opengl.GLES30.glTexParameteri
import android.opengl.GLES30.glVertexAttribDivisor
import android.opengl.GLES30.glVertexAttribPointer
import eu.liftradar.trailrider.core.GlyphAtlas
import eu.liftradar.trailrider.core.Scene
import java.nio.ByteBuffer
import kotlin.math.ceil
import kotlin.math.sqrt

/**
 * The pistes' and lifts' names on the snow (shared/shaders/ground_text.wgsl; the core's scene/ground_names.rs): the names'
 * characters drawn once in the phone's bold font into an atlas, handed to the core, which lays the names out along
 * their pistes; drawn each frame at the size the frame says (Frame's groundEm), with the land, after it. Made on
 * the GL thread, with its context.
 */
internal class SnowNames private constructor(
    private val program: Program,
    private val buffer: UniformBuffer,
    private val vao: Int,
    private val count: Int,
    private val atlas: Int,
    private val spreadPx: Float,
    private val emPx: Float,
) {
    private val params = GeneratedShaders.GroundText.GroundTextParams()

    /**
     * The names at sizes `ems` (metres an em) as much as `fades` says, the pistes' and the lifts' as much as `kinds` says,
     * on the land in `heights` (n points a side, `spacing` apart).
     */
    fun draw(
        ems: List<Float>,
        fades: List<Float>,
        kinds: List<Float>,
        viewProj: FloatArray,
        eye: FloatArray,
        fogNear: Float,
        fogFar: Float,
        heights: Int,
        n: Int,
        spacing: Float,
    ) {
        if (fades.none { it > 0f }) return
        params.viewProj(viewProj)
        params.eye(eye)
        params.spacing = spacing
        params.n = n
        params.fogNear = fogNear
        params.fogFar = fogFar
        params.ems(FloatArray(4) { ems.getOrElse(it) { 0f } })
        params.fades(FloatArray(4) { fades.getOrElse(it) { 0f } })
        params.kinds(FloatArray(2) { kinds.getOrElse(it) { 1f } })
        params.spreadPx = spreadPx
        params.emPx = emPx
        params.edgeEm = EDGE_EM
        params.lift = LIFT_M
        buffer.write(params.floats)
        program.use()
        program.block(GeneratedShaders.GroundText.BLOCK_TEXT, 0, buffer)
        program.texture(GeneratedShaders.GroundText.TEXTURE_HEIGHTS, 0, heights)
        program.texture(GeneratedShaders.GroundText.TEXTURE_ATLAS, 1, atlas)
        glEnable(GL_BLEND)
        glBlendFuncSeparate(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA, GL_ONE, GL_ONE_MINUS_SRC_ALPHA)
        glDepthMask(false)
        glBindVertexArray(vao)
        glDrawArraysInstanced(GL_TRIANGLES, 0, VERTICES, count)
        glBindVertexArray(0)
        glDepthMask(true)
        glDisable(GL_BLEND)
    }

    companion object {
        /** An em of the atlas, pixels, and the room round each glyph its distance field spreads into. */
        private const val EM_PX = 64f
        private const val PAD_PX = 10
        /** The edge round each letter, ems (inside the field's spread: PAD_PX / EM_PX). */
        private const val EDGE_EM = 0.11f
        /** Over the snow, metres. */
        private const val LIFT_M = 0.6f
        /** A glyph's vertices: its 4 × 2 grid of quads (ground_text.wgsl's GRID_U, GRID_V). */
        private const val VERTICES = 4 * 2 * 6
        /** A glyph's floats (the core's GLYPH_FLOATS): 6 vec4. */
        private const val GLYPH_BYTES = 24 * 4

        /** The scene's names on the snow, or null for a scene with none (a day, or a resort without named pistes). */
        fun of(scene: Scene): SnowNames? {
            val characters = scene.pisteNameCharacters()
            if (characters.isEmpty()) return null
            val text = scene.groundText(atlasOf(characters)) ?: return null
            val atlas = colorTexture(text.width.toInt(), text.height.toInt(), direct(text.field))
            glBindTexture(GL_TEXTURE_2D, atlas)
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR_MIPMAP_LINEAR)
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR)
            glGenerateMipmap(GL_TEXTURE_2D)
            val vao = newVertexArray()
            val vbo = newBuffer()
            glBindVertexArray(vao)
            glBindBuffer(GL_ARRAY_BUFFER, vbo)
            glBufferData(GL_ARRAY_BUFFER, text.glyphs.size, direct(text.glyphs), GL_STATIC_DRAW)
            for (k in 0 until 6) {
                glEnableVertexAttribArray(k)
                glVertexAttribPointer(k, 4, GL_FLOAT, false, GLYPH_BYTES, k * 16)
                glVertexAttribDivisor(k, 1)
            }
            glBindVertexArray(0)
            glBindBuffer(GL_ARRAY_BUFFER, 0)
            val program = Program(GeneratedShaders.GroundText.GLYPH_VERTEX, GeneratedShaders.GroundText.GLYPH_FRAGMENT)
            val buffer = UniformBuffer(GeneratedShaders.GroundText.GroundTextParams().floats.size)
            return SnowNames(program, buffer, vao, text.count.toInt(), atlas, text.spreadPx, text.emPx)
        }

        /** `characters` in the bold system font, white, each in a cell of a grid, as the core's GlyphAtlas says. */
        private fun atlasOf(characters: String): GlyphAtlas {
            val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
                textSize = EM_PX
                color = android.graphics.Color.WHITE
            }
            val metrics = paint.fontMetrics
            val advances = characters.map { paint.measureText(it.toString()) }
            val cellW = ceil(advances.maxOrNull() ?: EM_PX).toInt() + 2 * PAD_PX
            val cellH = ceil(metrics.descent - metrics.ascent).toInt() + 2 * PAD_PX
            val columns = maxOf(1, minOf(characters.length, ceil(sqrt(characters.length.toDouble() * cellH / cellW)).toInt()))
            val rows = (characters.length + columns - 1) / columns
            val bitmap = Bitmap.createBitmap(columns * cellW, rows * cellH, Bitmap.Config.ARGB_8888)
            val canvas = Canvas(bitmap)
            val baseline = PAD_PX - metrics.ascent
            characters.forEachIndexed { i, c ->
                canvas.drawText(c.toString(), (i % columns * cellW + PAD_PX).toFloat(), i / columns * cellH + baseline, paint)
            }
            val pixels = ByteBuffer.allocate(bitmap.byteCount)
            bitmap.copyPixelsToBuffer(pixels)
            bitmap.recycle()
            val rgba = pixels.array()
            val alpha = ByteArray(rgba.size / 4) { rgba[it * 4 + 3] }
            return GlyphAtlas(
                characters = characters,
                advances = advances.map { it / EM_PX },
                columns = columns.toUInt(),
                cellW = cellW.toUInt(),
                cellH = cellH.toUInt(),
                emPx = EM_PX,
                baselinePx = baseline,
                padPx = PAD_PX.toFloat(),
                alpha = alpha,
            )
        }
    }
}
