//! The core builds the samples' lifts over the made-up land as the engine did, and places their
//! chairs and the rider the same through the same frames (shared/fixtures/lifts, see
//! shared/fixtures/README.md).

use serde_json::{Value, json as to_json};
use std::f64::consts::PI;
use trailrider_core::Activity;
use trailrider_core::lift_scene::{CHAIR_FLOATS, KindChairs, Lifts};
use trailrider_core::plan::plan_day;

#[macro_use]
mod common;
use common::{close_all, day_of, f32s, f64s, fixture_land, json, matches, prepared, shared, with_resort_lifts, within};

cases!(builds_the_lifts_as_the_engine_did: builds {
    hintertux: ("hintertux", "samples/hintertux.gpx", true),
    hintertux_unmatched: ("hintertux-unmatched", "samples/hintertux.gpx", false),
    hintertux_przerwy: ("hintertux-przerwy", "fixtures/inputs/hintertux-przerwy.gpx", true),
});

fn builds(name: &str, file: &str, matched: bool) {
    let dir = shared().join("fixtures/lifts").join(name);
    let day = if matched { day_of(file, Activity::Ski) } else { prepared(file, Activity::Ski) };
    let plan = plan_day(&day).unwrap();
    let (grid, px_m) = fixture_land(&dir);
    let mut lifts = Lifts::build(&day.meta, &plan.samples, &day.altitude, plan.centre, plan.ground_scale, grid, plan.day_start, px_m, 1);

    // The stations, and each kind's parts.
    let stations: Vec<Value> = lifts
        .stations
        .iter()
        .map(|st| {
            let mut v = serde_json::to_value(st).unwrap();
            v["kind"] = to_json!(st.kind as u8);
            v
        })
        .collect();
    let mut parts = serde_json::Map::new();
    for KindChairs { kind, chairs, .. } in lifts.kinds() {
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
        parts.insert(kind.as_str().to_owned(), to_json!({ "pylons": pylons, "stations": stations, "chairs": chairs }));
    }
    matches(name, &to_json!({ "stations": stations, "parts": parts }), &json(&dir.join("lifts.json")));

    within(&format!("{name}: cables"), &lifts.cable_segments, &f32s(&dir.join("cables.f32")), 1e-3);
    let paths: Vec<f64> = lifts.paths().into_iter().flatten().collect();
    close_all(&format!("{name}: paths"), &paths, &f64s(&dir.join("paths.f64")));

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
            for (q, value) in chair.packed().iter().enumerate() {
                let want = placed[at + q];
                // A yaw is the same a full turn round: a chair right at a bullwheel can come out either side of it.
                let off = if q == 3 { ((value - want + PI).rem_euclid(2.0 * PI) - PI).abs() } else { (value - want).abs() };
                let same = (value.is_nan() && want.is_nan()) || off <= 1e-6 * want.abs().max(1.0);
                assert!(same, "{name}: frame {k}, chair {c}[{q}]: {value} but the fixture has {want}");
            }
            at += CHAIR_FLOATS;
        }
        let rider = lifts.rider_at(t, 0);
        let place = lifts.rider_place(t, 0).map(|(at, heading)| to_json!({ "at": at, "heading": heading }));
        let got = to_json!({ "t": t, "riderLift": rider.lift.map_or(-1, |l| l as i64), "riderF": rider.f, "place": place });
        matches(&format!("{name}: frame {k}'s rider"), &got, &riders[k as usize]);
    }
}

/// The resort's other lifts stand round the ridden ones, cut at the land's edge, and change next to
/// nothing of those: the same rides, on the same lifts, and the same stations framed, give or take a
/// middle station shared with one of them.
#[test]
fn stands_the_resorts_other_lifts() {
    let file = "samples/hintertux.gpx";
    let dir = shared().join("fixtures/lifts/hintertux");
    let build = |day: &trailrider_core::Day| {
        let plan = plan_day(day).unwrap();
        let (grid, px_m) = fixture_land(&dir);
        (Lifts::build(&day.meta, &plan.samples, &day.altitude, plan.centre, plan.ground_scale, grid, plan.day_start, px_m, 1), plan)
    };
    let alone = day_of(file, Activity::Ski);
    let whole = with_resort_lifts(file, Activity::Ski);
    let standing = whole.meta.resort_lifts.as_ref().expect("Hintertux has more lifts than were ridden");
    let ridden = alone.meta.lifts.as_ref().unwrap();
    assert!(standing.iter().all(|s| ridden.iter().all(|r| r.id != s.id)), "a ridden lift stands again");
    let (mut few, plan) = build(&alone);
    let (mut many, _) = build(&whole);
    assert!(many.stations.len() > few.stations.len(), "{} stations, as many as before", many.stations.len());
    assert!(many.cable_segments.len() > few.cable_segments.len());
    let framed = |l: &Lifts| l.stations.iter().filter(|st| st.ridden).map(|st| st.at).collect::<Vec<_>>();
    // A ridden lift may now share a middle station with one standing beside its top: that one moves a little.
    let (a, b) = (framed(&few), framed(&many));
    assert_eq!(a.len(), b.len(), "the stations framed");
    assert!(a.iter().zip(&b).all(|(p, q)| (p[0] - q[0]).hypot(p[2] - q[2]) < 70.0), "the stations framed: {a:?}, {b:?}");
    assert!(few.stations.iter().all(|st| st.ridden));
    let sample_s = f64::from(alone.meta.sample_s);
    let last = plan.runs.iter().map(|r| r.start_tod + r.count as f64 * sample_s).fold(f64::NEG_INFINITY, f64::max);
    for k in 0..200 {
        let t = (last - plan.day_start) * f64::from(k) / 200.0;
        let (a, b) = (few.rider_at(t, 0), many.rider_at(t, 0));
        assert_eq!((a.lift, a.f), (b.lift, b.f), "the rider at {t}");
        let chairs = many.place_chairs(t, 0, 0.0, true, 1.0 / 30.0);
        assert!(chairs.len() > few.place_chairs(t, 0, 0.0, true, 1.0 / 30.0).len());
    }
    // Each piece of cable says whose it is: a ridden lift's nobody's, a standing one's its index in resort_lifts,
    // and runs along that lift's own line.
    assert_eq!(few.cable_lifts.len() * 8, few.cable_segments.len());
    assert!(few.cable_lifts.iter().all(Option::is_none));
    assert_eq!(many.cable_lifts.len() * 8, many.cable_segments.len());
    let world = |p: [f64; 2]| [(p[0] - plan.centre[0]) * plan.ground_scale, (p[1] - plan.centre[1]) * plan.ground_scale];
    let off = |[a, b]: [[f64; 2]; 2], x: f64, z: f64| {
        let ([ax, az], [bx, bz]) = (world(a), world(b));
        let (dx, dz) = (bx - ax, bz - az);
        let t = (((x - ax) * dx + (z - az) * dz) / (dx * dx + dz * dz)).clamp(0.0, 1.0);
        (x - ax - dx * t).hypot(z - az - dz * t)
    };
    let mut owners: Vec<usize> = many.cable_lifts.iter().flatten().copied().collect();
    owners.dedup();
    assert!(owners.len() > 1, "the standing lifts' cables: {owners:?}");
    for (k, owner) in many.cable_lifts.iter().enumerate() {
        let Some(owner) = *owner else { continue };
        let piece = &many.cable_segments[k * 8..k * 8 + 8];
        for (x, z) in [(piece[0], piece[2]), (piece[4], piece[6])] {
            let d = off(standing[owner].line, f64::from(x), f64::from(z));
            assert!(d < 40.0, "piece {k} is {d} m off lift {owner}'s line");
        }
    }
}
