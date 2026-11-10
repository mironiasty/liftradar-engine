//! The core frames the samples' days as the engine did (shared/fixtures/camera, see
//! shared/fixtures/README.md): the wide view fitted to three pictures, and 150 frames' views.

use serde_json::Value;
use trailrider_core::Activity;
use trailrider_core::camera::{Rig, View, WIDE_PITCH, fit_distance, view_projection};
use trailrider_core::heights::HeightGrid;
use trailrider_core::look::cartoon_unit;
use trailrider_core::motion::ShotTuning;

#[macro_use]
mod common;
use common::{Scene, day_of, f64s, json, near, shared};

cases!(frames_the_days_as_the_engine_did: frames {
    hintertux_ski: ("hintertux-ski", "samples/hintertux.gpx", Activity::Ski),
    kasprowy_zjazd_run: ("kasprowy-zjazd-run", "samples/kasprowy-zjazd.gpx", Activity::Run),
});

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

fn frames(name: &str, file: &str, activity: Activity) {
    let dir = shared().join("fixtures/camera").join(name);
    let Scene { plan, lifts, mut motion, .. } = Scene::new(day_of(file, activity), |plan| {
        (land(plan.centre[0], plan.centre[1], plan.half_m / plan.ground_scale), cartoon_unit(plan.half_m, None))
    });

    let want = json(&dir.join("wide.json"));
    let mut wide = View { target: [0.0, motion.mean_y, 0.0], distance: plan.half_m * 2.5, yaw: motion.view_yaw, pitch: WIDE_PITCH };
    let fitted: Vec<f64> =
        [(1400.0, 900.0), (900.0, 1600.0), (640.0, 360.0)].iter().map(|&(w, h)| fit_distance(&wide, &motion.framed, w, h)).collect();
    let want_fitted: Vec<f64> = want["fitted"].as_array().unwrap().iter().map(|v: &Value| v.as_f64().unwrap()).collect();
    near(&format!("{name} fitted"), &fitted, &want_fitted, 1e-6);
    wide.distance = fitted[0];

    let mut rig = Rig::new();
    let pace = motion.pace(&lifts, 45.0);
    let shot = motion.shot(&lifts, &pace, 1400.0 / 900.0, ShotTuning::default());
    let mut views = Vec::new();
    for k in 0..150 {
        let kf = f64::from(k);
        let dt = if k % 25 == 0 { 0.0 } else { 1.0 / 30.0 + f64::from(k % 3) * 0.01 };
        let cam = View { target: [0.0; 3], distance: wide.distance * (0.12 + 0.002 * kf), yaw: 0.01 * kf - 0.4, pitch: 0.75 - 0.001 * kf };
        let clip = pace.total * kf / 150.0;
        let t = pace.time_at(clip);
        let view = if !(60..110).contains(&k) {
            rig.planned(&cam, &wide, &shot.at(clip), clip, pace.total, dt)
        } else {
            let (at, heading) = motion.followed(&lifts, t);
            rig.follow(&cam, at, heading, dt)
        };
        views.extend(view.packed());
        if k % 30 == 0 {
            views.extend(view_projection(&view, 1400.0 / 900.0));
        }
    }
    near(&format!("{name} views"), &views, &f64s(&dir.join("views.f64")), 1e-6);
}
