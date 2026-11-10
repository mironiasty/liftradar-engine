//! What every solid figure shares: rigid parts on a small skeleton, posed each frame. A figure
//! (skier, snowboarder, cyclist, runner, a rider on a horse) has its mesh and how to pose it; this
//! has the maths. Model units are the chair's: x to the figure's right, y up, z forward, feet at
//! the origin; the look's `skierMesh.scale` brings them down to the lift's size. Ported from the engine's rig.ts.

use super::shapes::{Mesh, add, cross, dot, length, sub, times, unit};
use crate::look::look;
use crate::math::Vec3;

/// A column-major 4×4 matrix.
pub type M4 = [f64; 16];

/// The top of the head, above the neck, in model units: where a figure's height is measured to.
const HEAD_TOP: f64 = 7.9;

/// The left (-x) and right (+x) side.
pub const SIDES: [f64; 2] = [-1.0, 1.0];

/// How a figure stands this frame. `crouch` 0 is the most upright, 1 the deepest (or fastest);
/// `lean` tips it into a turn, positive to the right; `turn` is how far the upper body faces from
/// the feet; `slope` is the ground's pitch, negative downhill; `phase` is where a pedalling or
/// running figure is in its cycle, in radians.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FigurePose {
    pub crouch: f64,
    pub lean: f64,
    pub turn: f64,
    pub slope: f64,
    pub phase: f64,
}

pub const IDENTITY: M4 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

pub fn mul(a: &M4, b: &M4) -> M4 {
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

pub fn shift([x, y, z]: Vec3) -> M4 {
    [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, x, y, z, 1.0]
}

/// Tips +y toward +z by `a`.
pub fn pitch_by(a: f64) -> M4 {
    [1.0, 0.0, 0.0, 0.0, 0.0, a.cos(), a.sin(), 0.0, 0.0, -a.sin(), a.cos(), 0.0, 0.0, 0.0, 0.0, 1.0]
}

/// Turns +z toward +x by `a`, like an instance's yaw.
pub fn yaw_by(a: f64) -> M4 {
    [a.cos(), 0.0, -a.sin(), 0.0, 0.0, 1.0, 0.0, 0.0, a.sin(), 0.0, a.cos(), 0.0, 0.0, 0.0, 0.0, 1.0]
}

/// Tips +y toward +x by `a`.
pub fn roll_by(a: f64) -> M4 {
    [a.cos(), -a.sin(), 0.0, 0.0, a.sin(), a.cos(), 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]
}

/// `m` applied about `pivot` instead of the origin.
pub fn about(pivot: Vec3, m: &M4) -> M4 {
    mul(&shift(pivot), &mul(m, &shift([-pivot[0], -pivot[1], -pivot[2]])))
}

/// `v` tipped by pitch_by(a), then moved to `from`.
pub fn along(from: Vec3, a: f64, [x, y, z]: Vec3) -> Vec3 {
    [from[0] + x, from[1] + y * a.cos() - z * a.sin(), from[2] + y * a.sin() + z * a.cos()]
}

/// A point through a matrix.
pub fn apply(m: &M4, [x, y, z]: Vec3) -> Vec3 {
    [m[0] * x + m[4] * y + m[8] * z + m[12], m[1] * x + m[5] * y + m[9] * z + m[13], m[2] * x + m[6] * y + m[10] * z + m[14]]
}

/// A bone at `from` whose +y points at `to`, with its +z (the part's front) as near `front` as it can be.
pub fn aim(from: Vec3, to: Vec3, front: Vec3) -> M4 {
    let y = unit(sub(to, from));
    let mut x = cross(y, front);
    if length(x) < 1e-6 {
        x = cross(y, [0.0, 0.0, 1.0]);
    }
    let x = unit(x);
    let z = cross(x, y);
    [x[0], x[1], x[2], 0.0, y[0], y[1], y[2], 0.0, z[0], z[1], z[2], 0.0, from[0], from[1], from[2], 1.0]
}

/// Where the knee (or elbow) goes between `hip` and `foot`, bending toward `bend`.
pub fn joint(hip: Vec3, foot: Vec3, upper: f64, lower: f64, bend: Vec3) -> Vec3 {
    let span = sub(foot, hip);
    let dist = length(span).min(upper + lower - 0.001);
    let dir = unit(span);
    let a = (upper * upper - lower * lower + dist * dist) / (2.0 * dist);
    let h = (upper * upper - a * a).max(0.0).sqrt();
    let side = unit(sub(bend, times(dir, dot(bend, dir))));
    add(add(hip, times(dir, a)), times(side, h))
}

/// A limb's two bones: `upper` from `a` to `b`, then `lower` from `b` to `c`, each facing `front`.
pub fn aim_limb(bones: &mut [M4], upper: usize, lower: usize, [a, b, c]: [Vec3; 3], front: Vec3) {
    bones[upper] = aim(a, b, front);
    bones[lower] = aim(b, c, front);
}

/// Where the knee and the foot go on a leg from `hip`, swung `swing` radians forward of straight
/// down, its lower piece folded back `fold` radians from the upper.
pub fn swing_leg(hip: Vec3, swing: f64, fold: f64, upper: f64, lower: f64) -> (Vec3, Vec3) {
    let knee = add(hip, times([0.0, -swing.cos(), swing.sin()], upper));
    let foot = add(knee, times([0.0, -(swing - fold).cos(), (swing - fold).sin()], lower));
    (knee, foot)
}

/// `x` within `-most..=most`.
pub fn clamp(x: f64, most: f64) -> f64 {
    (-most).max(most.min(x))
}

/// Each bone, through `tilt` (the whole figure leaning), into `out` as float32.
pub fn write(bones: &[M4], tilt: &M4, out: &mut [f32]) {
    for (bone, chunk) in bones.iter().zip(out.as_chunks_mut::<16>().0) {
        for (o, v) in chunk.iter_mut().zip(mul(tilt, bone)) {
            *o = v as f32;
        }
    }
}

/// The figures there are, each with its own skeleton and way of moving.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Rig {
    Skier,
    Snowboarder,
    Cyclist(super::cyclist::Kind),
    Runner,
    Rider(super::horse::Kind),
}

/// A posable figure: its mesh, how many bones, and its height at a middling pose (in scaled model
/// units, for the smallest it is drawn on screen).
#[derive(Clone, Debug)]
pub struct Figure {
    pub mesh: Mesh,
    pub bones: usize,
    pub height: f64,
    pub(crate) rig: Rig,
}

impl Figure {
    pub(crate) fn new(mesh: Mesh, bones: usize, rig: Rig, head_bone: usize) -> Figure {
        let mut figure = Figure { mesh, bones, height: 0.0, rig };
        figure.height = figure.height_of(head_bone, HEAD_TOP);
        figure
    }

    /// Each bone's matrix at `pose`, 16 floats a bone, column-major, into `out`.
    pub fn pose(&self, pose: &FigurePose, out: &mut [f32]) {
        assert!(out.len() >= self.bones * 16, "room for every bone");
        match self.rig {
            Rig::Skier => super::skier::pose(pose, out),
            Rig::Snowboarder => super::snowboarder::pose(pose, out),
            Rig::Cyclist(kind) => super::cyclist::pose(&kind, pose, out),
            Rig::Runner => super::runner::pose(pose, out),
            Rig::Rider(kind) => super::horse::pose(&kind, pose, out),
        }
    }

    /// The bones at `pose`.
    pub fn posed(&self, pose: &FigurePose) -> Vec<f32> {
        let mut out = vec![0.0; self.bones * 16];
        self.pose(pose, &mut out);
        out
    }

    /// The height at a middling pose, from the top of its head bone (`top` model units above the neck).
    fn height_of(&self, head_bone: usize, top: f64) -> f64 {
        let bones = self.posed(&FigurePose { crouch: 0.5, ..FigurePose::default() });
        let h = &bones.as_chunks::<16>().0[head_bone];
        (f64::from(h[13]) + f64::from(h[5]) * top) * look().skier_mesh.scale
    }
}
