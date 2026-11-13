//! What the fixture tests share: reading shared/fixtures, the days and scenes they play, and
//! comparing with its tolerances.

#![allow(dead_code, unused_macros)] // each test uses some of it

use serde_json::Value;
use std::fmt::Display;
use std::fs;
use std::ops::{Mul, Sub};
use std::path::{Path, PathBuf};
use trailrider_core::heights::HeightGrid;
use trailrider_core::lift_scene::Lifts;
use trailrider_core::motion::Motion;
use trailrider_core::plan::{DayPlan, plan_day};
use trailrider_core::ski::{SkiData, recognise, ski_tiles};
use trailrider_core::{Activity, Day, TimeZone, parse_gpx, prepare};

/// One #[test] per fixture case, so a failure names its case: `cases!(group: check { name: (args..), ... })`
/// runs `check(args..)` as the test `group::name`.
macro_rules! cases {
    ($group:ident: $check:ident { $($name:ident: ($($arg:expr),* $(,)?)),* $(,)? }) => {
        mod $group {
            use super::*;
            $(
                #[test]
                fn $name() {
                    $check($($arg),*);
                }
            )*
        }
    };
}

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

/// The zone every fixture was made in, as the core fixtures' manifest names it.
pub fn tz() -> TimeZone {
    let manifest = json(&shared().join("fixtures/core/manifest.json"));
    TimeZone::get(manifest["timeZone"].as_str().unwrap()).unwrap()
}

/// Within a relative 1e-9 (or a micrometre, near zero), or both missing (NaN).
pub fn close(what: &str, a: f64, b: f64) {
    let off = (a - b).abs();
    let same = (a.is_nan() && b.is_nan()) || a == b || off <= 1e-9 * a.abs().max(b.abs()) || off <= 1e-6;
    assert!(same, "{what}: {a} but the fixture has {b}");
}

/// `close` for each value, and as many of them.
pub fn close_all(what: &str, got: &[f64], want: &[f64]) {
    assert_eq!(got.len(), want.len(), "{what}: how many");
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        close(&format!("{what} [{i}]"), *g, *w);
    }
}

/// f32 or f64, for the tolerance checks below to compare in the fixture's own precision.
pub trait Float: Copy + Display + PartialOrd + Sub<Output = Self> + Mul<Output = Self> {
    const ONE: Self;
    fn abs(self) -> Self;
    fn max(self, other: Self) -> Self;
    fn is_nan(self) -> bool;
}

macro_rules! float {
    ($t:ty) => {
        impl Float for $t {
            const ONE: $t = 1.0;
            fn abs(self) -> $t {
                <$t>::abs(self)
            }
            fn max(self, other: $t) -> $t {
                <$t>::max(self, other)
            }
            fn is_nan(self) -> bool {
                <$t>::is_nan(self)
            }
        }
    };
}
float!(f32);
float!(f64);

/// Each value within `off` of the fixture's, or both missing (NaN), and as many of them.
pub fn within<T: Float>(what: &str, got: &[T], want: &[T], off: T) {
    assert_eq!(got.len(), want.len(), "{what}: how many");
    for (i, (&g, &w)) in got.iter().zip(want).enumerate() {
        let same = (g.is_nan() && w.is_nan()) || (g - w).abs() <= off;
        assert!(same, "{what} [{i}]: {g} but the fixture has {w}");
    }
}

/// Each value within a relative `rel` of the fixture's (`rel` itself near zero), or both missing
/// (NaN), and as many of them.
pub fn near<T: Float>(what: &str, got: &[T], want: &[T], rel: T) {
    assert_eq!(got.len(), want.len(), "{what}: how many");
    for (i, (&g, &w)) in got.iter().zip(want).enumerate() {
        let same = (g.is_nan() && w.is_nan()) || (g - w).abs() <= rel * w.abs().max(T::ONE);
        assert!(same, "{what} [{i}]: {g} but the fixture has {w}");
    }
}

/// Samples (`x, y, km/h, state` each) as the fixture's: the state exactly, the place within
/// `place` metres, and the speed within `speed` km/h when it is to be checked.
pub fn same_samples(what: &str, got: &[f32], want: &[f32], place: f32, speed: Option<f32>) {
    assert_eq!(got.len(), want.len(), "{what}: samples");
    let offs: Vec<f32> = [Some(place), Some(place), speed].into_iter().flatten().collect();
    for (i, (g, w)) in got.as_chunks::<4>().0.iter().zip(want.as_chunks::<4>().0).enumerate() {
        assert_eq!(g[3], w[3], "{what}: sample {i}'s state");
        for (k, off) in offs.iter().enumerate() {
            assert!((g[k] - w[k]).abs() <= *off, "{what}: sample {i}[{k}] is {} but the fixture has {}", g[k], w[k]);
        }
    }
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

/// A file read and prepared as `activity`, nothing recognised on it.
pub fn prepared(file: &str, activity: Activity) -> Day {
    let tz = tz();
    let text = fs::read_to_string(shared().join(file)).unwrap();
    prepare(&parse_gpx(&text, file, &tz).unwrap().points, activity, &tz).unwrap()
}

/// The day as the app hands it to the engine: a ski day with its lifts recognised on the kept tiles
/// (but not the resort's other lifts: see `with_resort_lifts`).
pub fn day_of(file: &str, activity: Activity) -> Day {
    day_recognised(file, activity, false)
}

/// As `day_of`, with the resort's other lifts standing too.
#[allow(dead_code)]
pub fn with_resort_lifts(file: &str, activity: Activity) -> Day {
    day_recognised(file, activity, true)
}

fn day_recognised(file: &str, activity: Activity, standing: bool) -> Day {
    let day = prepared(file, activity);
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
    let resort_lifts = (standing && !found.resort_lifts.is_empty()).then_some(found.resort_lifts);
    Day { samples: found.samples, meta: trailrider_core::DayMeta { lifts, pistes, resort_lifts, ..day.meta }, ..day }
}

/// The land a fixture was made over (its input.json's grid and land.f32), and its cartoon unit `pxM`.
pub fn fixture_land(dir: &Path) -> (HeightGrid, f64) {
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
    (grid, num(&input["pxM"]))
}

/// A day set up as the engine sets it up: planned, over its land, with its lifts (one person) and in motion.
pub struct Scene {
    pub day: Day,
    pub plan: DayPlan,
    pub grid: HeightGrid,
    pub px_m: f64,
    pub lifts: Lifts,
    pub motion: Motion,
}

impl Scene {
    /// The day over the land `land` makes for its plan: the grid and the cartoon unit.
    pub fn new(day: Day, land: impl FnOnce(&DayPlan) -> (HeightGrid, f64)) -> Scene {
        let plan = plan_day(&day).unwrap();
        let (grid, px_m) = land(&plan);
        let lifts =
            Lifts::build(&day.meta, &plan.samples, &day.altitude, plan.centre, plan.ground_scale, grid.clone(), plan.day_start, px_m, 1);
        let motion = Motion::build(&day.meta, &plan, grid.clone(), &lifts, px_m);
        Scene { day, plan, grid, px_m, lifts, motion }
    }

    /// The day over the fixture's land (`fixture_land`).
    pub fn on_fixture_land(day: Day, dir: &Path) -> Scene {
        Scene::new(day, |_| fixture_land(dir))
    }
}
