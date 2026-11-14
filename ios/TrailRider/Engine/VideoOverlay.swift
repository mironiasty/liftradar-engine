import CoreVideo
import UIKit

/// A chip over the video: its text, after a piste's coloured dot or a lift's icon (web preview/overlay.ts Chip).
struct OverlayChip: Equatable {
    var text: String
    /// The widest its text gets (the distance at its total): the chip keeps that width, its digits as wide.
    var fit: String?
    /// On the right, under the one before (the resort, the lift or piste); else on the left.
    var right = false
    /// A piste's colour, by the sign's name: green, blue, red, black, orange.
    var dot: String?
    var lift = false
}

/// The preview's chips, the maps' credit and our logo, drawn over every frame of a video as
/// web/src/preview/overlay.ts draws them: the same sizes, in a preview's pixels scaled to the
/// video's, and the same colours. Drawn with Core Graphics straight into the encoder's picture.
final class VideoOverlay {
    private let width: CGFloat
    private let height: CGFloat
    private let credit: String?
    /// One preview pixel, and one of the chips (smaller on a narrow, upright video).
    private let u: CGFloat
    private let cu: CGFloat
    private let margin: CGFloat
    private let chipFont: UIFont
    private let brandFont: UIFont
    private let creditFont: UIFont
    private let logo = UIImage(named: "logo")
    private let digitW: CGFloat

    /// The chips are sized as on a preview this many pixels across its shorter side.
    private static let previewPx: CGFloat = 420
    /// A 9:16 video is narrow for its size: its chips are this much smaller, as the preview's.
    private static let tallChips: CGFloat = 0.75
    /// Our logo and name, and the maps' credit, in preview pixels (web/src/preview/overlay.ts: BRAND, CREDIT).
    private enum Brand { static let icon: CGFloat = 18, font: CGFloat = 9, pad: CGFloat = 3, padLeft: CGFloat = 6, margin: CGFloat = 10 }
    private enum Credit { static let font: CGFloat = 8, line: CGFloat = 10, padX: CGFloat = 4, padY: CGFloat = 1.5, margin: CGFloat = 8, gap: CGFloat = 8 }
    private static let chipBg = UIColor(red: 15 / 255, green: 30 / 255, blue: 43 / 255, alpha: 0.85)
    private static let accentOnDark = UIColor(red: 0x5F / 255, green: 0xE0 / 255, blue: 0xD2 / 255, alpha: 1)
    private static let dots: [String: UIColor] = [
        "green": UIColor(red: 0x2E / 255, green: 0x9E / 255, blue: 0x4F / 255, alpha: 1),
        "blue": UIColor(red: 0x2F / 255, green: 0x6F / 255, blue: 0xDB / 255, alpha: 1),
        "red": UIColor(red: 0xD9 / 255, green: 0x36 / 255, blue: 0x3E / 255, alpha: 1),
        "black": UIColor(red: 0x1B / 255, green: 0x1F / 255, blue: 0x2A / 255, alpha: 1),
        "orange": UIColor(red: 0xF0 / 255, green: 0x8A / 255, blue: 0x24 / 255, alpha: 1),
    ]

    init(width: Int, height: Int, credit: String?) {
        self.width = CGFloat(width)
        self.height = CGFloat(height)
        self.credit = credit
        u = min(self.width, self.height) / Self.previewPx
        cu = height > width ? u * Self.tallChips : u
        margin = 16 * u
        chipFont = UIFont(name: "Barlow-SemiBold", size: 14 * cu) ?? .boldSystemFont(ofSize: 14 * cu)
        brandFont = UIFont(name: "Unbounded-Bold", size: Brand.font * cu) ?? .boldSystemFont(ofSize: Brand.font * cu)
        creditFont = UIFont(name: "Barlow-Regular", size: Credit.font * u) ?? .systemFont(ofSize: Credit.font * u)
        let font = chipFont
        digitW = (0...9).map { ("\($0)" as NSString).size(withAttributes: [.font: font]).width }.max() ?? 0
    }

    /// Draws the overlay with these chips over the picture in `buffer` (BGRA, as the encoder takes it).
    func draw(_ chips: [OverlayChip], on buffer: CVPixelBuffer) {
        CVPixelBufferLockBaseAddress(buffer, [])
        defer { CVPixelBufferUnlockBaseAddress(buffer, []) }
        guard let context = CGContext(
            data: CVPixelBufferGetBaseAddress(buffer), width: CVPixelBufferGetWidth(buffer), height: CVPixelBufferGetHeight(buffer),
            bitsPerComponent: 8, bytesPerRow: CVPixelBufferGetBytesPerRow(buffer), space: CGColorSpace(name: CGColorSpace.sRGB)!,
            bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)
        else { return }
        // UIKit's way up: y down from the top, as the canvas's.
        context.translateBy(x: 0, y: height)
        context.scaleBy(x: 1, y: -1)
        UIGraphicsPushContext(context)
        defer { UIGraphicsPopContext() }
        drawChips(chips)
        let brandEnd = drawBrand()
        if let credit { drawCredit(credit, after: brandEnd) }
    }

    private func width(_ text: String, _ font: UIFont) -> CGFloat { (text as NSString).size(withAttributes: [.font: font]).width }

    private func drawChips(_ chips: [OverlayChip]) {
        let (padX, h, gap, mark) = (12 * cu, 32 * cu, 6 * cu, 14 * cu)
        var (x, y) = (margin, margin)
        var rightY = margin
        for chip in chips {
            let lead = chip.dot != nil ? 10 * cu + gap : chip.lift ? mark + gap : 0
            // A right chip keeps clear of the left ones on the first line (x is past them, and a gap).
            let leftEnd = chip.right && rightY == margin ? x : margin
            let room = width - margin - leftEnd - 2 * padX - lead
            var text = chip.text
            if chip.fit == nil {
                while text.count > 1 && width(text, chipFont) > room { text = String(text.dropLast(2)) + "…" }
            }
            let w = 2 * padX + lead + (chip.fit.map(tabularWidth) ?? width(text, chipFont))
            if chip.right {
                drawChip(chip, text, CGRect(x: width - margin - w, y: rightY, width: w, height: h), padX: padX, lead: lead, mark: mark)
                rightY += h + gap
            } else {
                if x > margin && x + w > width - margin { (x, y) = (margin, y + h + gap) }
                drawChip(chip, text, CGRect(x: x, y: y, width: w, height: h), padX: padX, lead: lead, mark: mark)
                x += w + gap
            }
        }
    }

    private func tabularWidth(_ text: String) -> CGFloat {
        text.reduce(0) { $0 + ($1.isASCII && $1.isNumber ? digitW : width(String($1), chipFont)) }
    }

    private func drawChip(_ chip: OverlayChip, _ text: String, _ r: CGRect, padX: CGFloat, lead: CGFloat, mark: CGFloat) {
        pill(r)
        var at = r.minX + padX
        if let name = chip.dot, let color = Self.dots[name] {
            let dot = UIBezierPath(ovalIn: CGRect(x: at, y: r.midY - 5 * cu, width: 10 * cu, height: 10 * cu))
            color.setFill()
            dot.fill()
            UIColor.white.setStroke()
            dot.lineWidth = 1.5 * cu
            dot.stroke()
        } else if chip.lift {
            let scale = mark / 16
            let origin = CGPoint(x: at, y: r.minY + (r.height - mark) / 2)
            let p = { (x: CGFloat, y: CGFloat) in CGPoint(x: origin.x + x * scale, y: origin.y + y * scale) }
            UIColor.white.set()
            let cable = UIBezierPath()
            cable.move(to: p(1, 3.5))
            cable.addLine(to: p(15, 1))
            cable.lineWidth = 1.6 * scale
            cable.lineCapStyle = .round
            cable.stroke()
            let hanger = UIBezierPath()
            hanger.move(to: p(8, 2.3))
            hanger.addLine(to: p(8, 5.5))
            hanger.lineWidth = 1.6 * scale
            hanger.stroke()
            UIBezierPath(roundedRect: CGRect(origin: p(4, 6), size: CGSize(width: 8 * scale, height: 7.5 * scale)), cornerRadius: 2 * scale).fill()
        }
        at += lead
        let attributes: [NSAttributedString.Key: Any] = [.font: chipFont, .foregroundColor: UIColor.white]
        let y = middle(chipFont, r.midY + cu)
        guard chip.fit != nil else {
            (text as NSString).draw(at: CGPoint(x: at, y: y), withAttributes: attributes)
            return
        }
        for c in text {
            let s = String(c)
            let cw = width(s, chipFont)
            let cell = c.isASCII && c.isNumber ? digitW : cw
            (s as NSString).draw(at: CGPoint(x: at + (cell - cw) / 2, y: y), withAttributes: attributes)
            at += cell
        }
    }

    /// Our logo and name, bottom left: as small as the chips on a narrow video. Returns where it ends on the right.
    private func drawBrand() -> CGFloat {
        let (size, pad) = (Brand.icon * cu, Brand.pad * cu)
        let (trail, rider) = (width("TRAIL", brandFont), width("RIDER", brandFont))
        let brandH = size + 2 * pad
        let padLeft = Brand.padLeft * cu // keeps the icon clear of the pill's round end
        let brandW = padLeft + size + 2 * pad + trail + rider + 3 * pad
        let (bx, by) = (Brand.margin * cu, height - Brand.margin * cu - brandH)
        pill(CGRect(x: bx, y: by, width: brandW, height: brandH))
        logo?.draw(in: CGRect(x: bx + padLeft, y: by + pad, width: size, height: size))
        let tx = bx + padLeft + size + 2 * pad
        let y = middle(brandFont, by + brandH / 2 + 0.6 * cu)
        ("TRAIL" as NSString).draw(at: CGPoint(x: tx, y: y), withAttributes: [.font: brandFont, .foregroundColor: UIColor.white])
        ("RIDER" as NSString).draw(at: CGPoint(x: tx + trail, y: y), withAttributes: [.font: brandFont, .foregroundColor: Self.accentOnDark])
        return bx + brandW
    }

    /// The maps' credit, bottom right, beside the logo: over two lines, broken between its sources, when one is too long.
    private func drawCredit(_ text: String, after brandEnd: CGFloat) {
        let (pad, lineH, right) = (Credit.padX * u, Credit.line * u, Credit.margin * u)
        let room = width - right - (brandEnd + Credit.gap * u) - 2 * pad
        let lines = creditLines(text) { width($0, creditFont) <= room }
        let w = (lines.map { width($0, creditFont) }.max() ?? 0) + 2 * pad
        let ch = CGFloat(lines.count) * lineH + 2 * Credit.padY * u
        let r = CGRect(x: width - right - w, y: height - right - ch, width: w, height: ch)
        UIColor(white: 1, alpha: 0.85).setFill()
        UIBezierPath(roundedRect: r, cornerRadius: 3 * u).fill()
        let color = UIColor(red: 0x33 / 255, green: 0x33 / 255, blue: 0x33 / 255, alpha: 1)
        for (i, line) in lines.enumerated() {
            let y = middle(creditFont, r.minY + Credit.padY * u + (CGFloat(i) + 0.5) * lineH + 0.4 * u)
            (line as NSString).draw(at: CGPoint(x: r.maxX - pad - width(line, creditFont), y: y), withAttributes: [.font: creditFont, .foregroundColor: color])
        }
    }

    private func pill(_ r: CGRect) {
        Self.chipBg.setFill()
        UIBezierPath(roundedRect: r, cornerRadius: r.height / 2).fill()
    }

    /// Where a line's top goes for the line to sit centred on `y`, as canvas's `textBaseline = 'middle'`.
    private func middle(_ font: UIFont, _ y: CGFloat) -> CGFloat { y - font.lineHeight / 2 }
}

/// The credit's lines: all on one when it fits, else broken between its sources (at " · "), as
/// many on each line as fit (web/src/preview/credit.ts).
func creditLines(_ text: String, fits: (String) -> Bool) -> [String] {
    var lines: [String] = []
    var line = ""
    for part in text.components(separatedBy: " · ") {
        let longer = line.isEmpty ? part : "\(line) · \(part)"
        if line.isEmpty || fits(longer) {
            line = longer
        } else {
            lines.append(line)
            line = part
        }
    }
    return lines + [line]
}
