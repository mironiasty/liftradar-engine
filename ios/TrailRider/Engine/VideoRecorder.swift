import AVFoundation
import CoreVideo
import Metal

/// Why a video couldn't be made.
enum VideoError: Error {
    /// The phone's encoder won't take an H.264 video this size.
    case unsupported
    case failed(String)
}

/// Makes a day into an H.264 MP4, as web/src/preview/video.ts does in the browser: the day played
/// from its start by a scene of its own, a 30th of a second a frame, drawn at the video's size by
/// the preview's renderer (laid out at half its pixels, as the preview on a 2× screen) straight
/// into the encoder's picture, the chips drawn over it. Not in real time: each frame as soon as the
/// encoder takes it.
enum VideoRecorder {
    static let fps = 30
    /// Bits a second for a 1080p picture at 30 frames, scaled with the picture's size.
    private static let bitrate1080p = 12_000_000
    /// Laid out at half the video's pixels, as the preview is on a 2× screen.
    private static let layoutScale = 2.0

    /// Records `day` at `width` × `height` into `url`. `chips` says what the chips say on a frame;
    /// `progress` hears how much is done, 0 to 1. `waitWhilePaused` returns once the app may use the
    /// GPU again (iOS lets no app draw in the background). Cancelling the task stops it, and leaves
    /// no file.
    static func record(
        day: LoadedDay, pace: PaceSetting, width: Int, height: Int, credit: String?,
        chips: @escaping (Frame) -> [OverlayChip], to url: URL,
        waitWhilePaused: @escaping () async -> Void, progress: @escaping (Double) -> Void
    ) async throws {
        try? FileManager.default.removeItem(at: url)
        let settings: [String: Any] = [
            AVVideoCodecKey: AVVideoCodecType.h264,
            AVVideoWidthKey: width,
            AVVideoHeightKey: height,
            AVVideoCompressionPropertiesKey: [
                AVVideoAverageBitRateKey: bitrate1080p * width * height / (1920 * 1080),
                AVVideoExpectedSourceFrameRateKey: fps,
                AVVideoMaxKeyFrameIntervalKey: fps,
                AVVideoProfileLevelKey: AVVideoProfileLevelH264HighAutoLevel,
            ],
        ]
        let writer = try AVAssetWriter(outputURL: url, fileType: .mp4)
        guard writer.canApply(outputSettings: settings, forMediaType: .video) else { throw VideoError.unsupported }
        let input = AVAssetWriterInput(mediaType: .video, outputSettings: settings)
        input.expectsMediaDataInRealTime = false
        let adaptor = AVAssetWriterInputPixelBufferAdaptor(
            assetWriterInput: input,
            sourcePixelBufferAttributes: [
                kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA,
                kCVPixelBufferWidthKey as String: width,
                kCVPixelBufferHeightKey as String: height,
                kCVPixelBufferMetalCompatibilityKey as String: true,
                kCVPixelBufferIOSurfacePropertiesKey as String: [String: Any](),
            ])
        guard writer.canAdd(input) else { throw VideoError.unsupported }
        writer.add(input)

        guard let device = MTLCreateSystemDefaultDevice() else { throw VideoError.failed("no GPU") }
        var made: CVMetalTextureCache?
        CVMetalTextureCacheCreate(nil, nil, device, nil, &made)
        guard let cache = made else { throw VideoError.failed("no texture cache") }
        let scene = try day.anotherScene()
        scene.setPace(pace: pace)
        guard let renderer = DayRenderer(scene: scene, device: device, onFrame: { _ in }) else { throw VideoError.failed("no renderer") }
        let overlay = VideoOverlay(width: width, height: height, credit: credit)
        let points = CGSize(width: Double(width) / layoutScale, height: Double(height) / layoutScale)

        guard writer.startWriting() else { throw VideoError.failed(writer.error.map { "\($0)" } ?? "startWriting") }
        writer.startSession(atSourceTime: .zero)
        do {
            var f = scene.frame(dt: 0, width: points.width, height: points.height)
            let count = max(1, Int((f.totalS * Double(fps)).rounded()))
            for i in 0..<count {
                try Task.checkCancellation()
                if i > 0 { f = scene.frame(dt: 1 / Double(fps), width: points.width, height: points.height) }
                while !input.isReadyForMoreMediaData {
                    try Task.checkCancellation()
                    try await Task.sleep(nanoseconds: 2_000_000)
                }
                guard let pool = adaptor.pixelBufferPool else { throw VideoError.failed(writer.error.map { "\($0)" } ?? "no pixel buffers") }
                var buffer: CVPixelBuffer?
                CVPixelBufferPoolCreatePixelBuffer(nil, pool, &buffer)
                guard let buffer else { throw VideoError.failed("no pixel buffer") }
                // The frame again if the app went into the background as it was drawn.
                while true {
                    await waitWhilePaused()
                    try Task.checkCancellation()
                    if try draw(f, renderer, into: buffer, cache, points: points, time: Double(i) / Double(fps)) { break }
                }
                overlay.draw(chips(f), on: buffer)
                guard adaptor.append(buffer, withPresentationTime: CMTime(value: CMTimeValue(i), timescale: CMTimeScale(fps))) else {
                    throw VideoError.failed(writer.error.map { "\($0)" } ?? "append")
                }
                progress(Double(i + 1) / Double(count))
            }
            input.markAsFinished()
            await writer.finishWriting()
            guard writer.status == .completed else { throw VideoError.failed(writer.error.map { "\($0)" } ?? "finishWriting") }
        } catch {
            writer.cancelWriting()
            try? FileManager.default.removeItem(at: url)
            throw error
        }
    }

    /// Draws a frame into the pixel buffer and waits for the GPU; false when the GPU refused it
    /// (the app was sent to the background).
    private static func draw(_ f: Frame, _ renderer: DayRenderer, into buffer: CVPixelBuffer, _ cache: CVMetalTextureCache, points: CGSize, time: Double) throws -> Bool {
        var wrapped: CVMetalTexture?
        CVMetalTextureCacheCreateTextureFromImage(
            nil, cache, buffer, nil, .bgra8Unorm, CVPixelBufferGetWidth(buffer), CVPixelBufferGetHeight(buffer), 0, &wrapped)
        guard let wrapped, let target = CVMetalTextureGetTexture(wrapped), let commands = renderer.queue.makeCommandBuffer() else {
            throw VideoError.failed("no texture for the picture")
        }
        renderer.encode(f, into: target, commands, points: points, time: time)
        commands.commit()
        commands.waitUntilCompleted()
        return commands.status == .completed
    }
}
