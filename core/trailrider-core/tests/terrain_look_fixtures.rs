//! The core works out the realistic map's texture over the land, and its detail tile, as the web
//! app's WebAssembly did, each byte within one (shared/fixtures/terrain-look, see shared/fixtures/README.md).

use std::fs;
use trailrider_core::terrain_look::{DETAIL_CELLS, DETAIL_SIZE, DETAIL_SLOPE_GAIN, detail_texture, terrain_look};

mod common;
use common::{f32s, json, shared};

#[test]
fn works_out_the_land_as_the_web_app_did() {
    let dir = shared().join("fixtures/terrain-look");
    let spec = json(&dir.join("spec.json"));
    let heights = f32s(&shared().join(spec["heights"].as_str().unwrap()));
    let n = spec["n"].as_u64().unwrap() as usize;
    let trees: Vec<[f64; 2]> =
        spec["trees"].as_array().unwrap().as_chunks::<2>().0.iter().map(|[x, z]| [x.as_f64().unwrap(), z.as_f64().unwrap()]).collect();
    let got = terrain_look(&heights, n, spec["sizeM"].as_f64().unwrap(), &trees);
    let want = fs::read(dir.join("look.rgba")).unwrap();
    assert_eq!(got.len(), want.len());
    let worst = got.iter().zip(&want).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
    assert!(worst <= 1, "a byte differs by {worst}");
}

#[test]
fn makes_the_same_detail_tile() {
    let dir = shared().join("fixtures/terrain-look");
    let frame = json(&dir.join("detail.json"));
    let frame: Vec<f64> = frame.as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    assert_eq!(frame, [DETAIL_SIZE as f64, DETAIL_CELLS as f64, DETAIL_SLOPE_GAIN]);
    let want = fs::read(dir.join("detail.rgba")).unwrap();
    let got = detail_texture();
    assert_eq!(got.len(), want.len());
    let worst = got.iter().zip(&want).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
    assert!(worst <= 1, "a byte differs by {worst}");
}
