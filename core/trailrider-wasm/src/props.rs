//! What stands around a day (core/trailrider-core/src/props.rs): web/src/animation/props.ts.

use crate::boundary::{from_json, grid_of, points3};
use serde::Deserialize;
use trailrider_core::props::Prop;
use trailrider_core::ski::Piste;
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PisteSpec {
    pistes: Vec<Piste>,
    centre: [f64; 2],
    ground_scale: f64,
    pixel_m: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PineSettings {
    grid: [f64; 4],
    ground_scale: f64,
    px_m: f64,
    view_yaw: f64,
    pistes: Option<PisteSpec>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PropSettings {
    grid: [f64; 4],
    ground_scale: f64,
    px_m: f64,
    view_yaw: f64,
    land_n: usize,
}

fn piste_test(spec: &PisteSpec) -> trailrider_core::props::PisteTest {
    trailrider_core::props::PisteTest::new(&spec.pistes, spec.centre, spec.ground_scale, spec.pixel_m)
}

fn props_out(props: Vec<Prop>) -> Vec<f64> {
    props.iter().flat_map(Prop::packed).collect()
}

/// Whether places are on a day's pistes. Free it after.
#[wasm_bindgen]
pub struct PisteTest {
    test: trailrider_core::props::PisteTest,
}

#[wasm_bindgen]
impl PisteTest {
    /// The test for `spec` as JSON: pistes, centre, groundScale, pixelM (their width is look.json's).
    #[wasm_bindgen(constructor)]
    pub fn new(spec: &str) -> Result<PisteTest, JsError> {
        let spec: PisteSpec = from_json("piste test", spec)?;
        Ok(PisteTest { test: piste_test(&spec) })
    }

    /// Whether `x, z` metres from the day's centre is on a piste.
    pub fn on(&self, x: f64, z: f64) -> bool {
        self.test.on(x, z)
    }
}

/// A ski day's pines: `x, y, z, size, house, shade` each, far ones first. `settings` as JSON (PineSettings).
#[wasm_bindgen(js_name = scatterPines)]
pub fn scatter_pines(land: Vec<f32>, points: &[f32], paths: &[f64], settings: &str) -> Result<Vec<f64>, JsError> {
    let s: PineSettings = from_json("pine settings", settings)?;
    let grid = grid_of(land, s.grid);
    let paths = points3(paths);
    let test = s.pistes.as_ref().map(piste_test);
    Ok(props_out(trailrider_core::props::scatter_pines(&grid, points, &paths, s.ground_scale, s.px_m, s.view_yaw, test.as_ref())))
}

/// A ride's trees and houses on its street map (what may stand on each pixel, `landN` a side): `x, y,
/// z, size, house, shade` each, far ones first. `settings` as JSON (PropSettings).
#[wasm_bindgen(js_name = scatterProps)]
pub fn scatter_props(land: Vec<f32>, points: &[f32], map: &[u8], settings: &str) -> Result<Vec<f64>, JsError> {
    let s: PropSettings = from_json("prop settings", settings)?;
    let grid = grid_of(land, s.grid);
    Ok(props_out(trailrider_core::props::scatter_props(&grid, points, map, s.land_n, s.ground_scale, s.px_m, s.view_yaw)))
}
