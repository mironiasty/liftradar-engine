//! The solid shapes every model is built from (boxes with rounded edges, shapes turned on a lathe,
//! rods, balls, pipes, wheels, prisms), and how they are written into a mesh: each vertex its
//! position, normal, palette index and the way its outline is pushed out. A port of `shapes()` and
//! its emitter in the engine's old liftModel.ts, operation for operation; the meshes come out the
//! same to the last bit wherever the platform's `sin` and `cos` agree with JavaScript's.

use crate::look::model_palette;
use crate::math::{Vec3, js_round};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::f64::consts::PI;
use std::sync::LazyLock;

/// A position and its normal.
pub type Corner = (Vec3, Vec3);
/// A color, by its name in the palette (look::model_palette).
pub type Color = &'static str;

/// Floats per vertex: position + stretch, normal + bone, palette index + 0 + 0 + tint, outline direction + 0.
/// Where each one is, by name, is in `slot`.
pub const MESH_FLOATS: usize = 16;

/// Where each of a vertex's MESH_FLOATS floats is.
pub mod slot {
    use std::ops::Range;

    pub const POSITION: Range<usize> = 0..3;
    /// 1 where the vertex moves down with an instance's stretch.
    pub const STRETCH: usize = 3;
    pub const NORMAL: Range<usize> = 4..7;
    /// The rigid part it moves with, on a figure.
    pub const BONE: usize = 7;
    /// Its color's index in look::model_palette.
    pub const PALETTE: usize = 8;
    /// 1 where an instance's own color replaces the palette's: a figure's jacket, a station's status.
    pub const TINT: usize = 11;
    /// Which way, and how far, the outline pushes it out.
    pub const OUTLINE: Range<usize> = 12..15;
    /// Always 0, to keep the layout in fours.
    pub const UNUSED: [usize; 3] = [9, 10, 15];
}

/// Triangles, three vertices each, MESH_FLOATS floats a vertex.
#[derive(Clone, Debug, PartialEq)]
pub struct Mesh {
    pub data: Vec<f32>,
}

impl Mesh {
    /// How many vertices.
    pub fn count(&self) -> usize {
        self.data.len() / MESH_FLOATS
    }
}

pub fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn times(a: Vec3, k: f64) -> Vec3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
pub fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// JavaScript's Math.hypot as V8 computes it: scaled by the largest, summed with Kahan's
/// compensation, so it is the same to the bit.
pub fn hypot(values: &[f64]) -> f64 {
    if values.iter().any(|v| v.is_infinite()) {
        return f64::INFINITY;
    }
    if values.iter().any(|v| v.is_nan()) {
        return f64::NAN;
    }
    let max = values.iter().fold(0.0_f64, |max, v| if v.abs() > max { v.abs() } else { max });
    if max == 0.0 {
        return 0.0;
    }
    let (mut sum, mut compensation) = (0.0, 0.0);
    for v in values {
        let n = v.abs() / max;
        let summand = n * n - compensation;
        let preliminary = sum + summand;
        compensation = (preliminary - sum) - summand;
        sum = preliminary;
    }
    sum.sqrt() * max
}

pub fn length(a: Vec3) -> f64 {
    hypot(&a)
}

/// `a` made one long; nothing (or NaN) stays as it is.
pub fn unit(a: Vec3) -> Vec3 {
    let l = length(a);
    times(a, 1.0 / if l == 0.0 || l.is_nan() { 1.0 } else { l })
}

static PALETTE_INDEX: LazyLock<HashMap<&'static str, usize>> =
    LazyLock::new(|| model_palette().iter().enumerate().map(|(i, (name, _))| (name.as_str(), i)).collect());

fn palette_index(color: Color) -> usize {
    *PALETTE_INDEX.get(color).unwrap_or_else(|| panic!("no model color is called {color}"))
}

thread_local! {
    /// Whether models are being built for far away (see `far`).
    static FAR: Cell<bool> = const { Cell::new(false) };
}

/// Builds models with less detail, for when they're only a few pixels on screen: boxes without
/// rounded edges, round things with about half the sides. Their size, colors and outline don't
/// change, so the far model can stand in for the near one where it's small.
pub fn far<T>(build: impl FnOnce() -> T) -> T {
    let was = FAR.with(|far| far.replace(true));
    let built = build();
    FAR.with(|far| far.set(was));
    built
}

fn is_far() -> bool {
    FAR.with(Cell::get)
}

/// Sides of a round shape drawn with `sides` near: about half far away, and never fewer than five.
fn sides_for(sides: usize) -> usize {
    if is_far() { sides.div_ceil(2).max(5).min(sides) } else { sides }
}

/// Where shapes go: the mesh's floats, and what each vertex is told besides its shape.
struct Sink {
    floats: Vec<f32>,
    /// Vertices below this move down with an instance's stretch.
    stretch_below: f64,
    /// The outline's width, times the usual.
    ink: f64,
    /// The rigid part a vertex moves with.
    bone: f64,
    /// 1 where an instance's own color replaces the palette's: a figure's jacket, a station's status.
    tint: f64,
}

impl Sink {
    /// The outline pushes a shape out along the normals, averaged where corners meet, so it stays
    /// closed; it is thinner on thin parts, so it doesn't drown them.
    fn emit(&mut self, corners: &[Corner], color: Color, thickness: f64) {
        let width = self.ink * (thickness / 1.3).clamp(0.4, 1.0);
        // Corners within a thousandth of a unit are one.
        let key = |p: Vec3| p.map(|v| js_round(v * 1000.0) as i64);
        let mut summed: HashMap<[i64; 3], Vec3> = HashMap::new();
        for &(p, n) in corners {
            let sum = summed.entry(key(p)).or_insert([0.0; 3]);
            *sum = add(*sum, n);
        }
        let index = palette_index(color) as f32;
        for &(p, n) in corners {
            let out = times(unit(summed[&key(p)]), width);
            let stretch = if p[1] < self.stretch_below { 1.0 } else { 0.0 };
            // In `slot` order.
            #[rustfmt::skip]
            self.floats.extend_from_slice(&[
                p[0] as f32, p[1] as f32, p[2] as f32, stretch,
                n[0] as f32, n[1] as f32, n[2] as f32, self.bone as f32,
                index, 0.0, 0.0, self.tint as f32,
                out[0] as f32, out[1] as f32, out[2] as f32, 0.0,
            ]);
        }
    }
}

/// How shapes are moved before they are written.
#[derive(Clone, Copy, Debug)]
enum Place {
    AsDrawn,
    /// Turned `yaw` about the vertical (as cos, sin), moved by `offset`, then tipped `roll` about x.
    Turned {
        c: f64,
        s: f64,
        cr: f64,
        sr: f64,
        offset: Vec3,
    },
    /// Moved by `offset`, then brought down `scale` times about `pivot`: a rider, drawn at the chair's scale.
    Scaled {
        offset: Vec3,
        pivot: Vec3,
        scale: f64,
    },
}

/// The shapes, drawn into one mesh.
#[derive(Clone, Copy)]
pub struct Shapes<'a> {
    sink: &'a RefCell<Sink>,
    place: Place,
}

/// `[radius, along]` pairs, up the outside of a shape turned on a lathe.
pub type Profile<'p> = &'p [[f64; 2]];

impl<'a> Shapes<'a> {
    /// From here on, whether an instance's own colour replaces the palette's (a lift station's canopy,
    /// in its lift's status), as a figure's tinted parts take its jacket.
    pub fn tint(self, on: bool) {
        self.sink.borrow_mut().tint = if on { 1.0 } else { 0.0 };
    }

    /// Shapes turned `yaw` radians about the vertical, then moved by `offset`, then tipped `roll`
    /// radians about the x axis (for the windmill's sails).
    pub fn turned(self, yaw: f64, offset: Vec3, roll: f64) -> Shapes<'a> {
        assert!(matches!(self.place, Place::AsDrawn), "shapes are placed once");
        let place = Place::Turned { c: yaw.cos(), s: yaw.sin(), cr: roll.cos(), sr: roll.sin(), offset };
        Shapes { sink: self.sink, place }
    }

    /// Shapes moved by `offset`, then brought down `scale` times about `pivot`.
    pub(crate) fn scaled(self, offset: Vec3, pivot: Vec3, scale: f64) -> Shapes<'a> {
        assert!(matches!(self.place, Place::AsDrawn), "shapes are placed once");
        Shapes { sink: self.sink, place: Place::Scaled { offset, pivot, scale } }
    }

    fn emit(&self, mut corners: Vec<Corner>, color: Color, thickness: f64) {
        let thickness = match self.place {
            Place::AsDrawn => thickness,
            Place::Turned { c, s, cr, sr, offset } => {
                let turn = |[x, y, z]: Vec3| -> Vec3 {
                    let (tx, tz) = (x * c + z * s, z * c - x * s);
                    [tx, y * cr - tz * sr, y * sr + tz * cr]
                };
                for (p, n) in &mut corners {
                    *p = add(turn(*p), offset);
                    *n = turn(*n);
                }
                thickness
            }
            Place::Scaled { offset, pivot, scale } => {
                for (p, _) in &mut corners {
                    *p = add(pivot, times(sub(add(*p, offset), pivot), scale));
                }
                thickness * scale
            }
        };
        self.sink.borrow_mut().emit(&corners, color, thickness);
    }

    /// A box between two opposite corners, its edges rounded by `corner`.
    pub fn bx(&self, a: Vec3, b: Vec3, color: Color, corner: f64) {
        self.bx_tilt(a, b, color, corner, 0.0);
    }

    /// A box between two opposite corners, its edges rounded by `corner`, leaning back by `tilt` radians.
    pub fn bx_tilt(&self, a: Vec3, b: Vec3, color: Color, corner: f64, tilt: f64) {
        let lo: Vec3 = std::array::from_fn(|i| a[i].min(b[i]));
        let hi: Vec3 = std::array::from_fn(|i| a[i].max(b[i]));
        let half = |i: usize| (hi[i] - lo[i]) / 2.0;
        let r = corner.min(half(0)).min(half(1)).min(half(2)).max(0.01);
        // Far away a face is one quad, its corners where the rounded box's are, lit flat.
        let far = is_far();
        let stops = |i: usize| if far { vec![lo[i], hi[i]] } else { vec![lo[i], lo[i] + r, hi[i] - r, hi[i]] };
        let pieces = if far { 1 } else { 3 };
        let (c, s) = (tilt.cos(), tilt.sin());
        let mid: Vec3 = std::array::from_fn(|i| (lo[i] + hi[i]) / 2.0);
        let lean = |[x, y, z]: Vec3| -> Vec3 { [x, y * c + z * s, z * c - y * s] };
        let point = |q: Vec3| -> Corner {
            let inner: Vec3 = std::array::from_fn(|i| (hi[i] - r).min((lo[i] + r).max(q[i])));
            let n = unit(sub(q, inner));
            (add(mid, lean(sub(add(inner, times(n, r)), mid))), lean(n))
        };
        let mut out = Vec::with_capacity(324);
        for axis in 0..3 {
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            for face in [lo[axis], hi[axis]] {
                let at = |i: usize, j: usize| {
                    let mut q = [0.0; 3];
                    q[axis] = face;
                    q[u] = stops(u)[i];
                    q[v] = stops(v)[j];
                    let (p, n) = point(q);
                    if far {
                        let mut flat = [0.0; 3];
                        flat[axis] = if face == hi[axis] { 1.0 } else { -1.0 };
                        (p, lean(flat))
                    } else {
                        (p, n)
                    }
                };
                for i in 0..pieces {
                    for j in 0..pieces {
                        if face == hi[axis] {
                            quad(&mut out, at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
                        } else {
                            quad(&mut out, at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j));
                        }
                    }
                }
            }
        }
        self.emit(out, color, half(0).min(half(1)).min(half(2)));
    }

    /// A shape turned round the line from `from` along `axis`, with flat pieces.
    pub fn lathe(&self, from: Vec3, axis: Vec3, profile: Profile, color: Color, sides: usize) {
        self.turn(from, axis, profile, color, sides, false);
    }

    /// A shape turned round the line from `from` along `axis`, the normals blended between its pieces.
    pub fn lathe_smooth(&self, from: Vec3, axis: Vec3, profile: Profile, color: Color, sides: usize) {
        self.turn(from, axis, profile, color, sides, true);
    }

    /// `profile` goes up the outside, so it starts at the bottom.
    fn turn(&self, from: Vec3, axis: Vec3, profile: Profile, color: Color, sides: usize, smooth: bool) {
        let sides = sides_for(sides);
        let w = unit(axis);
        let u = unit(cross(if w[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] }, w));
        let v = cross(w, u);
        let pieces: Vec<[f64; 2]> = profile
            .windows(2)
            .map(|pair| {
                let (dr, da) = (pair[1][0] - pair[0][0], pair[1][1] - pair[0][1]);
                let l = hypot(&[dr, da]);
                let l = if l == 0.0 { 1.0 } else { l };
                [da / l, -dr / l]
            })
            .collect();
        let mut out = Vec::with_capacity(pieces.len() * sides * 6);
        for i in 0..pieces.len() {
            let blended = |k: usize| -> [f64; 2] {
                let near: &[[f64; 2]] = if smooth { &[pieces[k.saturating_sub(1)], pieces[k.min(pieces.len() - 1)]] } else { &[pieces[i]] };
                [near.iter().fold(0.0, |sum, n| sum + n[0]), near.iter().fold(0.0, |sum, n| sum + n[1])]
            };
            let at = |k: usize, side: usize| -> Corner {
                let angle = (2.0 * PI * side as f64) / sides as f64;
                let round = add(times(u, angle.cos()), times(v, angle.sin()));
                let [nr, na] = blended(k);
                (add(add(from, times(round, profile[k][0])), times(w, profile[k][1])), unit(add(times(round, nr), times(w, na))))
            };
            for j in 0..sides {
                quad(&mut out, at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j));
            }
        }
        self.emit(out, color, profile.iter().fold(f64::NEG_INFINITY, |max, p| max.max(p[0])));
    }

    /// A round bar from a to b, ten-sided.
    pub fn rod(&self, a: Vec3, b: Vec3, r: f64, color: Color) {
        self.rod_n(a, b, r, color, r, 10);
    }

    /// A round bar from a to b, thinning from radius ra to rb, ten-sided.
    pub fn rod_to(&self, a: Vec3, b: Vec3, ra: f64, color: Color, rb: f64) {
        self.rod_n(a, b, ra, color, rb, 10);
    }

    /// A round bar from a to b, thinning from radius ra to rb, with `sides` sides.
    pub fn rod_n(&self, a: Vec3, b: Vec3, ra: f64, color: Color, rb: f64, sides: usize) {
        let l = length(sub(b, a));
        self.lathe(a, sub(b, a), &[[0.0, 0.0], [ra, 0.0], [rb, l], [0.0, l]], color, sides);
    }

    /// A ball, twelve-sided.
    pub fn ball(&self, at: Vec3, r: f64, color: Color) {
        self.ball_n(at, r, color, PI, 12);
    }

    /// A ball, or its top down to `top` radians from the pole, with `sides` sides.
    pub fn ball_n(&self, at: Vec3, r: f64, color: Color, top: f64, sides: usize) {
        let steps: usize = if is_far() { 4 } else { 8 };
        let profile: Vec<[f64; 2]> = (0..=steps)
            .map(|i| {
                let a = (top * (steps - i) as f64) / steps as f64;
                [r * a.sin(), r * a.cos()]
            })
            .collect();
        self.lathe_smooth(at, [0.0, 1.0, 0.0], &profile, color, sides);
    }

    /// Round bars through the points, with a joint at each bend.
    pub fn pipe(&self, points: &[Vec3], r: f64, color: Color) {
        for pair in points.windows(2) {
            self.rod(pair[0], pair[1], r, color);
        }
        for &p in &points[1..points.len() - 1] {
            self.ball(p, r, color);
        }
    }

    /// A wheel on the axle `axis` through `at`, with a groove in its rim for the cable.
    pub fn wheel(&self, at: Vec3, axis: Vec3, r: f64, half: f64, color: Color) {
        self.lathe(at, axis, &[[0.0, -half], [r, -half], [r * 0.82, 0.0], [r, half], [0.0, half]], color, 14);
    }

    /// A convex outline of [x, y] pairs, counter-clockwise, stretched from z0 to z1.
    pub fn prism(&self, outline: &[[f64; 2]], z0: f64, z1: f64, color: Color) {
        let ring = |z: f64| -> Vec<Vec3> { outline.iter().map(|&[x, y]| [x, y, z]).collect() };
        let (back, front) = (ring(z0), ring(z1));
        let mut out = Vec::new();
        for i in 0..outline.len() {
            let j = (i + 1) % outline.len();
            let n = unit(cross(sub(back[j], back[i]), [0.0, 0.0, 1.0]));
            quad(&mut out, (back[i], n), (back[j], n), (front[j], n), (front[i], n));
        }
        for i in 1..outline.len() - 1 {
            let (f, b) = ([0.0, 0.0, 1.0], [0.0, 0.0, -1.0]);
            out.extend([(front[0], f), (front[i], f), (front[i + 1], f)]);
            out.extend([(back[0], b), (back[i + 1], b), (back[i], b)]);
        }
        self.emit(out, color, 2.0);
    }
}

fn quad(out: &mut Vec<Corner>, a: Corner, b: Corner, c: Corner, d: Corner) {
    out.extend([a, b, c, a, c, d]);
}

/// A model's shapes in a mesh. Vertices below `stretch_below` move down with an instance's stretch;
/// the outline is `ink` times as wide as usual.
pub fn build_with(stretch_below: f64, ink: f64, draw: impl FnOnce(Shapes)) -> Mesh {
    let sink = RefCell::new(Sink { floats: Vec::new(), stretch_below, ink, bone: 0.0, tint: 0.0 });
    draw(Shapes { sink: &sink, place: Place::AsDrawn });
    Mesh { data: sink.into_inner().floats }
}

/// A model's shapes in a mesh.
pub fn build(draw: impl FnOnce(Shapes)) -> Mesh {
    build_with(f64::NEG_INFINITY, 1.0, draw)
}

/// One rigid part of a posable model, drawn in its bone's own frame with the joint at the origin.
pub struct Part<'d> {
    pub bone: usize,
    /// Where the figure's own color (its jacket) replaces the palette's.
    pub tint: bool,
    pub draw: Box<dyn Fn(Shapes) + 'd>,
}

impl<'d> Part<'d> {
    pub fn new(bone: usize, draw: impl Fn(Shapes) + 'd) -> Self {
        Part { bone, tint: false, draw: Box::new(draw) }
    }
    pub fn tinted(bone: usize, draw: impl Fn(Shapes) + 'd) -> Self {
        Part { bone, tint: true, draw: Box::new(draw) }
    }
}

/// A posable model: each part with its bone.
pub fn build_parts(parts: &[Part]) -> Mesh {
    let sink = RefCell::new(Sink { floats: Vec::new(), stretch_below: f64::NEG_INFINITY, ink: 1.0, bone: 0.0, tint: 0.0 });
    for part in parts {
        {
            let mut sink = sink.borrow_mut();
            sink.bone = part.bone as f64;
            sink.tint = if part.tint { 1.0 } else { 0.0 };
        }
        (part.draw)(Shapes { sink: &sink, place: Place::AsDrawn });
    }
    Mesh { data: sink.into_inner().floats }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hypot_is_javascripts() {
        assert_eq!(hypot(&[3.0, 4.0]), 5.0);
        assert_eq!(hypot(&[0.0, -0.0, 0.0]), 0.0);
        assert!(hypot(&[1.0, f64::NAN]).is_nan());
    }

    #[test]
    fn a_box_is_closed() {
        let mesh = build(|s| s.bx([0.0, 0.0, 0.0], [2.0, 3.0, 4.0], "wall", 0.5));
        assert_eq!(mesh.count(), 6 * 9 * 6);
    }

    #[test]
    fn far_away_a_box_is_a_quad_a_face() {
        let mesh = far(|| build(|s| s.bx([0.0, 0.0, 0.0], [2.0, 3.0, 4.0], "wall", 0.5)));
        assert_eq!(mesh.count(), 6 * 6);
        // And the detail comes back after.
        assert_eq!(build(|s| s.bx([0.0, 0.0, 0.0], [2.0, 3.0, 4.0], "wall", 0.5)).count(), 6 * 9 * 6);
    }

    #[test]
    fn far_away_round_things_have_about_half_the_sides() {
        assert_eq!(sides_for(10), 10);
        far(|| {
            assert_eq!(sides_for(12), 6);
            assert_eq!(sides_for(10), 5);
            assert_eq!(sides_for(8), 5);
            assert_eq!(sides_for(4), 4);
        });
    }
}
