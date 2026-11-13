//! What the realistic map knows of the land (core/trailrider-core/src/terrain_look.rs):
//! web/src/animation/realistic.ts.

use wasm_bindgen::prelude::*;

/// The realistic map's texture over the terrain square, `n` × `n` RGBA8: openness to the sky, hollows
/// close by and wider around, forest density. `heights` row by row over a square `size_m` metres a
/// side; `trees` as `x, z` pairs, metres from its middle.
#[wasm_bindgen(js_name = terrainLook)]
pub fn terrain_look(heights: &[f32], n: usize, size_m: f64, trees: &[f64]) -> Vec<u8> {
    let trees: Vec<[f64; 2]> = trees.as_chunks::<2>().0.to_vec();
    trailrider_core::terrain_look::terrain_look(heights, n, size_m, &trees)
}

/// The realistic map's detail tile, repeating, RGBA8: smooth noise, its slope east and south, white
/// noise. `detailFrame` says how to read it.
#[wasm_bindgen(js_name = detailTexture)]
pub fn detail_texture() -> Vec<u8> {
    trailrider_core::terrain_look::detail_texture()
}

/// The detail tile's side in texels, its coarsest noise's cells across it, and how strongly its
/// slope moves g and b off 0.5.
#[wasm_bindgen(js_name = detailFrame)]
pub fn detail_frame() -> Vec<f64> {
    use trailrider_core::terrain_look::{DETAIL_CELLS, DETAIL_SIZE, DETAIL_SLOPE_GAIN};
    vec![DETAIL_SIZE as f64, DETAIL_CELLS as f64, DETAIL_SLOPE_GAIN]
}
