//! The day in motion (core/trailrider-core/src/motion.rs): web/src/animation/motion.ts.

use crate::boundary::{day_of, from_json, grid_of, place_out, to_json};
use crate::lifts::Lifts;
use serde::Deserialize;
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MotionSettings {
    /// A cartoon size unit, in metres.
    px_m: f64,
    /// The land's n, x0, y0, step.
    grid: [f64; 4],
}

/// The day in motion, over its land, with its lifts. Free it when the scene goes.
#[wasm_bindgen]
pub struct Motion {
    motion: trailrider_core::motion::Motion,
}

/// The day in motion: its meta and samples, the land's heights (row by row), `settings` as JSON
/// (MotionSettings), and its lifts.
#[wasm_bindgen(js_name = createMotion)]
pub fn create_motion(
    meta: &str,
    samples: &[f32],
    altitude: &[f32],
    land: Vec<f32>,
    settings: &str,
    lifts: &Lifts,
) -> Result<Motion, JsError> {
    let day = day_of(meta, samples, altitude)?;
    let s: MotionSettings = from_json("motion settings", settings)?;
    let plan = trailrider_core::plan::plan_day(&day).ok_or_else(|| JsError::new("no run to show"))?;
    let motion = trailrider_core::motion::Motion::build(&day.meta, &plan, grid_of(land, s.grid), &lifts.lifts, s.px_m);
    Ok(Motion { motion })
}

#[wasm_bindgen]
impl Motion {
    /// viewYaw, meanY, duration, longestRun and the packed runs, as JSON.
    pub fn json(&self) -> String {
        to_json(&self.motion.summary())
    }

    /// The runs' samples on the land: `x, y, z, km/h` each.
    pub fn points(&self) -> Vec<f32> {
        self.motion.points().to_vec()
    }

    /// The places the wide view fits: `x, y, z` each.
    pub fn framed(&self) -> Vec<f64> {
        self.motion.framed.iter().flatten().copied().collect()
    }

    /// The run under way at replay time t, -1 for none.
    #[wasm_bindgen(js_name = runAt)]
    pub fn run_at(&self, t: f64) -> i32 {
        self.motion.run_at(t).map_or(-1, |r| r as i32)
    }

    /// Where you are at replay time t: `x, y, z`.
    #[wasm_bindgen(js_name = placeOf)]
    pub fn place_of(&self, lifts: &Lifts, t: f64) -> Vec<f64> {
        self.motion.place_of(&lifts.lifts, t).to_vec()
    }

    /// Who the camera follows: `x, y, z`, and the heading's `x, z`.
    pub fn followed(&mut self, lifts: &Lifts, t: f64) -> Vec<f64> {
        let (at, heading) = self.motion.followed(&lifts.lifts, t);
        place_out(at, heading)
    }

    /// The figures: `x, y, z, yaw, body, pitch, lean, crouch, r, g, b, day (-1 for none), phase` each.
    #[wasm_bindgen(js_name = placeFigures)]
    pub fn place_figures(&mut self, lifts: &Lifts, t: f64, dt: f64, rate: f64, phase: f64) -> Vec<f64> {
        self.motion.place_figures(&lifts.lifts, t, dt, rate, phase).iter().flat_map(|f| f.packed()).collect()
    }

    /// The part of the day at replay time t: 0 highlight, 1 run, 2 lift, 3 rest.
    #[wasm_bindgen(js_name = partOfDay)]
    pub fn part_of_day(&self, lifts: &Lifts, t: f64) -> u8 {
        self.motion.part_of_day(&lifts.lifts, t) as u8
    }

    #[wasm_bindgen(js_name = metresAt)]
    pub fn metres_at(&self, lifts: &Lifts, t: f64) -> f64 {
        self.motion.metres_at(&lifts.lifts, t)
    }

    #[wasm_bindgen(js_name = hopAt)]
    pub fn hop_at(&self, lifts: &Lifts, t: f64) -> f64 {
        self.motion.hop_at(&lifts.lifts, t)
    }

    /// A set-length replay of `seconds`, hold included.
    pub fn pace(&self, lifts: &Lifts, seconds: f64) -> Pace {
        Pace { pace: self.motion.pace(&lifts.lifts, seconds) }
    }

    /// The planned camera for `pace`, in a picture `aspect` wide to high, tuned (each left out for its default).
    pub fn shot(&self, lifts: &Lifts, pace: &Pace, aspect: f64, zoom: Option<f64>, reach_s: Option<f64>, frame: Option<f64>) -> Shot {
        let d = trailrider_core::motion::ShotTuning::default();
        let tuning = trailrider_core::motion::ShotTuning {
            zoom: zoom.unwrap_or(d.zoom),
            reach_s: reach_s.unwrap_or(d.reach_s),
            frame: frame.unwrap_or(d.frame),
        };
        Shot { shot: self.motion.shot(&lifts.lifts, &pace.pace, aspect, tuning) }
    }

    #[wasm_bindgen(js_name = doneAt)]
    pub fn done_at(&self, t: f64) -> f64 {
        self.motion.done_at(t)
    }

    #[wasm_bindgen(js_name = sampleAt)]
    pub fn sample_at(&self, t: f64) -> usize {
        self.motion.sample_at(t)
    }
}

/// The hold on the finished picture of a set-length replay of `seconds`.
#[wasm_bindgen(js_name = holdOf)]
pub fn hold_of(seconds: f64) -> f64 {
    trailrider_core::motion::Motion::hold_of(seconds)
}

/// A set-length replay's pace. Free it when the scene goes.
#[wasm_bindgen]
pub struct Pace {
    pace: trailrider_core::motion::Pace,
}

#[wasm_bindgen]
impl Pace {
    #[wasm_bindgen(getter)]
    pub fn total(&self) -> f64 {
        self.pace.total
    }

    #[wasm_bindgen(js_name = rateAt)]
    pub fn rate_at(&self, t: f64) -> f64 {
        self.pace.rate_at(t)
    }

    #[wasm_bindgen(js_name = clipAt)]
    pub fn clip_at(&self, t: f64) -> f64 {
        self.pace.clip_at(t)
    }

    #[wasm_bindgen(js_name = timeAt)]
    pub fn time_at(&self, clip: f64) -> f64 {
        self.pace.time_at(clip)
    }
}

/// A set-length replay's planned camera. Free it when the scene goes.
#[wasm_bindgen]
pub struct Shot {
    shot: trailrider_core::motion::Shot,
}

#[wasm_bindgen]
impl Shot {
    /// The camera `clip` real seconds in: `target x, y, z, yaw, zoom, reach`.
    pub fn at(&self, clip: f64) -> Vec<f64> {
        self.shot.at(clip).packed().to_vec()
    }
}
