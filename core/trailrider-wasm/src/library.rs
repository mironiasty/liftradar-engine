//! What the library keeps of a file (core/trailrider-core/src/library.rs): web/src/storage/library.ts.

use crate::gpx::unpack;
use wasm_bindgen::prelude::*;

/// A file's id: the first 16 bytes of its text's SHA-256, as hex.
#[wasm_bindgen(js_name = fileId)]
pub fn file_id(text: &str) -> String {
    trailrider_core::library::file_id(text)
}

/// The route's shape for its card, from points packed as `parseGpx` gives them: `x, y` pairs.
#[wasm_bindgen(js_name = routeOutline)]
pub fn route_outline(points: &[f64]) -> Vec<f64> {
    trailrider_core::library::outline(&unpack(points)).into_iter().flatten().collect()
}
