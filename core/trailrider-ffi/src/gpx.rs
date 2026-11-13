//! What the phones say of a GPX file before a day is made of it: the card on "Nowa animacja" (its
//! length, time, descent and the sport it names), and what their library keeps of it (its id, the
//! route's shape, when it started: core `library.rs`, `core/<file>/file.json`). The same as `parseGpx` in the web app, and as
//! `core/<file>/gpx.json` in shared/fixtures.

use crate::CoreError;
use trailrider_core::{TimeZone, library, parse_gpx};

/// A GPX file, summed up.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GpxSummary {
    pub file_name: String,
    pub point_count: u32,
    pub distance_m: f64,
    /// None when the file has no usable timestamps.
    pub duration_s: Option<f64>,
    /// None when the file has no elevation data.
    pub descent_m: Option<f64>,
    /// `ski`, `board`, `bike` or `run`; none when the file doesn't name a sport the app knows.
    pub activity: Option<String>,
    /// The id the library keeps it under: the first 16 bytes of the text's SHA-256, as hex.
    pub id: String,
    /// The route's shape for its card: `x, y` pairs in a unit square, y down.
    pub outline: Vec<f64>,
    /// When the ride started, ms since 1970; none for a file without times.
    pub started_at_ms: Option<f64>,
}

/// Reads a GPX file, in the phone's time zone (an IANA name such as `Europe/Warsaw`), as
/// `DayLoader::new` will read it again. The file comes as bytes: a phone hands over what it read,
/// without a copy of it as text on its side (a big file as a Kotlin string ran out of memory).
#[uniffi::export]
pub fn read_gpx(gpx: Vec<u8>, file_name: String, time_zone: String) -> Result<GpxSummary, CoreError> {
    // As the phones decoded it before: anything not UTF-8 becomes U+FFFD, so ids don't change.
    let gpx = String::from_utf8_lossy(&gpx);
    let zone = TimeZone::get(&time_zone).unwrap_or(TimeZone::UTC);
    let track = parse_gpx(&gpx, &file_name, &zone).map_err(|e| CoreError::Gpx { detail: e.0.to_owned() })?;
    Ok(GpxSummary {
        file_name: track.file_name,
        point_count: u32::try_from(track.point_count).unwrap_or(u32::MAX),
        distance_m: track.distance_m,
        duration_s: track.duration_s,
        descent_m: track.descent_m,
        activity: track.activity.map(|a| a.as_str().to_owned()),
        id: library::file_id(&gpx),
        outline: library::outline(&track.points).into_iter().flatten().collect(),
        started_at_ms: library::started_at(&track.points),
    })
}
