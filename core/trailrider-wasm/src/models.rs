//! The solid models (core/trailrider-core/src/models): what web/src/animation/models.ts draws. A
//! mesh is MESH_FLOATS (16) floats a vertex, three vertices a triangle; its colors are indices into
//! the palette.

use crate::boundary::{points3, to_json};
use wasm_bindgen::prelude::*;

/// The models' colors in order, `[[name, "#rrggbb"], ...]`, as JSON.
#[wasm_bindgen(js_name = modelPalette)]
pub fn model_palette() -> String {
    to_json(trailrider_core::look::model_palette())
}

/// A model by name (trailrider_core::models::MESHES).
#[wasm_bindgen(js_name = modelMesh)]
pub fn model_mesh(name: &str) -> Result<Vec<f32>, JsError> {
    Ok(trailrider_core::models::mesh(name).ok_or_else(|| JsError::new(&format!("no model is called {name}")))?.data)
}

/// A lift's cable round a closed loop of points (`x, y, z` each): steel, or the fantasy world's rope.
#[wasm_bindgen(js_name = cableMesh)]
pub fn cable_mesh(points: &[f64], rope: bool) -> Vec<f32> {
    trailrider_core::models::cable_loop(&points3(points), rope).data
}

/// How tall a tree or house is in its own units; an instance's size scales it.
#[wasm_bindgen(js_name = propSize)]
pub fn prop_size() -> f64 {
    trailrider_core::models::PROP_SIZE
}

/// A posable figure (trailrider_core::models::FIGURES). Free it when the scene goes.
#[wasm_bindgen(getter_with_clone)]
pub struct FigureModel {
    #[wasm_bindgen(readonly)]
    pub mesh: Vec<f32>,
    #[wasm_bindgen(readonly)]
    pub bones: usize,
    /// Its height at a middling pose, in scaled model units.
    #[wasm_bindgen(readonly)]
    pub height: f64,
    figure: trailrider_core::models::Figure,
}

#[wasm_bindgen]
impl FigureModel {
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str) -> Result<FigureModel, JsError> {
        let mut figure = trailrider_core::models::figure(name).ok_or_else(|| JsError::new(&format!("no figure is called {name}")))?;
        // Moved out: posing doesn't need the mesh.
        Ok(FigureModel { mesh: std::mem::take(&mut figure.mesh.data), bones: figure.bones, height: figure.height, figure })
    }

    /// Each bone's matrix at the pose, 16 floats a bone, column-major, into `out`.
    pub fn pose(&self, crouch: f64, lean: f64, turn: f64, slope: f64, phase: f64, out: &mut [f32]) {
        self.figure.pose(&trailrider_core::models::FigurePose { crouch, lean, turn, slope, phase }, out);
    }
}
