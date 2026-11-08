//! The core makes what the TypeScript made of every case in shared/fixtures (see its README):
//! exactly where it must, within the README's tolerances where another math library may differ.

use jiff::tz::TimeZone;
use std::fs;
use std::path::{Path, PathBuf};
use trailrider_core::{Activity, GpxTrack, parse_gpx, prepare};

mod common;
use common::{close, f32s, f64s, json, matches, shared};

struct Case {
    file: String,
    activities: Vec<Activity>,
}

fn cases() -> (Vec<Case>, TimeZone) {
    let manifest = json(&shared().join("fixtures/core/manifest.json"));
    let tz = TimeZone::get(manifest["timeZone"].as_str().unwrap()).unwrap();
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
            let sport = serde_json::to_value(activity).unwrap();
            let base = dir.join(format!("prepare-{}", sport.as_str().unwrap()));
            let day = prepare(&track.as_ref().unwrap().points, activity, &tz).unwrap();

            let want = json(&base.with_extension("json"));
            matches(&what, &serde_json::to_value(&day.meta).unwrap(), &want);
            // Exact where the fixture's README says so, whatever the float comparison above allows.
            for key in ["date", "utc_offset_s", "samples", "sample_s", "kind", "one_run"] {
                assert_eq!(serde_json::to_value(&day.meta).unwrap().get(key), want.get(key), "{what}: {key}");
            }
            assert_eq!(day.meta.activities[0].start_tod, want["activities"][0]["start_tod"].as_f64().unwrap(), "{what}: start_tod");

            let samples = f32s(&base.with_extension("samples.f32"));
            assert_eq!(day.samples.len(), samples.len(), "{what}: samples");
            let mut worst = [0f32; 3];
            for (i, (g, w)) in day.samples.as_chunks::<4>().0.iter().zip(samples.as_chunks::<4>().0).enumerate() {
                assert_eq!(g[3], w[3], "{what}: sample {i}'s state");
                for k in 0..3 {
                    worst[k] = worst[k].max((g[k] - w[k]).abs());
                }
            }
            assert!(worst[0] <= 1e-3 && worst[1] <= 1e-3, "{what}: x, y off by up to {:?} m", &worst[..2]);
            assert!(worst[2] <= 1e-2, "{what}: speed off by up to {} km/h", worst[2]);

            let altitude = f32s(&base.with_extension("altitude.f32"));
            assert_eq!(day.altitude.len(), altitude.len(), "{what}: altitude");
            let off = day.altitude.iter().zip(&altitude).map(|(g, w)| (g - w).abs()).fold(0f32, f32::max);
            assert!(off <= 1e-3, "{what}: altitude off by up to {off} m");
            checked += 1;
        }
    }
    assert!(checked > 0);
}
