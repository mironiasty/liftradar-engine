//! The core plans the samples' days and places the sun as the engine did (shared/fixtures/plan,
//! see shared/fixtures/README.md), each day prepared and, for skiing, recognised as the app does.

use serde_json::{Value, json as to_json};
use std::path::Path;
use trailrider_core::Activity;
use trailrider_core::plan::plan_day;
use trailrider_core::sun::sun_position;

#[macro_use]
mod common;
use common::{close_all, day_of, f32s, f64s, json, matches, same_samples, shared};

cases!(plans_the_days_as_the_engine_did: plans {
    hintertux_ski: ("samples/hintertux.gpx", Activity::Ski),
    hintertux_przerwy_ski: ("fixtures/inputs/hintertux-przerwy.gpx", Activity::Ski),
    hintertux_skok_ski: ("fixtures/inputs/hintertux-skok.gpx", Activity::Ski),
    kasprowy_zjazd_ski: ("samples/kasprowy-zjazd.gpx", Activity::Ski),
    kasprowy_zjazd_bike: ("samples/kasprowy-zjazd.gpx", Activity::Bike),
    kasprowy_zjazd_run: ("samples/kasprowy-zjazd.gpx", Activity::Run),
    bez_czasu_ski: ("samples/bez-czasu.gpx", Activity::Ski),
    bez_czasu_run: ("samples/bez-czasu.gpx", Activity::Run),
});

fn plans(file: &str, activity: Activity) {
    let name = format!("{}-{}", Path::new(file).file_stem().unwrap().to_str().unwrap(), activity.as_str());
    let dir = shared().join("fixtures/plan").join(&name);
    let day = day_of(file, activity);
    let Some(plan) = plan_day(&day) else {
        assert_eq!(json(&dir.join("plan.json")), Value::Null, "{name}: no plan");
        return;
    };
    // What the web gets, and how many ticks the track has (it gets the track itself as arrays).
    let mut got = serde_json::to_value(plan.summary()).unwrap();
    got["ticks"] = to_json!(plan.track.x.len());
    matches(&name, &got, &json(&dir.join("plan.json")));

    same_samples(&name, &plan.samples, &f32s(&dir.join("samples.f32")), 1e-2, Some(1e-2));
    for (axis, got) in [("x", &plan.track.x), ("y", &plan.track.y)] {
        close_all(&format!("{name}: track {axis}"), got, &f64s(&dir.join(format!("track-{axis}.f64"))));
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
