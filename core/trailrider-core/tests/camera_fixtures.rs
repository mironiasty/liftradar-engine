//! The core frames the samples' days as the engine did (shared/fixtures/camera, see
//! shared/fixtures/README.md): the wide view fitted to three pictures, and 150 frames' views.

use serde_json::Value;
use std::fs;
use trailrider_core::camera::{Rig, View, fit_distance, view_projection};
use trailrider_core::heights::HeightGrid;
use trailrider_core::lifts::{LiftSizes, Lifts};
use trailrider_core::motion::{Motion, ShotTuning};
use trailrider_core::plan::plan_day;
use trailrider_core::{Activity, Day, TimeZone, parse_gpx, prepare};

mod common;
use common::{day_of, f64s, json, shared};

const CASES: [(&str, &str, Activity); 2] =
    [("hintertux-ski", "samples/hintertux.gpx", Activity::Ski), ("kasprowy-zjazd-run", "samples/kasprowy-zjazd.gpx", Activity::Run)];

/// Made-up land over the plan's square, as camera.test.ts makes it.
fn land(cx: f64, cy: f64, half: f64) -> HeightGrid {
    let n = 161;
    let step = 2.0 * half / (n - 1) as f64;
    let mut heights = vec![0f32; n * n];
    for r in 0..n {
        for c in 0..n {
            let (rf, cf) = (r as f64, c as f64);
            heights[r * n + c] = (2000.0 - rf * 3.0 + cf * 1.5 + 40.0 * (cf / 9.0).sin() * (rf / 13.0).cos()) as f32;
        }
    }
    HeightGrid { n, heights, x0: cx - half, y0: cy - half, step }
}

fn near(what: &str, got: &[f64], want: &[f64]) {
    assert_eq!(got.len(), want.len(), "{what}: how many");
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        assert!((g - w).abs() <= 1e-6 * w.abs().max(1.0), "{what} [{i}]: {g} but the fixture has {w}");
    }
}

#[test]
fn frames_the_days_as_the_engine_did() {
    let tz = TimeZone::get("Europe/Warsaw").unwrap();
    for (name, file, activity) in CASES {
        let dir = shared().join("fixtures/camera").join(name);
        let day: Day = if activity == Activity::Ski {
            day_of(file, activity, &tz)
        } else {
            let text = fs::read_to_string(shared().join(file)).unwrap();
            prepare(&parse_gpx(&text, file, &tz).unwrap().points, activity, &tz).unwrap()
        };
        let plan = plan_day(&day).unwrap();
        let grid = land(plan.centre[0], plan.centre[1], plan.half_m / plan.ground_scale);
        let px_m = 2.0 * plan.half_m / 1000.0 * 0.5; // LOOK.figureScale
        let unit = [27.0, 8.0, 100.0, 52.0, 34.0].map(|v| v * px_m);
        let sizes = LiftSizes {
            cable_height: unit[0],
            cable_gap: unit[1],
            pylon_spacing: unit[2],
            chair_spacing: unit[3],
            middle_gap: unit[4],
            model_cable_height: 27.0,
        };
        let lifts =
            Lifts::build(&day.meta, &plan.samples, &day.altitude, plan.centre, plan.ground_scale, grid.clone(), plan.day_start, sizes, 1);
        let mut motion = Motion::build(&day.meta, &plan, grid, &lifts, px_m, vec![[0.0; 3]; 6]);

        let want = json(&dir.join("wide.json"));
        let mut wide = View { target: [0.0, motion.mean_y, 0.0], distance: plan.half_m * 2.5, yaw: motion.view_yaw, pitch: 0.55 };
        let fitted: Vec<f64> =
            [(1400.0, 900.0), (900.0, 1600.0), (640.0, 360.0)].iter().map(|&(w, h)| fit_distance(&wide, &motion.framed, w, h)).collect();
        near(
            &format!("{name} fitted"),
            &fitted,
            &want["fitted"].as_array().unwrap().iter().map(|v: &Value| v.as_f64().unwrap()).collect::<Vec<_>>(),
        );
        wide.distance = fitted[0];

        let mut rig = Rig::new();
        let pace = motion.pace(&lifts, 45.0);
        let shot = motion.shot(&lifts, &pace, 1400.0 / 900.0, ShotTuning::default());
        let mut views = Vec::new();
        for k in 0..150 {
            let kf = f64::from(k);
            let dt = if k % 25 == 0 { 0.0 } else { 1.0 / 30.0 + f64::from(k % 3) * 0.01 };
            let cam =
                View { target: [0.0; 3], distance: wide.distance * (0.12 + 0.002 * kf), yaw: 0.01 * kf - 0.4, pitch: 0.75 - 0.001 * kf };
            let clip = pace.total * kf / 150.0;
            let t = pace.time_at(clip);
            let view = if !(60..110).contains(&k) {
                rig.planned(&cam, &wide, &shot.at(clip), clip, pace.total, dt)
            } else {
                let (at, heading) = motion.followed(&lifts, t);
                rig.follow(&cam, at, heading, dt)
            };
            views.extend(view.target);
            views.extend([view.distance, view.yaw, view.pitch]);
            if k % 30 == 0 {
                views.extend(view_projection(&view, 1400.0 / 900.0));
            }
        }
        near(&format!("{name} views"), &views, &f64s(&dir.join("views.f64")));
    }
}
