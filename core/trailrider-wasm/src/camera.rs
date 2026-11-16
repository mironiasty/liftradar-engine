//! The camera (core/trailrider-core/src/camera.rs): web/src/animation/camera.ts. A view is
//! `target x, y, z, distance, yaw, pitch` (View::packed).

use trailrider_core::camera::View;
use trailrider_core::motion::ShotAt;
use wasm_bindgen::prelude::*;

fn view_out(v: View) -> Vec<f64> {
    v.packed().to_vec()
}

/// How far back the wide view must be for every place in `framed` (`x, y, z` each) to fit a `w` by `h` picture.
#[wasm_bindgen(js_name = fitDistance)]
pub fn fit_distance(wide: &[f64], framed: &[f64], w: f64, h: f64) -> f64 {
    trailrider_core::camera::fit_distance(&View::from_packed(wide), framed.as_chunks::<3>().0, w, h)
}

/// The best view of a resort on its own (camera::best_resort_view), at `pitch`, for a `w` by `h`
/// picture: `framed` and `seen` places `x, y, z` each, its lifts' `ups` `x, z` each, the land as
/// `heights` on `grid` (`n, x0, y0, step`, local units) round the scene's `centre` (local units),
/// `ground_scale` metres a local unit.
#[wasm_bindgen(js_name = bestResortView)]
#[allow(clippy::too_many_arguments)]
pub fn best_resort_view(
    framed: &[f64],
    seen: &[f64],
    ups: &[f64],
    heights: Vec<f32>,
    grid: &[f64],
    centre: &[f64],
    ground_scale: f64,
    pitch: f64,
    w: f64,
    h: f64,
) -> Result<Vec<f64>, JsError> {
    let (&[n, x0, y0, step], &[cx, cy]) = (grid, centre) else { return Err(JsError::new("grid is n, x0, y0, step; centre x, y")) };
    let land = crate::boundary::grid_of(heights, [n, x0, y0, step]);
    let ground = |x: f64, z: f64| land.at(x / ground_scale + cx, z / ground_scale + cy);
    let view = trailrider_core::camera::best_resort_view(
        framed.as_chunks::<3>().0,
        seen.as_chunks::<3>().0,
        ups.as_chunks::<2>().0,
        &ground,
        pitch,
        w,
        h,
    );
    Ok(view_out(view))
}

/// A view's view-projection matrix, column-major, for a picture `aspect` wide to high.
#[wasm_bindgen(js_name = viewProjection)]
pub fn view_projection(view: &[f64], aspect: f64) -> Vec<f64> {
    trailrider_core::camera::view_projection(&View::from_packed(view), aspect).to_vec()
}

/// The camera from frame to frame. Free it when the scene goes.
#[wasm_bindgen]
pub struct CameraRig {
    rig: trailrider_core::camera::Rig,
}

impl Default for CameraRig {
    fn default() -> CameraRig {
        CameraRig::new()
    }
}

#[wasm_bindgen]
impl CameraRig {
    #[wasm_bindgen(constructor)]
    pub fn new() -> CameraRig {
        CameraRig { rig: trailrider_core::camera::Rig::new() }
    }

    /// The planned view: `shot` is `target x, y, z, yaw, zoom, reach`.
    pub fn planned(&mut self, cam: &[f64], wide: &[f64], shot: &[f64], clip: f64, total: f64, dt: f64) -> Vec<f64> {
        let shot = ShotAt::from_packed(shot);
        view_out(self.rig.planned(&View::from_packed(cam), &View::from_packed(wide), &shot, clip, total, dt))
    }

    /// Following you, `at` (`x, y, z`) heading `hx, hz`.
    pub fn follow(&mut self, cam: &[f64], at: &[f64], hx: f64, hz: f64, dt: f64) -> Vec<f64> {
        view_out(self.rig.follow(&View::from_packed(cam), [at[0], at[1], at[2]], [hx, hz], dt))
    }
}
