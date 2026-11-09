//! What the fixture tests share: reading shared/fixtures, and comparing with its tolerances.

#![allow(dead_code)] // each test uses some of it

use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use trailrider_core::ski::{SkiData, recognise, ski_tiles};
use trailrider_core::{Activity, Day, TimeZone, parse_gpx, prepare};

pub fn shared() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shared")
}

pub fn json(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))).unwrap()
}

pub fn floats<const N: usize>(path: &Path) -> Vec<[u8; N]> {
    fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())).as_chunks::<N>().0.to_vec()
}

pub fn f64s(path: &Path) -> Vec<f64> {
    floats::<8>(path).into_iter().map(f64::from_le_bytes).collect()
}

pub fn f32s(path: &Path) -> Vec<f32> {
    floats::<4>(path).into_iter().map(f32::from_le_bytes).collect()
}

pub fn i32s(path: &Path) -> Vec<i32> {
    floats::<4>(path).into_iter().map(i32::from_le_bytes).collect()
}

/// Within a relative 1e-9 (or a micrometre, near zero), or both missing (NaN).
pub fn close(what: &str, a: f64, b: f64) {
    let off = (a - b).abs();
    let same = (a.is_nan() && b.is_nan()) || a == b || off <= 1e-9 * a.abs().max(b.abs()) || off <= 1e-6;
    assert!(same, "{what}: {a} but the fixture has {b}");
}

/// Numbers within a relative 1e-9; everything else exactly.
pub fn matches(what: &str, got: &Value, want: &Value) {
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

/// The day as the app hands it to the engine: a ski day with its lifts recognised on the kept tiles.
pub fn day_of(file: &str, activity: Activity, tz: &TimeZone) -> Day {
    let text = fs::read_to_string(shared().join(file)).unwrap();
    let day = prepare(&parse_gpx(&text, file, tz).unwrap().points, activity, tz).unwrap();
    let tiles = ski_tiles(&day);
    if activity != Activity::Ski || tiles.is_empty() {
        return day;
    }
    let kept = shared().join("fixtures/inputs/ski");
    let meta: Value = serde_json::from_str(&fs::read_to_string(kept.join("meta.json")).unwrap()).unwrap();
    let texts: Vec<Option<String>> = tiles.iter().map(|[x, y]| fs::read_to_string(kept.join(format!("10/{x}/{y}.json"))).ok()).collect();
    let data = SkiData::merge(meta["attribution"].as_str().unwrap(), &texts.iter().map(Option::as_deref).collect::<Vec<_>>()).unwrap();
    let found = recognise(&day, &data);
    if found.lifts.is_empty() && found.pistes.is_empty() {
        return day;
    }
    // As the app hands it to the engine: the samples with the rides' ends on their lifts, and the lifts in the meta.
    let lifts = (!found.lifts.is_empty()).then_some(found.lifts);
    let pistes = (!found.pistes.is_empty()).then_some(found.pistes);
    Day { samples: found.samples, meta: trailrider_core::DayMeta { lifts, pistes, ..day.meta }, ..day }
}
