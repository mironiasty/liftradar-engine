//! What every export shares at the boundary: JSON in and out, the day as the web app hands it
//! over, and the land as a flat array and its frame.

use serde::Serialize;
use serde::de::DeserializeOwned;
use trailrider_core::heights::HeightGrid;
use trailrider_core::{Day, TimeZone};
use wasm_bindgen::JsError;

/// JSON of what the core made: plain data, so it always writes.
pub fn to_json<T: Serialize + ?Sized>(value: &T) -> String {
    serde_json::to_string(value).expect("plain data")
}

/// What the web app passed as JSON; throws an Error saying `what` it was when it doesn't read.
pub fn from_json<T: DeserializeOwned>(what: &str, json: &str) -> Result<T, JsError> {
    serde_json::from_str(json).map_err(|e| JsError::new(&format!("{what}: {e}")))
}

/// The zone by name, as `Intl.DateTimeFormat().resolvedOptions().timeZone` gives it. A name the
/// bundled database doesn't know (none should) reads as UTC rather than failing the file.
pub fn zone(name: &str) -> TimeZone {
    TimeZone::get(name).unwrap_or(TimeZone::UTC)
}

/// The day as the web app has it: its meta as JSON (more than DayMeta is fine), and its arrays.
pub fn day_of(meta: &str, samples: &[f32], altitude: &[f32]) -> Result<Day, JsError> {
    let meta = from_json("not a day's meta", meta)?;
    Ok(Day { meta, samples: samples.to_vec(), altitude: altitude.to_vec() })
}

/// The land's heights (row by row) on the grid `n, x0, y0, step` they come with.
pub fn grid_of(heights: Vec<f32>, [n, x0, y0, step]: [f64; 4]) -> HeightGrid {
    HeightGrid { n: n as usize, heights, x0, y0, step }
}

/// Points as the web passes them, `x, y, z` each.
pub fn points3(flat: &[f64]) -> Vec<[f64; 3]> {
    flat.as_chunks::<3>().0.to_vec()
}

/// A place and a heading, as the web has them: `x, y, z`, and the heading's `x, z`.
pub fn place_out(at: [f64; 3], [hx, hz]: [f64; 2]) -> Vec<f64> {
    vec![at[0], at[1], at[2], hx, hz]
}
