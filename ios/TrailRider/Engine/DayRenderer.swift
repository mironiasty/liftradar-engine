import CoreGraphics
import MetalKit
import SwiftUI

/// Where the replay is, as the controls around the preview show it.
struct Playhead: Equatable {
    var clipS = 0.0
    var totalS = 0.0
    var doneFraction = 0.0
    var playing = true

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
/// fantasy map through its finish.
final class DayRenderer: NSObject, MTKViewDelegate {
    private let scene: Scene
    private let onFrame: (Frame) -> Void
    private let device: MTLDevice
    private let queue: MTLCommandQueue
    private let fantasy: Bool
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
    private let depthLess: MTLDepthStencilState
    private let depthWrite: MTLDepthStencilState
    private let depthKeep: MTLDepthStencilState

    private let heights: MTLBuffer
    private let n: Int
    private let spacing: Float
    private let light: MTLTexture
    private let tracks: MTLTexture
    private let map: MTLTexture
    private let points: MTLBuffer
    private let runs: MTLBuffer
    private let cables: MTLBuffer?
    private let cableCount: Int
    private let cableColor: SIMD4<Float>
    private let liftUnit: Float

    private struct Mesh {
        let vertices: MTLBuffer
        let count: Int
    }
    private var meshes: [String: Mesh] = [:]
    private var layers: [(mesh: Mesh, sizing: Sizing, instances: MTLBuffer, count: Int)] = []
    private let figure: Mesh
    private let figureInfo: FigureInfo

    private var msaa: MTLTexture?
    private var depth: MTLTexture?
    private var resolved: MTLTexture?
    private var last: CFTimeInterval = 0

    private static let samples = 4
    private static let tracksSize = 2048
    private static let colorFormat = MTLPixelFormat.bgra8Unorm

    init?(scene: Scene, device: MTLDevice, onFrame: @escaping (Frame) -> Void) {
        guard let queue = device.makeCommandQueue() else { return nil }
        self.scene = scene
        self.onFrame = onFrame
        self.device = device
        self.queue = queue
        fantasy = scene.world() == .fantasy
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
            constants.setConstantValue(&snowFlag, type: .bool, index: 0)
            constants.setConstantValue(&fantasyFlag, type: .bool, index: 1)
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
            finishPipeline = try pipeline("fullScreen", "finishFragment", samples: 1, depth: false)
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
        let lightSize = 2 * (n - 1)
        light = Self.target(device, lightSize, lightSize)
        tracks = Self.target(device, Self.tracksSize, Self.tracksSize)
        map = Self.mapTexture(device, scene)
        points = Self.buffer(device, scene.points())
        var runData = [Float]()
        for run in runList { runData += [Float(run.offset), Float(run.count), run.start, 0] }
        runs = Self.buffer(device, runData.withUnsafeBytes { Data($0) })

        liftUnit = scene.liftUnit()
        let segments = scene.cables()
        cableCount = segments.count / 32
        cables = cableCount > 0 ? Self.buffer(device, segments) : nil
        let c = scene.cableColor()
        cableColor = SIMD4(c[0], c[1], c[2], 1)
        figureInfo = scene.figure()
        figure = Mesh(vertices: Self.buffer(device, figureInfo.mesh), count: figureInfo.mesh.count / 64)
        super.init()
        for layer in scene.layers() {
            layers.append((meshOf(layer.mesh), layer.sizing, Self.buffer(device, layer.instances), layer.instances.count / 32))
        }
        for name in scene.chairMeshes() { _ = meshOf(name) }
    }

    private func meshOf(_ name: String) -> Mesh {
        if let mesh = meshes[name] { return mesh }
        let data = scene.mesh(name: name)
        let mesh = Mesh(vertices: Self.buffer(device, data), count: data.count / 64)
        meshes[name] = mesh
        return mesh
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
        let (w, h) = (Int(size.width), Int(size.height))
        if msaa?.width != w || msaa?.height != h { makeTargets(w, h) }
        let points = view.bounds.size
        let f = scene.frame(dt: dt, width: Double(points.width), height: Double(points.height))
        onFrame(f)
        let m = f.viewProjUnitDepth
        let viewProj = simd_float4x4(columns: (
            SIMD4(m[0], m[1], m[2], m[3]), SIMD4(m[4], m[5], m[6], m[7]), SIMD4(m[8], m[9], m[10], m[11]), SIMD4(m[12], m[13], m[14], m[15])))
        let eye = SIMD4(f.eye[0], f.eye[1], f.eye[2], 1)
        let sunDir = SIMD4(f.sunDir[0], f.sunDir[1], f.sunDir[2], 0)
        let sunColor = SIMD4(f.sunColor[0], f.sunColor[1], f.sunColor[2], 1)
        let halfSize = Float(n - 1) * spacing * 0.5
        var landU = LandUniforms(
            viewProj: viewProj, eye: eye, sunDir: sunDir, sunColor: sunColor,
            fog: SIMD4(f.fogNear, f.fogFar, Float(now.truncatingRemainder(dividingBy: 10_000)), 1.5 / Float(Self.tracksSize)),
            grid: SIMD4(Float(n), spacing, Float(light.width), 0))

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

        // The mountains' shadows under this moment's sun.
        if let pass = commands.makeRenderCommandEncoder(descriptor: Self.pass(light, clear: MTLClearColor(red: 1, green: 1, blue: 1, alpha: 1))) {
            pass.setRenderPipelineState(shadowPipeline)
            pass.setFragmentBytes(&landU, length: MemoryLayout<LandUniforms>.stride, index: 0)
            pass.setFragmentBuffer(heights, offset: 0, index: 1)
            pass.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3)
            pass.endEncoding()
        }

        // The picture, resolved onto the screen or, on the fantasy map, for its finish.
        let picture = MTLRenderPassDescriptor()
        let sky = fantasy ? Look.FantasyMap.sky.simd : SIMD4<Float>(Look.Shading.sky.map { Float($0) } + [1])
        picture.colorAttachments[0].texture = msaa
        picture.colorAttachments[0].resolveTexture = fantasy ? resolved : drawable.texture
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
        pass.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: (n - 1) * (n - 1) * 6)

        var modelU = ModelUniforms(viewProj: viewProj, sunDir: sunDir, sunColor: sunColor)
        pass.setRenderPipelineState(modelPipeline)
        // Trees and houses, then the lifts that stand still.
        for layer in layers where layer.sizing == .prop {
            drawModel(pass, layer.mesh, layer.instances, layer.count, f.propUnit, &modelU)
        }
        for layer in layers where layer.sizing == .lift {
            drawModel(pass, layer.mesh, layer.instances, layer.count, liftUnit, &modelU)
        }
        var lineU = LineUniforms(
            viewProj: viewProj, viewPx: SIMD4(Float(points.width), Float(points.height), 0, 0),
            trail: SIMD4(f.time, sampleS, Float(Look.Trail.fadePower), Float(Look.Trail.minAlpha)),
            width: SIMD4(Float(Look.Rides.trailWidthPx), 0, 0, 0), counts: SIMD4(Int32(longestRun), Int32(runCount), 0, 0),
            ramp: Self.ramp(fantasy), outline: fantasy ? Look.FantasyMap.trailOutline.simd : SIMD4(1, 1, 1, 1), color: cableColor)
        if let cables {
            pass.setRenderPipelineState(cablePipeline)
            pass.setDepthStencilState(depthKeep)
            pass.setCullMode(.none)
            pass.setVertexBytes(&lineU, length: MemoryLayout<LineUniforms>.stride, index: 0)
            pass.setVertexBuffer(cables, offset: 0, index: 1)
            pass.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 6, instanceCount: cableCount)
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
            drawModel(pass, meshOf(chairs.mesh), Self.buffer(device, chairs.instances), chairs.instances.count / 32, liftUnit, &modelU)
        }
        drawFigures(pass, f, &modelU, Float(points.height))
        pass.endEncoding()

        if fantasy, let resolved, let finish = commands.makeRenderCommandEncoder(descriptor: Self.pass(drawable.texture, clear: MTLClearColor())) {
            finish.setRenderPipelineState(finishPipeline)
            finish.setFragmentTexture(resolved, index: 0)
            finish.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3)
            finish.endEncoding()
        }
        commands.present(drawable)
        commands.commit()
    }

    /// The halo first, leaving no depth, then the body, then the ink outline (meshes.ts).
    private func drawModel(_ pass: MTLRenderCommandEncoder, _ mesh: Mesh, _ instances: MTLBuffer, _ count: Int, _ unit: Float, _ u: inout ModelUniforms) {
        guard count > 0 else { return }
        pass.setVertexBuffer(mesh.vertices, offset: 0, index: 1)
        pass.setVertexBuffer(instances, offset: 0, index: 2)
        let ink = Float(Look.Lift3d.inkWidth)
        let halo = ink + Float(Look.Lift3d.haloWidth)
        for (cull, depth, flat, color, grow) in [
            (MTLCullMode.front, depthKeep, Float(1), SIMD4<Float>(1, 1, 1, 1), halo),
            (.back, depthWrite, 0, SIMD4<Float>(0, 0, 0, 1), 0),
            (.front, depthWrite, 1, Look.Toon.ink.simd, ink),
        ] {
            u.p = SIMD4(unit, grow, flat, 0)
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
        for (cull, depth, flat, color, inkUnits, px) in [
            (MTLCullMode.front, depthKeep, Float(1), SIMD4<Float>(1, 1, 1, 1), halo, haloPx),
            (.back, depthWrite, 0, SIMD4<Float>(0, 0, 0, 1), 0, 0),
            (.front, depthWrite, 1, Look.Toon.ink.simd, ink, inkPx),
        ] {
            u.p = SIMD4(figureInfo.unit, 0, flat, 0)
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
        resolved = fantasy ? texture(Self.colorFormat, samples: 1, usage: [.renderTarget, .shaderRead]) : nil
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

    /// Bytes from the core (f32s, little-endian, as Apple's chips are) as a GPU buffer.
    private static func buffer(_ device: MTLDevice, _ data: Data) -> MTLBuffer {
        if data.isEmpty { return device.makeBuffer(length: 16)! }
        return data.withUnsafeBytes { device.makeBuffer(bytes: $0.baseAddress!, length: data.count)! }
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
            context.setFillColor(CGColor(srgbRed: 1, green: 1, blue: 1, alpha: 1))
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
/// is on the main thread, every frame.
struct LivePreview: UIViewRepresentable {
    let scene: Scene
    let onPlayhead: (Playhead) -> Void

    final class Coordinator {
        var renderer: DayRenderer?
    }

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeUIView(context: Context) -> MTKView {
        let view = MTKView(frame: .zero, device: MTLCreateSystemDefaultDevice())
        view.colorPixelFormat = .bgra8Unorm
        view.preferredFramesPerSecond = 60
        let onPlayhead = onPlayhead
        if let device = view.device {
            context.coordinator.renderer = DayRenderer(scene: scene, device: device) { frame in
                let head = Playhead(clipS: frame.clipS, totalS: frame.totalS, doneFraction: frame.doneFraction, playing: frame.playing)
                DispatchQueue.main.async { onPlayhead(head) }
            }
        }
        view.delegate = context.coordinator.renderer
        return view
    }

    func updateUIView(_ view: MTKView, context: Context) {}
}
