//! How the day looks, as far as the core spreads and colors things by it: shared/look.json, read
//! when the core is built. The engines read the same file for everything they draw (the web app
//! directly, the phones as constants tools/look.mjs writes), so no size or color is written twice.
//! Change look.json and build the core again.

use crate::props::{PineLook, PropLook};
use serde::Deserialize;
use std::sync::LazyLock;

/// The parts of look.json the core uses; the rest is the engines'.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Look {
    /// Lifts, skiers and trees against the mountain: 1 is toy-sized.
    pub figure_scale: f64,
    /// Cartoon sizes are pixels of a wide view this wide across the scene.
    pub wide_view_px: f64,
    /// The lift, in those pixels.
    pub lift3d: Lift3d,
    /// A ski day's pines.
    pub pines: PineLook,
    pub rides: Rides,
    pub pistes: Pistes,
    pub trail: Trail,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lift3d {
    pub cable_height: f64,
    pub cable_gap: f64,
    pub pylon_spacing: f64,
    pub chair_spacing: f64,
    pub middle_gap: f64,
}

#[derive(Debug, Deserialize)]
pub struct Rides {
    /// A ride's trees and houses.
    pub props: PropLook,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pistes {
    /// A piste mapped as a line, painted this wide.
    pub width_m: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Trail {
    /// The speeds, in km/h, the trail's colors are at.
    pub speed_stops: Vec<f64>,
    /// The trail's colors from slow to fast, one per speed stop, as `#rrggbb`.
    #[serde(deserialize_with = "colors")]
    pub speed_colors: Vec<[f64; 3]>,
}

/// `#rrggbb` as `[r, g, b]`, 0 to 1.
pub fn rgb(hex: &str) -> Option<[f64; 3]> {
    let n = u32::from_str_radix(hex.strip_prefix('#')?, 16).ok()?;
    Some([f64::from((n >> 16) & 255) / 255.0, f64::from((n >> 8) & 255) / 255.0, f64::from(n & 255) / 255.0])
}

fn colors<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<[f64; 3]>, D::Error> {
    Vec::<String>::deserialize(d)?
        .iter()
        .map(|hex| rgb(hex).ok_or_else(|| serde::de::Error::custom(format!("not a #rrggbb color: {hex}"))))
        .collect()
}

static LOOK: LazyLock<Look> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../../shared/look.json")).expect("shared/look.json is the look"));

/// shared/look.json, as the core was built with it.
pub fn look() -> &'static Look {
    &LOOK
}

/// A cartoon size unit in metres, for a day whose land is `half_m` either side of its centre:
/// cartoon sizes are pixels of the wide view, so figures look the same on any route. `figure_scale`
/// overrides the look's (?scale= in the web app's address).
pub fn cartoon_unit(half_m: f64, figure_scale: Option<f64>) -> f64 {
    let look = look();
    ((2.0 * half_m) / look.wide_view_px) * figure_scale.unwrap_or(look.figure_scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_look() {
        let look = look();
        assert_eq!(look.trail.speed_colors.len(), look.trail.speed_stops.len());
        assert!(look.pines.count > 0 && look.rides.props.across > 0 && look.lift3d.cable_height > 0.0);
        assert_eq!(rgb("#ff8000"), Some([1.0, 128.0 / 255.0, 0.0]));
        assert_eq!(rgb("ff8000"), None);
    }
}
