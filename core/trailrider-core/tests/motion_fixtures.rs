//! The core moves through the samples' days as the engine did (shared/fixtures/motion, see
//! shared/fixtures/README.md): the parts of the day, a 45 second replay's pace and camera, and the
//! figures through the same frames.

use serde_json::{Value, json as to_json};
use std::fs;
use trailrider_core::heights::HeightGrid;
use trailrider_core::lifts::{LiftSizes, Lifts};
use trailrider_core::motion::{Motion, Part, ShotTuning};
use trailrider_core::plan::plan_day;
use trailrider_core::{Activity, Day, TimeZone, parse_gpx, prepare};

mod common;
use common::{day_of, f32s, f64s, json, matches, shared};

const CASES: [(&str, &str, Activity); 4] = [
    ("hintertux-ski", "samples/hintertux.gpx", Activity::Ski),
    ("hintertux-skok-ski", "fixtures/inputs/hintertux-skok.gpx", Activity::Ski),
    ("hintertux-bike", "samples/hintertux.gpx", Activity::Bike),
    ("kasprowy-zjazd-run", "samples/kasprowy-zjazd.gpx", Activity::Run),
];

/// LOOK.trail.speedColors, as rgb() reads them.
const SPEED_COLORS: [u32; 6] = [0xec8583, 0xe34948, 0xc8302f, 0xa3211f, 0x7d1715, 0x5c0f0d];

/// Each value within a relative 1e-6 (or 1e-6 near zero) of the fixture's.
fn near(what: &str, got: &[f64], want: &[f64]) {
    assert_eq!(got.len(), want.len(), "{what}: how many");
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        let same = (g.is_nan() && w.is_nan()) || (g - w).abs() <= 1e-6 * w.abs().max(1.0);
        assert!(same, "{what} [{i}]: {g} but the fixture has {w}");
    }
}

#[test]
fn moves_through_the_days_as_the_engine_did() {
    let tz = TimeZone::get("Europe/Warsaw").unwrap();
    for (name, file, activity) in CASES {
        let dir = shared().join("fixtures/motion").join(name);
        let day: Day = if activity == Activity::Ski {
            day_of(file, activity, &tz)
        } else {
            let text = fs::read_to_string(shared().join(file)).unwrap();
            prepare(&parse_gpx(&text, file, &tz).unwrap().points, activity, &tz).unwrap()
        };
        let plan = plan_day(&day).unwrap();
        let input = json(&dir.join("input.json"));
        let num = |v: &Value| v.as_f64().unwrap();
        let g = &input["grid"];
        let grid = HeightGrid {
            n: num(&g["n"]) as usize,
            heights: f32s(&dir.join("land.f32")),
            x0: num(&g["x0"]),
            y0: num(&g["y0"]),
            step: num(&g["step"]),
        };
        let s = &input["sizes"];
        let sizes = LiftSizes {
            cable_height: num(&s["cableHeight"]),
            cable_gap: num(&s["cableGap"]),
            pylon_spacing: num(&s["pylonSpacing"]),
            chair_spacing: num(&s["chairSpacing"]),
            middle_gap: num(&s["middleGap"]),
            model_cable_height: 27.0,
        };
        let px_m = num(&input["pxM"]);
        let lifts =
            Lifts::build(&day.meta, &plan.samples, &day.altitude, plan.centre, plan.ground_scale, grid.clone(), plan.day_start, sizes, 1);
        let colors = SPEED_COLORS.iter().map(|c| [c >> 16, (c >> 8) & 255, c & 255].map(|v| f64::from(v) / 255.0)).collect();
        let mut motion = Motion::build(&day.meta, &plan, grid, &lifts, px_m, colors);
        let sample_s = f64::from(day.meta.sample_s);

        let got = to_json!({
            "viewYaw": motion.view_yaw, "meanY": motion.mean_y, "duration": motion.duration,
            "longestRun": motion.longest_run, "packed": motion.packed,
        });
        matches(name, &got, &json(&dir.join("motion.json")));
        near(
            &format!("{name} points"),
            &motion.points.iter().map(|&v| f64::from(v)).collect::<Vec<_>>(),
            &f32s(&dir.join("points.f32")).iter().map(|&v| f64::from(v)).collect::<Vec<_>>(),
        );
        near(&format!("{name} framed"), &motion.framed.iter().flatten().copied().collect::<Vec<_>>(), &f64s(&dir.join("framed.f64")));

        let ticks = (motion.duration / sample_s).ceil() as usize + 1;
        let index = |part: Part| [Part::Highlight, Part::Run, Part::Lift, Part::Rest].iter().position(|p| *p == part).unwrap();
        let parts: Vec<usize> = (0..ticks).map(|k| index(motion.part_of_day(&lifts, k as f64 * sample_s))).collect();
        assert_eq!(to_json!(parts), json(&dir.join("parts.json")), "{name}: parts of the day");
        let values: Vec<f64> = (0..ticks)
            .flat_map(|k| {
                let t = k as f64 * sample_s;
                let [x, y, z] = motion.place_of(&lifts, t);
                [motion.metres_at(&lifts, t), motion.hop_at(&lifts, t), x, y, z, motion.done_at(t), motion.sample_at(t) as f64]
            })
            .collect();
        near(&format!("{name} ticks"), &values, &f64s(&dir.join("ticks.f64")));

        let pace = motion.pace(&lifts, 45.0);
        let mut paced = vec![pace.total];
        for k in 0..ticks {
            let t = k as f64 * sample_s + 1.0;
            paced.extend([pace.clip_at(t), pace.rate_at(t)]);
        }
        let mut clip = -0.5;
        while clip < pace.total + 1.0 {
            paced.push(pace.time_at(clip));
            clip += 0.1;
        }
        near(&format!("{name} pace"), &paced, &f64s(&dir.join("pace.f64")));

        for (shape, aspect) in [("wide", 16.0 / 9.0), ("tall", 9.0 / 16.0)] {
            let shot = motion.shot(&lifts, &pace, aspect, ShotTuning::default());
            let mut planned = Vec::new();
            let mut clip = -0.2;
            while clip < pace.total + 0.5 {
                let at = shot.at(clip);
                planned.extend(at.target);
                planned.extend([at.yaw, at.zoom, at.reach]);
                clip += 1.0 / 15.0;
            }
            near(&format!("{name} shot {shape}"), &planned, &f64s(&dir.join(format!("shot-{shape}.f64"))));
        }

        let mut figures = Vec::new();
        for k in 0..120 {
            let t = motion.duration * f64::from(k) / 120.0 + f64::from(k % 4) * 0.9;
            let dt = if k % 15 == 0 { 0.0 } else { 1.0 / 30.0 + f64::from(k % 3) * 0.02 };
            let rate = if k % 7 == 0 { 400.0 } else { 30.0 };
            let (at, heading) = motion.followed(&lifts, t);
            figures.extend(at);
            figures.extend(heading);
            let placed = motion.place_figures(&lifts, t, dt, rate, f64::from(k) * 0.3);
            figures.push(placed.len() as f64);
            for f in placed {
                figures.extend(f.at);
                figures.extend([f.yaw, f.body, f.pitch, f.lean, f.crouch]);
                figures.extend(f.tint);
                figures.extend([f.day.map_or(-1.0, |d| d as f64), f.phase]);
            }
        }
        near(&format!("{name} figures"), &figures, &f64s(&dir.join("figures.f64")));
    }
}
