import CoreText
import Metal
import simd
import UIKit

/// The pistes' and lifts' names on the snow (shared/shaders/ground_text.wgsl; the core's scene/ground_names.rs), as Android's
/// SnowNames.kt and the web's snowNames.ts draw them: the names' characters drawn once in the system's bold font into
/// an atlas, handed to the core, which lays the names out along their pistes; drawn each frame at the sizes the frame
/// says (Frame's groundEms, groundFades), with the land, after it.
final class SnowNames {
    private let pipeline: MTLRenderPipelineState
    private let glyphs: MTLBuffer
    private let count: Int
    private let atlas: MTLTexture
    private let spreadPx: Float
    private let emPx: Float

    /// An em of the atlas, pixels, and the room round each glyph its distance field spreads into.
    private static let emPx: CGFloat = 64
    private static let padPx = 10
    /// The edge round each letter, ems (inside the field's spread: padPx / emPx).
    private static let edgeEm: Float = 0.11
    /// Over the snow, metres.
    private static let liftM: Float = 0.6
    /// A glyph's vertices: its 4 × 2 grid of quads (ground_text.wgsl's GRID_U, GRID_V).
    private static let vertices = 4 * 2 * 6
    /// A glyph's floats (the core's GLYPH_FLOATS): 6 vec4.
    private static let glyphBytes = 24 * 4

    private init(pipeline: MTLRenderPipelineState, glyphs: MTLBuffer, count: Int, atlas: MTLTexture, spreadPx: Float, emPx: Float) {
        self.pipeline = pipeline
        self.glyphs = glyphs
        self.count = count
        self.atlas = atlas
        self.spreadPx = spreadPx
        self.emPx = emPx
    }

    /// The scene's names on the snow, drawn into 4× multisampled `colorFormat` over depth32Float with the glyphs
    /// read from vertex buffer `slot`; nil for a scene with none (a day, or a resort without named pistes).
    static func of(_ scene: Scene, device: MTLDevice, queue: MTLCommandQueue, colorFormat: MTLPixelFormat, samples: Int, slot: Int) -> SnowNames? {
        let characters = scene.pisteNameCharacters()
        guard !characters.isEmpty, let text = scene.groundText(atlas: atlasOf(characters)), text.count > 0 else { return nil }
        do {
            let library = try device.makeLibrary(source: GeneratedShaders.GroundText.source, options: nil)
            let attributes = MTLVertexDescriptor()
            for k in 0..<6 {
                attributes.attributes[k].format = .float4
                attributes.attributes[k].offset = k * 16
                attributes.attributes[k].bufferIndex = slot
            }
            attributes.layouts[slot].stride = glyphBytes
            attributes.layouts[slot].stepFunction = .perInstance
            let d = MTLRenderPipelineDescriptor()
            d.vertexFunction = library.makeFunction(name: "glyphVertex")
            d.fragmentFunction = library.makeFunction(name: "glyphFragment")
            d.vertexDescriptor = attributes
            d.rasterSampleCount = samples
            d.depthAttachmentPixelFormat = .depth32Float
            let c = d.colorAttachments[0]!
            c.pixelFormat = colorFormat
            c.isBlendingEnabled = true
            c.sourceRGBBlendFactor = .sourceAlpha
            c.destinationRGBBlendFactor = .oneMinusSourceAlpha
            c.sourceAlphaBlendFactor = .one
            c.destinationAlphaBlendFactor = .oneMinusSourceAlpha
            let pipeline = try device.makeRenderPipelineState(descriptor: d)
            guard let glyphs = text.glyphs.withUnsafeBytes({ device.makeBuffer(bytes: $0.baseAddress!, length: text.glyphs.count) }),
                  let atlas = fieldTexture(device, queue, text)
            else { return nil }
            return SnowNames(pipeline: pipeline, glyphs: glyphs, count: Int(text.count), atlas: atlas, spreadPx: text.spreadPx, emPx: text.emPx)
        } catch {
            print("TrailRider snow names: \(error)")
            return nil
        }
    }

    /// The names at sizes `ems` (metres an em) as much as `fades` says, the pistes' and the lifts' as much as `kinds`
    /// says, on the land in `heights` (n points a side,
    /// `spacing` apart), into `pass` with `depth` (tested, not written).
    func draw(_ pass: MTLRenderCommandEncoder, depth: MTLDepthStencilState, ems: [Float], fades: [Float], kinds: [Float], viewProj: simd_float4x4,
              eye: SIMD3<Float>, fogNear: Float, fogFar: Float, heights: MTLTexture, n: Int, spacing: Float, slot: Int) {
        guard fades.contains(where: { $0 > 0 }) else { return }
        typealias Slot = GeneratedShaders.GroundText.Slot
        var u = GeneratedShaders.GroundText.GroundTextParams()
        u.viewProj = viewProj
        u.eye = eye
        u.spacing = spacing
        u.n = UInt32(n)
        u.fogNear = fogNear
        u.fogFar = fogFar
        let four = { (v: [Float]) in SIMD4((0..<4).map { $0 < v.count ? v[$0] : 0 }) }
        u.ems = four(ems)
        u.fades = four(fades)
        u.kinds = SIMD2(kinds.count > 0 ? kinds[0] : 1, kinds.count > 1 ? kinds[1] : 1)
        u.spreadPx = spreadPx
        u.emPx = emPx
        u.edgeEm = Self.edgeEm
        u.lift = Self.liftM
        pass.setRenderPipelineState(pipeline)
        pass.setDepthStencilState(depth)
        pass.setCullMode(.none)
        u.setVertex(pass, Slot.text)
        u.setFragment(pass, Slot.text)
        pass.setVertexTexture(heights, index: Slot.heights)
        pass.setFragmentTexture(atlas, index: Slot.atlas)
        pass.setVertexBuffer(glyphs, offset: 0, index: slot)
        pass.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: Self.vertices, instanceCount: count)
    }

    /// The distance field, RGBA as the core gives it, with its mipmaps.
    private static func fieldTexture(_ device: MTLDevice, _ queue: MTLCommandQueue, _ text: GroundText) -> MTLTexture? {
        let (w, h) = (Int(text.width), Int(text.height))
        let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm, width: w, height: h, mipmapped: true)
        guard let texture = device.makeTexture(descriptor: d) else { return nil }
        text.field.withUnsafeBytes { raw in
            texture.replace(region: MTLRegionMake2D(0, 0, w, h), mipmapLevel: 0, withBytes: raw.baseAddress!, bytesPerRow: w * 4)
        }
        if let commands = queue.makeCommandBuffer(), let blit = commands.makeBlitCommandEncoder() {
            blit.generateMipmaps(for: texture)
            blit.endEncoding()
            commands.commit()
        }
        return texture
    }

    /// `characters` in the bold system font, white, each in a cell of a grid, as the core's GlyphAtlas says.
    private static func atlasOf(_ characters: String) -> GlyphAtlas {
        let font = CTFontCreateWithFontDescriptor(UIFont.boldSystemFont(ofSize: emPx).fontDescriptor as CTFontDescriptor, emPx, nil)
        let lines = characters.map { c in
            CTLineCreateWithAttributedString(NSAttributedString(string: String(c), attributes: [
                .font: font, NSAttributedString.Key(kCTForegroundColorAttributeName as String): CGColor(gray: 1, alpha: 1),
            ]))
        }
        let advances = lines.map { CGFloat(CTLineGetTypographicBounds($0, nil, nil, nil)) }
        let ascent = CTFontGetAscent(font), descent = CTFontGetDescent(font)
        let pad = CGFloat(padPx)
        let cellW = Int(ceil(advances.max() ?? emPx)) + 2 * padPx
        let cellH = Int(ceil(ascent + descent)) + 2 * padPx
        let count = lines.count
        let columns = max(1, min(count, Int(ceil(sqrt(Double(count * cellH) / Double(cellW))))))
        let rows = (count + columns - 1) / columns
        let (width, height) = (columns * cellW, rows * cellH)
        var alpha = [UInt8](repeating: 0, count: width * height)
        let baseline = pad + ascent
        alpha.withUnsafeMutableBytes { raw in
            // White on black in grey, so a pixel's grey is its coverage: a byte a pixel, its first row the picture's top.
            guard let context = CGContext(data: raw.baseAddress, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width,
                                          space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGImageAlphaInfo.none.rawValue)
            else { return }
            context.setShouldAntialias(true)
            for (i, line) in lines.enumerated() {
                let top = CGFloat(i / columns * cellH)
                context.textPosition = CGPoint(x: CGFloat(i % columns * cellW) + pad, y: CGFloat(height) - top - baseline)
                CTLineDraw(line, context)
            }
        }
        return GlyphAtlas(
            characters: characters,
            advances: advances.map { Float($0 / emPx) },
            columns: UInt32(columns),
            cellW: UInt32(cellW),
            cellH: UInt32(cellH),
            emPx: Float(emPx),
            baselinePx: Float(baseline),
            padPx: Float(padPx),
            alpha: Data(alpha)
        )
    }
}
