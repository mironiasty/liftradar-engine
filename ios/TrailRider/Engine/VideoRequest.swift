import Foundation

/// What a video is made of besides the day: its name, the chips on each frame and the maps'
/// credit, in the app's language.
struct VideoRequest {
    /// The file's name, without `.mp4`.
    var name: String
    var credit: String?
    var chips: (Frame) -> [OverlayChip]
}
