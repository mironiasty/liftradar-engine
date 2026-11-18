//! The towns round a resort (core/trailrider-core/src/towns.rs): web/src/animation/towns.ts. The page
//! fetches OpenFreeMap's TileJSON and the tiles `townTiles` names (the browser undoes their gzip), hands
//! each to `Towns.provide`, and `Towns.build` says what to draw: the houses, the villages' patches and
//! the roads on the snow, and the places' names, as the apps' ResortLoader has them (trailrider-ffi).

use crate::boundary::{from_json, grid_of};
use serde::{Deserialize, Serialize};
use trailrider_core::towns::{self, PlaceClass, Square, Town};
use wasm_bindgen::prelude::*;

/// A resort's land, as the core's resort view has it (ski::ResortView's `land`).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Land {
    origin: [f64; 2],
    unit_m: f64,
    centre: [f64; 2],
    half_m: f64,
    ground_scale: f64,
}

impl Land {
    fn square(&self) -> Square {
        Square {
            origin: self.origin,
            unit_m: self.unit_m,
            centre: self.centre,
            half: self.half_m / self.ground_scale,
            ground_scale: self.ground_scale,
        }
    }
}

#[derive(Serialize)]
struct TileOut {
    z: u32,
    x: u32,
    y: u32,
    url: String,
}

/// A road to paint, in ground metres from the land's middle, and how wide (RoadClass::width_m).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RoadOut {
    width_m: f64,
    line: Vec<[f64; 2]>,
}

/// A place's name: `rank` 0 for a hamlet, 1 a village, 2 a town, 3 a city; where it stands, on the land.
#[derive(Serialize)]
struct LabelOut {
    name: String,
    rank: u8,
    at: [f64; 3],
}

/// What `Towns.build` gives, in ground metres from the land's middle (x east, z south).
#[derive(Serialize)]
struct Built {
    /// Each `x, y, z, yaw, size, shade`: on the land, turned along its longest wall, its size as an
    /// instance has it (House::size) and its roof (House::shade).
    houses: Vec<[f64; 6]>,
    /// Each village's smoothed outline (Villages::outlines).
    villages: Vec<Vec<[f64; 2]>>,
    /// The roads that matter (towns::valley_roads), the smaller ones first.
    roads: Vec<RoadOut>,
    labels: Vec<LabelOut>,
}

/// OpenFreeMap's TileJSON, which says where this week's tiles are.
#[wasm_bindgen(js_name = townTilejsonUrl)]
pub fn town_tilejson_url() -> String {
    towns::TILEJSON_URL.to_owned()
}

/// The tiles with the towns on a resort's land (`land` as JSON), from the TileJSON as fetched: JSON
/// `[{z, x, y, url}]`, the middle ones first; none when the TileJSON names no tiles.
#[wasm_bindgen(js_name = townTiles)]
pub fn town_tiles(tilejson: &str, land: &str) -> Result<String, JsError> {
    let land: Land = from_json("land", land)?;
    let Some(template) = towns::tile_template(tilejson) else { return Ok("[]".into()) };
    let half = land.half_m / land.ground_scale;
    let tiles: Vec<TileOut> = towns::tiles_over(land.origin, land.unit_m, land.centre, half)
        .into_iter()
        .map(|tile @ [z, x, y]| TileOut { z, x, y, url: towns::tile_url(&template, tile) })
        .collect();
    Ok(serde_json::to_string(&tiles).expect("tiles are JSON"))
}

/// The towns' tiles as they come. Free it after.
#[wasm_bindgen]
#[derive(Default)]
pub struct Towns {
    town: Town,
}

#[wasm_bindgen]
impl Towns {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Towns {
        Towns::default()
    }

    /// A tile's protobuf, its gzip undone; false when it can't be read (and is left out).
    pub fn provide(&mut self, z: u32, x: u32, y: u32, pbf: &[u8]) -> bool {
        let Some(town) = towns::decode(pbf, [z, x, y]) else { return false };
        self.town.extend(town);
        true
    }

    /// What to draw on `land` (JSON), over its height grid (`heights` and `grid`: n, x0, y0, step, as
    /// props.ts passes them), with its lifts' stations (`x, z` each, ground metres from the middle),
    /// as JSON (`Built`).
    pub fn build(&self, land: &str, heights: Vec<f32>, grid: &[f64], stations: &[f64]) -> Result<String, JsError> {
        let land: Land = from_json("land", land)?;
        let [n, x0, y0, step] = grid.try_into().map_err(|_| JsError::new("grid: n, x0, y0, step"))?;
        let grid = grid_of(heights, [n, x0, y0, step]);
        let square = land.square();
        let [cx, cy] = land.centre;
        let ground_at = |[x, z]: [f64; 2]| grid.at(cx + x / land.ground_scale, cy + z / land.ground_scale);
        let villages = towns::villages(&self.town.buildings, &self.town.areas, &square);
        let stations: Vec<[f64; 2]> = stations.as_chunks::<2>().0.to_vec();
        let mut roads = towns::valley_roads(&self.town.roads, &villages, &stations, &square, &ground_at);
        roads.sort_by_key(|r| r.class);
        let built = Built {
            houses: villages.houses.iter().map(|h| [h.x, ground_at([h.x, h.z]), h.z, h.yaw, h.size(), h.shade()]).collect(),
            villages: villages.outlines(),
            roads: roads
                .iter()
                .map(|r| RoadOut { width_m: r.class.width_m(), line: r.line.iter().map(|&p| square.ground(p)).collect() })
                .collect(),
            labels: towns::labels(&self.town.places, &square, &villages)
                .into_iter()
                .map(|l| LabelOut {
                    at: [l.x, ground_at([l.x, l.z]), l.z],
                    rank: match l.class {
                        PlaceClass::Hamlet => 0,
                        PlaceClass::Village => 1,
                        PlaceClass::Town => 2,
                        PlaceClass::City => 3,
                    },
                    name: l.name,
                })
                .collect(),
        };
        Ok(serde_json::to_string(&built).expect("towns are JSON"))
    }
}
