package eu.liftradar.trailrider.engine

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.PorterDuff
import android.graphics.RectF
import android.graphics.Typeface
import androidx.core.content.res.ResourcesCompat
import eu.liftradar.trailrider.R

/** A chip over the video: its text, after a piste's coloured dot or a lift's icon (web preview/overlay.ts Chip). */
data class OverlayChip(
    val text: String,
    /** The widest its text gets (the distance at its total): the chip keeps that width, its digits as wide. */
    val fit: String? = null,
    /** On the right, under the one before (the resort, the lift or piste); else on the left. */
    val right: Boolean = false,
    /** A piste's colour, by the sign's name: green, blue, red, black, orange. */
    val dot: String? = null,
    val lift: Boolean = false,
)

/**
 * The preview's chips, the maps' credit and our logo, drawn over every frame of a video as
 * web/src/preview/overlay.ts draws them: the same sizes, in a preview's pixels scaled to the
 * video's, and the same colours.
 */
class VideoOverlay(context: Context, private val width: Int, private val height: Int, private val credit: String?) {
    val bitmap: Bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
    private val canvas = Canvas(bitmap)

    /** One preview pixel, and one of the chips (smaller on a narrow, upright video). */
    private val u = minOf(width, height) / PREVIEW_PX
    private val cu = if (height > width) u * TALL_CHIPS else u
    private val margin = 16 * u

    private val chipText = paint(ResourcesCompat.getFont(context, R.font.barlow_semi_bold), 14 * cu, Color.WHITE)
    private val brandText = paint(ResourcesCompat.getFont(context, R.font.unbounded_bold), BRAND_FONT * cu, Color.WHITE)
    private val creditText = paint(ResourcesCompat.getFont(context, R.font.barlow_regular), CREDIT_FONT * u, 0xFF333333.toInt())
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val stroke = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        color = Color.WHITE
    }
    private val logo = BitmapFactory.decodeResource(context.resources, R.drawable.logo)
    private val digitW = (0..9).maxOf { chipText.measureText(it.toString()) }

    private var drawn: List<OverlayChip>? = null

    /** Draws the overlay with these chips; false when they're as last time, so the picture is the same. */
    fun draw(chips: List<OverlayChip>): Boolean {
        if (chips == drawn) return false
        drawn = chips
        canvas.drawColor(Color.TRANSPARENT, PorterDuff.Mode.CLEAR)
        drawChips(chips)
        val brandEnd = drawBrand()
        credit?.let { drawCredit(it, brandEnd) }
        return true
    }

    private fun drawChips(chips: List<OverlayChip>) {
        val padX = 12 * cu
        val h = 32 * cu
        val gap = 6 * cu
        val mark = 14 * cu
        var x = margin
        var y = margin
        var rightY = margin
        for (chip in chips) {
            val lead = if (chip.dot != null) 10 * cu + gap else if (chip.lift) mark + gap else 0f
            // A right chip keeps clear of the left ones on the first line (x is past them, and a gap).
            val leftEnd = if (chip.right && rightY == margin) x else margin
            val room = width - margin - leftEnd - 2 * padX - lead
            var text = chip.text
            if (chip.fit == null) while (text.length > 1 && chipText.measureText(text) > room) text = text.dropLast(2) + "…"
            val w = 2 * padX + lead + (chip.fit?.let(::tabularWidth) ?: chipText.measureText(text))
            if (chip.right) {
                drawChip(chip, text, width - margin - w, rightY, w, h, padX, lead, mark)
                rightY += h + gap
            } else {
                if (x > margin && x + w > width - margin) {
                    x = margin
                    y += h + gap
                }
                drawChip(chip, text, x, y, w, h, padX, lead, mark)
                x += w + gap
            }
        }
    }

    private fun tabularWidth(text: String) = text.sumOf { (if (it.isDigit()) digitW else chipText.measureText(it.toString())).toDouble() }.toFloat()

    private fun drawChip(chip: OverlayChip, text: String, x: Float, y: Float, w: Float, h: Float, padX: Float, lead: Float, mark: Float) {
        pill(x, y, w, h)
        var at = x + padX
        val dot = chip.dot?.let { DOTS[it] }
        if (dot != null) {
            fill.color = dot
            canvas.drawCircle(at + 5 * cu, y + h / 2, 5 * cu, fill)
            stroke.strokeWidth = 1.5f * cu
            canvas.drawCircle(at + 5 * cu, y + h / 2, 5 * cu, stroke)
        } else if (chip.lift) {
            canvas.save()
            canvas.translate(at, y + (h - mark) / 2)
            canvas.scale(mark / 16, mark / 16)
            stroke.strokeWidth = 1.6f
            stroke.strokeCap = Paint.Cap.ROUND
            canvas.drawLine(1f, 3.5f, 15f, 1f, stroke)
            stroke.strokeCap = Paint.Cap.BUTT
            canvas.drawLine(8f, 2.3f, 8f, 5.5f, stroke)
            fill.color = Color.WHITE
            canvas.drawRoundRect(RectF(4f, 6f, 12f, 13.5f), 2f, 2f, fill)
            canvas.restore()
        }
        at += lead
        val baseline = middle(chipText, y + h / 2 + cu)
        if (chip.fit == null) {
            canvas.drawText(text, at, baseline, chipText)
            return
        }
        for (c in text) {
            val s = c.toString()
            val cw = chipText.measureText(s)
            val cell = if (c.isDigit()) digitW else cw
            canvas.drawText(s, at + (cell - cw) / 2, baseline, chipText)
            at += cell
        }
    }

    /** Our logo and name, bottom left: as small as the chips on a narrow video. Returns where it ends on the right. */
    private fun drawBrand(): Float {
        val size = BRAND_ICON * cu
        val pad = BRAND_PAD * cu
        val trail = brandText.measureText("TRAIL")
        val rider = brandText.measureText("RIDER")
        val brandH = size + 2 * pad
        val padLeft = BRAND_PAD_LEFT * cu
        val brandW = padLeft + size + 2 * pad + trail + rider + 3 * pad
        val bx = BRAND_MARGIN * cu
        val by = height - BRAND_MARGIN * cu - brandH
        pill(bx, by, brandW, brandH)
        canvas.drawBitmap(logo, null, RectF(bx + padLeft, by + pad, bx + padLeft + size, by + pad + size), fill.apply { color = Color.WHITE })
        val tx = bx + padLeft + size + 2 * pad
        val baseline = middle(brandText, by + brandH / 2 + 0.6f * cu)
        brandText.color = Color.WHITE
        canvas.drawText("TRAIL", tx, baseline, brandText)
        brandText.color = ACCENT_ON_DARK
        canvas.drawText("RIDER", tx + trail, baseline, brandText)
        return bx + brandW
    }

    /** The maps' credit, bottom right, beside the logo: over two lines, broken between its sources, when one is too long. */
    private fun drawCredit(text: String, brandEnd: Float) {
        val pad = CREDIT_PAD_X * u
        val lineH = CREDIT_LINE * u
        val right = CREDIT_MARGIN * u
        val room = width - right - (brandEnd + CREDIT_GAP * u) - 2 * pad
        val lines = creditLines(text) { creditText.measureText(it) <= room }
        val w = lines.maxOf { creditText.measureText(it) } + 2 * pad
        val ch = lines.size * lineH + 2 * CREDIT_PAD_Y * u
        val cx = width - right - w
        val cy = height - right - ch
        fill.color = Color.argb(217, 255, 255, 255)
        canvas.drawRoundRect(RectF(cx, cy, cx + w, cy + ch), 3 * u, 3 * u, fill)
        creditText.textAlign = Paint.Align.RIGHT
        lines.forEachIndexed { i, line ->
            canvas.drawText(line, cx + w - pad, middle(creditText, cy + CREDIT_PAD_Y * u + (i + 0.5f) * lineH + 0.4f * u), creditText)
        }
        creditText.textAlign = Paint.Align.LEFT
    }

    private fun pill(x: Float, y: Float, w: Float, h: Float) {
        fill.color = CHIP_BG
        canvas.drawRoundRect(RectF(x, y, x + w, y + h), h / 2, h / 2, fill)
    }

    private companion object {
        /** The chips are sized as on a preview this many pixels across its shorter side. */
        const val PREVIEW_PX = 420f

        /** A 9:16 video is narrow for its size: its chips are this much smaller, as the preview's. */
        const val TALL_CHIPS = 0.75f

        /** Our logo and name, and the maps' credit, in preview pixels (web/src/preview/overlay.ts: BRAND, CREDIT). */
        const val BRAND_ICON = 18f
        const val BRAND_FONT = 9f
        const val BRAND_PAD = 3f
        const val BRAND_PAD_LEFT = 6f // keeps the icon clear of the pill's round end
        const val BRAND_MARGIN = 10f
        const val CREDIT_FONT = 8f
        const val CREDIT_LINE = 10f
        const val CREDIT_PAD_X = 4f
        const val CREDIT_PAD_Y = 1.5f
        const val CREDIT_MARGIN = 8f
        const val CREDIT_GAP = 8f
        val CHIP_BG = Color.argb(217, 15, 30, 43) // tokens: night, 85 %
        val ACCENT_ON_DARK = Color.rgb(0x5F, 0xE0, 0xD2) // "Rider", readable on the dark chip
        val DOTS = mapOf(
            "green" to Color.rgb(0x2E, 0x9E, 0x4F),
            "blue" to Color.rgb(0x2F, 0x6F, 0xDB),
            "red" to Color.rgb(0xD9, 0x36, 0x3E),
            "black" to Color.rgb(0x1B, 0x1F, 0x2A),
            "orange" to Color.rgb(0xF0, 0x8A, 0x24),
        )

        fun paint(face: Typeface?, size: Float, color: Int) = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            typeface = face
            textSize = size
            this.color = color
        }

        /** The baseline that centres a line of text on `y`, as canvas's `textBaseline = 'middle'`. */
        fun middle(paint: Paint, y: Float) = y - (paint.descent() + paint.ascent()) / 2
    }
}

/**
 * The credit's lines: all on one when it fits, else broken between its sources (at " · "), as many
 * on each line as fit (web/src/preview/credit.ts).
 */
fun creditLines(text: String, fits: (String) -> Boolean): List<String> {
    val lines = mutableListOf<String>()
    var line = ""
    for (part in text.split(" · ")) {
        val longer = if (line.isEmpty()) part else "$line · $part"
        if (line.isEmpty() || fits(longer)) {
            line = longer
        } else {
            lines += line
            line = part
        }
    }
    return lines + line
}
