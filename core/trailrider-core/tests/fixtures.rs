//! The core makes what the TypeScript made of every case in shared/fixtures (see its README):
//! exactly where it must, within the README's tolerances where another math library may differ.

use jiff::tz::TimeZone;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use trailrider_core::{Activity, GpxTrack, parse_gpx, prepare};

fn shared() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shared")
}

fn json(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))).unwrap()
}

fn floats<const N: usize>(path: &Path) -> Vec<[u8; N]> {
    fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())).as_chunks::<N>().0.to_vec()
}

fn f64s(path: &Path) -> Vec<f64> {
    floats::<8>(path).into_iter().map(f64::from_le_bytes).collect()
}

fn f32s(path: &Path) -> Vec<f32> {
    floats::<4>(path).into_iter().map(f32::from_le_bytes).collect()
}

/// Within a relative 1e-9, or both missing (NaN).
fn close(what: &str, a: f64, b: f64) {
    let same = (a.is_nan() && b.is_nan()) || a == b || (a - b).abs() <= 1e-9 * a.abs().max(b.abs());
    assert!(same, "{what}: {a} but the fixture has {b}");
}

/// Numbers within a relative 1e-9; everything else exactly.
fn matches(what: &str, got: &Value, want: &Value) {
    match (got, want) {
        (Value::Number(a), Value::Number(b)) => close(what, a.as_f64().unwrap(), b.as_f64().unwrap()),
        (Value::Object(a), Value::Object(b)) => {
            let mut keys: Vec<_> = a.keys().chain(b.keys()).collect();
            keys.sort();
            keys.dedup();
            for k in keys {
                matches(&format!("{what}.{k}"), a.get(k).unwrap_or(&Value::Null), b.get(k).unwrap_or(&Value::Null));
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{what}: length");
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                matches(&format!("{what}[{i}]"), x, y);
            }
        }
        _ => assert_eq!(got, want, "{what}"),
    }
}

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
