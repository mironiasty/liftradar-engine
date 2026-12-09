//! The pistes' names on the snow (core/trailrider-core/src/ground_text.rs): web/src/animation/snowNames.ts.
//! The page draws the names' characters into an atlas with the browser's font, hands it and the pistes'
//! lines to `groundText`, uploads what comes back and draws it with ground_text.wgsl, at the sizes
//! `groundShown` gives for the zoom, as the apps do (trailrider-ffi's scene/ground_names.rs).

use crate::boundary::from_json;
use serde::Deserialize;
use trailrider_core::ground_text::{self, Atlas, GroundName, Paint};
use trailrider_core::ski::PisteColour;
use wasm_bindgen::prelude::*;

/// A piste's or lift's name: a piste's colour on the signs, whether it's a lift's, and its line on the snow
/// (scene x, z, metres: a piste's middle, a lift's stations).
#[derive(Deserialize)]
struct NameIn {
    name: String,
    colour: Option<PisteColour>,
    #[serde(default)]
    lift: bool,
    line: Vec<[f64; 2]>,
}

/// The atlas's grid, as the core's Atlas says (its pixels apart).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AtlasIn {
    characters: String,
    advances: Vec<f32>,
    columns: u32,
    cell_w: u32,
    cell_h: u32,
    em_px: f32,
    baseline_px: f32,
    pad_px: f32,
}

/// The names laid out (ground_text::Laid): copy it out, then `free()` it.
#[wasm_bindgen(getter_with_clone)]
pub struct GroundText {
    #[wasm_bindgen(readonly)]
    pub width: u32,
    #[wasm_bindgen(readonly)]
    pub height: u32,
    /// The distance field, a byte a pixel, rows from the top.
    #[wasm_bindgen(readonly)]
    pub field: Vec<u8>,
    #[wasm_bindgen(readonly, js_name = spreadPx)]
    pub spread_px: f32,
    /// GLYPH_FLOATS a glyph.
    #[wasm_bindgen(readonly)]
    pub glyphs: Vec<f32>,
    /// For each name given, the sizes it's written at (a bit each, groundEms's order).
    #[wasm_bindgen(readonly)]
    pub written: Vec<u8>,
}

/// `names` (JSON, NameIn each) laid out from the atlas `atlas` (JSON, AtlasIn) with coverage `alpha`
/// (a byte a pixel); undefined when there's nothing to write.
#[wasm_bindgen(js_name = groundText)]
pub fn ground_text(names: &str, atlas: &str, alpha: &[u8]) -> Result<Option<GroundText>, JsError> {
    let names: Vec<NameIn> = from_json("names", names)?;
    let a: AtlasIn = from_json("atlas", atlas)?;
    let font = Atlas {
        characters: &a.characters,
        advances: &a.advances,
        columns: a.columns,
        cell_w: a.cell_w,
        cell_h: a.cell_h,
        em_px: a.em_px,
        baseline_px: a.baseline_px,
        pad_px: a.pad_px,
        alpha,
    };
    let names: Vec<GroundName> = names
        .iter()
        .map(|n| GroundName { name: &n.name, paint: if n.lift { Paint::Lift } else { Paint::Piste(n.colour) }, line: &n.line })
        .collect();
    Ok(ground_text::lay_out(&names, &font).map(|laid| GroundText {
        width: laid.width,
        height: laid.height,
        field: laid.field,
        spread_px: laid.spread_px,
        glyphs: laid.glyphs,
        written: laid.written,
    }))
}

/// The names' sizes, metres an em.
#[wasm_bindgen(js_name = groundEms)]
pub fn ground_ems() -> Vec<f64> {
    ground_text::EMS_M.to_vec()
}

/// How much each of groundEms shows at `metres_per_px` (0 to 1).
#[wasm_bindgen(js_name = groundShown)]
pub fn ground_shown(metres_per_px: f64) -> Vec<f64> {
    ground_text::shown(metres_per_px).to_vec()
}
