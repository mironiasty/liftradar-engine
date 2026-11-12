//! The core makes what the TypeScript made of every case in shared/fixtures (see its README):
//! exactly where it must, within the README's tolerances where another math library may differ.

use jiff::tz::TimeZone;
use std::fs;
use std::path::{Path, PathBuf};
use trailrider_core::{Activity, GpxTrack, library, parse_gpx, prepare, ride_stats};

mod common;
use common::{close, f32s, f64s, json, matches, same_samples, shared, tz, within};

struct Case {
    file: String,
    activities: Vec<Activity>,
}

fn cases() -> (Vec<Case>, TimeZone) {
    let manifest = json(&shared().join("fixtures/core/manifest.json"));
    let tz = tz();
    let cases = manifest["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| Case {
            file: c["file"].as_str().unwrap().to_owned(),
            activities: serde_json::from_value(c["activities"].clone()).unwrap(),
        })
        .collect();
    (cases, tz)
}

fn fixture_dir(file: &str) -> (String, PathBuf) {
    let name = Path::new(file).file_name().unwrap().to_str().unwrap().to_owned();
    let dir = shared().join("fixtures/core").join(name.trim_end_matches(".gpx"));
    (name, dir)
}

fn parsed(case: &Case, tz: &TimeZone) -> (Result<GpxTrack, trailrider_core::GpxError>, PathBuf) {
    let (name, dir) = fixture_dir(&case.file);
    let text = fs::read_to_string(shared().join(&case.file)).unwrap();
    (parse_gpx(&text, &name, tz), dir)
}

#[test]
fn parses_every_file_as_the_typescript_does() {
    let (cases, tz) = cases();
    assert!(!cases.is_empty());
    for case in &cases {
        let (track, dir) = parsed(case, &tz);
        let want = json(&dir.join("gpx.json"));
        let track = match track {
            Err(e) => {
                matches(&case.file, &serde_json::json!({ "error": "GpxError", "message": e.to_string() }), &want);
                continue;
            }
            Ok(track) => track,
        };
        matches(&case.file, &serde_json::to_value(&track).unwrap(), &want);
        let points = f64s(&dir.join("points.f64"));
        assert_eq!(points.len(), track.points.len() * 4, "{}: points", case.file);
        for (i, (p, w)) in track.points.iter().zip(points.as_chunks::<4>().0).enumerate() {
            let got = [p.lat, p.lon, p.ele.unwrap_or(f64::NAN), p.time.unwrap_or(f64::NAN)];
            for (k, field) in ["lat", "lon", "ele", "time"].iter().enumerate() {
                close(&format!("{} point {i} {field}", case.file), got[k], w[k]);
            }
        }
    }
}

#[test]
fn prepares_every_file_as_the_typescript_does() {
    let (cases, tz) = cases();
    let mut checked = 0;
    for case in &cases {
        let (track, dir) = parsed(case, &tz);
        for &activity in &case.activities {
            let what = format!("{} as {activity:?}", case.file);
            let base = dir.join(format!("prepare-{}", activity.as_str()));
            let day = prepare(&track.as_ref().unwrap().points, activity, &tz).unwrap();

            let want = json(&base.with_extension("json"));
            matches(&what, &serde_json::to_value(&day.meta).unwrap(), &want);
            // Exact where the fixture's README says so, whatever the float comparison above allows.
            for key in ["date", "utc_offset_s", "samples", "sample_s", "kind", "one_run"] {
                assert_eq!(serde_json::to_value(&day.meta).unwrap().get(key), want.get(key), "{what}: {key}");
            }
            assert_eq!(day.meta.activities[0].start_tod, want["activities"][0]["start_tod"].as_f64().unwrap(), "{what}: start_tod");

            // x, y within a millimetre, speed within 0.01 km/h, altitude within a millimetre.
            same_samples(&what, &day.samples, &f32s(&base.with_extension("samples.f32")), 1e-3, Some(1e-2));
            within(&format!("{what}: altitude"), &day.altitude, &f32s(&base.with_extension("altitude.f32")), 1e-3);

            // The top speed within 0.01 km/h, the profile within a millimetre.
            let track = track.as_ref().unwrap();
            let stats = ride_stats(&day.samples, &day.altitude, track.duration_s.is_some());
            let want = json(&dir.join(format!("stats-{}.json", activity.as_str())));
            match (stats.max_kmh, want["maxKmh"].as_f64()) {
                (Some(got), Some(w)) => assert!((got - w).abs() <= 1e-2, "{what}: maxKmh {got} against {w}"),
                (got, w) => assert_eq!(got, w, "{what}: maxKmh"),
            }
            let profile: Vec<f32> = serde_json::from_value(want["profile"].clone()).unwrap();
            within(&format!("{what}: profile"), &stats.profile, &profile, 1e-3);
            checked += 1;
        }
    }
    assert!(checked > 0);
}

#[test]
fn keeps_every_file_as_the_typescript_library_does() {
    let (cases, tz) = cases();
    let mut checked = 0;
    for case in &cases {
        let (track, dir) = parsed(case, &tz);
        let Ok(track) = track else { continue };
        let text = fs::read_to_string(shared().join(&case.file)).unwrap();
        let want = json(&dir.join("file.json"));
        assert_eq!(library::file_id(&text), want["id"].as_str().unwrap(), "{}: id", case.file);
        assert_eq!(library::started_at(&track.points), want["startedAt"].as_f64(), "{}: startedAt", case.file);
        // Rounded to thousandths, so another math library's last bit doesn't show: exactly.
        let outline: Vec<[f64; 2]> = serde_json::from_value(want["outline"].clone()).unwrap();
        assert_eq!(library::outline(&track.points), outline, "{}: outline", case.file);
        checked += 1;
    }
    assert_eq!(checked, 4);
}
