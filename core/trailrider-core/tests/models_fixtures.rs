//! The core builds the solid models as the engine did (shared/fixtures/models, see
//! shared/fixtures/README.md): the palette, every mesh, every figure and its bones in a few poses.

use serde_json::Value;
use std::path::Path;
use trailrider_core::look::model_palette;
use trailrider_core::math::Vec3;
use trailrider_core::models::{FIGURES, FigurePose, MESH_FLOATS, MESHES, cable_loop, figure, mesh, slot};

mod common;
use common::{close, f32s, json, shared};

fn dir() -> std::path::PathBuf {
    shared().join("fixtures/models")
}

/// Within a float32's last bits; the bone, the palette index, the tint and whether a vertex
/// stretches exactly.
fn same_floats(what: &str, got: &[f32], path: &Path, exact_slots: &[usize]) {
    let want = f32s(path);
    assert_eq!(got.len(), want.len(), "{what}: how many floats");
    for (i, (&g, &w)) in got.iter().zip(&want).enumerate() {
        let slot = i % MESH_FLOATS;
        let ok = if exact_slots.contains(&slot) { g == w } else { (g - w).abs() <= 2e-5 * w.abs().max(1.0) };
        assert!(ok, "{what}: vertex {} float {slot} is {g} but the fixture has {w}", i / MESH_FLOATS);
    }
}

const EXACT: [usize; 7] = [slot::STRETCH, slot::BONE, slot::PALETTE, slot::UNUSED[0], slot::UNUSED[1], slot::TINT, slot::UNUSED[2]];

#[test]
fn keeps_the_palette() {
    let got: Vec<Value> = model_palette().iter().map(|(name, hex)| Value::from(vec![name.as_str(), hex.as_str()])).collect();
    assert_eq!(Value::from(got), json(&dir().join("palette.json")));
}

#[test]
fn builds_every_mesh_as_the_engine_did() {
    let kept = json(&dir().join("meshes.json"));
    let counts = kept["counts"].as_object().unwrap();
    let loop_points: Vec<Vec3> = kept["loop"].as_array().unwrap().iter().map(|p| std::array::from_fn(|i| p[i].as_f64().unwrap())).collect();
    let mut names: Vec<&str> = MESHES.to_vec();
    names.extend(["cable", "rope"]);
    assert_eq!(names.len(), counts.len(), "every mesh the engine had");
    for name in names {
        let built = match name {
            "cable" => cable_loop(&loop_points, false),
            "rope" => cable_loop(&loop_points, true),
            _ => mesh(name).unwrap(),
        };
        assert_eq!(built.count() as u64, counts[name].as_u64().unwrap(), "{name}: how many vertices");
        same_floats(name, &built.data, &dir().join(format!("meshes/{name}.f32")), &EXACT);
    }
}

#[test]
fn builds_and_poses_every_figure_as_the_engine_did() {
    let kept = json(&dir().join("figures.json"));
    let poses: Vec<FigurePose> = kept["poses"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            let n = |k: &str| p[k].as_f64().unwrap();
            FigurePose { crouch: n("crouch"), lean: n("lean"), turn: n("turn"), slope: n("slope"), phase: n("phase") }
        })
        .collect();
    assert_eq!(FIGURES.len(), kept["figures"].as_object().unwrap().len(), "every figure the engine had");
    for name in FIGURES {
        let want = &kept["figures"][name];
        let built = figure(name).unwrap();
        assert_eq!(built.bones as u64, want["bones"].as_u64().unwrap(), "{name}: bones");
        assert_eq!(built.mesh.count() as u64, want["count"].as_u64().unwrap(), "{name}: how many vertices");
        close(&format!("{name}: height"), built.height, want["height"].as_f64().unwrap());
        same_floats(name, &built.mesh.data, &dir().join(format!("figures/{name}.f32")), &EXACT);
        let bones: Vec<f32> = poses.iter().flat_map(|pose| built.posed(pose)).collect();
        same_floats(&format!("{name} posed"), &bones, &dir().join(format!("figures/{name}.poses.f32")), &[]);
    }
}
