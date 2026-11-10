//! Where the camera is: the wide view pulled back until the whole day fits the picture, and each
//! frame's view, gliding into a set-length replay's planned shot, or following you round. The user's
//! own turn and zoom (the orbit) come on top (web/src/animation/camera.ts). The engine turns the view
//! into its matrices.

use crate::math::{Vec3, shortest_turn};
use crate::motion::ShotAt;
use crate::motion::{SHOT_CLOSE_S, SHOT_OPEN_S};
use std::f64::consts::PI;

/// The wide view's pitch, ~31 degrees: steep enough to see the runs, low enough to feel the slopes.
pub const WIDE_PITCH: f64 = 0.55;
/// The follow camera's pitch, higher than the wide view's, so the slope behind you doesn't get in the
/// way; the planned camera frames for it too.
pub const FOLLOW_PITCH: f64 = 0.75;
const FIT_REACH: f64 = 0.82; // the wide view fits the day into this much of the free space
const MARGIN_PX: f64 = 16.0; // ...that far in from each edge
const FOLLOW_SETTLE_S: f64 = 0.15; // real seconds for the camera to catch up with you
const FOLLOW_TURN_S: f64 = 0.6; // ...and to swing round behind you
const SHOT_SETTLE_S: f64 = 0.8; // gliding into the shot when you switch to it

/// The vertical field of view.
pub const FOVY: f64 = PI / 4.0;

/// A camera orbiting `target` at `distance`, `yaw` around y and `pitch` above the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub target: Vec3,
    pub distance: f64,
    pub yaw: f64,
    pub pitch: f64,
}

/// Floats a view packs into.
pub const VIEW_FLOATS: usize = 6;

impl View {
    /// As the web and the camera fixtures have it: `target x, y, z, distance, yaw, pitch`.
    pub fn packed(&self) -> [f64; VIEW_FLOATS] {
        let [x, y, z] = self.target;
        [x, y, z, self.distance, self.yaw, self.pitch]
    }

    /// Back from `packed`'s floats (the first VIEW_FLOATS of them).
    pub fn from_packed(v: &[f64]) -> View {
        View { target: [v[0], v[1], v[2]], distance: v[3], yaw: v[4], pitch: v[5] }
    }
}

fn smooth(x: f64) -> f64 {
    let k = x.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// The view-projection matrix of a view, column-major, for a picture `aspect` wide to high.
pub fn view_projection(view: &View, aspect: f64) -> [f64; 16] {
    let View { target, distance, yaw, pitch } = *view;
    let eye = [
        target[0] + distance * pitch.cos() * yaw.sin(),
        target[1] + distance * pitch.sin(),
        target[2] + distance * pitch.cos() * yaw.cos(),
    ];
    multiply(&perspective(FOVY, aspect, distance * 0.01, distance * 20.0), &look_at(eye, target, [0.0, 1.0, 0.0]))
}

/// How far back the wide view must be for every place in `framed` to fit a `w` by `h` picture: in
/// FIT_REACH of it, MARGIN_PX in from its edges. Starts from `wide`'s distance.
pub fn fit_distance(wide: &View, framed: &[Vec3], w: f64, h: f64) -> f64 {
    let half = [(w - 2.0 * MARGIN_PX) / w, (h - 2.0 * MARGIN_PX) / h]; // in clip units
    let mut view = *wide;
    for _ in 0..8 {
        let m = view_projection(&view, w / h);
        let mut reach: f64 = 0.0;
        for p in framed {
            let x = m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12];
            let y = m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13];
            let ww = m[3] * p[0] + m[7] * p[1] + m[11] * p[2] + m[15];
            if ww <= 0.0 {
                reach = 2.0; // behind the camera: much further back
                break;
            }
            // As the screen sees it: clip x, y back from pixels.
            let (sx, sy) = ((x / ww + 1.0) * 0.5 * w, (1.0 - y / ww) * 0.5 * h);
            reach = reach.max(((sx / w) * 2.0 - 1.0).abs() / half[0]).max((1.0 - (sy / h) * 2.0).abs() / half[1]);
        }
        view.distance *= reach / FIT_REACH;
    }
    view.distance
}

/// The camera from frame to frame: how far it has glided into a planned shot, and where it follows
/// you. Call it once a frame, in the order the frames come.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rig {
    settled: f64,
    followed: Option<(Vec3, f64)>,
}

impl Rig {
    pub fn new() -> Rig {
        Rig::default()
    }

    /// A set-length replay's view `clip` real seconds into its `total`, `dt` after the last frame:
    /// the planned `shot`, out from and back to the `wide` view at the ends, glided into when you
    /// switch to it. `cam` is the user's orbit: its turn and pitch, and its distance as the nearest.
    pub fn planned(&mut self, cam: &View, wide: &View, shot: &ShotAt, clip: f64, total: f64, dt: f64) -> View {
        self.settled += (1.0 - self.settled) * (1.0 - (-dt / SHOT_SETTLE_S).exp());
        // Out from and back to the whole route: 1 is the wide view.
        let wideness = (1.0 - self.settled).max(1.0 - smooth(clip / SHOT_OPEN_S)).max(smooth((clip - total + SHOT_CLOSE_S) / SHOT_CLOSE_S));
        let near = (cam.distance * shot.zoom).max(shot.reach);
        let view = View {
            target: [0, 1, 2].map(|i| shot.target[i] + (wide.target[i] - shot.target[i]) * wideness),
            distance: near * (wide.distance / near).powf(wideness),
            yaw: shot.yaw + cam.yaw + shortest_turn(shot.yaw + cam.yaw, wide.yaw) * wideness,
            pitch: cam.pitch + (wide.pitch - cam.pitch) * wideness,
        };
        self.followed = Some((view.target, view.yaw - cam.yaw));
        view
    }

    /// Following you round, `at` heading `heading` (x, z), `dt` after the last frame; `cam` is the user's orbit.
    pub fn follow(&mut self, cam: &View, at: Vec3, heading: [f64; 2], dt: f64) -> View {
        self.settled = 0.0;
        let behind = (-heading[0]).atan2(-heading[1]);
        let (target, yaw) = self.followed.unwrap_or((at, behind));
        let catch_up = 1.0 - (-dt / FOLLOW_SETTLE_S).exp();
        let swing_round = 1.0 - (-dt / FOLLOW_TURN_S).exp();
        let target = [0, 1, 2].map(|i| target[i] + (at[i] - target[i]) * catch_up);
        let yaw = yaw + shortest_turn(yaw, behind) * swing_round;
        self.followed = Some((target, yaw));
        View { target, distance: cam.distance, yaw: yaw + cam.yaw, pitch: cam.pitch }
    }
}

// Column-major 4x4 helpers.
fn perspective(fovy: f64, aspect: f64, near: f64, far: f64) -> [f64; 16] {
    let f = 1.0 / (fovy / 2.0).tan();
    let nf = 1.0 / (near - far);
    [f / aspect, 0.0, 0.0, 0.0, 0.0, f, 0.0, 0.0, 0.0, 0.0, far * nf, -1.0, 0.0, 0.0, far * near * nf, 0.0]
}

fn look_at(eye: Vec3, target: Vec3, up: Vec3) -> [f64; 16] {
    let z = normalize(sub(eye, target));
    let x = normalize(cross(up, z));
    let y = cross(z, x);
    [x[0], y[0], z[0], 0.0, x[1], y[1], z[1], 0.0, x[2], y[2], z[2], 0.0, -dot(x, eye), -dot(y, eye), -dot(z, eye), 1.0]
}

fn multiply(a: &[f64; 16], b: &[f64; 16]) -> [f64; 16] {
    let mut out = [0.0; 16];
    for c in 0..4 {
        for r in 0..4 {
            for k in 0..4 {
                out[c * 4 + r] += a[k * 4 + r] * b[c * 4 + k];
            }
        }
    }
    out
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn normalize(a: Vec3) -> Vec3 {
    let l = a[0].hypot(a[1]).hypot(a[2]);
    let l = if l == 0.0 { 1.0 } else { l };
    [a[0] / l, a[1] / l, a[2] / l]
}
