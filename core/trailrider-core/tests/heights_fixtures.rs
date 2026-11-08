//! The core builds the height grid from the made-up tiles as the engine did, and sizes each day's
//! land the same (shared/fixtures/heights, see shared/fixtures/README.md).

use serde_json::Value;
use std::fs;
use trailrider_core::heights::{HeightGrid, HeightGridBuilder, TileId, raise_flat_land, size_for};

mod common;
use common::{close, f32s, json, shared};

#[test]
fn builds_the_grid_as_the_engine_did() {
    let dir = shared().join("fixtures/heights");
    let spec = json(&dir.join("grid.json"));
    let num = |key: &str| spec[key].as_f64().unwrap();
    let origin = [spec["origin"][0].as_f64().unwrap(), spec["origin"][1].as_f64().unwrap()];
    let mut builder =
        HeightGridBuilder::new(origin, num("unit_m"), num("cx"), num("cy"), num("half"), num("n") as usize, num("zoom") as u32);
    let mut rounds: Vec<Vec<TileId>> = Vec::new();
    loop {
        let wanted = builder.wanted();
        if wanted.is_empty() {
            break;
        }
        for &[z, x, y] in &wanted {
            builder.provide([z, x, y], fs::read(dir.join(format!("tiles/{z}-{x}-{y}.rgba"))).unwrap());
        }
        rounds.push(wanted);
    }
    assert_eq!(serde_json::to_value(&rounds).unwrap(), spec["rounds"], "rounds of tiles asked for");

    let grid = builder.build();
    for key in ["x0", "y0", "step"] {
        let got = match key {
            "x0" => grid.x0,
            "y0" => grid.y0,
            _ => grid.step,
        };
        close(key, got, num(key));
    }
    let near = |what: &str, got: &[f32], want: &[f32]| {
        assert_eq!(got.len(), want.len(), "{what}: count");
        for (i, (g, w)) in got.iter().zip(want).enumerate() {
            assert!((g - w).abs() <= 1e-3, "{what} at {i}: {g} but the fixture has {w}");
        }
    };
    near("heights", &grid.heights, &f32s(&dir.join("heights.f32")));
    let at: Value = json(&dir.join("height-at.json"));
    for point in at.as_array().unwrap() {
        let [x, y, h] = [0, 1, 2].map(|k| point[k].as_f64().unwrap());
        close(&format!("height at {x}, {y}"), HeightGrid::at(&grid, x, y), h);
    }
    let mut raised = grid.heights.clone();
    raise_flat_land(&mut raised, 2.5);
    near("raised", &raised, &f32s(&dir.join("raised.f32")));
}

#[test]
fn sizes_the_land_as_the_engine_did() {
    let sizes = json(&shared().join("fixtures/heights/sizes.json"));
    for (name, want) in sizes.as_object().unwrap() {
        let (half_m, ground_scale) = match name.strip_prefix("halfM ") {
            Some(half) => (half.parse().unwrap(), 0.66),
            None => {
                let plan = json(&shared().join("fixtures/plan").join(name).join("plan.json"));
                (plan["halfM"].as_f64().unwrap(), plan["groundScale"].as_f64().unwrap())
            }
        };
        let size = size_for(half_m, ground_scale);
        assert_eq!(size.n as u64, want["n"].as_u64().unwrap(), "{name}: n");
        assert_eq!(u64::from(size.zoom), want["zoom"].as_u64().unwrap(), "{name}: zoom");
        close(&format!("{name}: half"), size.half, want["half"].as_f64().unwrap());
    }
}
