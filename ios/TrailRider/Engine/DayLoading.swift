import CoreGraphics
import Foundation
import ImageIO

/// What the options screen shows of a GPX file, as the core reads it (`readGpx`).
struct GpxTrack: Equatable {
    var fileName: String
    var pointCount: Int
    var distanceMeters: Double
    /// Nil when the file has no usable timestamps.
    var durationSeconds: Double?
    /// Nil when the file has no elevation data.
    var descentMeters: Double?
    /// Nil when the file doesn't name a recognised activity.
    var activity: Activity?

    /// Throws `CoreError` for a file that isn't a GPX track.
    static func read(_ data: Data, fileName: String, timeZone: String = TimeZone.current.identifier) throws -> GpxTrack {
        let summary = try readGpx(gpx: String(decoding: data, as: UTF8.self), fileName: fileName, timeZone: timeZone)
        return GpxTrack(
            fileName: summary.fileName,
            pointCount: Int(summary.pointCount),
            distanceMeters: summary.distanceM,
            durationSeconds: summary.durationS,
            descentMeters: summary.descentM,
            activity: summary.activity.flatMap(Activity.init(rawValue:)))
    }
}

/// Why a day couldn't be made into a scene.
enum LoadError: Error {
    case unreadable
    case noRuns
    case tiles
}

/// A day ready to play, and the resort it was at, if any.
struct LoadedDay {
    let scene: Scene
    let resort: String?
}

/// The platform's half of loading a day: the core says what to fetch, this fetches it (and
/// decodes the PNGs) and hands it back, as web/src/core/ski/index.ts and
/// web/src/animation/terrain.ts do. Only the tiles' numbers leave the phone, never the route.
enum DayLoading {
    private static let skiTimeout: TimeInterval = 5
    private static let tileTimeout: TimeInterval = 15

    static func load(gpx: Data, fileName: String, activity: String, world: World, progress: @escaping @Sendable (Double) -> Void) async throws -> LoadedDay {
        let loader: DayLoader
        do {
            loader = try DayLoader(gpx: String(decoding: gpx, as: UTF8.self), fileName: fileName, activity: activity, timeZone: TimeZone.current.identifier)
        } catch {
            throw LoadError.unreadable
        }
        progress(0.05)
        let resort = await recogniseSki(loader)
        progress(0.15)
        try await fetchHeights(loader) { progress(0.15 + 0.8 * $0) }
        guard let scene = try? loader.scene(world: world) else { throw LoadError.unreadable }
        progress(1)
        return LoadedDay(scene: scene, resort: resort)
    }

    /// A ski day's lifts and pistes; offline or with liftradar.eu down, the day plays without them.
    private static func recogniseSki(_ loader: DayLoader) async -> String? {
        guard let metaUrl = loader.skiMetaUrl(),
            let metaText = try? await text(metaUrl, timeout: skiTimeout),
            let meta = try? JSONSerialization.jsonObject(with: Data(metaText.utf8)) as? [String: Any],
            let build = meta["build"] as? String
        else { return nil }
        let urls = loader.skiTileUrls(build: build)
        let tiles = await withTaskGroup(of: (Int, String).self) { group in
            for (k, url) in urls.enumerated() {
                group.addTask { (k, (try? await text(url, timeout: skiTimeout)) ?? "") }
            }
            var out = [String](repeating: "", count: urls.count)
            for await (k, text) in group { out[k] = text }
            return out
        }
        let lookup = loader.recogniseSki(attribution: meta["attribution"] as? String ?? "", tiles: tiles)
        var name: String?
        if let lookup, let found = try? await text(lookup, timeout: skiTimeout),
            let json = try? JSONSerialization.jsonObject(with: Data(found.utf8)) as? [String: Any]
        {
            name = (json["name"] as? String).flatMap { $0.isEmpty ? nil : $0 }
        }
        return loader.finishSki(resortName: name)
    }

    /// The elevation tiles, round after round until the core wants no more.
    private static func fetchHeights(_ loader: DayLoader, progress: @escaping (Double) -> Void) async throws {
        var round = 0
        while true {
            guard let wanted = try? loader.heightTiles() else { throw LoadError.noRuns }
            if wanted.isEmpty { return }
            var done = 0
            try await withThrowingTaskGroup(of: (TileRequest, Data).self) { group in
                for tile in wanted {
                    group.addTask {
                        guard let rgba = try await png(tile.url) else { throw LoadError.tiles }
                        return (tile, rgba)
                    }
                }
                for try await (tile, rgba) in group {
                    loader.provideHeight(zoom: tile.zoom, x: tile.x, y: tile.y, rgba: rgba)
                    done += 1
                    if round == 0 { progress(Double(done) / Double(wanted.count)) }
                }
            }
            round += 1
        }
    }

    private static func fetch(_ url: String, timeout: TimeInterval) async throws -> (Data, Int) {
        guard let url = URL(string: url) else { throw LoadError.tiles }
        var request = URLRequest(url: url)
        request.timeoutInterval = timeout
        let (data, response) = try await URLSession.shared.data(for: request)
        return (data, (response as? HTTPURLResponse)?.statusCode ?? 0)
    }

    /// A JSON file's text; nil for a 404 (nothing there).
    private static func text(_ url: String, timeout: TimeInterval) async throws -> String? {
        let (data, status) = try await fetch(url, timeout: timeout)
        if status == 404 { return nil }
        guard (200..<300).contains(status) else { throw LoadError.tiles }
        return String(decoding: data, as: UTF8.self)
    }

    /// A PNG's pixels as RGBA, exactly as stored: heights are coded in them, so no color management.
    private static func png(_ url: String) async throws -> Data? {
        guard let (data, status) = try? await fetch(url, timeout: tileTimeout), (200..<300).contains(status),
            let source = CGImageSourceCreateWithData(data as CFData, nil),
            let image = CGImageSourceCreateImageAtIndex(source, 0, nil),
            image.bitsPerComponent == 8, image.bitsPerPixel == 24 || image.bitsPerPixel == 32,
            let raw = image.dataProvider?.data as Data?
        else { return nil }
        let alpha = image.alphaInfo
        // RGB, or RGB then alpha (or padding); a decoder that puts alpha first isn't expected.
        guard image.bitsPerPixel == 24 || [.last, .noneSkipLast, .premultipliedLast].contains(alpha) else { return nil }
        let (width, height, row, step) = (image.width, image.height, image.bytesPerRow, image.bitsPerPixel / 8)
        var out = Data(count: width * height * 4)
        out.withUnsafeMutableBytes { (dst: UnsafeMutableRawBufferPointer) in
            raw.withUnsafeBytes { (src: UnsafeRawBufferPointer) in
                for y in 0..<height {
                    for x in 0..<width {
                        let s = y * row + x * step
                        let d = (y * width + x) * 4
                        dst[d] = src[s]
                        dst[d + 1] = src[s + 1]
                        dst[d + 2] = src[s + 2]
                        dst[d + 3] = step == 4 && alpha != .noneSkipLast ? src[s + 3] : 255
                    }
                }
            }
        }
        return out
    }
}
