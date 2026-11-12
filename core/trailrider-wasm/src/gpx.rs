//! Reading a GPX file and preparing its day (core/trailrider-core/src/gpx.rs and prepare.rs):
//! web/src/core/gpx.ts and prepare.ts.

use crate::boundary::{to_json, zone};
use trailrider_core::{Activity, TrackPoint};
use wasm_bindgen::prelude::*;

/// What `parseGpx` read: copy both out, then `free()` it.
#[wasm_bindgen(getter_with_clone)]
pub struct ParsedGpx {
    /// GpxTrack without its points, as JSON.
    #[wasm_bindgen(readonly)]
    pub summary: String,
    #[wasm_bindgen(readonly)]
    pub points: Vec<f64>,
}

/// Reads a GPX file; throws an Error with the GpxError message when it isn't one.
#[wasm_bindgen(js_name = parseGpx)]
pub fn parse_gpx(text: &str, file_name: &str, time_zone: &str) -> Result<ParsedGpx, JsError> {
    let track = trailrider_core::parse_gpx(text, file_name, &zone(time_zone)).map_err(|e| JsError::new(e.0))?;
    let points = track.points.iter().flat_map(|p| [p.lat, p.lon, p.ele.unwrap_or(f64::NAN), p.time.unwrap_or(f64::NAN)]).collect();
    Ok(ParsedGpx { summary: to_json(&track), points })
}

/// Maps a GPX `<type>` value to an activity, or undefined.
#[wasm_bindgen(js_name = detectActivity)]
pub fn detect_activity(kind: &str) -> Option<String> {
    trailrider_core::detect_activity(kind).map(|a| a.as_str().to_owned())
}

/// What `prepare` made: copy all three out, then `free()` it.
#[wasm_bindgen(getter_with_clone)]
pub struct PreparedDay {
    /// DayMeta, as JSON.
    #[wasm_bindgen(readonly)]
    pub meta: String,
    #[wasm_bindgen(readonly)]
    pub samples: Vec<f32>,
    #[wasm_bindgen(readonly)]
    pub altitude: Vec<f32>,
}

/// The day the animation plays, from points packed as `parseGpx` gives them; throws an Error with
/// the PrepareError message when there is too little to play.
#[wasm_bindgen]
pub fn prepare(points: &[f64], sport: &str, time_zone: &str) -> Result<PreparedDay, JsError> {
    let points = unpack(points);
    let activity = Activity::from_name(sport).ok_or_else(|| JsError::new(&format!("unknown activity {sport}")))?;
    let day = trailrider_core::prepare(&points, activity, &zone(time_zone)).map_err(|e| JsError::new(e.0))?;
    Ok(PreparedDay { meta: to_json(&day.meta), samples: day.samples, altitude: day.altitude })
}

/// The route sheet's top speed and the playhead's elevation profile (core stats.rs), as JSON
/// (`RideStats`), from what `prepare` made. `timed`: whether the file had timestamps.
#[wasm_bindgen(js_name = rideStats)]
pub fn ride_stats(samples: &[f32], altitude: &[f32], timed: bool) -> String {
    to_json(&trailrider_core::ride_stats(samples, altitude, timed))
}

/// Points packed as `parseGpx` gives them (`lat, lon, ele, time`, NaN where missing), as the core's.
pub(crate) fn unpack(points: &[f64]) -> Vec<TrackPoint> {
    let missing = |v: f64| (!v.is_nan()).then_some(v);
    points.as_chunks::<4>().0.iter().map(|p| TrackPoint { lat: p[0], lon: p[1], ele: missing(p[2]), time: missing(p[3]) }).collect()
}
