//! What every realistic day shares (core/trailrider-core/src/terrain_look.rs): the detail finer than
//! the height grid, one repeating tile, uploaded once.

use trailrider_core::terrain_look::{DETAIL_CELLS, DETAIL_SIZE, DETAIL_SLOPE_GAIN};

/// The realistic map's detail tile, repeating, `side` × `side` RGBA8: r smooth noise, `cells` of
/// its coarsest across; g and b its slope east and south per cell, `0.5 + slope * slope_gain`;
/// a white noise, one value a texel.
#[derive(Debug, Clone, uniffi::Record)]
pub struct DetailTile {
    pub side: u32,
    pub cells: u32,
    pub slope_gain: f64,
    pub rgba: Vec<u8>,
}

#[uniffi::export]
pub fn detail_tile() -> DetailTile {
    DetailTile {
        side: DETAIL_SIZE as u32,
        cells: DETAIL_CELLS as u32,
        slope_gain: DETAIL_SLOPE_GAIN,
        rgba: trailrider_core::terrain_look::detail_texture(),
    }
}
