//! The day as the animation plays it (core/trailrider-core/src/plan.rs): web/src/animation/plan.ts.

use crate::boundary::{day_of, to_json};
use wasm_bindgen::prelude::*;

/// A day's plan: copy it out, then `free()` it.
#[wasm_bindgen(getter_with_clone)]
pub struct DayPlan {
    /// The samples, the gaps inside runs bridged.
    #[wasm_bindgen(readonly)]
    pub samples: Vec<f32>,
    #[wasm_bindgen(readonly, js_name = trackX)]
    pub track_x: Vec<f64>,
    #[wasm_bindgen(readonly, js_name = trackY)]
    pub track_y: Vec<f64>,
    summary: String,
}

#[wasm_bindgen]
impl DayPlan {
    /// The rest, as JSON: runs, centre, lngLat, groundScale, halfM, dayStart, leaps, stops.
    pub fn json(&self) -> String {
        self.summary.clone()
    }
}

/// The day as the animation plays it; undefined for a day with no run to show.
#[wasm_bindgen(js_name = planDay)]
pub fn plan_day(meta: &str, samples: &[f32], altitude: &[f32]) -> Result<Option<DayPlan>, JsError> {
    let plan = trailrider_core::plan::plan_day(&day_of(meta, samples, altitude)?);
    Ok(plan.map(|plan| DayPlan { summary: to_json(&plan.summary()), samples: plan.samples, track_x: plan.track.x, track_y: plan.track.y }))
}

/// The sun's elevation and azimuth, in degrees, for a date, place and local time of day.
#[wasm_bindgen(js_name = sunPosition)]
pub fn sun_position(date: &str, lat: f64, lng: f64, local_seconds: f64, utc_offset_h: f64) -> Result<Vec<f64>, JsError> {
    let sun = trailrider_core::sun::sun_position(date, lat, lng, local_seconds, utc_offset_h)
        .ok_or_else(|| JsError::new(&format!("not a date: {date}")))?;
    Ok(vec![sun.elevation, sun.azimuth])
}

/// The sun's light for an elevation and azimuth in degrees: its direction x, y, z, then its color r, g, b.
#[wasm_bindgen(js_name = sunLight)]
pub fn sun_light(elevation_deg: f64, azimuth_deg: f64) -> Vec<f64> {
    let light = trailrider_core::sun::sun_light(elevation_deg, azimuth_deg);
    [light.dir, light.color].concat()
}
