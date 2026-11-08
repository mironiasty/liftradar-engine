//! The core builds the samples' lifts over the made-up land as the engine did, and places their
//! chairs and the rider the same through the same frames (shared/fixtures/lifts, see
//! shared/fixtures/README.md).

use serde_json::{Value, json as to_json};
use std::f64::consts::PI;
use std::fs;
use trailrider_core::heights::HeightGrid;
use trailrider_core::lifts::{LiftSizes, Lifts};
use trailrider_core::plan::plan_day;
use trailrider_core::ski::LiftKind;
use trailrider_core::{Activity, Day, TimeZone, parse_gpx, prepare};

mod common;
use common::{close, day_of, f32s, f64s, json, matches, shared};

const CASES: [(&str, &str, bool); 3] = [
    ("hintertux", "samples/hintertux.gpx", true),
    ("hintertux-unmatched", "samples/hintertux.gpx", false),
    ("hintertux-przerwy", "fixtures/inputs/hintertux-przerwy.gpx", true),
];

fn kind_index(kind: LiftKind) -> u8 {
    match kind {
        LiftKind::Chair => 0,
        LiftKind::Gondola => 1,
        LiftKind::Tbar => 2,
    }
}

#[test]
fn builds_the_lifts_as_the_engine_did() {
    let tz = TimeZone::get("Europe/Warsaw").unwrap();
    for (name, file, matched) in CASES {
        let dir = shared().join("fixtures/lifts").join(name);
        let day: Day = if matched {
            day_of(file, Activity::Ski, &tz)
        } else {
            let text = fs::read_to_string(shared().join(file)).unwrap();
            prepare(&parse_gpx(&text, file, &tz).unwrap().points, Activity::Ski, &tz).unwrap()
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
        let mut lifts =
            Lifts::build(&day.meta, &plan.samples, &day.altitude, plan.centre, plan.ground_scale, grid, plan.day_start, sizes, 1);

        // The stations, and each kind's parts.
        let stations: Vec<Value> = lifts
            .stations
            .iter()
            .map(|st| {
                let mut v = serde_json::to_value(st).unwrap();
                v["kind"] = to_json!(kind_index(st.kind));
                v
            })
            .collect();
        let mut parts = serde_json::Map::new();
        for (kind, chairs) in lifts.kinds() {
            let pylons: Vec<_> = lifts.pylons.iter().filter(|p| p.kind == kind).collect();
            let stations: Vec<Value> = lifts
                .stations
                .iter()
                .filter(|st| st.kind == kind)
                .map(|st| {
                    let mut v = serde_json::to_value(st).unwrap();
                    v.as_object_mut().unwrap().remove("kind");
                    v
                })
                .collect();
            parts.insert(
                serde_json::to_value(kind).unwrap().as_str().unwrap().to_owned(),
                to_json!({ "pylons": pylons, "stations": stations, "chairs": chairs }),
            );
        }
        matches(name, &to_json!({ "stations": stations, "parts": parts }), &json(&dir.join("lifts.json")));

        let cables = f32s(&dir.join("cables.f32"));
        assert_eq!(lifts.cable_segments.len(), cables.len(), "{name}: cables");
        for (i, (g, w)) in lifts.cable_segments.iter().zip(&cables).enumerate() {
            assert!((g - w).abs() <= 1e-3, "{name}: cable {i}: {g} but the fixture has {w}");
        }
        let paths: Vec<f64> = lifts.paths().into_iter().flatten().collect();
        let want = f64s(&dir.join("paths.f64"));
        assert_eq!(paths.len(), want.len(), "{name}: paths");
        for (i, (g, w)) in paths.iter().zip(&want).enumerate() {
            close(&format!("{name}: path {i}"), *g, *w);
        }

        // The frames, as lifts.test.ts plays them.
        let sample_s = f64::from(day.meta.sample_s);
        let last = plan.runs.iter().map(|r| r.start_tod + r.count as f64 * sample_s).fold(f64::NEG_INFINITY, f64::max);
        let duration = last - plan.day_start + 60.0;
        let placed = f64s(&dir.join("chairs.f64"));
        let riders = json(&dir.join("riders.json"));
        let mut at = 0;
        for k in 0..80 {
            let t = duration * f64::from(k) / 80.0 + f64::from(k % 3) * 0.7;
            let dt = if k % 10 == 0 { 0.0 } else { 1.0 / 30.0 + f64::from(k % 4) * 0.01 };
            let chairs = lifts.place_chairs(t, 0, f64::from(k) * 0.37, k % 17 != 5, dt);
            assert_eq!(chairs.len() as f64, placed[at], "{name}: frame {k}'s chairs");
            at += 1;
            for (c, chair) in chairs.iter().enumerate() {
                let got = [
                    chair.at[0],
                    chair.at[1],
                    chair.at[2],
                    chair.yaw,
                    chair.pitch,
                    f64::from(u8::from(chair.occupied)),
                    f64::from(kind_index(chair.kind)),
                    chair.stretch.unwrap_or(f64::NAN),
                ];
                for (q, value) in got.iter().enumerate() {
                    let want = placed[at + q];
                    // A yaw is the same a full turn round: a chair right at a bullwheel can come out either side of it.
                    let off = if q == 3 { ((value - want + PI).rem_euclid(2.0 * PI) - PI).abs() } else { (value - want).abs() };
                    let same = (value.is_nan() && want.is_nan()) || off <= 1e-6 * want.abs().max(1.0);
                    assert!(same, "{name}: frame {k}, chair {c}[{q}]: {value} but the fixture has {want}");
                }
                at += 8;
            }
            let rider = lifts.rider_at(t, 0);
            let place = lifts.rider_place(t, 0).map(|(at, heading)| to_json!({ "at": at, "heading": heading }));
            let got = to_json!({ "t": t, "riderLift": rider.lift.map_or(-1, |l| l as i64), "riderF": rider.f, "place": place });
            matches(&format!("{name}: frame {k}'s rider"), &got, &riders[k as usize]);
        }
    }
}
