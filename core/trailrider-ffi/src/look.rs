//! The parts of shared/look.json the scene needs that the core's own `look` doesn't type: read
//! from the same file when the core is built, so no number is written twice.

use serde_json::Value;
use std::sync::LazyLock;
use trailrider_core::look::rgb;

static LOOK: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../../shared/look.json")).expect("shared/look.json is the look"));

fn at(path: &[&str]) -> &'static Value {
    path.iter().fold(&*LOOK, |v, key| &v[key])
}

/// A number at `path`, as look.json has it.
pub fn number(path: &[&str]) -> f64 {
    at(path).as_f64().unwrap_or_else(|| panic!("look.json: {} is not a number", path.join(".")))
}

/// A `#rrggbb` color at `path`, as `[r, g, b]`, 0 to 1.
pub fn color(path: &[&str]) -> [f64; 3] {
    at(path).as_str().and_then(rgb).unwrap_or_else(|| panic!("look.json: {} is not a #rrggbb color", path.join(".")))
}

/// A color as 0xAARRGGBB, opaque, as Android's and most platforms' pictures take it.
pub fn argb([r, g, b]: [f64; 3]) -> u32 {
    let channel = |v: f64| (v * 255.0).round().clamp(0.0, 255.0) as u32;
    0xff00_0000 | (channel(r) << 16) | (channel(g) << 8) | channel(b)
}
