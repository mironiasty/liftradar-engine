//! The 3D lift, and solid trees and houses, built from solid shapes. Coordinates are model units:
//! one is a pixel of the wide view, like every cartoon size, with x to the model's right, y up, z
//! forward (the way it travels). Shapes are closed and may overlap. Ported from the engine's liftModel.ts.

use super::parts::{Dress, MODERN, TORSO, head, hips, torso};
use super::shapes::{Color, Mesh, Shapes, V3, add, build, build_with, times, unit};
use crate::look::look;
use std::f64::consts::PI;

fn cable_height() -> f64 {
    look().lift3d.cable_height
}
fn cable_gap() -> f64 {
    look().lift3d.cable_gap
}

/// The top of the seat, below the cable.
pub const SEAT_Y: f64 = -17.0;
/// The middle of a place on the bench.
pub const SEAT_X: f64 = 2.9;
/// The rider is the same person as the skier on the slope.
fn rider_scale() -> f64 {
    look().skier_mesh.scale
}

/// A chair, with its grip on the cable at the origin: a two-seat bench on a hanger that passes behind it.
pub fn draw_chair(s: Shapes) {
    s.bx([-1.1, -1.4, -2.6], [1.1, 1.5, 2.6], "wheel", 0.6);
    s.pipe(
        &[[0.0, -1.0, 0.0], [0.0, -4.0, -1.2], [0.0, -8.0, -5.0], [0.0, -15.5, -5.4], [0.0, -19.4, -3.4], [0.0, -19.4, 0.6]],
        0.7,
        "steel",
    );
    // Bench and backrest, each place its own cushion.
    s.bx([-5.6, SEAT_Y - 1.6, -3.2], [5.6, SEAT_Y - 0.7, 3.2], "steel", 0.4);
    for side in [-1.0, 1.0] {
        s.bx([side * 0.2, SEAT_Y - 1.0, -3.2], [side * 5.4, SEAT_Y, 3.6], "seat", 0.7);
        s.bx_tilt([side * 0.2, SEAT_Y, -4.2], [side * 5.4, SEAT_Y + 6.0, -3.0], "seat", 0.6, 0.12);
        // The safety bar is down, with the footrest hanging from it.
        s.pipe(&[[side * 5.8, SEAT_Y + 2.4, -3.4], [side * 5.8, SEAT_Y + 3.2, 3.4], [0.0, SEAT_Y + 3.2, 3.4]], 0.42, "steel");
        s.pipe(&[[0.0, SEAT_Y - 4.6, 3.8], [side * 4.6, SEAT_Y - 4.6, 3.8]], 0.42, "steel");
        s.ball([side * 5.8, SEAT_Y + 2.4, -3.4], 0.7, "wheel");
    }
    s.rod([0.0, SEAT_Y + 3.2, 3.4], [0.0, SEAT_Y - 4.6, 3.8], 0.42, "steel");
}

/// How a rider rides: sitting on a chair, sitting in a cabin, or standing on the snow at a T-bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seat {
    Chair,
    Cabin,
    Standing,
}

/// You, sitting on the right of the seat, drawn with `at(offset)`: shapes moved by `offset` and
/// brought down to the rider's scale. The body is the skier's (parts.rs), in `dress`. On a chair the
/// skis are on and the hands on the bar; in a cabin the skis are in the rack and the hands on the knees.
fn draw_rider<'a>(at: &dyn Fn(V3) -> Shapes<'a>, seat: Seat, c: &Dress) {
    let x = SEAT_X;
    let hip = SEAT_Y + 1.6;
    let s = at([0.0, 0.0, 0.0]);
    for side in [-1.0, 1.0] {
        let leg = x + side * 1.6;
        s.pipe(&[[leg, hip, -1.4], [leg, hip + 0.2, 3.4], [leg, hip - 6.0, 4.1]], 1.35, c.leg);
        s.bx([leg - 1.3, hip - 8.4, 2.6], [leg + 1.3, hip - 6.2, 6.8], c.boot, 0.9);
        let shoulder: V3 = [x + side * 2.7, hip + 5.0, -1.6];
        if seat == Seat::Chair {
            s.bx([leg - 0.65, hip - 9.0, -4.0], [leg + 0.65, hip - 8.4, 12.0], c.ski, 0.25);
            s.rod_n([leg, hip - 8.7, 12.0], [leg, hip - 7.7, 14.0], 0.55, c.ski, 0.3, 6);
            // A hand on the bar.
            let arm = x + side * 3.2;
            s.pipe(&[shoulder, [arm, shoulder[1] - 2.6, 0.8], [arm, hip + 3.4, 4.3]], 1.0, "torso");
            s.ball([arm, hip + 3.3, 4.6], 1.15, c.glove);
        } else {
            // A hand on each knee.
            let hand: V3 = [x + side * 1.8, hip + 1.7, 2.8];
            s.pipe(&[shoulder, [x + side * 3.4, hip + 2.4, 0.0], hand], 1.0, "torso");
            s.ball(hand, 1.15, c.glove);
        }
    }
    hips(at([x, hip, -1.6]), c.leg);
    torso(at([x, hip, -1.6]));
    head(at([x, hip + TORSO, -1.6]), c.helmet());
}

/// The T-bar: a spring box on the grip, a strap that it pays out, and a stem down to a crossbar,
/// which two skiers lean on from either side, standing on the snow. Pulled out it reaches the
/// ground, `cableHeight` below the cable; going back up empty it is wound in, high off the ground.
struct TBar {
    z: f64,
    half: f64,
    stem: f64,
    drum_y: f64,
}
const TBAR: TBar = TBar { z: -0.6, half: 6.2, stem: 8.4, drum_y: -4.4 };
/// The middle of the skier on the right of the bar.
const TBAR_X: f64 = 3.6;
/// How much strap is paid out, with you on it and empty.
pub const TBAR_RIDDEN: f64 = 4.6;
pub const TBAR_EMPTY: f64 = 0.6;
/// Vertices below this move down with an instance's stretch: the strap pays out to where the snow is.
pub const TBAR_STRETCH_BELOW: f64 = TBAR.drum_y - 3.6;

/// A T-bar's colors, part by part.
pub struct TBarColors {
    pub grip: Color,
    pub drum: Color,
    pub hub: Color,
    pub strap: Color,
    pub stem: Color,
    pub sleeve: Color,
    pub bar: Color,
    pub pad: Color,
}

/// A T-bar with `out` of its strap paid out, in the colors `c`.
pub fn draw_t_bar(s: Shapes, out: f64, c: &TBarColors) {
    let TBar { z, half, stem, drum_y: y } = TBAR;
    s.bx([-1.1, -1.4, -2.2], [1.1, 1.4, 2.2], c.grip, 0.6);
    // The spring box: a spool on an axle across the cable, the strap wound on it, held in two cheeks.
    s.rod([0.0, -1.0, 0.0], [0.0, -2.6, 0.0], 0.5, c.hub);
    s.bx([-2.3, -3.0, -0.7], [2.3, -2.2, 0.7], c.hub, 0.3);
    for side in [-1.0, 1.0] {
        s.bx([side * 1.85 - 0.25, y - 0.7, -0.7], [side * 1.85 + 0.25, -2.4, 0.7], c.hub, 0.15);
        s.ball([side * 2.15, y, 0.0], 0.55, c.hub);
    }
    s.lathe(
        [-1.6, y, 0.0],
        [1.0, 0.0, 0.0],
        &[[0.0, 0.0], [2.1, 0.0], [2.1, 0.5], [1.5, 0.5], [1.5, 2.7], [2.1, 2.7], [2.1, 3.2], [0.0, 3.2]],
        c.drum,
        14,
    );
    s.lathe([-1.1, y, 0.0], [1.0, 0.0, 0.0], &[[0.0, 0.0], [1.85, 0.0], [1.85, 2.2], [0.0, 2.2]], c.strap, 14);
    // The strap off the bottom of the spool, a shackle, then the stem with a grip on it.
    let end = y - 2.2 - out;
    let bar = end - stem;
    s.rod_n([0.0, y - 1.85, 0.0], [0.0, end, z], 0.24, c.strap, 0.24, 6);
    s.ball([0.0, end, z], 0.65, c.hub);
    s.rod_n([0.0, end, z], [0.0, bar, z], 0.5, c.stem, 0.5, 8);
    s.rod_n([0.0, end - 2.2, z], [0.0, end - 5.6, z], 0.68, c.sleeve, 0.68, 8);
    // The crossbar, padded where the skiers lean on it.
    s.rod_n([-half, bar, z], [half, bar, z], 0.55, c.bar, 0.55, 10);
    s.ball([0.0, bar, z], 0.85, c.bar);
    for side in [-1.0, 1.0] {
        s.rod_n([side * 1.3, bar, z], [side * (half - 0.4), bar, z], 0.9, c.pad, 0.9, 10);
        s.ball([side * half, bar, z], 0.75, c.pad);
    }
}

/// You, standing on the snow on the right of the T-bar, the bar behind your seat, the inner hand on
/// the stem and the outer holding both poles off the snow behind. Drawn like the sitting rider.
fn draw_standing_rider<'a>(at: &dyn Fn(V3) -> Shapes<'a>, c: &Dress) {
    let x = TBAR_X;
    let g = -cable_height();
    let z = 3.0;
    let hip = g + 12.0;
    let s = at([0.0, 0.0, 0.0]);
    for side in [-1.0, 1.0] {
        let leg = x + side * 1.7;
        s.pipe(&[[leg, hip, z - 0.3], [leg, g + 6.9, z + 1.5], [leg, g + 1.6, z + 0.3]], 1.4, c.leg);
        s.bx([leg - 1.3, g + 0.6, z - 2.0], [leg + 1.3, g + 3.0, z + 2.3], c.boot, 0.9);
        s.bx([leg - 0.65, g, z - 8.5], [leg + 0.65, g + 0.6, z + 9.5], c.ski, 0.25);
        s.rod_n([leg, g + 0.3, z + 9.4], [leg, g + 1.7, z + 11.2], 0.55, c.ski, 0.3, 6);
    }
    hips(at([x, hip, z]), c.leg);
    torso(at([x, hip, z]));
    head(at([x, hip + TORSO, z]), c.helmet());
    // Where the stem is (x 0, TBAR.z) before the rider is brought down to scale about [x, g, 0].
    let on_stem: V3 = [x - x / rider_scale(), hip + 3.5, TBAR.z / rider_scale()];
    s.pipe(&[[x - 2.7, hip + 5.0, z], [x - 3.6, hip + 2.8, z - 1.4], on_stem], 1.0, "torso");
    s.ball(on_stem, 1.15, c.glove);
    let hand: V3 = [x + 3.8, hip - 0.8, z + 1.4];
    s.pipe(&[[x + 2.7, hip + 5.0, z], [x + 3.7, hip + 1.8, z - 0.2], hand], 1.0, "torso");
    s.ball(hand, 1.15, c.glove);
    let back = unit([0.15, -0.6, -0.78]);
    for dx in [-0.35, 0.35] {
        let grip = add(hand, [dx, 1.2, 0.0]);
        let tip = add(grip, times(back, look().skier_mesh.pole_length));
        s.rod(grip, tip, 0.42, c.pole);
        s.rod_n(add(tip, times(back, -1.6)), add(tip, times(back, -1.3)), 1.0, c.basket, 1.0, 8);
    }
}

/// One mesh with a carrier and you on it, so the rider's outline doesn't cross the seat. A carrier
/// has its grip on the cable at the origin and a seat whose top is SEAT_Y, with room at SEAT_X; a
/// T-bar (`Standing`) has its bar where TBAR puts it, with the snow `cableHeight` below the cable.
pub fn build_ridden(draw_carrier: impl FnOnce(Shapes), seat: Seat, dress: &Dress, stretch_below: f64) -> Mesh {
    build_with(stretch_below, 1.0, |s| {
        draw_carrier(s);
        // The rider is drawn at chair scale, and brought down to the size of the skier on the slope.
        let pivot: V3 = if seat == Seat::Standing { [TBAR_X, -cable_height(), 0.0] } else { [SEAT_X, SEAT_Y, -1.5] };
        let at = |offset: V3| s.scaled(offset, pivot, rider_scale());
        if seat == Seat::Standing { draw_standing_rider(&at, dress) } else { draw_rider(&at, seat, dress) }
    })
}

/// The gondola: a cabin for the ride up sitting down, skis in the rack outside. Its grip is on the
/// cable at the origin, like the chair's, and its bench top at SEAT_Y. Low walls with open windows
/// at the sides, so you show inside, and glass at the front and back.
pub struct Cabin {
    pub half: f64,
    pub depth: f64,
    pub floor: f64,
    pub sill: f64,
    pub roof: f64,
}
pub const CABIN: Cabin = Cabin { half: 5.8, depth: 6.0, floor: -21.4, sill: -15.6, roof: -6.6 };

fn draw_gondola(s: Shapes, skis: bool) {
    let Cabin { half: w, depth: d, floor, sill, roof } = CABIN;
    s.bx([-1.1, -1.4, -2.6], [1.1, 1.5, 2.6], "wheel", 0.6);
    // The hanger: a bar down from the grip onto a yoke along the roof.
    s.rod([0.0, -1.0, 0.0], [0.0, roof + 2.0, 0.0], 0.75, "steel");
    s.ball([0.0, roof + 2.0, 0.0], 0.9, "steel");
    s.bx([-1.4, roof + 1.1, -3.6], [1.4, roof + 1.9, 3.6], "steel", 0.35);
    // The roof, round-edged, and the body under the windows, with a cream band and a dark skirt.
    s.bx([-w - 0.3, roof - 0.5, -d - 0.3], [w + 0.3, roof + 1.2, d + 0.3], "cabin", 1.2);
    s.bx([-w, floor - 1.6, -d], [w, sill, d], "cabin", 1.4);
    s.bx([-w - 0.15, sill - 2.4, -d - 0.15], [w + 0.15, sill - 1.4, d + 0.15], "wall", 0.4);
    s.bx([-w + 0.8, floor - 2.4, -d + 0.8], [w - 0.8, floor - 1.2, d - 0.8], "wheel", 0.5);
    // Pillars at the corners and down the middle of the front and back, with glass either side.
    for x in [-w + 0.6, w - 0.6] {
        for z in [-d + 0.6, d - 0.6] {
            s.bx([x - 0.6, sill - 0.5, z - 0.6], [x + 0.6, roof, z + 0.6], "cabin", 0.4);
        }
    }
    for z in [-d + 0.4, d - 0.4] {
        s.bx([-0.5, sill - 0.5, z - 0.4], [0.5, roof, z + 0.4], "cabin", 0.3);
        s.bx([-w + 1.2, sill, z - 0.15], [w - 1.2, roof - 0.2, z + 0.15], "glass", 0.1);
        for side in [-1.0, 1.0] {
            s.bx([side * 2.2 - 0.25, sill + 3.4, z - 0.3], [side * 2.2 + 0.25, roof - 1.2, z + 0.3], "snow", 0.15); // a gleam
        }
    }
    // The doors on the right, sliding apart, and a handle.
    for z in [-2.6, 0.0, 2.6] {
        s.bx([w - 0.1, floor - 1.0, z - 0.12], [w + 0.2, sill - 2.6, z + 0.12], "wheel", 0.08);
    }
    s.ball([w + 0.2, floor + 3.2, -0.8], 0.35, "wheel");
    // Two benches, facing each other.
    for side in [-1.0, 1.0] {
        let (z0, z1) = if side < 0.0 { (-d + 0.6, -1.2) } else { (3.4, d - 0.6) };
        s.bx([-w + 0.6, SEAT_Y - 1.6, z0], [w - 0.6, SEAT_Y, z1], "seat", 0.6);
        s.bx([-w + 0.6, SEAT_Y, side * (d - 0.6)], [w - 0.6, SEAT_Y + 5.0, side * (d - 1.6)], "seat", 0.6);
    }
    // The ski rack on the back, and your skis in it, standing on their tails.
    for y in [floor + 0.6, sill - 3.2] {
        s.bx([-3.8, y, -d - 1.2], [3.8, y + 0.6, -d - 0.4], "steel", 0.2);
    }
    if skis {
        for x in [1.2, 2.5] {
            s.bx([x - 0.42, floor - 0.6, -d - 1.6], [x + 0.42, floor + 10.4, -d - 1.2], "ski", 0.15);
            s.rod_n([x, floor + 10.2, -d - 1.4], [x, floor + 11.4, -d - 2.2], 0.36, "ski", 0.2, 6);
        }
    }
}

const STEEL_T_BAR: TBarColors =
    TBarColors { grip: "wheel", drum: "tbar", hub: "steel", strap: "wheel", stem: "tbar", sleeve: "gear", bar: "tbar", pad: "gear" };

pub fn chair() -> Mesh {
    build(draw_chair)
}
pub fn ridden_chair() -> Mesh {
    build_ridden(draw_chair, Seat::Chair, &MODERN, f64::NEG_INFINITY)
}
pub fn gondola() -> Mesh {
    build(|s| draw_gondola(s, false))
}
/// A cabin with you sitting in it, as the ridden chair.
pub fn ridden_gondola() -> Mesh {
    build_ridden(|s| draw_gondola(s, true), Seat::Cabin, &MODERN, f64::NEG_INFINITY)
}
/// An empty T-bar, wound in.
pub fn t_bar() -> Mesh {
    build(|s| draw_t_bar(s, TBAR_EMPTY, &STEEL_T_BAR))
}
/// A T-bar pulled out to the snow, with you leaning on it. An instance's stretch pays out more strap.
pub fn ridden_t_bar() -> Mesh {
    build_ridden(|s| draw_t_bar(s, TBAR_RIDDEN, &STEEL_T_BAR), Seat::Standing, &MODERN, TBAR_STRETCH_BELOW)
}

/// A gondola's pylon, like the chair's but heavier: a thick column, and a long train of six wheels
/// under each cable, held from inside so the hangers pass, with a beacon on top.
pub fn gondola_pylon() -> Mesh {
    let (foot, gap) = (-cable_height(), cable_gap());
    build_with(foot + 3.5, 1.0, |s| {
        s.lathe([0.0, foot - 1.0, 0.0], [0.0, 1.0, 0.0], &[[0.0, 0.0], [6.4, 0.0], [6.4, 2.4], [4.4, 3.4], [0.0, 3.4]], "concrete", 16);
        s.rod_n([0.0, foot, 0.0], [0.0, -6.4, 0.0], 3.2, "tower", 2.3, 16);
        s.lathe([0.0, -8.4, 0.0], [0.0, 1.0, 0.0], &[[0.0, 0.0], [3.0, 0.0], [3.0, 1.2], [0.0, 1.2]], "crossarm", 16);
        s.bx([-gap + 1.6, -6.8, -2.4], [gap - 1.6, -3.6, 2.4], "crossarm", 1.0);
        s.rod_n([0.0, -3.8, 0.0], [0.0, 3.4, 0.0], 0.35, "steel", 0.35, 6);
        s.ball([0.0, 3.8, 0.0], 0.9, "crossarm");
        for side in [-1.0, 1.0] {
            let x = side * gap;
            s.rod_n([side * 1.8, -15.0, 0.0], [side * (gap - 2.4), -6.4, 0.0], 0.8, "tower", 0.7, 10);
            s.bx([side * (gap - 2.2), -5.6, -1.4], [x - side * 0.8, -2.2, 1.4], "crossarm", 0.5);
            s.bx([x - 1.2, -3.0, -9.8], [x - 0.8, -0.9, 9.8], "steel", 0.15);
            s.bx([x + 0.8, -3.0, -9.8], [x + 1.2, -0.9, 9.8], "steel", 0.15);
            for k in 0..6 {
                let z = -8.0 + f64::from(k) * 3.2;
                s.wheel([x, -1.45, z], [1.0, 0.0, 0.0], 1.45, 0.6, "wheel");
                s.ball([x, -1.45, z], 0.45, "steel");
            }
        }
    })
}

/// A T-bar's pylon: a slim pole under a crossarm, braced, with two wheels under each cable.
pub fn t_bar_pylon() -> Mesh {
    let (foot, gap) = (-cable_height(), cable_gap());
    build_with(foot + 3.5, 1.0, |s| {
        s.lathe([0.0, foot - 1.0, 0.0], [0.0, 1.0, 0.0], &[[0.0, 0.0], [3.6, 0.0], [3.6, 2.0], [2.4, 3.0], [0.0, 3.0]], "concrete", 12);
        s.rod_n([0.0, foot, 0.0], [0.0, -2.8, 0.0], 1.25, "tower", 0.95, 12);
        s.ball([0.0, -2.8, 0.0], 1.05, "tower");
        s.bx([-gap + 1.6, -4.6, -1.1], [gap - 1.6, -2.8, 1.1], "tbar", 0.6);
        for side in [-1.0, 1.0] {
            let x = side * gap;
            s.rod_n([side * 0.9, -11.5, 0.0], [side * (gap - 3.0), -4.4, 0.0], 0.45, "tower", 0.45, 8);
            s.bx([side * (gap - 1.8), -4.2, -0.9], [x - side * 0.75, -2.2, 0.9], "tbar", 0.3);
            s.bx([x - 1.1, -2.8, -3.8], [x - 0.75, -0.9, 3.8], "steel", 0.15);
            s.bx([x + 0.75, -2.8, -3.8], [x + 1.1, -0.9, 3.8], "steel", 0.15);
            for z in [-1.8, 1.8] {
                s.wheel([x, -1.5, z], [1.0, 0.0, 0.0], 1.5, 0.55, "wheel");
                s.ball([x, -1.5, z], 0.45, "steel");
            }
        }
    })
}

/// A pylon with the middle of its crossarm under the cables at the origin, `cableHeight` above the
/// ground. Its foot stretches down to any height. A beam of wheels carries each cable.
pub fn pylon() -> Mesh {
    let (foot, gap) = (-cable_height(), cable_gap());
    build_with(foot + 3.5, 1.0, |s| {
        s.lathe([0.0, foot - 1.0, 0.0], [0.0, 1.0, 0.0], &[[0.0, 0.0], [5.4, 0.0], [5.4, 2.2], [3.6, 3.2], [0.0, 3.2]], "concrete", 14);
        s.rod_n([0.0, foot, 0.0], [0.0, -4.4, 0.0], 2.5, "tower", 1.6, 14);
        s.lathe([0.0, -9.0, 0.0], [0.0, 1.0, 0.0], &[[0.0, 0.0], [2.3, 0.0], [2.3, 0.9], [0.0, 0.9]], "crossarm", 14);
        s.bx([-gap - 2.2, -5.9, -2.0], [gap + 2.2, -3.7, 2.0], "crossarm", 0.8);
        for side in [-1.0, 1.0] {
            let x = side * gap;
            s.pipe(&[[side * 1.4, -12.0, 0.0], [side * gap * 0.75, -5.4, 0.0]], 0.65, "tower");
            s.bx([x - 0.9, -3.9, -1.1], [x + 0.9, -2.4, 1.1], "wheel", 0.4);
            s.bx([x - 1.15, -2.7, -6.8], [x - 0.75, -0.9, 6.8], "steel", 0.15);
            s.bx([x + 0.75, -2.7, -6.8], [x + 1.15, -0.9, 6.8], "steel", 0.15);
            for z in [-5.0, -1.7, 1.7, 5.0] {
                s.wheel([x, -1.7, z], [1.0, 0.0, 0.0], 1.7, 0.6, "wheel");
                s.ball([x, -1.7, z], 0.5, "steel");
            }
        }
    })
}

/// A loading deck from z0 to z1, with a rail along each side.
pub fn draw_deck(s: Shapes, z0: f64, z1: f64, base: Color, top: Color, rail: Color) {
    s.bx([-15.5, -3.0, z0 - 1.0], [15.5, 0.2, z1 + 1.0], base, 1.0);
    s.bx([-14.8, 0.0, z0], [14.8, 1.4, z1], top, 0.6);
    let posts = ((z1 - z0 - 4.0) / 6.5 + 0.5).floor();
    for side in [-1.0, 1.0] {
        let mut k = 0.0;
        while k <= posts {
            let z = z0 + 2.0 + ((z1 - z0 - 4.0) * k) / posts;
            s.rod_n([side * 14.2, 1.4, z], [side * 14.2, 5.0, z], 0.35, rail, 0.35, 6);
            k += 1.0;
        }
        s.pipe(&[[side * 14.2, 5.0, z0 + 2.0], [side * 14.2, 5.0, z1 - 2.0]], 0.4, rail);
    }
}

/// A bullwheel at z, at cable height: a rim the cable runs round, on spokes.
fn draw_bullwheel(s: Shapes, z: f64) {
    let (y, r) = (cable_height(), cable_gap());
    s.lathe(
        [0.0, y, z],
        [0.0, 1.0, 0.0],
        &[[r - 1.7, -0.9], [r + 0.4, -0.9], [r + 0.1, 0.0], [r + 0.4, 0.9], [r - 1.7, 0.9], [r - 1.7, -0.9]],
        "wheel",
        28,
    );
    for k in 0..6 {
        let a = (f64::from(k) * PI) / 3.0;
        s.rod([0.0, y, z], [(r - 1.0) * a.cos(), y, z + (r - 1.0) * a.sin()], 0.55, "crossarm");
    }
    s.lathe([0.0, y - 1.8, z], [0.0, 1.0, 0.0], &[[0.0, 0.0], [2.2, 0.0], [2.2, 1.2], [1.3, 2.0], [1.3, 5.0], [0.0, 5.0]], "steel", 14);
}

/// A terminal standing on the ground at the origin, with the cables leaving along +z from the
/// bullwheel, whose axle is at the origin too. Chairs swing round under the hood, so everything
/// that holds the wheel up stands behind it, out of their way: a column, and the operator's hut.
pub fn station() -> Mesh {
    build(|s| {
        let (y, r) = (cable_height(), cable_gap());
        let hood_half = r + 2.5;
        let hood_back = -20.0;
        let hood_front = r + 3.0;
        let column = -17.0;

        draw_deck(s, -10.0, 20.0, "concrete", "deck", "tower");
        draw_bullwheel(s, 0.0);

        // The hood over it, on a column: a red roof, so it stands out from the snow, with snow on the ridge.
        s.lathe([0.0, -1.0, column], [0.0, 1.0, 0.0], &[[0.0, 0.0], [5.0, 0.0], [5.0, 2.2], [3.6, 3.2], [0.0, 3.2]], "concrete", 16);
        s.rod_n([0.0, 0.0, column], [0.0, y + 4.0, column], 3.0, "tower", 2.6, 16);
        s.bx([-hood_half + 0.6, y + 2.4, hood_back + 0.6], [hood_half - 0.6, y + 3.8, hood_front - 0.6], "wall", 0.6);
        s.bx([-hood_half, y + 3.2, hood_back], [hood_half, y + 6.0, hood_front], "roof", 1.2);
        s.prism(&[[-hood_half, y + 5.8], [hood_half, y + 5.8], [0.0, y + 9.6]], hood_back, hood_front, "roof");
        s.prism(&[[-3.4, y + 8.2], [3.4, y + 8.2], [0.0, y + 10.0]], hood_back - 0.2, hood_front + 0.2, "snow");

        // The hut behind it, under a big snow-capped roof.
        let (hut_back, hut_front) = (-33.0, -20.0);
        s.bx([-8.0, -3.0, hut_back - 1.0], [8.0, 0.2, hut_front + 1.0], "concrete", 1.0);
        s.bx([-7.0, 0.0, hut_back], [7.0, 10.5, hut_front], "wall", 0.7);
        s.bx([-2.0, 0.2, hut_back - 0.3], [2.0, 7.5, hut_back + 1.0], "deck", 0.4); // the door
        s.ball([1.2, 3.9, hut_back - 0.25], 0.35, "wheel");
        for side in [-1.0, 1.0] {
            s.bx([side * 6.7, 4.2, hut_back + 2.5], [side * 7.3, 8.0, hut_front - 2.5], "window", 0.3);
            s.bx([side * 2.8, 4.4, hut_front - 0.4], [side * 5.8, 8.0, hut_front + 0.25], "window", 0.3);
        }
        s.prism(&[[-9.4, 10.2], [9.4, 10.2], [0.0, 16.6]], hut_back - 1.6, hut_front + 1.6, "roof");
        s.prism(&[[-4.4, 13.5], [4.4, 13.5], [0.0, 17.2]], hut_back - 1.8, hut_front + 1.8, "snow");
    })
}

/// Where two lifts meet: one long roof over a bullwheel for each, with the ground at the origin, the
/// lower lift arriving from -z and the upper leaving along +z. The two columns stand beside the
/// middle, clear of the chairs going round either wheel, and the hut stands to the side.
pub fn middle_station() -> Mesh {
    build(|s| {
        let (y, gap) = (cable_height(), cable_gap());
        let half = look().lift3d.middle_gap / 2.0;
        let hood_half = gap + 2.5;
        let hood_end = half + gap + 3.0;

        draw_deck(s, -half - 12.0, half + 12.0, "concrete", "deck", "tower");
        draw_bullwheel(s, -half);
        draw_bullwheel(s, half);
        for side in [-1.0, 1.0] {
            s.lathe(
                [side * hood_half, -1.0, 0.0],
                [0.0, 1.0, 0.0],
                &[[0.0, 0.0], [3.6, 0.0], [3.6, 2.2], [2.8, 3.2], [0.0, 3.2]],
                "concrete",
                14,
            );
            s.rod_n([side * hood_half, 0.0, 0.0], [side * hood_half, y + 4.0, 0.0], 2.4, "tower", 2.0, 14);
        }
        s.bx([-hood_half + 0.6, y + 2.4, -hood_end + 0.6], [hood_half - 0.6, y + 3.8, hood_end - 0.6], "wall", 0.6);
        s.bx([-hood_half, y + 3.2, -hood_end], [hood_half, y + 6.0, hood_end], "roof", 1.2);
        s.prism(&[[-hood_half, y + 5.8], [hood_half, y + 5.8], [0.0, y + 9.6]], -hood_end, hood_end, "roof");
        s.prism(&[[-3.4, y + 8.2], [3.4, y + 8.2], [0.0, y + 10.0]], -hood_end - 0.2, hood_end + 0.2, "snow");

        // The operator's hut, beside the deck.
        s.bx([15.5, -3.0, -7.5], [29.0, 0.2, 7.5], "concrete", 1.0);
        s.bx([16.0, 0.0, -6.5], [28.0, 10.0, 6.5], "wall", 0.7);
        s.bx([15.7, 0.2, -2.0], [17.0, 7.5, 2.0], "deck", 0.4);
        s.bx([20.0, 4.2, 6.2], [25.0, 8.0, 6.8], "window", 0.3);
        s.bx([20.0, 4.2, -6.8], [25.0, 8.0, -6.2], "window", 0.3);
        s.prism(&[[14.2, 9.8], [29.8, 9.8], [22.0, 15.6]], -8.0, 8.0, "roof");
        s.prism(&[[18.6, 12.8], [25.4, 12.8], [22.0, 16.2]], -8.2, 8.2, "snow");
    })
}

/// A cable of radius `r` in `color` through the points, which go round in a closed loop. It has no outline.
pub fn cable_loop(points: &[V3], color: Color, r: f64) -> Mesh {
    build_with(f64::NEG_INFINITY, 0.0, |s| {
        for (i, &p) in points.iter().enumerate() {
            s.rod_n(p, points[(i + 1) % points.len()], r, color, r, 6);
        }
    })
}

/// Trees and houses, solid, in place of the flat ones: the same shapes, so the two can be compared.
/// Each is PROP_SIZE units tall with its foot at the origin; an instance's size scales it. The foot
/// goes a little into the ground, so a prop on a slope doesn't float on its low side.
pub const PROP_SIZE: f64 = 12.0;
pub(crate) const SINK: f64 = 2.5;

/// A pine, as the flat one is drawn: a trunk under three tiers, snow on the top two if `snowy`.
fn draw_pine(s: Shapes, snowy: bool) {
    let size = PROP_SIZE;
    let w = size * 0.34;
    let sides = 8;
    s.rod_n([0.0, -SINK, 0.0], [0.0, size * 0.24, 0.0], size * 0.05, "trunk", size * 0.05, 6);
    // Each tier's top and height, as parts of the size, and half its width.
    let tiers: [(f64, f64, f64, Color); 3] = [(0.66, 0.52, w, "pineShade"), (0.84, 0.42, w * 0.78, "pine"), (1.0, 0.34, w * 0.56, "pine")];
    for (top, height, half, color) in tiers {
        let (bottom, peak) = ((top - height) * size, top * size);
        s.lathe([0.0, bottom, 0.0], [0.0, 1.0, 0.0], &[[0.0, 0.0], [half, 0.0], [0.0, peak - bottom]], color, sides);
    }
    if !snowy {
        return;
    }
    // A cap on each of the top two tiers, a little wider than the tier where it sits.
    for ((top, height, half, _), from) in [(tiers[2], 0.84), (tiers[1], 0.56)] {
        let (peak, bottom) = (top * size, (top - height) * size);
        let y = from * size;
        let r = ((half * (peak - y)) / (peak - bottom)) * 1.06;
        s.lathe([0.0, y, 0.0], [0.0, 1.0, 0.0], &[[0.0, 0.0], [r, 0.0], [0.0, peak - y + 0.25]], "snow", sides);
    }
}

/// A house, as the flat one is drawn: white walls, a window and a door at the front, a pitched roof.
fn draw_house(s: Shapes, roof: Color) {
    let size = PROP_SIZE;
    let w = size * 0.36;
    let depth = size * 0.3;
    let wall = size * 0.48;
    s.bx([-w, -SINK, -depth], [w, wall, depth], "wall", size * 0.03);
    s.bx([-w * 0.35 - size * 0.08, size * 0.17, depth - 0.3], [-w * 0.35 + size * 0.08, size * 0.35, depth + 0.3], "window", 0.2);
    s.bx([w * 0.42 - size * 0.08, 0.0, depth - 0.3], [w * 0.42 + size * 0.08, size * 0.3, depth + 0.3], "deck", 0.2);
    // The roof: its ridge runs front to back, so the front shows the gable, as the flat house does.
    s.prism(&[[-w * 1.4, wall - 0.4], [w * 1.4, wall - 0.4], [0.0, size * 0.92]], -depth - 0.8, depth + 0.8, roof);
}

pub fn pine() -> Mesh {
    build(|s| draw_pine(s, false))
}
pub fn snowy_pine() -> Mesh {
    build(|s| draw_pine(s, true))
}
/// The house with each of the flat houses' three roof colors, by their `shade`: under 0.4, under 0.75, the rest.
pub const HOUSE_ROOFS: [Color; 3] = ["roof", "roofOrange", "roofBrown"];
pub fn house(roof: Color) -> Mesh {
    build(|s| draw_house(s, roof))
}
