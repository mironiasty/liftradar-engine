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
    /// The figures' sizes, at the chair's scale.
    pub skier_mesh: SkierMesh,
    /// A ski day's pines.
    pub pines: PineLook,
    pub rides: Rides,
    pub pistes: Pistes,
    pub trail: Trail,
    /// Light and shade; the core uses only the sun's and the fog's numbers.
    pub shading: Shading,
    /// The realistic map; the core uses only how it spreads the forest.
    pub realistic: Realistic,
    /// A liftradar resort seen on its own (ski::resort_view): its lifts and trees in metres.
    pub resort: ResortLook,
}

/// How a resort seen on its own is drawn (liftradar's docs/3d-engine-plan.md): lifts and trees
/// `lift_m` and `tree_m` metres a model unit, pylons `pylon_m` apart, the chairs at `idle_rate`
/// times their speed, `margin_m` of land round its outline; the web and the phones also read the
/// pistes' fill, the camera's pitch and turning, and the sun's hour from look.json.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResortLook {
    pub lift_m: f64,
    pub tree_m: f64,
    pub pylon_m: f64,
    pub idle_rate: f64,
    pub margin_m: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Realistic {
    pub forest: crate::terrain_look::ForestLook,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Shading {
    /// The land fades into the sky from `fog_near` to `fog_far` times the wide view's distance.
    pub fog_near: f64,
    pub fog_far: f64,
    pub sun: SunLook,
}

/// The sun's light: never lower than `min_elevation_deg`; warmer below `warm_below_deg`, fully so
/// `warm_over_deg` lower, its green and blue down by `warm_green` and `warm_blue`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SunLook {
    pub min_elevation_deg: f64,
    pub warm_below_deg: f64,
    pub warm_over_deg: f64,
    pub warm_green: f64,
    pub warm_blue: f64,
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
#[serde(rename_all = "camelCase")]
pub struct SkierMesh {
    /// Figures are built at the chair's scale, and brought down by this to the skier on the slope.
    pub scale: f64,
    pub pole_length: f64,
}

#[derive(Debug, Deserialize)]
pub struct Rides {
    /// A ride's trees and houses.
    pub props: PropLook,
    /// The flat colors a ride's street map is repainted in.
    pub land: RideLand,
}

/// A ride's street map's colors, by what is on the ground, as `[r, g, b]` bytes.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RideLand {
    #[serde(deserialize_with = "bytes")]
    pub ground: [u8; 3],
    #[serde(deserialize_with = "bytes")]
    pub field: [u8; 3],
    #[serde(deserialize_with = "bytes")]
    pub meadow: [u8; 3],
    #[serde(deserialize_with = "bytes")]
    pub forest: [u8; 3],
    #[serde(deserialize_with = "bytes")]
    pub scrub: [u8; 3],
    #[serde(deserialize_with = "bytes")]
    pub park: [u8; 3],
    #[serde(deserialize_with = "bytes")]
    pub town: [u8; 3],
    #[serde(deserialize_with = "bytes")]
    pub roofs: [u8; 3],
    #[serde(deserialize_with = "bytes")]
    pub works: [u8; 3],
    #[serde(deserialize_with = "bytes")]
    pub beach: [u8; 3],
    #[serde(deserialize_with = "bytes")]
    pub road: [u8; 3],
    #[serde(deserialize_with = "bytes")]
    pub big_road: [u8; 3],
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

/// `#rrggbb` as `[r, g, b]` bytes.
fn bytes<'de, D: serde::Deserializer<'de>>(d: D) -> Result<[u8; 3], D::Error> {
    let hex = String::deserialize(d)?;
    let n = hex
        .strip_prefix('#')
        .filter(|h| h.len() == 6)
        .and_then(|h| u32::from_str_radix(h, 16).ok())
        .ok_or_else(|| serde::de::Error::custom(format!("not a #rrggbb color: {hex}")))?;
    Ok([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

fn colors<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<[f64; 3]>, D::Error> {
    Vec::<String>::deserialize(d)?
        .iter()
        .map(|hex| rgb(hex).ok_or_else(|| serde::de::Error::custom(format!("not a #rrggbb color: {hex}"))))
        .collect()
}

const LOOK_JSON: &str = include_str!("../../../shared/look.json");

static LOOK: LazyLock<Look> = LazyLock::new(|| serde_json::from_str(LOOK_JSON).expect("shared/look.json is the look"));

/// shared/look.json, as the core was built with it.
pub fn look() -> &'static Look {
    &LOOK
}

/// The groups of look.json the solid models' colors come from, in the palette's order.
const PALETTE_GROUPS: [&str; 6] = ["colors", "skierLook", "sports", "fantasy", "lifts", "models"];
/// Then these, each from its own group.
const PALETTE_SINGLES: [(&str, &str); 26] = [
    ("chair", "seat"),
    ("toon", "pine"),
    ("toon", "pineShade"),
    ("toon", "trunk"),
    ("realistic", "spruce"),
    ("realistic", "spruceShade"),
    ("realistic", "spruceBark"),
    ("realistic", "liftSteel"),
    ("realistic", "liftDark"),
    ("realistic", "liftCabin"),
    ("realistic", "liftAccent"),
    ("realistic", "liftGlass"),
    ("realistic", "liftSeat"),
    ("realistic", "liftConcrete"),
    ("realistic", "liftCanopy"),
    ("realistic", "liftBubble"),
    ("realistic", "realHelmet"),
    ("realistic", "realStrap"),
    ("realistic", "realLens"),
    ("realistic", "realTrousers"),
    ("realistic", "realGlove"),
    ("realistic", "realBoot"),
    ("realistic", "realSki"),
    ("realistic", "realBinding"),
    ("realistic", "realPole"),
    ("realistic", "realBoard"),
];

static PALETTE: LazyLock<Vec<(String, String)>> = LazyLock::new(|| {
    let json: serde_json::Value = serde_json::from_str(LOOK_JSON).expect("shared/look.json is the look");
    let mut palette: Vec<(String, String)> = Vec::new();
    let mut put = |name: &str, hex: &serde_json::Value| {
        let hex = hex.as_str().filter(|hex| rgb(hex).is_some()).unwrap_or_else(|| panic!("look.json: {name} is not a #rrggbb color"));
        assert!(palette.iter().all(|(n, _)| n != name), "look.json: two model colors are called {name}");
        palette.push((name.to_owned(), hex.to_owned()));
    };
    for group in PALETTE_GROUPS {
        for (name, hex) in json[group].as_object().unwrap_or_else(|| panic!("look.json has no {group}")) {
            put(name, hex);
        }
    }
    for (group, name) in PALETTE_SINGLES {
        put(name, &json[group][name]);
    }
    palette
});

/// The solid models' colors, `(name, "#rrggbb")` in order: a model's vertex holds its color's index
/// here, so the look can change without building the models again.
pub fn model_palette() -> &'static [(String, String)] {
    &PALETTE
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
