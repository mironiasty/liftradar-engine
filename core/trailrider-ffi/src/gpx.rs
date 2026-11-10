//! What the phones say of a GPX file before a day is made of it: the card on "Nowa animacja" (its
//! length, time, descent and the sport it names). The same as `parseGpx` in the web app, and as
//! `core/<file>/gpx.json` in shared/fixtures.

use crate::CoreError;
use trailrider_core::{TimeZone, parse_gpx};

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
}

/// Reads a GPX file, in the phone's time zone (an IANA name such as `Europe/Warsaw`), as
/// `DayLoader::new` will read it again.
#[uniffi::export]
pub fn read_gpx(gpx: String, file_name: String, time_zone: String) -> Result<GpxSummary, CoreError> {
    let zone = TimeZone::get(&time_zone).unwrap_or(TimeZone::UTC);
    let track = parse_gpx(&gpx, &file_name, &zone).map_err(|e| CoreError::Gpx { detail: e.0.to_owned() })?;
    Ok(GpxSummary {
        file_name: track.file_name,
        point_count: u32::try_from(track.point_count).unwrap_or(u32::MAX),
        distance_m: track.distance_m,
        duration_s: track.duration_s,
        descent_m: track.descent_m,
        activity: track.activity.map(|a| a.as_str().to_owned()),
    })
}
