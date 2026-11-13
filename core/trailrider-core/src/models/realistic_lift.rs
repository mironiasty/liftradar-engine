//! The realistic map's lifts (docs/realistic-plan.md): a four-seat chair with a bubble, a modern
//! gondola with tall glass, steel pylons and terminals with a flat metal canopy, in the greys of real
//! lift steel. Every model keeps the cartoon lift's measurements (lift.rs): its grip on the cable at
//! the origin, its seat top at SEAT_Y with room at SEAT_X, the T-bar's strap, the cable height and gap,
//! so the same placing, the same riders and the same cables fit them.

use super::lift::{
    CABIN, Seat, TBAR_EMPTY, TBAR_RIDDEN, TBAR_STRETCH_BELOW, TBarColors, build_ridden, cable_gap, cable_height, draw_bullwheel_in,
    draw_deck, draw_t_bar,
};
use super::parts::REAL;
use super::shapes::{Mesh, Shapes, build, build_with};
use crate::look::look;

use super::lift::SEAT_Y;

/// Half the chair's width: four places, as wide as fits between the two lines of the cable.
const CHAIR_HALF: f64 = 7.4;

/// The grip on the cable, and the hanger from it, as on every carrier.
fn draw_grip(s: Shapes) {
    s.bx([-1.2, -1.5, -2.8], [1.2, 1.6, 2.8], "liftDark", 0.5);
    s.bx([-1.5, -2.4, -1.6], [1.5, -1.2, 1.6], "liftSteel", 0.3);
}

/// A detachable four-seat chair: a curved hanger down behind the backrest, padded seats, a safety
/// bar with footrests, and a tinted bubble raised over the back.
fn draw_chair(s: Shapes) {
    draw_grip(s);
    s.pipe(
        &[[0.0, -2.0, 0.0], [0.0, -5.0, -1.6], [0.0, -9.0, -5.6], [0.0, -15.6, -6.0], [0.0, -19.6, -4.0], [0.0, -19.8, 0.4]],
        0.62,
        "liftSteel",
    );
    // The frame under the seats, and four places, each cushion and back its own.
    s.bx([-CHAIR_HALF, SEAT_Y - 1.8, -3.4], [CHAIR_HALF, SEAT_Y - 0.9, 3.2], "liftSteel", 0.3);
    for k in 0..4 {
        let x0 = -CHAIR_HALF + 0.2 + f64::from(k) * (2.0 * CHAIR_HALF - 0.4) / 4.0;
        let x1 = x0 + (2.0 * CHAIR_HALF - 0.4) / 4.0 - 0.25;
        s.bx([x0, SEAT_Y - 1.1, -3.2], [x1, SEAT_Y, 3.4], "liftSeat", 0.6);
        s.bx_tilt([x0, SEAT_Y, -4.4], [x1, SEAT_Y + 6.4, -3.1], "liftSeat", 0.5, 0.14);
    }
    // The bubble, raised: a tinted shell arching back over the seat.
    s.pipe(&[[-CHAIR_HALF, SEAT_Y + 6.0, -4.6], [-CHAIR_HALF, SEAT_Y + 9.0, -2.6], [-CHAIR_HALF, SEAT_Y + 9.6, 0.4]], 0.35, "liftSteel");
    s.pipe(&[[CHAIR_HALF, SEAT_Y + 6.0, -4.6], [CHAIR_HALF, SEAT_Y + 9.0, -2.6], [CHAIR_HALF, SEAT_Y + 9.6, 0.4]], 0.35, "liftSteel");
    s.bx_tilt([-CHAIR_HALF + 0.2, SEAT_Y + 7.2, -5.2], [CHAIR_HALF - 0.2, SEAT_Y + 9.4, -0.6], "liftBubble", 0.8, -0.45);
    // The safety bar down in front, its footrests below.
    for side in [-1.0, 1.0] {
        s.pipe(
            &[[side * (CHAIR_HALF + 0.2), SEAT_Y + 2.2, -3.6], [side * (CHAIR_HALF + 0.2), SEAT_Y + 3.0, 3.6], [0.0, SEAT_Y + 3.0, 3.6]],
            0.36,
            "liftSteel",
        );
        s.pipe(&[[0.0, SEAT_Y - 4.8, 4.0], [side * (CHAIR_HALF - 1.6), SEAT_Y - 4.8, 4.0]], 0.36, "liftSteel");
    }
    s.rod([0.0, SEAT_Y + 3.0, 3.6], [0.0, SEAT_Y - 4.8, 4.0], 0.36, "liftSteel");
}

/// A modern gondola: a rounded cabin, glass most of the way down on every side, a silver body with
/// a red band, a curved hanger to a roof yoke, benches facing each other inside, and a ski rack.
fn draw_gondola(s: Shapes, skis: bool) {
    let w = CABIN.half;
    let d = CABIN.depth;
    let (floor, roof) = (CABIN.floor, CABIN.roof);
    let sill = floor + 3.6; // low: most of the side is glass
    draw_grip(s);
    s.pipe(&[[0.0, -2.0, 0.0], [0.0, -3.6, 0.6], [0.0, roof + 2.6, 0.6]], 0.6, "liftSteel");
    s.bx([-1.2, roof + 1.2, -3.8], [1.2, roof + 2.2, 3.8], "liftSteel", 0.4);
    // Roof, rounded, and the floor pan.
    s.bx([-w - 0.2, roof - 0.6, -d - 0.2], [w + 0.2, roof + 1.3, d + 0.2], "liftCabin", 1.4);
    s.bx([-w, floor - 1.4, -d], [w, sill, d], "liftCabin", 1.5);
    s.bx([-w - 0.1, sill - 1.2, -d - 0.1], [w + 0.1, sill - 0.3, d + 0.1], "liftAccent", 0.3);
    // Glass all round between thin corner posts.
    s.bx([-w + 0.1, sill, -d + 0.1], [w - 0.1, roof - 0.5, d - 0.1], "liftGlass", 1.2);
    for x in [-w + 0.4, w - 0.4] {
        for z in [-d + 0.4, d - 0.4] {
            s.bx([x - 0.35, sill, z - 0.35], [x + 0.35, roof, z + 0.35], "liftCabin", 0.2);
        }
    }
    // The door seam on the right.
    s.bx([w - 0.05, floor - 0.6, -0.12], [w + 0.15, roof - 0.8, 0.12], "liftDark", 0.05);
    // Benches inside, seen through the glass.
    for side in [-1.0, 1.0] {
        let (z0, z1) = if side < 0.0 { (-d + 0.6, -1.2) } else { (3.4, d - 0.6) };
        s.bx([-w + 0.6, SEAT_Y - 1.6, z0], [w - 0.6, SEAT_Y, z1], "liftSeat", 0.6);
        s.bx([-w + 0.6, SEAT_Y, side * (d - 0.6)], [w - 0.6, SEAT_Y + 5.0, side * (d - 1.6)], "liftSeat", 0.6);
    }
    for y in [floor + 0.6, sill + 3.0] {
        s.bx([-3.8, y, -d - 1.2], [3.8, y + 0.5, -d - 0.4], "liftSteel", 0.2);
    }
    if skis {
        for x in [1.2, 2.5] {
            s.bx([x - 0.42, floor - 0.6, -d - 1.6], [x + 0.42, floor + 10.4, -d - 1.2], "ski", 0.15);
            s.rod_n([x, floor + 10.2, -d - 1.4], [x, floor + 11.4, -d - 2.2], 0.36, "ski", 0.2, 6);
        }
    }
}

const T_BAR: TBarColors = TBarColors {
    grip: "liftDark",
    drum: "liftSteel",
    hub: "liftDark",
    strap: "liftDark",
    stem: "liftSteel",
    sleeve: "liftDark",
    bar: "liftSteel",
    pad: "liftAccent",
};

/// A pylon: a tapered steel tube on a concrete foot, a crossarm, and a train of wheels under each
/// line of the cable. `wheels` per train, `thick` how heavy the tube is.
fn draw_pylon(s: Shapes, wheels: usize, thick: f64) {
    let (foot, gap) = (-cable_height(), cable_gap());
    s.lathe([0.0, foot - 1.0, 0.0], [0.0, 1.0, 0.0], &[[0.0, 0.0], [3.6 * thick, 0.0], [3.6 * thick, 1.6], [0.0, 1.6]], "liftConcrete", 12);
    s.rod_n([0.0, foot, 0.0], [0.0, -5.0, 0.0], 1.7 * thick, "liftSteel", 1.1 * thick, 14);
    s.bx([-gap - 1.6, -6.0, -1.2], [gap + 1.6, -4.4, 1.2], "liftSteel", 0.3);
    // A ladder up the tube, and a walkway on the crossarm.
    s.bx([-0.3, foot + 4.0, -1.9 * thick], [0.3, -6.0, -1.6 * thick], "liftDark", 0.1);
    s.bx([-gap - 2.0, -4.5, 1.2], [gap + 2.0, -4.2, 2.6], "liftDark", 0.1);
    let span = 2.6 * (wheels as f64 - 1.0);
    for side in [-1.0, 1.0] {
        let x = side * gap;
        s.rod_n([side * 0.8, -11.0, 0.0], [side * (gap - 1.6), -5.2, 0.0], 0.38, "liftSteel", 0.38, 8);
        s.bx([x - 0.5, -4.6, -0.5], [x + 0.5, -2.8, 0.5], "liftSteel", 0.2);
        for dx in [-0.95, 0.95] {
            s.bx([x + dx - 0.15, -2.6, -span / 2.0 - 1.4], [x + dx + 0.15, -1.0, span / 2.0 + 1.4], "liftDark", 0.08);
        }
        for k in 0..wheels {
            let z = -span / 2.0 + 2.6 * k as f64;
            s.wheel([x, -1.4, z], [1.0, 0.0, 0.0], 1.3, 0.5, "liftDark");
        }
    }
}

/// A terminal: the deck, the bullwheel under a flat metal canopy on two columns behind it, and a
/// glass operator's booth beside the deck.
fn draw_terminal(s: Shapes, z0: f64, z1: f64, wheels: &[f64]) {
    let (y, gap) = (cable_height(), cable_gap());
    draw_deck(s, z0, z1, "liftConcrete", "liftConcrete", "liftSteel");
    for &z in wheels {
        draw_bullwheel_in(s, z, "liftDark", "liftSteel", "liftSteel");
    }
    let (back, front) = (wheels[0] - gap - 4.0, wheels[wheels.len() - 1] + gap + 4.0);
    let half = gap + 3.0;
    for side in [-1.0, 1.0] {
        s.bx([side * half - 0.8, 0.0, back + 1.0], [side * half + 0.8, y + 4.0, back + 2.6], "liftSteel", 0.3);
    }
    // The canopy: a shallow sloping slab of grey metal, its edge darker, a little snow on it.
    s.bx_tilt([-half - 1.0, y + 4.0, back], [half + 1.0, y + 6.2, front], "liftCanopy", 0.6, 0.04);
    s.bx([-half - 1.2, y + 3.6, front - 0.6], [half + 1.2, y + 4.4, front + 0.4], "liftDark", 0.2);
    s.bx([-half + 1.0, y + 6.0, back + 2.0], [half - 1.0, y + 6.7, front - 2.0], "snow", 0.5);
    // The operator's booth, glazed on three sides.
    let (bx0, bx1) = (16.0, 24.0);
    let (bz0, bz1) = (z0 + 2.0, z0 + 10.0);
    s.bx([bx0 - 0.5, -3.0, bz0 - 0.5], [bx1 + 0.5, 0.2, bz1 + 0.5], "liftConcrete", 0.6);
    s.bx([bx0, 0.0, bz0], [bx1, 3.2, bz1], "liftCanopy", 0.4);
    s.bx([bx0 + 0.1, 3.2, bz0 + 0.1], [bx1 - 0.1, 8.2, bz1 - 0.1], "liftGlass", 0.3);
    s.bx([bx0 - 0.6, 8.2, bz0 - 0.6], [bx1 + 0.6, 9.4, bz1 + 0.6], "liftCanopy", 0.4);
    s.bx([bx0, 9.4, bz0], [bx1, 10.0, bz1], "snow", 0.4);
}

pub fn chair() -> Mesh {
    build(draw_chair)
}
pub fn ridden_chair() -> Mesh {
    build_ridden(draw_chair, Seat::Chair, &REAL, f64::NEG_INFINITY)
}
pub fn gondola() -> Mesh {
    build(|s| draw_gondola(s, false))
}
pub fn ridden_gondola() -> Mesh {
    build_ridden(|s| draw_gondola(s, true), Seat::Cabin, &REAL, f64::NEG_INFINITY)
}
pub fn t_bar() -> Mesh {
    build(|s| draw_t_bar(s, TBAR_EMPTY, &T_BAR))
}
pub fn ridden_t_bar() -> Mesh {
    build_ridden(|s| draw_t_bar(s, TBAR_RIDDEN, &T_BAR), Seat::Standing, &REAL, TBAR_STRETCH_BELOW)
}
/// Its foot stretches down to any height, as every pylon's does.
pub fn pylon() -> Mesh {
    build_with(-cable_height() + 3.5, 1.0, |s| draw_pylon(s, 4, 1.0))
}
pub fn gondola_pylon() -> Mesh {
    build_with(-cable_height() + 3.5, 1.0, |s| draw_pylon(s, 6, 1.35))
}
pub fn t_bar_pylon() -> Mesh {
    build_with(-cable_height() + 3.5, 1.0, |s| draw_pylon(s, 2, 0.7))
}
/// A terminal standing on the ground at the origin, the cables leaving along +z from the bullwheel there.
pub fn station() -> Mesh {
    build(|s| draw_terminal(s, -10.0, 20.0, &[0.0]))
}
/// Where two lifts meet, a bullwheel for each under one canopy (as lift.rs's middle_station).
pub fn middle_station() -> Mesh {
    let half = look().lift3d.middle_gap / 2.0;
    build(|s| draw_terminal(s, -half - 12.0, half + 12.0, &[-half, half]))
}
