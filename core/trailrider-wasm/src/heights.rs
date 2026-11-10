//! The land's heights (core/trailrider-core/src/heights.rs): web/src/animation/heights.ts.

use wasm_bindgen::prelude::*;

/// Builds a height grid from the elevation tiles it asks for. Free it after.
#[wasm_bindgen]
pub struct HeightGridBuilder {
    builder: trailrider_core::heights::HeightGridBuilder,
}

#[wasm_bindgen]
impl HeightGridBuilder {
    #[wasm_bindgen(constructor)]
    /// The grid over half-width `half` around (cx, cy), in a day's samples' units: its meta's `origin` and `unit_m`.
    pub fn new(origin: &[f64], unit_m: f64, cx: f64, cy: f64, half: f64, n: usize, zoom: u32) -> HeightGridBuilder {
        HeightGridBuilder {
            builder: trailrider_core::heights::HeightGridBuilder::new([origin[0], origin[1]], unit_m, cx, cy, half, n, zoom),
        }
    }

    /// The tiles it still wants, `zoom, x, y` after each other.
    pub fn wanted(&self) -> Vec<u32> {
        self.builder.wanted().into_iter().flatten().collect()
    }

    /// A tile's pixels, RGBA, 256 by 256.
    pub fn provide(&mut self, zoom: u32, x: u32, y: u32, rgba: Vec<u8>) {
        self.builder.provide([zoom, x, y], rgba);
    }

    /// The grid's heights, row by row; `x0`, `y0`, `step` and `n` from `grid`.
    pub fn build(&self) -> HeightGrid {
        let grid = self.builder.build();
        HeightGrid { frame: vec![grid.n as f64, grid.x0, grid.y0, grid.step], heights: grid.heights }
    }
}

/// A built height grid: copy it out, then `free()` it.
#[wasm_bindgen(getter_with_clone)]
pub struct HeightGrid {
    #[wasm_bindgen(readonly)]
    pub heights: Vec<f32>,
    /// n, x0, y0, step.
    #[wasm_bindgen(readonly)]
    pub frame: Vec<f64>,
}

/// Where a Terrarium tile is.
#[wasm_bindgen(js_name = heightTileUrl)]
pub fn height_tile_url(zoom: u32, x: u32, y: u32) -> String {
    trailrider_core::heights::height_tile_url([zoom, x, y])
}

/// The grid for a day's land: n, zoom, half.
#[wasm_bindgen(js_name = terrainSize)]
pub fn terrain_size(half_m: f64, ground_scale: f64) -> Vec<f64> {
    let size = trailrider_core::heights::size_for(half_m, ground_scale);
    vec![size.n as f64, f64::from(size.zoom), size.half]
}

/// Flat land made taller, up to `most` times, in place.
#[wasm_bindgen(js_name = raiseFlatLand)]
pub fn raise_flat_land(heights: &mut [f32], most: f64) {
    trailrider_core::heights::raise_flat_land(heights, most);
}
