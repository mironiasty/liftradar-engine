//! The look and the core's own tuning (core/trailrider-core/src/look.rs).

use crate::boundary::to_json;
use serde::Serialize;
use wasm_bindgen::prelude::*;

/// A cartoon size unit in metres, for a day whose land is `half_m` either side of its centre;
/// `figure_scale` overrides look.json's (?scale=).
#[wasm_bindgen(js_name = cartoonUnit)]
pub fn cartoon_unit(half_m: f64, figure_scale: Option<f64>) -> f64 {
    trailrider_core::look::cartoon_unit(half_m, figure_scale)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Tuning {
    wide_pitch: f64,
    follow_pitch: f64,
    hold_s: f64,
    cycle_rate: f64,
}

/// The core's numbers the engine draws by, as JSON: the wide view's and the follow camera's
/// `widePitch` and `followPitch`, the `holdS` on the finished picture of a replay at a set speed,
/// and the figures' beat `cycleRate` (radians a real second).
#[wasm_bindgen]
pub fn tuning() -> String {
    to_json(&Tuning {
        wide_pitch: trailrider_core::camera::WIDE_PITCH,
        follow_pitch: trailrider_core::camera::FOLLOW_PITCH,
        hold_s: trailrider_core::motion::HOLD_S,
        cycle_rate: trailrider_core::motion::CYCLE_RATE,
    })
}
