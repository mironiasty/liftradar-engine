//! The core moves through the samples' days as the engine did (shared/fixtures/motion, see
//! shared/fixtures/README.md): the parts of the day, a 45 second replay's pace and camera, and the
//! figures through the same frames.

use serde_json::json as to_json;
use trailrider_core::Activity;
use trailrider_core::motion::ShotTuning;

#[macro_use]
mod common;
use common::{Scene, day_of, f32s, f64s, json, matches, near, shared};

cases!(moves_through_the_days_as_the_engine_did: moves {
    hintertux_ski: ("hintertux-ski", "samples/hintertux.gpx", Activity::Ski),
    hintertux_skok_ski: ("hintertux-skok-ski", "fixtures/inputs/hintertux-skok.gpx", Activity::Ski),
    hintertux_bike: ("hintertux-bike", "samples/hintertux.gpx", Activity::Bike),
    kasprowy_zjazd_run: ("kasprowy-zjazd-run", "samples/kasprowy-zjazd.gpx", Activity::Run),
});

fn moves(name: &str, file: &str, activity: Activity) {
    let dir = shared().join("fixtures/motion").join(name);
    let Scene { day, lifts, mut motion, .. } = Scene::on_fixture_land(day_of(file, activity), &dir);
    let sample_s = f64::from(day.meta.sample_s);

    matches(name, &serde_json::to_value(motion.summary()).unwrap(), &json(&dir.join("motion.json")));
    near(
        &format!("{name} points"),
        &motion.points().iter().map(|&v| f64::from(v)).collect::<Vec<_>>(),
        &f32s(&dir.join("points.f32")).iter().map(|&v| f64::from(v)).collect::<Vec<_>>(),
        1e-6,
    );
    near(&format!("{name} framed"), &motion.framed.iter().flatten().copied().collect::<Vec<_>>(), &f64s(&dir.join("framed.f64")), 1e-6);

    let ticks = (motion.duration / sample_s).ceil() as usize + 1;
    let parts: Vec<u8> = (0..ticks).map(|k| motion.part_of_day(&lifts, k as f64 * sample_s) as u8).collect();
    assert_eq!(to_json!(parts), json(&dir.join("parts.json")), "{name}: parts of the day");
    let values: Vec<f64> = (0..ticks)
        .flat_map(|k| {
            let t = k as f64 * sample_s;
            let [x, y, z] = motion.place_of(&lifts, t);
            [motion.metres_at(&lifts, t), motion.hop_at(&lifts, t), x, y, z, motion.done_at(t), motion.sample_at(t) as f64]
        })
        .collect();
    near(&format!("{name} ticks"), &values, &f64s(&dir.join("ticks.f64")), 1e-6);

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
    near(&format!("{name} pace"), &paced, &f64s(&dir.join("pace.f64")), 1e-6);

    for (shape, aspect) in [("wide", 16.0 / 9.0), ("tall", 9.0 / 16.0)] {
        let shot = motion.shot(&lifts, &pace, aspect, ShotTuning::default());
        let mut planned = Vec::new();
        let mut clip = -0.2;
        while clip < pace.total + 0.5 {
            planned.extend(shot.at(clip).packed());
            clip += 1.0 / 15.0;
        }
        near(&format!("{name} shot {shape}"), &planned, &f64s(&dir.join(format!("shot-{shape}.f64"))), 1e-6);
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
            figures.extend(f.packed());
        }
    }
    near(&format!("{name} figures"), &figures, &f64s(&dir.join("figures.f64")), 1e-6);
}
