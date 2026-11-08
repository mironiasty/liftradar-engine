//! The core plans the samples' days and places the sun as the engine did (shared/fixtures/plan,
//! see shared/fixtures/README.md), each day prepared and, for skiing, recognised as the app does.

use serde_json::{Value, json as to_json};
use std::path::Path;
use trailrider_core::plan::{plan_day, sun_position};
use trailrider_core::{Activity, TimeZone};

mod common;
use common::{close, day_of, f32s, f64s, json, matches, shared};

const CASES: [(&str, Activity); 8] = [
    ("samples/hintertux.gpx", Activity::Ski),
    ("fixtures/inputs/hintertux-przerwy.gpx", Activity::Ski),
    ("fixtures/inputs/hintertux-skok.gpx", Activity::Ski),
    ("samples/kasprowy-zjazd.gpx", Activity::Ski),
    ("samples/kasprowy-zjazd.gpx", Activity::Bike),
    ("samples/kasprowy-zjazd.gpx", Activity::Run),
    ("samples/bez-czasu.gpx", Activity::Ski),
    ("samples/bez-czasu.gpx", Activity::Run),
];

#[test]
fn plans_the_days_as_the_engine_did() {
    let tz = TimeZone::get("Europe/Warsaw").unwrap();
    for (file, activity) in CASES {
        let sport = serde_json::to_value(activity).unwrap();
        let name = format!("{}-{}", Path::new(file).file_stem().unwrap().to_str().unwrap(), sport.as_str().unwrap());
        let dir = shared().join("fixtures/plan").join(&name);
        let day = day_of(file, activity, &tz);
        let Some(plan) = plan_day(&day) else {
            assert_eq!(json(&dir.join("plan.json")), Value::Null, "{name}: no plan");
            continue;
        };
        let got = to_json!({
            "runs": plan.runs, "centre": plan.centre, "lngLat": plan.lng_lat, "groundScale": plan.ground_scale,
            "halfM": plan.half_m, "dayStart": plan.day_start, "ticks": plan.track.x.len(),
            "leaps": plan.track.leaps, "stops": plan.track.stops,
        });
        matches(&name, &got, &json(&dir.join("plan.json")));

        let samples = f32s(&dir.join("samples.f32"));
        assert_eq!(plan.samples.len(), samples.len(), "{name}: samples");
        for (i, (g, w)) in plan.samples.as_chunks::<4>().0.iter().zip(samples.as_chunks::<4>().0).enumerate() {
            assert_eq!(g[3], w[3], "{name}: sample {i}'s state");
            for k in 0..3 {
                assert!((g[k] - w[k]).abs() <= 1e-2, "{name}: sample {i}[{k}] is {} but the fixture has {}", g[k], w[k]);
            }
        }
        for (axis, got) in [("x", &plan.track.x), ("y", &plan.track.y)] {
            let want = f64s(&dir.join(format!("track-{axis}.f64")));
            assert_eq!(got.len(), want.len(), "{name}: track {axis}");
            for (i, (g, w)) in got.iter().zip(&want).enumerate() {
                close(&format!("{name}: track {axis} at {i}"), *g, *w);
            }
        }

        let [lng, lat] = plan.lng_lat;
        let sun: Vec<[f64; 2]> = (0..96)
            .map(|k| {
                let sun = sun_position(&day.meta.date, lat, lng, f64::from(k * 900), f64::from(day.meta.utc_offset_s) / 3600.0).unwrap();
                [sun.elevation, sun.azimuth]
            })
            .collect();
        matches(&format!("{name} sun"), &to_json!(sun), &json(&dir.join("sun.json")));
    }
}
