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

// The best view of a resort on its own (best_resort_view).
const RESORT_YAWS: usize = 24; // the ways round it tried, 15 degrees apart
const RESORT_SEEN: usize = 400; // at most this many of its places looked at, evenly through them
const SIGHT_STEPS: usize = 32; // the land looked at this many times along each place's line to the camera
const SIGHT_CLEAR_M: f64 = 3.0; // a place is hidden where the land rises this much over that line
const UPHILL_WEIGHT: f64 = 0.25; // looking up its lifts counts this much against seeing more of it
const CLOSER_WEIGHT: f64 = 0.15; // ...and having to stand further back than the nearest view this much

/// The best view of a resort on its own (liftradar's 3D page), at `pitch`, for a `w` by `h` picture:
/// round the middle of `framed` (its outline and stations) from whichever of RESORT_YAWS ways sees
/// most of `seen` (its stations and pistes) over the land (`ground`: the land's height at a scene
/// x, z), looking up its lifts (`ups`: each lift's bottom to top, x and z) and from as close as
/// fits it, all in `framed` fitting the picture (fit_distance).
pub fn best_resort_view(
    framed: &[Vec3],
    seen: &[Vec3],
    ups: &[[f64; 2]],
    ground: &dyn Fn(f64, f64) -> f64,
    pitch: f64,
    w: f64,
    h: f64,
) -> View {
    let count = framed.len().max(1) as f64;
    let target = framed.iter().fold([0.0; 3], |sum, p| [sum[0] + p[0] / count, sum[1] + p[1] / count, sum[2] + p[2] / count]);
    let reach = framed.iter().map(|p| (p[0] - target[0]).hypot(p[2] - target[2])).fold(1.0, f64::max);
    let every = seen.len().div_ceil(RESORT_SEEN).max(1);
    let seen: Vec<Vec3> = seen.iter().step_by(every).copied().collect();
    let climb: f64 = ups.iter().map(|u| u[0].hypot(u[1])).sum();
    let views: Vec<(View, f64, f64)> = (0..RESORT_YAWS)
        .map(|k| {
            let yaw = 2.0 * PI * k as f64 / RESORT_YAWS as f64;
            let mut view = View { target, distance: reach * 2.5, yaw, pitch };
            view.distance = fit_distance(&view, framed, w, h);
            let eye = [
                target[0] + view.distance * pitch.cos() * yaw.sin(),
                target[1] + view.distance * pitch.sin(),
                target[2] + view.distance * pitch.cos() * yaw.cos(),
            ];
            let in_sight = |p: &Vec3| {
                (1..SIGHT_STEPS).all(|i| {
                    let f = i as f64 / SIGHT_STEPS as f64;
                    let q = [p[0] + (eye[0] - p[0]) * f, p[1] + (eye[1] - p[1]) * f, p[2] + (eye[2] - p[2]) * f];
                    ground(q[0], q[2]) < q[1] + SIGHT_CLEAR_M
                })
            };
            let sight = if seen.is_empty() { 1.0 } else { seen.iter().filter(|p| in_sight(p)).count() as f64 / seen.len() as f64 };
            // The camera looks the other way from where it stands: (-sin, -cos) of its yaw.
            let uphill = if climb > 0.0 { ups.iter().map(|u| -(u[0] * yaw.sin() + u[1] * yaw.cos())).sum::<f64>() / climb } else { 0.0 };
            (view, sight + UPHILL_WEIGHT * uphill, view.distance)
        })
        .collect();
    let nearest = views.iter().map(|v| v.2).fold(f64::INFINITY, f64::min);
    let score = |(_, s, d): &(View, f64, f64)| s - CLOSER_WEIGHT * (d / nearest - 1.0);
    views.iter().max_by(|a, b| score(a).total_cmp(&score(b))).map(|v| v.0).expect("RESORT_YAWS ways")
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A resort on a slope going up to the north (-z), its lifts with it, and a ridge to the east.
    fn ground(x: f64, z: f64) -> f64 {
        -z * 0.3 + if x > 1500.0 { 2000.0 } else { 0.0 }
    }

    #[test]
    fn a_resort_is_seen_up_its_lifts_and_not_from_behind_a_ridge() {
        let places: Vec<Vec3> = (0..10)
            .flat_map(|i| (0..10).map(move |j| [i as f64 * 100.0 - 500.0, 0.0, j as f64 * 100.0 - 500.0]))
            .map(|[x, _, z]| [x, ground(x, z), z])
            .collect();
        let view = best_resort_view(&places, &places, &[[0.0, -1000.0]], &ground, WIDE_PITCH, 1000.0, 700.0);
        // From the south (yaw 0, the camera at +z) looking north, up the lifts; never from the east, over the ridge.
        assert!(view.yaw.sin().abs() < 0.3 && view.yaw.cos() > 0.9, "yaw {}", view.yaw);
        assert!((view.target[0]).abs() < 60.0 && (view.target[2]).abs() < 60.0);
    }
}
