//! A ride's street map (core/trailrider-core/src/street_map.rs): web/src/animation/streetMap.ts.

use trailrider_core::street_map;
use wasm_bindgen::prelude::*;

/// Repaints a street map, `n` by `n` RGBA pixels, in place; gives what may stand on each pixel.
#[wasm_bindgen(js_name = paintStreetMap)]
pub fn paint_street_map(rgba: &mut [u8], n: usize) -> Vec<u8> {
    street_map::paint_street_map(rgba, n)
}

/// The tiles of a street map: its zoom, then `x, y, left, top, size` for each tile.
#[wasm_bindgen(js_name = mapTiles)]
pub fn map_tiles(origin: &[f64], unit_m: f64, cx: f64, cy: f64, half: f64, size: f64) -> Vec<f64> {
    let (zoom, tiles) = street_map::map_tiles([origin[0], origin[1]], unit_m, cx, cy, half, size);
    std::iter::once(f64::from(zoom)).chain(tiles.iter().flat_map(|t| [f64::from(t.x), f64::from(t.y), t.left, t.top, t.size])).collect()
}

/// Where a street map's tile is.
#[wasm_bindgen(js_name = mapTileUrl)]
pub fn map_tile_url(zoom: u32, x: u32, y: u32) -> String {
    street_map::tile_url(zoom, x, y)
}

/// The picture's color under the tiles, as `#rrggbb`.
#[wasm_bindgen(js_name = mapBackground)]
pub fn map_background() -> String {
    let [r, g, b] = street_map::BACKGROUND;
    format!("#{r:02x}{g:02x}{b:02x}")
}
