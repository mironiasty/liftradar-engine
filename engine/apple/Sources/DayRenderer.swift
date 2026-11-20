import CoreGraphics
import MetalKit
import UIKit
import SwiftUI

/// Where the replay is, as the controls around the preview show it.
struct Playhead: Equatable {
    var clipS = 0.0
    var totalS = 0.0
    var doneFraction = 0.0
    var playing = true
    /// The lift or piste on the chip, in `LoadedDay.places`; -1 for none.
    var whereabout = -1

    var fraction: Double { totalS > 0 ? min(max(clipS / totalS, 0), 1) : 0 }
}

// What the shaders are given, laid out as Shaders.swift's structs.
private struct LandUniforms {
    var viewProj: simd_float4x4
    var eye: SIMD4<Float>
    var sunDir: SIMD4<Float>
    var sunColor: SIMD4<Float>
    var fog: SIMD4<Float>
    var grid: SIMD4<Float>
    var real = SIMD4<Float>(1, 1, 1, 0)
}

private struct SkyUniforms {
    var invViewProj: simd_float4x4
    var sunDir: SIMD4<Float>
    var sunColor: SIMD4<Float>
}

private struct GrooveUniforms {
    var a: SIMD4<Float>
    var b: SIMD4<Int32>
}

private struct LineUniforms {
    var viewProj: simd_float4x4
    var viewPx: SIMD4<Float>
    var trail: SIMD4<Float>
    var width: SIMD4<Float>
    var counts: SIMD4<Int32>
    var ramp: (SIMD4<Float>, SIMD4<Float>, SIMD4<Float>, SIMD4<Float>, SIMD4<Float>, SIMD4<Float>)
    var outline: SIMD4<Float>
    var color: SIMD4<Float>
}

private struct ModelUniforms {
    var viewProj: simd_float4x4
    var sunDir: SIMD4<Float>
    var sunColor: SIMD4<Float>
    var flatColor = SIMD4<Float>(0, 0, 0, 1)
    var p = SIMD4<Float>(0, 0, 0, 0)
    var fig = SIMD4<Float>(0, 0, 0, 0)
}

/// Draws a Scene from the core with Metal, a frame at a time, as the web engine does
/// (web/src/animation/scene.ts) and Android's DayRenderer: the grooves skied so far into a texture
/// over the land, the mountains' shadows into a light map, then the land, the trees and houses,
/// the lifts and their cables, a ride's trail, the chairs and the figures, 4× multisampled; on the
/// fantasy map through its finish, on the realistic map through its vignette, under a sky of its own.
final class DayRenderer: NSObject, MTKViewDelegate {
    private let scene: Scene
    private let onFrame: (Frame) -> Void
    /// Hears a picture of the day once the panorama is on (`pictureAtS` in), for Biblioteka's card; then let go.
    var onPicture: ((UIImage) -> Void)?
    /// When the card's picture is taken: the opening panorama, once its first frames are drawn (web preview.ts).
    private static let pictureAtS: Float = 0.5
    /// The card's picture, in its card's shape, from the middle of the frame (web preview.ts PICTURE_W, PICTURE_H).
    private static let pictureSize = (w: 480, h: 270)
    private let device: MTLDevice
    let queue: MTLCommandQueue
    private let fantasy: Bool
    /// The realistic map (docs/realistic-plan.md): its land, sky, model light and finish.
    private let realistic: Bool
    private let snow: Bool
    private let sampleS: Float
    private let runCount: Int
    private let maxCount: Int
    private let longestRun: Int

    private let shadowPipeline: MTLRenderPipelineState
    private let groovePipeline: MTLRenderPipelineState
    private let terrainPipeline: MTLRenderPipelineState
    private let modelPipeline: MTLRenderPipelineState
    private let figurePipeline: MTLRenderPipelineState
    private let cablePipeline: MTLRenderPipelineState
    private let trailPipeline: MTLRenderPipelineState
    private let finishPipeline: MTLRenderPipelineState
    private let skyPipeline: MTLRenderPipelineState
    private let depthLess: MTLDepthStencilState
    private let depthWrite: MTLDepthStencilState
    private let depthKeep: MTLDepthStencilState

    private let heights: MTLBuffer
    private let n: Int
    private let spacing: Float
    private let light: MTLTexture
    private let tracks: MTLTexture
    private let map: MTLTexture
    private let look: MTLTexture
    private let detail: MTLTexture
    private var detailFrame = SIMD4<Float>(1, 1, 1, 0)
    private let points: MTLBuffer
    private let runs: MTLBuffer
    private let cables: MTLBuffer?
    private let cableCount: Int
    private let cableColor: SIMD4<Float>
    private let liftUnit: Float
    /// A resort's picked lift's cables, drawn over the others wider and amber on a dark edge, and its picked
    /// piste's mask over the land (white on black), drawn in its colour in full; fetched again whenever the
    /// frame's `marked` changes.
    private var pickedCables: MTLBuffer?
    private var pickedCableCount = 0
    private var pickedMask: MTLTexture
    private var marked: UInt32 = 0

    private struct Mesh {
        let vertices: MTLBuffer
        let count: Int
        /// How far it reaches from where it stands, in model units: around, down when stretched, and its outline.
        let radius: Float
        let stretch: Float
        let outward: Float
    }
    private var meshes: [String: Mesh] = [:]
    private var farMeshes: [String: Mesh] = [:]
    /// The meshes that stand still, their instances kept, so those in view are drawn.
    private var layers: [(near: Mesh, far: Mesh, sizing: Sizing, instances: [Float])] = []
    private let gridIndices: MTLBuffer
    /// The sun each strip of the light map was last drawn under, and the strip to draw next.
    private var lightSun = [SIMD3<Float>](repeating: SIMD3(.nan, .nan, .nan), count: DayRenderer.shadowStrips)
    private var nextStrip = 0
    private let figure: Mesh
    private let figureInfo: FigureInfo

    private var msaa: MTLTexture?
    private var depth: MTLTexture?
    private var resolved: MTLTexture?
    private var last: CFTimeInterval = 0

    private static let samples = 4
    private static let shadowStrips = 8
    /// The sun further than this from a strip's (a seek): all strips at once, so they never show.
    private static let sunJump = Float(cos(Double.pi / 180))
    private static let instanceFloats = 8
    private static let tracksSize = 2048
    private static let colorFormat = MTLPixelFormat.bgra8Unorm

    init?(scene: Scene, device: MTLDevice, onFrame: @escaping (Frame) -> Void) {
        guard let queue = device.makeCommandQueue() else { return nil }
        self.scene = scene
        self.onFrame = onFrame
        self.device = device
        self.queue = queue
        fantasy = scene.world() == .fantasy
        realistic = scene.world() == .realistic
        snow = scene.ground() == .snow
        sampleS = scene.sampleS()
        let runList = scene.runs()
        runCount = runList.count
        maxCount = Int(runList.map(\.count).max() ?? 0)
        longestRun = Int(scene.longestRun())

        do {
            let library = try device.makeLibrary(source: Shaders.source, options: nil)
            let constants = MTLFunctionConstantValues()
            var snowFlag = snow
            var fantasyFlag = scene.world() == .fantasy
            var realisticFlag = scene.world() == .realistic
            constants.setConstantValue(&snowFlag, type: .bool, index: 0)
            constants.setConstantValue(&fantasyFlag, type: .bool, index: 1)
            constants.setConstantValue(&realisticFlag, type: .bool, index: 2)
            func pipeline(_ vertex: String, _ fragment: String, format: MTLPixelFormat = Self.colorFormat, samples: Int = Self.samples,
                          depth: Bool = true, blend: ((MTLRenderPipelineColorAttachmentDescriptor) -> Void)? = nil) throws -> MTLRenderPipelineState {
                let d = MTLRenderPipelineDescriptor()
                d.vertexFunction = library.makeFunction(name: vertex)
                d.fragmentFunction = fragment == "terrainFragment"
                    ? try library.makeFunction(name: fragment, constantValues: constants) : library.makeFunction(name: fragment)
                d.colorAttachments[0].pixelFormat = format
                d.rasterSampleCount = samples
                if depth { d.depthAttachmentPixelFormat = .depth32Float }
                blend?(d.colorAttachments[0])
                return try device.makeRenderPipelineState(descriptor: d)
            }
            shadowPipeline = try pipeline("fullScreen", "shadowFragment", format: .rgba8Unorm, samples: 1, depth: false)
            groovePipeline = try pipeline("grooveVertex", "grooveFragment", format: .rgba8Unorm, samples: 1, depth: false) { c in
                c.isBlendingEnabled = true
                c.rgbBlendOperation = .max
                c.alphaBlendOperation = .max
                c.sourceRGBBlendFactor = .one
                c.destinationRGBBlendFactor = .one
                c.sourceAlphaBlendFactor = .one
                c.destinationAlphaBlendFactor = .one
            }
            terrainPipeline = try pipeline("terrainVertex", "terrainFragment")
            modelPipeline = try pipeline("meshVertex", "modelFragment")
            figurePipeline = try pipeline("figureVertex", "modelFragment")
            cablePipeline = try pipeline("cableVertex", "cableFragment") { c in
                c.isBlendingEnabled = true
                c.sourceRGBBlendFactor = .sourceAlpha
                c.destinationRGBBlendFactor = .oneMinusSourceAlpha
                c.sourceAlphaBlendFactor = .one
                c.destinationAlphaBlendFactor = .oneMinusSourceAlpha
            }
            trailPipeline = try pipeline("trailVertex", "trailFragment") { c in
                // Premultiplied "over": overlapping trails stay their own color instead of adding up.
                c.isBlendingEnabled = true
                c.sourceRGBBlendFactor = .one
                c.destinationRGBBlendFactor = .oneMinusSourceAlpha
                c.sourceAlphaBlendFactor = .one
                c.destinationAlphaBlendFactor = .oneMinusSourceAlpha
            }
            finishPipeline = try pipeline("fullScreen", scene.world() == .realistic ? "realFinishFragment" : "finishFragment", samples: 1, depth: false)
            skyPipeline = try pipeline("skyVertex", "skyFragment")
        } catch {
            print("TrailRider shaders: \(error)")
            return nil
        }
        func depthState(_ compare: MTLCompareFunction, write: Bool) -> MTLDepthStencilState {
            let d = MTLDepthStencilDescriptor()
            d.depthCompareFunction = compare
            d.isDepthWriteEnabled = write
            return device.makeDepthStencilState(descriptor: d)!
        }
        depthLess = depthState(.less, write: true)
        depthWrite = depthState(.lessEqual, write: true)
        depthKeep = depthState(.lessEqual, write: false)

        let land = scene.terrain()
        n = Int(land.n)
        spacing = land.spacing
        heights = Self.buffer(device, land.heights)
        gridIndices = Self.gridIndices(device, n)
        let lightSize = 2 * (n - 1)
        light = Self.target(device, lightSize, lightSize)
        tracks = Self.target(device, Self.tracksSize, Self.tracksSize)
        map = Self.mapTexture(device, scene)
        // The realistic map's: the core's texture over the land, and its repeating detail tile, mipmapped.
        look = Self.rgbaTexture(device, scene.terrainLook() ?? Data([255, 128, 128, 0]), side: scene.terrainLook() == nil ? 1 : n)
        if scene.world() == .realistic {
            let tile = detailTile()
            detail = Self.rgbaTexture(device, tile.rgba, side: Int(tile.side), mipmapped: true, queue: queue)
            // w: how much of each piste is tinted (none on a day; a resort on its own sets it).
            detailFrame = SIMD4(Float(tile.cells), Float(tile.slopeGain), Float(tile.side), scene.pisteFill())
        } else {
            detail = Self.rgbaTexture(device, Data([128, 128, 128, 0]), side: 1)
        }
        points = Self.buffer(device, scene.points())
        var runData = [Float]()
        for run in runList { runData += [Float(run.offset), Float(run.count), run.start, 0] }
        runs = Self.buffer(device, runData.withUnsafeBytes { Data($0) })

        liftUnit = scene.liftUnit()
        let segments = scene.cables()
        cableCount = segments.count / 32
        cables = cableCount > 0 ? Self.buffer(device, segments) : nil
        let c = scene.cableColor()
        cableColor = SIMD4(c[0], c[1], c[2], 0.9)
        pickedMask = Self.rgbaTexture(device, Data([0, 0, 0, 255]), side: 1)
        figureInfo = scene.figure()
        figure = Mesh(vertices: Self.buffer(device, figureInfo.mesh), count: figureInfo.mesh.count / 64, radius: 0, stretch: 0, outward: 0)
        super.init()
        for layer in scene.layers() {
            layers.append((meshOf(layer.mesh), farMeshOf(layer.mesh), layer.sizing, Self.floats(layer.instances)))
        }
        for name in scene.chairMeshes() {
            _ = meshOf(name)
            _ = farMeshOf(name)
        }
    }

    /// A model's vertices, uploaded once.
    private func meshOf(_ name: String) -> Mesh {
        if let mesh = meshes[name] { return mesh }
        let mesh = upload(scene.mesh(name: name))
        meshes[name] = mesh
        return mesh
    }

    /// The same with less detail, for where it's small on screen.
    private func farMeshOf(_ name: String) -> Mesh {
        if let mesh = farMeshes[name] { return mesh }
        let mesh = upload(scene.farMesh(name: name))
        farMeshes[name] = mesh
        return mesh
    }

    private func upload(_ data: Data) -> Mesh {
        let v = Self.floats(data)
        var radius: Float = 0, stretch: Float = 0, outward: Float = 0
        for o in stride(from: 0, to: v.count - 15, by: 16) {
            radius = max(radius, simd_length(SIMD3(v[o], v[o + 1], v[o + 2])))
            stretch = max(stretch, abs(v[o + 3]))
            outward = max(outward, simd_length(SIMD3(v[o + 12], v[o + 13], v[o + 14])))
        }
        return Mesh(vertices: Self.buffer(device, data), count: data.count / 64, radius: radius, stretch: stretch, outward: outward)
    }

    func mtkView(_ view: MTKView, drawableSizeWillChange size: CGSize) {
        msaa = nil
    }

    func draw(in view: MTKView) {
        let now = CACurrentMediaTime()
        let dt = last == 0 ? 0 : now - last
        last = now
        let size = view.drawableSize
        guard size.width > 0, size.height > 0, let drawable = view.currentDrawable,
            let commands = queue.makeCommandBuffer()
        else { return }
        let points = view.bounds.size
        let f = scene.frame(dt: dt, width: Double(points.width), height: Double(points.height))
        if f.marked != marked {
            marked = f.marked
            remark()
        }
        onFrame(f)
        encode(f, into: drawable.texture, commands, points: points, time: now)
        if let onPicture, Float(f.clipS) >= Self.pictureAtS {
            self.onPicture = nil
            picture(f, commands, points: points, time: now, then: onPicture)
        }
        commands.present(drawable)
        commands.commit()
    }

    /// Draws `f` once more, small, into a texture the CPU can read, and hands it over as a picture
    /// in the card's shape when the GPU is done.
    private func picture(_ f: Frame, _ commands: MTLCommandBuffer, points: CGSize, time: Double, then: @escaping (UIImage) -> Void) {
        let (pw, ph) = Self.pictureSize
        // The frame's own shape, as wide as the picture at least, so the middle can be cut out.
        let scale = max(Double(pw) / points.width, Double(ph) / points.height)
        let (w, h) = (Int((points.width * scale).rounded()), Int((points.height * scale).rounded()))
        let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: Self.colorFormat, width: w, height: h, mipmapped: false)
        d.usage = [.renderTarget, .shaderRead]
        d.storageMode = .shared
        guard let texture = device.makeTexture(descriptor: d) else { return }
        encode(f, into: texture, commands, points: points, time: time)
        commands.addCompletedHandler { _ in
            var bytes = [UInt8](repeating: 0, count: w * h * 4)
            texture.getBytes(&bytes, bytesPerRow: w * 4, from: MTLRegionMake2D(0, 0, w, h), mipmapLevel: 0)
            let info = CGBitmapInfo(rawValue: CGImageAlphaInfo.noneSkipFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)
            guard let provider = CGDataProvider(data: Data(bytes) as CFData),
                let image = CGImage(width: w, height: h, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: w * 4,
                                    space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: info, provider: provider,
                                    decode: nil, shouldInterpolate: true, intent: .defaultIntent),
                let middle = image.cropping(to: CGRect(x: (w - pw) / 2, y: (h - ph) / 2, width: pw, height: ph))
            else { return }
            let picture = UIImage(cgImage: middle)
            DispatchQueue.main.async { then(picture) }
        }
    }

    /// Draws a frame into `target`: the screen's drawable, or a video's picture (VideoRecorder).
    /// `points` is the size the scene was laid out at; `time` the clock the land's shimmer runs on, in seconds.
    func encode(_ f: Frame, into target: MTLTexture, _ commands: MTLCommandBuffer, points: CGSize, time: Double) {
        let (w, h) = (target.width, target.height)
        if msaa?.width != w || msaa?.height != h { makeTargets(w, h) }
        let m = f.viewProjUnitDepth
        let viewProj = simd_float4x4(columns: (
            SIMD4(m[0], m[1], m[2], m[3]), SIMD4(m[4], m[5], m[6], m[7]), SIMD4(m[8], m[9], m[10], m[11]), SIMD4(m[12], m[13], m[14], m[15])))
        let eye = SIMD4(f.eye[0], f.eye[1], f.eye[2], 1)
        let sunDir = SIMD4(f.sunDir[0], f.sunDir[1], f.sunDir[2], 0)
        let sunColor = SIMD4(f.sunColor[0], f.sunColor[1], f.sunColor[2], 1)
        let halfSize = Float(n - 1) * spacing * 0.5
        var landU = LandUniforms(
            viewProj: viewProj, eye: eye, sunDir: sunDir, sunColor: sunColor,
            fog: SIMD4(f.fogNear, f.fogFar, Float(time.truncatingRemainder(dividingBy: 10_000)), 1.5 / Float(Self.tracksSize)),
            grid: SIMD4(Float(n), spacing, Float(light.width), 0), real: detailFrame)

        // The grooves skied so far, max-blended so crossing tracks don't dig deeper than one.
        if let pass = commands.makeRenderCommandEncoder(descriptor: Self.pass(tracks, clear: MTLClearColor(red: 0, green: 0, blue: 0, alpha: 0))) {
            if snow && f.grooveHalfM > 0 && maxCount > 0 {
                var u = GrooveUniforms(a: SIMD4(f.time, sampleS, halfSize, f.grooveHalfM), b: SIMD4(Int32(maxCount), 0, 0, 0))
                pass.setRenderPipelineState(groovePipeline)
                pass.setVertexBytes(&u, length: MemoryLayout<GrooveUniforms>.stride, index: 0)
                pass.setFragmentBytes(&u, length: MemoryLayout<GrooveUniforms>.stride, index: 0)
                pass.setVertexBuffer(self.points, offset: 0, index: 1)
                pass.setVertexBuffer(runs, offset: 0, index: 2)
                pass.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 6, instanceCount: runCount * maxCount)
            }
            pass.endEncoding()
        }

        drawShadows(commands, &landU, SIMD3(f.sunDir[0], f.sunDir[1], f.sunDir[2]))

        // The picture, resolved onto the screen or, on the fantasy map, for its finish.
        let picture = MTLRenderPassDescriptor()
        let sky = fantasy ? Look.FantasyMap.sky.simd : SIMD4<Float>(Look.Shading.sky.map { Float($0) } + [1])
        picture.colorAttachments[0].texture = msaa
        picture.colorAttachments[0].resolveTexture = fantasy || realistic ? resolved : target
        picture.colorAttachments[0].loadAction = .clear
        picture.colorAttachments[0].storeAction = .multisampleResolve
        picture.colorAttachments[0].clearColor = MTLClearColor(red: Double(sky.x), green: Double(sky.y), blue: Double(sky.z), alpha: 1)
        picture.depthAttachment.texture = depth
        picture.depthAttachment.loadAction = .clear
        picture.depthAttachment.storeAction = .dontCare
        picture.depthAttachment.clearDepth = 1
        guard let pass = commands.makeRenderCommandEncoder(descriptor: picture) else { return }
        pass.setFrontFacing(.counterClockwise) // as WebGPU's and OpenGL's
        pass.setRenderPipelineState(terrainPipeline)
        pass.setDepthStencilState(depthLess)
        pass.setVertexBytes(&landU, length: MemoryLayout<LandUniforms>.stride, index: 0)
        pass.setVertexBuffer(heights, offset: 0, index: 1)
        pass.setFragmentBytes(&landU, length: MemoryLayout<LandUniforms>.stride, index: 0)
        pass.setFragmentTexture(light, index: 0)
        pass.setFragmentTexture(tracks, index: 1)
        pass.setFragmentTexture(map, index: 2)
        pass.setFragmentTexture(look, index: 3)
        pass.setFragmentTexture(detail, index: 4)
        pass.setFragmentTexture(pickedMask, index: 5)
        pass.drawIndexedPrimitives(type: .triangle, indexCount: (n - 1) * (n - 1) * 6, indexType: .uint32, indexBuffer: gridIndices, indexBufferOffset: 0)
        // The realistic map's sky, on the far plane: only where the land left the depth clear.
        if realistic {
            var skyU = SkyUniforms(invViewProj: viewProj.inverse, sunDir: sunDir, sunColor: sunColor)
            pass.setRenderPipelineState(skyPipeline)
            pass.setDepthStencilState(depthKeep)
            pass.setCullMode(.none)
            pass.setFragmentBytes(&skyU, length: MemoryLayout<SkyUniforms>.stride, index: 0)
            pass.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3)
        }

        var modelU = ModelUniforms(viewProj: viewProj, sunDir: sunDir, sunColor: sunColor)
        pass.setRenderPipelineState(modelPipeline)
        // Trees and houses, then the lifts that stand still: those in view.
        let camera = View(f.viewProj, height: Float(h))
        for layer in layers where layer.sizing == .prop {
            drawLayer(pass, layer.near, layer.far, layer.instances, f.propUnit, camera, &modelU)
        }
        for layer in layers where layer.sizing == .lift {
            drawLayer(pass, layer.near, layer.far, layer.instances, liftUnit, camera, &modelU)
        }
        var lineU = LineUniforms(
            viewProj: viewProj, viewPx: SIMD4(Float(points.width), Float(points.height), 0, 0),
            trail: SIMD4(f.time, sampleS, Float(Look.Trail.fadePower), Float(Look.Trail.minAlpha)),
            width: SIMD4(Float(Look.Rides.trailWidthPx), 1.1, 0, 0), counts: SIMD4(Int32(longestRun), Int32(runCount), 0, 0),
            ramp: Self.ramp(fantasy), outline: fantasy ? Look.FantasyMap.trailOutline.simd : SIMD4(1, 1, 1, 1), color: cableColor)
        if let cables {
            pass.setRenderPipelineState(cablePipeline)
            pass.setDepthStencilState(depthKeep)
            pass.setCullMode(.none)
            pass.setVertexBytes(&lineU, length: MemoryLayout<LineUniforms>.stride, index: 0)
            pass.setVertexBuffer(cables, offset: 0, index: 1)
            pass.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 6, instanceCount: cableCount)
        }
        // A picked lift's own cables over the others: amber on a dark edge, so they show on snow, rock and the
        // pistes' colours alike (the web's scene.ts setPickedCables).
        if let pickedCables, pickedCableCount > 0 {
            pass.setRenderPipelineState(cablePipeline)
            pass.setDepthStencilState(depthKeep)
            pass.setCullMode(.none)
            pass.setVertexBuffer(pickedCables, offset: 0, index: 1)
            for (halfPx, color) in [(Float(3.2), Self.pickedEdge), (Float(2), Self.pickedCable)] {
                var u = lineU
                u.width.y = halfPx
                u.color = color
                pass.setVertexBytes(&u, length: MemoryLayout<LineUniforms>.stride, index: 0)
                pass.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 6, instanceCount: pickedCableCount)
            }
        }
        if f.trailCount > 0 && runCount > 0 {
            pass.setRenderPipelineState(trailPipeline)
            pass.setDepthStencilState(depthKeep)
            pass.setCullMode(.none)
            pass.setVertexBytes(&lineU, length: MemoryLayout<LineUniforms>.stride, index: 0)
            pass.setVertexBuffer(self.points, offset: 0, index: 1)
            pass.setVertexBuffer(runs, offset: 0, index: 2)
            pass.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 6, instanceCount: runCount * (longestRun + 1) * 2)
        }

        // What moves: the chairs, then the figures.
        pass.setRenderPipelineState(modelPipeline)
        for chairs in f.chairs where !chairs.instances.isEmpty {
            drawLayer(pass, meshOf(chairs.mesh), farMeshOf(chairs.mesh), Self.floats(chairs.instances), liftUnit, camera, &modelU)
        }
        drawFigures(pass, f, &modelU, Float(points.height))
        pass.endEncoding()

        if fantasy || realistic, let resolved, let finish = commands.makeRenderCommandEncoder(descriptor: Self.pass(target, clear: MTLClearColor())) {
            finish.setRenderPipelineState(finishPipeline)
            finish.setFragmentTexture(resolved, index: 0)
            finish.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3)
            finish.endEncoding()
        }
    }

    private static let pickedCable = SIMD4<Float>(1, 0xB4 / 255.0, 0, 1)
    private static let pickedEdge = SIMD4<Float>(0x1A / 255.0, 0x1A / 255.0, 0x1A / 255.0, 1)

    /// What's marked changed (a tap picked a lift or a piste, or nothing): its cables and its mask, again.
    private func remark() {
        let segments = scene.pickedCables()
        pickedCableCount = segments.count / 32
        pickedCables = pickedCableCount > 0 ? Self.buffer(device, segments) : nil
        if let mask = scene.pickedPiste() {
            pickedMask = Self.painted(device, mask, background: CGColor(srgbRed: 0, green: 0, blue: 0, alpha: 1))
        } else {
            pickedMask = Self.rgbaTexture(device, Data([0, 0, 0, 255]), side: 1)
        }
    }

    /**
     The mountains' shadows under the sun, a strip of the light map a frame: the sun moves a
     fraction of a degree a frame, so a strip a frame keeps up, at an eighth of the cost. A strip
     already drawn under this sun is left; the first frame draws them all, and so does one whose
     sun jumped (a seek), so the strips never show.
     */
    private func drawShadows(_ commands: MTLCommandBuffer, _ landU: inout LandUniforms, _ sun: SIMD3<Float>) {
        let count = Self.shadowStrips
        let all = lightSun.contains { $0.x.isNaN || simd_dot($0, sun) < Self.sunJump }
        let strips = all ? Array(0..<count) : (0..<count).map { (nextStrip + $0) % count }.first { lightSun[$0] != sun }.map { [$0] } ?? []
        guard let last = strips.last else { return }
        let descriptor = Self.pass(light, clear: MTLClearColor(red: 1, green: 1, blue: 1, alpha: 1))
        if !all { descriptor.colorAttachments[0].loadAction = .load }
        guard let pass = commands.makeRenderCommandEncoder(descriptor: descriptor) else { return }
        pass.setRenderPipelineState(shadowPipeline)
        pass.setFragmentBytes(&landU, length: MemoryLayout<LandUniforms>.stride, index: 0)
        pass.setFragmentBuffer(heights, offset: 0, index: 1)
        if !all {
            let size = light.height
            let (from, to) = (size * last / count, size * (last + 1) / count)
            pass.setScissorRect(MTLScissorRect(x: 0, y: from, width: light.width, height: to - from))
        }
        pass.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3)
        pass.endEncoding()
        for strip in strips { lightSun[strip] = sun }
        nextStrip = (last + 1) % count
    }

    /// The camera, for which instances are in view and how big: the clip space's six planes, and
    /// below how many of the picture's pixels a model's bounding radius is drawn far.
    private struct View {
        let m: [Float]
        var planes: [SIMD4<Float>] = []
        let focal: Float
        let farBelow: Float

        /// `m` column-major, for OpenGL's clip space; `height` the picture's, in pixels.
        init(_ m: [Float], height: Float) {
            self.m = m
            for k in 0..<6 {
                let (row, sign): (Int, Float) = (k / 2, k % 2 == 0 ? 1 : -1)
                planes.append(SIMD4((0..<4).map { c in m[c * 4 + 3] + sign * m[c * 4 + row] }))
            }
            // A sphere's radius on screen, in pixels, is its radius times `focal` over its depth (w).
            focal = simd_length(SIMD3(m[1], m[5], m[9])) * height / 2
            farBelow = Float(Look.Lift3d.farBelowPx) * height / Float(Look.wideViewPx)
        }
    }

    /// The instances whose bounding sphere is in view, drawn near, or far where they're small.
    private func drawLayer(_ pass: MTLRenderCommandEncoder, _ near: Mesh, _ far: Mesh, _ instances: [Float], _ unit: Float, _ view: View,
                           _ u: inout ModelUniforms) {
        let grow = Float(Look.Lift3d.inkWidth + Look.Lift3d.haloWidth)
        let m = view.m
        var nearOut: [Float] = [], farOut: [Float] = []
        for o in stride(from: 0, to: instances.count - Self.instanceFloats + 1, by: Self.instanceFloats) {
            let at = SIMD4(instances[o], instances[o + 1], instances[o + 2], 1)
            let radius = (near.radius + near.stretch * abs(instances[o + 5]) + near.outward * grow) * instances[o + 6] * unit
            guard view.planes.allSatisfy({ simd_dot($0, at) >= -radius * simd_length(SIMD3($0.x, $0.y, $0.z)) }) else { continue }
            let w = m[3] * at.x + m[7] * at.y + m[11] * at.z + m[15]
            let chosen = instances[o..<(o + Self.instanceFloats)]
            if w > 0 && radius * view.focal < view.farBelow * w { farOut += chosen } else { nearOut += chosen }
        }
        for (mesh, out) in [(near, nearOut), (far, farOut)] where !out.isEmpty {
            let buffer = out.withUnsafeBytes { device.makeBuffer(bytes: $0.baseAddress!, length: $0.count)! }
            drawModel(pass, mesh, buffer, out.count / Self.instanceFloats, unit, &u)
        }
    }

    /// The halo first, leaving no depth, then the body, then the ink outline (meshes.ts).
    private func drawModel(_ pass: MTLRenderCommandEncoder, _ mesh: Mesh, _ instances: MTLBuffer, _ count: Int, _ unit: Float, _ u: inout ModelUniforms) {
        guard count > 0 else { return }
        pass.setVertexBuffer(mesh.vertices, offset: 0, index: 1)
        pass.setVertexBuffer(instances, offset: 0, index: 2)
        let ink = Float(Look.Lift3d.inkWidth)
        let halo = ink + Float(Look.Lift3d.haloWidth)
        let passes: [(MTLCullMode, MTLDepthStencilState, Float, SIMD4<Float>, Float)] = [
            (.front, depthKeep, 1, SIMD4<Float>(1, 1, 1, 1), halo),
            (.back, depthWrite, 0, SIMD4<Float>(0, 0, 0, 1), 0),
            (.front, depthWrite, 1, Look.Toon.ink.simd, ink),
        ]
        // On the realistic map, no outline: only the body, lit as the land is.
        for (cull, depth, flat, color, grow) in realistic ? [passes[1]] : passes {
            u.p = SIMD4(unit, grow, flat, realistic ? 1 : 0)
            u.flatColor = color
            pass.setCullMode(cull)
            pass.setDepthStencilState(depth)
            pass.setVertexBytes(&u, length: MemoryLayout<ModelUniforms>.stride, index: 0)
            pass.setFragmentBytes(&u, length: MemoryLayout<ModelUniforms>.stride, index: 0)
            pass.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: mesh.count, instanceCount: count)
        }
    }

    private func drawFigures(_ pass: MTLRenderCommandEncoder, _ f: Frame, _ u: inout ModelUniforms, _ viewHeight: Float) {
        let count = f.figures.count / 32
        guard count > 0 else { return }
        pass.setRenderPipelineState(figurePipeline)
        pass.setVertexBuffer(figure.vertices, offset: 0, index: 1)
        pass.setVertexBuffer(Self.buffer(device, f.figures), offset: 0, index: 2)
        pass.setVertexBuffer(Self.buffer(device, f.bones), offset: 0, index: 3)
        var bones = Int32(figureInfo.bones)
        pass.setVertexBytes(&bones, length: 4, index: 4)
        let ink = Float(Look.Lift3d.inkWidth)
        let halo = ink + Float(Look.Lift3d.haloWidth)
        let inkPx = Float(Look.SkierMesh.inkMinPx)
        let haloPx = inkPx + Float(Look.SkierMesh.haloMinPx)
        let passes: [(MTLCullMode, MTLDepthStencilState, Float, SIMD4<Float>, Float, Float)] = [
            (.front, depthKeep, 1, SIMD4<Float>(1, 1, 1, 1), halo, haloPx),
            (.back, depthWrite, 0, SIMD4<Float>(0, 0, 0, 1), 0, 0),
            (.front, depthWrite, 1, Look.Toon.ink.simd, ink, inkPx),
        ]
        for (cull, depth, flat, color, inkUnits, px) in realistic ? [passes[1]] : passes {
            u.p = SIMD4(figureInfo.unit, 0, flat, realistic ? 1 : 0)
            u.fig = SIMD4(viewHeight, figureInfo.height, inkUnits, px)
            u.flatColor = color
            pass.setCullMode(cull)
            pass.setDepthStencilState(depth)
            pass.setVertexBytes(&u, length: MemoryLayout<ModelUniforms>.stride, index: 0)
            pass.setFragmentBytes(&u, length: MemoryLayout<ModelUniforms>.stride, index: 0)
            pass.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: figure.count, instanceCount: count)
        }
    }

    private func makeTargets(_ w: Int, _ h: Int) {
        func texture(_ format: MTLPixelFormat, samples: Int, usage: MTLTextureUsage) -> MTLTexture? {
            let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: format, width: w, height: h, mipmapped: false)
            d.textureType = samples > 1 ? .type2DMultisample : .type2D
            d.sampleCount = samples
            d.usage = usage
            d.storageMode = .private
            return device.makeTexture(descriptor: d)
        }
        msaa = texture(Self.colorFormat, samples: Self.samples, usage: .renderTarget)
        depth = texture(.depth32Float, samples: Self.samples, usage: .renderTarget)
        resolved = fantasy || realistic ? texture(Self.colorFormat, samples: 1, usage: [.renderTarget, .shaderRead]) : nil
    }

    private static func ramp(_ fantasy: Bool) -> (SIMD4<Float>, SIMD4<Float>, SIMD4<Float>, SIMD4<Float>, SIMD4<Float>, SIMD4<Float>) {
        let colors = fantasy ? Look.FantasyMap.trail : Look.Trail.speedColors
        let stops = Look.Trail.speedStops
        let at = { (i: Int) -> SIMD4<Float> in
            let (r, g, b) = colors[i].components
            return SIMD4(r, g, b, Float(stops[i]))
        }
        return (at(0), at(1), at(2), at(3), at(4), at(5))
    }

    private static func pass(_ texture: MTLTexture, clear: MTLClearColor) -> MTLRenderPassDescriptor {
        let d = MTLRenderPassDescriptor()
        d.colorAttachments[0].texture = texture
        d.colorAttachments[0].loadAction = .clear
        d.colorAttachments[0].storeAction = .store
        d.colorAttachments[0].clearColor = clear
        return d
    }

    /// Bytes from the core (f32s, little-endian, as Apple's chips are) as floats.
    private static func floats(_ data: Data) -> [Float] {
        data.withUnsafeBytes { Array($0.bindMemory(to: Float.self)) }
    }

    /// Two triangles a cell of the n×n grid, as indices of its points (row-major).
    private static func gridIndices(_ device: MTLDevice, _ n: Int) -> MTLBuffer {
        var indices = [UInt32]()
        indices.reserveCapacity((n - 1) * (n - 1) * 6)
        for row in 0..<(n - 1) {
            for col in 0..<(n - 1) {
                let a = UInt32(row * n + col), n = UInt32(n)
                indices += [a, a + 1, a + n, a + n, a + 1, a + n + 1]
            }
        }
        return indices.withUnsafeBytes { device.makeBuffer(bytes: $0.baseAddress!, length: $0.count)! }
    }

    /// Bytes from the core (f32s, little-endian, as Apple's chips are) as a GPU buffer.
    private static func buffer(_ device: MTLDevice, _ data: Data) -> MTLBuffer {
        if data.isEmpty { return device.makeBuffer(length: 16)! }
        return data.withUnsafeBytes { device.makeBuffer(bytes: $0.baseAddress!, length: data.count)! }
    }

    /// An RGBA8 texture of `pixels`, `side` a side; mipmapped (made on `queue`) for one that repeats.
    private static func rgbaTexture(_ device: MTLDevice, _ pixels: Data, side: Int, mipmapped: Bool = false, queue: MTLCommandQueue? = nil) -> MTLTexture {
        let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm, width: side, height: side, mipmapped: mipmapped)
        let texture = device.makeTexture(descriptor: d)!
        pixels.withUnsafeBytes { raw in
            texture.replace(region: MTLRegionMake2D(0, 0, side, side), mipmapLevel: 0, withBytes: raw.baseAddress!, bytesPerRow: side * 4)
        }
        if mipmapped, let commands = queue?.makeCommandBuffer(), let blit = commands.makeBlitCommandEncoder() {
            blit.generateMipmaps(for: texture)
            blit.endEncoding()
            commands.commit()
        }
        return texture
    }

    /// An RGBA8 texture the GPU draws into and samples.
    private static func target(_ device: MTLDevice, _ w: Int, _ h: Int) -> MTLTexture {
        let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm, width: w, height: h, mipmapped: false)
        d.usage = [.renderTarget, .shaderRead]
        d.storageMode = .private
        return device.makeTexture(descriptor: d)!
    }

    /**
     What tints the land: a ski day's pistes painted as the core lays them out (pistes.ts), white
     where there are none; a ride's street map as the core repainted it, its alpha the water, or
     without one its ground color, as land.
     */
    private static func mapTexture(_ device: MTLDevice, _ scene: Scene) -> MTLTexture {
        if let street = scene.streetMap() {
            let size = Int(street.size)
            let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm, width: size, height: size, mipmapped: false)
            let texture = device.makeTexture(descriptor: d)!
            street.rgba.withUnsafeBytes { raw in
                texture.replace(region: MTLRegionMake2D(0, 0, size, size), mipmapLevel: 0, withBytes: raw.baseAddress!, bytesPerRow: size * 4)
            }
            return texture
        }
        let snow = scene.ground() == .snow
        guard snow, let pistes = scene.pistes() else {
            let (r, g, b) = (snow ? Color.white : Look.Rides.Land.ground).components
            let byte = { (v: Float) in UInt8((v * 255).rounded()) }
            var pixel: [UInt8] = [byte(r), byte(g), byte(b), snow ? 255 : 0]
            let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm, width: 1, height: 1, mipmapped: false)
            let texture = device.makeTexture(descriptor: d)!
            texture.replace(region: MTLRegionMake2D(0, 0, 1, 1), mipmapLevel: 0, withBytes: &pixel, bytesPerRow: 4)
            return texture
        }
        return painted(device, pistes, background: CGColor(srgbRed: 1, green: 1, blue: 1, alpha: 1))
    }

    /// The core's piste shapes painted on `background`, as a texture: an area filled, then edged; a line
    /// edge first, wide, then its fill, narrower; round joins and caps.
    private static func painted(_ device: MTLDevice, _ pistes: PisteMap, background: CGColor) -> MTLTexture {
        let size = Int(pistes.size)
        var pixels = [UInt8](repeating: 0, count: size * size * 4)
        pixels.withUnsafeMutableBytes { raw in
            guard let context = CGContext(
                data: raw.baseAddress, width: size, height: size, bitsPerComponent: 8, bytesPerRow: size * 4,
                space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
            else { return }
            // The core's pixels go down from the top, north up, as the picture's rows do.
            context.translateBy(x: 0, y: CGFloat(size))
            context.scaleBy(x: 1, y: -1)
            context.setFillColor(background)
            context.fill(CGRect(x: 0, y: 0, width: size, height: size))
            context.setLineJoin(.round)
            context.setLineCap(.round)
            let color = { (argb: UInt32) in
                CGColor(srgbRed: CGFloat((argb >> 16) & 255) / 255, green: CGFloat((argb >> 8) & 255) / 255, blue: CGFloat(argb & 255) / 255, alpha: 1)
            }
            for shape in pistes.shapes {
                let path = CGMutablePath()
                let p = shape.points
                for k in 0..<(p.count / 2) {
                    let point = CGPoint(x: CGFloat(p[k * 2]), y: CGFloat(p[k * 2 + 1]))
                    if k == 0 { path.move(to: point) } else { path.addLine(to: point) }
                }
                if shape.area {
                    path.closeSubpath()
                    context.addPath(path)
                    context.setFillColor(color(shape.fill))
                    context.fillPath()
                    context.addPath(path)
                    context.setStrokeColor(color(shape.edge))
                    context.setLineWidth(CGFloat(shape.edgeWidth))
                    context.strokePath()
                } else {
                    context.addPath(path)
                    context.setStrokeColor(color(shape.edge))
                    context.setLineWidth(CGFloat(shape.edgeWidth))
                    context.strokePath()
                    context.addPath(path)
                    context.setStrokeColor(color(shape.fill))
                    context.setLineWidth(CGFloat(shape.fillWidth))
                    context.strokePath()
                }
            }
        }
        let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm, width: size, height: size, mipmapped: false)
        let texture = device.makeTexture(descriptor: d)!
        texture.replace(region: MTLRegionMake2D(0, 0, size, size), mipmapLevel: 0, withBytes: pixels, bytesPerRow: size * 4)
        return texture
    }
}

/// The day playing live, drawn by the phone's GPU as the frames come. `onPlayhead` hears where it
/// is on the main thread, up to `playheadHz` times a second while it moves.
struct LivePreview: UIViewRepresentable {
    let scene: Scene
    /// Hears a picture of the day once its panorama is on, for Biblioteka's card.
    var onPicture: ((UIImage) -> Void)?
    let onPlayhead: (Playhead) -> Void

    /// The controls redraw the whole screen around the preview, so they hear of it only when it
    /// changed, and moving, at most this often.
    private static let playheadHz = 15.0

    final class Coordinator {
        var renderer: DayRenderer?
        var told: Playhead?
        var toldAt: CFTimeInterval = 0
    }

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeUIView(context: Context) -> MTKView {
        let view = MTKView(frame: .zero, device: MTLCreateSystemDefaultDevice())
        view.colorPixelFormat = .bgra8Unorm
        view.preferredFramesPerSecond = 60
        let onPlayhead = onPlayhead
        let coordinator = context.coordinator
        if let device = view.device {
            coordinator.renderer = DayRenderer(scene: scene, device: device) { frame in
                let head = Playhead(
                    clipS: frame.clipS, totalS: frame.totalS, doneFraction: frame.doneFraction, playing: frame.playing,
                    whereabout: Int(frame.whereabout))
                let now = CACurrentMediaTime()
                let due = coordinator.told.map {
                    $0.playing != head.playing || $0.totalS != head.totalS || $0.whereabout != head.whereabout || ($0 != head && now - coordinator.toldAt >= 1 / Self.playheadHz)
                } ?? true
                guard due else { return }
                coordinator.told = head
                coordinator.toldAt = now
                DispatchQueue.main.async { onPlayhead(head) }
            }
        }
        coordinator.renderer?.onPicture = onPicture
        view.delegate = context.coordinator.renderer
        return view
    }

    func updateUIView(_ view: MTKView, context: Context) {}
}
