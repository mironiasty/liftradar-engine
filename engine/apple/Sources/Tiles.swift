import CoreGraphics
import Foundation
import ImageIO

/// The tiles the core asks for, fetched and decoded for it (as web/src/animation/terrain.ts does): the elevation
/// tiles' PNGs as RGBA, the ski tiles' JSON as text. Only the tiles' numbers leave the phone.
enum Tiles {
    static let tileTimeout: TimeInterval = 15
    /// Where the elevation tiles are kept once fetched, if an app sets it (LiftRadar does, in its caches): they never
    /// change, and a big resort needs a couple of hundred of them. Nil: fetched each time.
    nonisolated(unsafe) static var cacheDirectory: URL?

    enum Failure: Error {
        /// An elevation tile couldn't be had: the land can't be made.
        case tiles
    }

    /// The elevation tiles, round after round until the core wants no more: `wanted` asks the loader (DayLoader's
    /// or ResortLoader's heightTiles), `provide` hands each back. `progress` follows the first round.
    static func heights(
        wanted: () throws -> [TileRequest], provide: @escaping (TileRequest, Data) -> Void,
        progress: @escaping (Double) -> Void = { _ in }
    ) async throws {
        var round = 0
        while true {
            let tiles = try wanted()
            if tiles.isEmpty { return }
            var done = 0
            try await withThrowingTaskGroup(of: (TileRequest, Data).self) { group in
                for tile in tiles {
                    group.addTask {
                        guard let rgba = try await png(tile.url) else { throw Failure.tiles }
                        return (tile, rgba)
                    }
                }
                for try await (tile, rgba) in group {
                    provide(tile, rgba)
                    done += 1
                    if round == 0 { progress(Double(done) / Double(tiles.count)) }
                }
            }
            round += 1
        }
    }

    static func fetch(_ url: String, timeout: TimeInterval) async throws -> (Data, Int) {
        guard let url = URL(string: url) else { throw Failure.tiles }
        var request = URLRequest(url: url)
        request.timeoutInterval = timeout
        let (data, response) = try await URLSession.shared.data(for: request)
        return (data, (response as? HTTPURLResponse)?.statusCode ?? 0)
    }

    /// A JSON file's text; nil for a 404 (nothing there).
    static func text(_ url: String, timeout: TimeInterval) async throws -> String? {
        let (data, status) = try await fetch(url, timeout: timeout)
        if status == 404 { return nil }
        guard (200..<300).contains(status) else { throw Failure.tiles }
        return String(decoding: data, as: UTF8.self)
    }

    /// A PNG's pixels as RGBA, exactly as stored: heights are coded in them, so no color management.
    static func png(_ url: String) async throws -> Data? {
        let kept = cacheDirectory.map { $0.appendingPathComponent(url.replacingOccurrences(of: "https://", with: "").replacingOccurrences(of: "/", with: "_")) }
        var data: Data
        if let kept, let cached = try? Data(contentsOf: kept) {
            data = cached
        } else {
            guard let (fetched, status) = try? await fetch(url, timeout: tileTimeout), (200..<300).contains(status) else { return nil }
            data = fetched
            if let kept {
                try? FileManager.default.createDirectory(at: kept.deletingLastPathComponent(), withIntermediateDirectories: true)
                try? fetched.write(to: kept, options: .atomic)
            }
        }
        guard let source = CGImageSourceCreateWithData(data as CFData, nil),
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
