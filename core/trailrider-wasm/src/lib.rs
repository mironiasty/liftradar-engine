//! The core for the web app, as WebAssembly (web/src/core/gpx.ts and prepare.ts wrap it). Only flat
//! arrays and JSON cross: points as float64 `lat, lon, ele, time` (NaN where missing), samples as
//! float32, summaries and the day's meta as JSON in the shapes the TypeScript types describe.

use trailrider_core::{Activity, TimeZone, TrackPoint};
use wasm_bindgen::prelude::*;

/// The zone by name, as `Intl.DateTimeFormat().resolvedOptions().timeZone` gives it. A name the
/// bundled database doesn't know (none should) reads as UTC rather than failing the file.
fn zone(name: &str) -> TimeZone {
    TimeZone::get(name).unwrap_or(TimeZone::UTC)
}

fn activity(name: &str) -> Result<Activity, JsError> {
    serde_json::from_value(serde_json::Value::from(name)).map_err(|_| JsError::new(&format!("unknown activity {name}")))
}

/// What `parseGpx` read: copy both out, then `free()` it.
#[wasm_bindgen]
pub struct ParsedGpx {
    summary: String,
    points: Vec<f64>,
}

#[wasm_bindgen]
impl ParsedGpx {
    /// GpxTrack without its points, as JSON.
    #[wasm_bindgen(getter)]
    pub fn summary(&self) -> String {
        self.summary.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn points(&self) -> Vec<f64> {
        self.points.clone()
    }
}

/// Reads a GPX file; throws an Error with the GpxError message when it isn't one.
#[wasm_bindgen(js_name = parseGpx)]
pub fn parse_gpx(text: &str, file_name: &str, time_zone: &str) -> Result<ParsedGpx, JsError> {
    let track = trailrider_core::parse_gpx(text, file_name, &zone(time_zone)).map_err(|e| JsError::new(e.0))?;
    let points = track.points.iter().flat_map(|p| [p.lat, p.lon, p.ele.unwrap_or(f64::NAN), p.time.unwrap_or(f64::NAN)]).collect();
    Ok(ParsedGpx { summary: serde_json::to_string(&track).expect("plain data"), points })
}

/// Maps a GPX `<type>` value to an activity, or undefined.
#[wasm_bindgen(js_name = detectActivity)]
pub fn detect_activity(kind: &str) -> Option<String> {
    trailrider_core::detect_activity(kind).map(|a| serde_json::to_value(a).expect("plain data").as_str().unwrap_or_default().to_owned())
}

/// What `prepare` made: copy all three out, then `free()` it.
#[wasm_bindgen]
pub struct PreparedDay {
    meta: String,
    samples: Vec<f32>,
    altitude: Vec<f32>,
}

#[wasm_bindgen]
impl PreparedDay {
    /// DayMeta, as JSON.
    #[wasm_bindgen(getter)]
    pub fn meta(&self) -> String {
        self.meta.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn samples(&self) -> Vec<f32> {
        self.samples.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn altitude(&self) -> Vec<f32> {
        self.altitude.clone()
    }
}

/// The day the animation plays, from points packed as `parseGpx` gives them; throws an Error with
/// the PrepareError message when there is too little to play.
#[wasm_bindgen]
pub fn prepare(points: &[f64], sport: &str, time_zone: &str) -> Result<PreparedDay, JsError> {
    let missing = |v: f64| (!v.is_nan()).then_some(v);
    let points: Vec<TrackPoint> =
        points.as_chunks::<4>().0.iter().map(|p| TrackPoint { lat: p[0], lon: p[1], ele: missing(p[2]), time: missing(p[3]) }).collect();
    let day = trailrider_core::prepare(&points, activity(sport)?, &zone(time_zone)).map_err(|e| JsError::new(e.0))?;
    Ok(PreparedDay { meta: serde_json::to_string(&day.meta).expect("plain data"), samples: day.samples, altitude: day.altitude })
}
