//! The realistic map's lifts (docs/realistic-plan.md): a four-seat chair with a bubble, a modern
//! gondola with tall glass, steel pylons and terminals with a flat metal canopy, in the greys of real
//! lift steel. Every model keeps the cartoon lift's measurements (lift.rs): its grip on the cable at
//! the origin, its seat top at SEAT_Y with room at SEAT_X, the T-bar's strap, the cable height and gap,
//! so the same placing, the same riders and the same cables fit them.

use super::lift::{
    CABIN, Cabin, DragEnd, Hold, Seat, TBAR_EMPTY, TBAR_RIDDEN, TBAR_STRETCH_BELOW, TBAR_X, TBarColors, build_ridden, build_standing,
    cable_gap, cable_height, draw_bullwheel_r, draw_deck_wide, draw_drag, draw_t_bar,
};
use super::parts::REAL;
use super::shapes::{Mesh, Shapes, build, build_with};
use crate::lift_scene::WIDE_GAP;
use crate::lift_scene::{CARPET_HEIGHT, CARPET_PIECE, RAIL_HEIGHT, ROPE_TOW_GAP, ROPE_TOW_HEIGHT, TRACK_PIECE, TRAM_GAP, TRAM_HEIGHT};
use crate::look::look;
use crate::ski::LiftKind;
use std::f64::consts::PI;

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
    draw_chair_of(s, 4, CHAIR_HALF, true);
}

/// Half a chair's width for `seats`: four fit between the cable's lines, six and eight need them
/// WIDE_GAP apart, two and three are narrower.
fn chair_half(seats: u32) -> f64 {
    match seats {
        4 => CHAIR_HALF,
        n if n > 4 => 1.8 * f64::from(n),
        n => 1.85 * f64::from(n) + 0.4,
    }
}

/// A chair with `seats` places, `half` wide each side, with or without the bubble.
fn draw_chair_of(s: Shapes, seats: u32, half: f64, bubble: bool) {
    draw_grip(s);
    s.pipe(
        &[[0.0, -2.0, 0.0], [0.0, -5.0, -1.6], [0.0, -9.0, -5.6], [0.0, -15.6, -6.0], [0.0, -19.6, -4.0], [0.0, -19.8, 0.4]],
        0.62,
        "liftSteel",
    );
    // The frame under the seats, and the places, each cushion and back its own.
    s.bx([-half, SEAT_Y - 1.8, -3.4], [half, SEAT_Y - 0.9, 3.2], "liftSteel", 0.3);
    let n = f64::from(seats);
    for k in 0..seats {
        let x0 = -half + 0.2 + f64::from(k) * (2.0 * half - 0.4) / n;
        let x1 = x0 + (2.0 * half - 0.4) / n - 0.25;
        s.bx([x0, SEAT_Y - 1.1, -3.2], [x1, SEAT_Y, 3.4], "liftSeat", 0.6);
        s.bx_tilt([x0, SEAT_Y, -4.4], [x1, SEAT_Y + 6.4, -3.1], "liftSeat", 0.5, 0.14);
    }
    // The bubble, raised: a tinted shell arching back over the seat.
    if bubble {
        s.pipe(&[[-half, SEAT_Y + 6.0, -4.6], [-half, SEAT_Y + 9.0, -2.6], [-half, SEAT_Y + 9.6, 0.4]], 0.35, "liftSteel");
        s.pipe(&[[half, SEAT_Y + 6.0, -4.6], [half, SEAT_Y + 9.0, -2.6], [half, SEAT_Y + 9.6, 0.4]], 0.35, "liftSteel");
        s.bx_tilt([-half + 0.2, SEAT_Y + 7.2, -5.2], [half - 0.2, SEAT_Y + 9.4, -0.6], "liftBubble", 0.8, -0.45);
    }
    // The safety bar down in front, its footrests below.
    for side in [-1.0, 1.0] {
        s.pipe(
            &[[side * (half + 0.2), SEAT_Y + 2.2, -3.6], [side * (half + 0.2), SEAT_Y + 3.0, 3.6], [0.0, SEAT_Y + 3.0, 3.6]],
            0.36,
            "liftSteel",
        );
        s.pipe(&[[0.0, SEAT_Y - 4.8, 4.0], [side * (half - 1.6), SEAT_Y - 4.8, 4.0]], 0.36, "liftSteel");
    }
    s.rod([0.0, SEAT_Y + 3.0, 3.6], [0.0, SEAT_Y - 4.8, 4.0], 0.36, "liftSteel");
}

/// A modern gondola: a rounded cabin, glass most of the way down on every side, a silver body with
/// a red band, a curved hanger to a roof yoke, benches facing each other inside, and a ski rack.
fn draw_gondola(s: Shapes, skis: bool) {
    draw_gondola_of(s, skis, &CABIN);
}

/// Cabins smaller and bigger than CABIN (eight places): for four to six, ten to twelve, fifteen and more.
const SMALL_CABIN: Cabin = Cabin { half: 4.6, depth: 4.8, floor: -19.2, sill: 0.0, roof: -7.0 };
const BIG_CABIN: Cabin = Cabin { half: 6.6, depth: 6.8, floor: -22.6, sill: 0.0, roof: -6.4 };
const LARGE_CABIN: Cabin = Cabin { half: 7.2, depth: 7.8, floor: -23.6, sill: 0.0, roof: -6.5 }; // the hanger bends at -3.6: the roof keeps below it

/// How far below the cable a lift's carriers reach, in model units, to the bottom of a cabin's
/// floor pan or a chair's footrests (lift_scene keeps the cables this high over the land).
pub fn carrier_reach(kind: LiftKind, variant: u8) -> f64 {
    let cabin = |c: &Cabin| -c.floor + CABIN_PAN;
    let chair = -(SEAT_Y - 4.8) + 0.36;
    match (kind, variant) {
        (LiftKind::Gondola, 1) => cabin(&SMALL_CABIN),
        (LiftKind::Gondola, 2) => cabin(&BIG_CABIN),
        (LiftKind::Gondola, 3) => cabin(&LARGE_CABIN),
        (LiftKind::Gondola, 4) => cabin(&CABIN).max(chair), // cabins among chairs
        (LiftKind::Gondola, _) => cabin(&CABIN),
        _ => chair,
    }
}

/// How far a cabin's floor pan reaches below its floor.
const CABIN_PAN: f64 = 1.4;

/// The gondola in a `cabin` of its size (its sill is the gondola's own, low).
fn draw_gondola_of(s: Shapes, skis: bool, cabin: &Cabin) {
    let w = cabin.half;
    let d = cabin.depth;
    let (floor, roof) = (cabin.floor, cabin.roof);
    let sill = floor + 3.6; // low: most of the side is glass
    draw_grip(s);
    s.pipe(&[[0.0, -2.0, 0.0], [0.0, -3.6, 0.6], [0.0, roof + 2.6, 0.6]], 0.6, "liftSteel");
    s.bx([-1.2, roof + 1.2, -3.8], [1.2, roof + 2.2, 3.8], "liftSteel", 0.4);
    // Roof, rounded, and the floor pan.
    s.bx([-w - 0.2, roof - 0.6, -d - 0.2], [w + 0.2, roof + 1.3, d + 0.2], "liftCabin", 1.4);
    s.bx([-w, floor - CABIN_PAN, -d], [w, sill, d], "liftCabin", 1.5);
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
    draw_pylon_of(s, wheels, thick, cable_gap());
}

/// The pylon with its trains `gap` each side of the middle.
fn draw_pylon_of(s: Shapes, wheels: usize, thick: f64, gap: f64) {
    let foot = -cable_height();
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
    draw_terminal_of(s, z0, z1, wheels, cable_gap());
}

/// The terminal for cable lines `gap` each side of the middle: deck, wheels, canopy and booth wider.
fn draw_terminal_of(s: Shapes, z0: f64, z1: f64, wheels: &[f64], gap: f64) {
    let y = cable_height();
    let more = gap - cable_gap();
    draw_deck_wide(s, z0, z1, more, "liftConcrete", "liftConcrete", "liftSteel");
    for &z in wheels {
        draw_bullwheel_r(s, z, gap, "liftDark", "liftSteel", "liftSteel");
    }
    let (back, front) = (wheels[0] - gap - 4.0, wheels[wheels.len() - 1] + gap + 4.0);
    let half = gap + 3.0;
    for side in [-1.0, 1.0] {
        s.bx([side * half - 0.8, 0.0, back + 1.0], [side * half + 0.8, y + 4.0, back + 2.6], "liftSteel", 0.3);
    }
    // The canopy: a shallow sloping slab of grey metal, its edge darker, a little snow on it. All three
    // tinted: a lift with a status paints them in it (open or closed), the snow too, as it's what's seen from above.
    s.tint(true);
    s.bx_tilt([-half - 1.0, y + 4.0, back], [half + 1.0, y + 6.2, front], "liftCanopy", 0.6, 0.04);
    s.bx([-half - 1.2, y + 3.6, front - 0.6], [half + 1.2, y + 4.4, front + 0.4], "liftDark", 0.2);
    s.bx([-half + 1.0, y + 6.0, back + 2.0], [half - 1.0, y + 6.7, front - 2.0], "snow", 0.5);
    s.tint(false);
    // The operator's booth, glazed on three sides.
    let (bx0, bx1) = (16.0 + more, 24.0 + more);
    let (bz0, bz1) = (z0 + 2.0, z0 + 10.0);
    s.bx([bx0 - 0.5, -3.0, bz0 - 0.5], [bx1 + 0.5, 0.2, bz1 + 0.5], "liftConcrete", 0.6);
    s.bx([bx0, 0.0, bz0], [bx1, 3.2, bz1], "liftCanopy", 0.4);
    s.bx([bx0 + 0.1, 3.2, bz0 + 0.1], [bx1 - 0.1, 8.2, bz1 - 0.1], "liftGlass", 0.3);
    // Its roof, as the canopy, in its lift's status.
    s.tint(true);
    s.bx([bx0 - 0.6, 8.2, bz0 - 0.6], [bx1 + 0.6, 9.4, bz1 + 0.6], "liftCanopy", 0.4);
    s.bx([bx0, 9.4, bz0], [bx1, 10.0, bz1], "snow", 0.4);
    s.tint(false);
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

pub fn platter() -> Mesh {
    build(|s| draw_drag(s, TBAR_EMPTY, &T_BAR, DragEnd::Platter))
}
/// You astride the disc, both hands on the pole.
pub fn ridden_platter() -> Mesh {
    build_standing(|s| draw_drag(s, TBAR_RIDDEN, &T_BAR, DragEnd::Platter), &REAL, TBAR_STRETCH_BELOW, 0.0, -cable_height(), Hold::Pole)
}
pub fn j_bar() -> Mesh {
    build(|s| draw_drag(s, TBAR_EMPTY, &T_BAR, DragEnd::JBar))
}
pub fn ridden_j_bar() -> Mesh {
    build_standing(|s| draw_drag(s, TBAR_RIDDEN, &T_BAR, DragEnd::JBar), &REAL, TBAR_STRETCH_BELOW, TBAR_X, -cable_height(), Hold::Stem)
}

/// A rope tow's post: a short steel post on a small foot, a crossarm with a pulley under each line of
/// the rope, the rope ROPE_TOW_HEIGHT over the snow. Built, as every pylon, with its foot cableHeight
/// below the cable: the lift's stretch brings it up to the snow.
fn draw_rope_post(s: Shapes) {
    let foot = -cable_height();
    s.lathe([0.0, foot - 0.6, 0.0], [0.0, 1.0, 0.0], &[[0.0, 0.0], [1.6, 0.0], [1.6, 0.9], [0.0, 0.9]], "liftConcrete", 10);
    s.rod_n([0.0, foot, 0.0], [0.0, -0.4, 0.0], 0.45, "liftSteel", 0.4, 8);
    s.bx([-ROPE_TOW_GAP - 0.5, -1.4, -0.3], [ROPE_TOW_GAP + 0.5, -0.9, 0.3], "liftSteel", 0.1);
    for side in [-1.0, 1.0] {
        s.wheel([side * ROPE_TOW_GAP, -0.5, 0.0], [1.0, 0.0, 0.0], 0.55, 0.22, "liftDark");
    }
    // A yellow band, as such posts have, to be seen in the snow.
    s.rod_n([0.0, -ROPE_TOW_HEIGHT + 2.0, 0.0], [0.0, -ROPE_TOW_HEIGHT + 3.2, 0.0], 0.5, "liftAccent", 0.5, 8);
}
pub fn rope_post() -> Mesh {
    build_with(-cable_height() + 1.0, 1.0, draw_rope_post)
}

/// A rope tow's end, standing on the snow: the wheel the rope turns round, flat at ROPE_TOW_HEIGHT on a
/// post, and at the bottom a small hut for the motor.
fn draw_rope_end(s: Shapes, motor: bool) {
    let y = ROPE_TOW_HEIGHT;
    s.rod_n([0.0, 0.0, -0.6], [0.0, y - 0.4, -0.6], 0.5, "liftSteel", 0.45, 8);
    s.lathe(
        [0.0, y, 0.0],
        [0.0, 1.0, 0.0],
        &[
            [ROPE_TOW_GAP - 0.5, -0.4],
            [ROPE_TOW_GAP + 0.2, -0.4],
            [ROPE_TOW_GAP, 0.0],
            [ROPE_TOW_GAP + 0.2, 0.4],
            [ROPE_TOW_GAP - 0.5, 0.4],
        ],
        "liftDark",
        20,
    );
    // Its top, and the motor's hut's roof (the snow on it too), in its lift's status, as a terminal's canopy.
    s.tint(true);
    s.lathe([0.0, y - 0.6, 0.0], [0.0, 1.0, 0.0], &[[0.0, 0.0], [0.8, 0.0], [0.8, 0.9], [0.0, 0.9]], "liftSteel", 10);
    s.tint(false);
    if motor {
        s.bx([-3.0, 0.0, -9.0], [3.0, 5.0, -4.0], "liftCanopy", 0.3);
        s.tint(true);
        s.bx_tilt([-3.4, 5.0, -9.4], [3.4, 5.8, -3.6], "liftDark", 0.2, 0.08);
        s.bx([-3.0, 5.6, -9.0], [3.0, 6.0, -4.0], "snow", 0.2);
        s.tint(false);
    }
}
pub fn rope_station() -> Mesh {
    build(|s| draw_rope_end(s, true))
}
pub fn rope_middle_station() -> Mesh {
    build(|s| draw_rope_end(s, false))
}
/// You beside the rope, holding it: the origin is where your hands are on it.
pub fn ridden_rope_tow() -> Mesh {
    build_standing(|_| {}, &REAL, f64::NEG_INFINITY, 2.6, -ROPE_TOW_HEIGHT, Hold::Rope)
}

/// A piece of a magic carpet, CARPET_PIECE long (a little more, to overlap the next): the belt, its top
/// at the origin, CARPET_HEIGHT over the snow, between low side rails.
fn draw_carpet_piece(s: Shapes) {
    let (half, len) = (2.6, CARPET_PIECE / 2.0 + 0.3);
    s.bx([-half, -CARPET_HEIGHT - 0.2, -len], [half, 0.0, len], "liftDark", 0.1);
    for side in [-1.0, 1.0] {
        s.bx([side * half, -CARPET_HEIGHT - 0.2, -len], [side * (half + 0.6), 0.6, len], "liftSteel", 0.15);
        s.bx([side * (half + 0.05), 0.5, -len], [side * (half + 0.55), 0.8, len], "liftAccent", 0.1);
    }
}
pub fn carpet_piece() -> Mesh {
    build(draw_carpet_piece)
}

/// The piece under a gallery, as a magic carpet the map says is in a tunnel has: a half-round roof
/// of tinted panels on steel hoops over the belt.
fn draw_carpet_gallery(s: Shapes) {
    draw_carpet_piece(s);
    let len = CARPET_PIECE / 2.0 + 0.3;
    let (r0, r1, steps) = (4.4, 4.8, 8);
    let ring = |a: f64, r: f64| [r * a.cos(), r * a.sin() - CARPET_HEIGHT - 0.2];
    for k in 0..steps {
        let (a0, a1) = (PI * f64::from(k) / f64::from(steps), PI * f64::from(k + 1) / f64::from(steps));
        s.prism(&[ring(a0, r0), ring(a0, r1), ring(a1, r1), ring(a1, r0)], -len, len, "liftBubble");
    }
    for z in [-len + 0.4, 0.0, len - 0.4] {
        let hoop: Vec<[f64; 3]> = (0..=steps)
            .map(|k| {
                let [x, y] = ring(PI * f64::from(k) / f64::from(steps), r1 + 0.1);
                [x, y, z]
            })
            .collect();
        s.pipe(&hoop, 0.22, "liftSteel");
    }
}
pub fn carpet_gallery() -> Mesh {
    build(draw_carpet_gallery)
}

/// A rib across a magic carpet's belt, its top at the origin: the belt's ribs move with it.
fn draw_carpet_rib(s: Shapes) {
    s.bx([-2.3, -0.12, -0.18], [2.3, 0.06, 0.18], "liftSteel", 0.02);
}
pub fn carpet_rib() -> Mesh {
    build(draw_carpet_rib)
}

/// A magic carpet's end, on the snow at the origin: a ramp up to the belt behind it (-z), and at the
/// bottom a post with the controls.
fn draw_carpet_end(s: Shapes, controls: bool) {
    let half = 3.2;
    s.prism(&[[-half, 0.0], [half, 0.0], [half, 0.05], [-half, 0.05]], -6.0, 0.0, "liftSteel");
    s.bx_tilt([-half, 0.0, -6.0], [half, CARPET_HEIGHT, 0.4], "liftSteel", 0.1, -CARPET_HEIGHT.atan2(6.0));
    // It has no roof: the band at the belt's end and the controls' box are in its lift's status instead.
    s.tint(true);
    s.bx([-half + 0.4, CARPET_HEIGHT - 0.1, -1.0], [half - 0.4, CARPET_HEIGHT + 0.05, 0.4], "liftAccent", 0.05);
    s.tint(false);
    if controls {
        s.rod_n([half + 1.6, 0.0, -2.0], [half + 1.6, 6.0, -2.0], 0.35, "liftSteel", 0.35, 8);
        s.tint(true);
        s.bx([half + 0.9, 5.0, -2.6], [half + 2.3, 7.2, -1.4], "liftAccent", 0.2);
        s.tint(false);
    }
}
pub fn carpet_station() -> Mesh {
    build(|s| draw_carpet_end(s, true))
}
pub fn carpet_middle_station() -> Mesh {
    build(|s| draw_carpet_end(s, false))
}
/// You standing on the belt, the poles in your hands: the origin is the belt's top under your feet.
pub fn ridden_carpet() -> Mesh {
    build_standing(|_| {}, &REAL, f64::NEG_INFINITY, 0.0, 0.0, Hold::Poles)
}

/// A chair with `seats` places, with a bubble or without: realChair2 … realChair8Bubble.
fn chair_with(seats: u32, bubble: bool) -> Mesh {
    build(|s| draw_chair_of(s, seats, chair_half(seats), bubble))
}
fn ridden_chair_with(seats: u32, bubble: bool) -> Mesh {
    build_ridden(|s| draw_chair_of(s, seats, chair_half(seats), bubble), Seat::Chair, &REAL, f64::NEG_INFINITY)
}
pub fn chair2() -> Mesh {
    chair_with(2, false)
}
pub fn ridden_chair2() -> Mesh {
    ridden_chair_with(2, false)
}
pub fn chair3() -> Mesh {
    chair_with(3, false)
}
pub fn ridden_chair3() -> Mesh {
    ridden_chair_with(3, false)
}
pub fn chair4() -> Mesh {
    chair_with(4, false)
}
pub fn ridden_chair4() -> Mesh {
    ridden_chair_with(4, false)
}
pub fn chair6() -> Mesh {
    chair_with(6, false)
}
pub fn ridden_chair6() -> Mesh {
    ridden_chair_with(6, false)
}
pub fn chair6_bubble() -> Mesh {
    chair_with(6, true)
}
pub fn ridden_chair6_bubble() -> Mesh {
    ridden_chair_with(6, true)
}
pub fn chair8() -> Mesh {
    chair_with(8, false)
}
pub fn ridden_chair8() -> Mesh {
    ridden_chair_with(8, false)
}
pub fn chair8_bubble() -> Mesh {
    chair_with(8, true)
}
pub fn ridden_chair8_bubble() -> Mesh {
    ridden_chair_with(8, true)
}

pub fn gondola_small() -> Mesh {
    build(|s| draw_gondola_of(s, false, &SMALL_CABIN))
}
pub fn ridden_gondola_small() -> Mesh {
    build_ridden(|s| draw_gondola_of(s, true, &SMALL_CABIN), Seat::Cabin, &REAL, f64::NEG_INFINITY)
}
pub fn gondola_big() -> Mesh {
    build(|s| draw_gondola_of(s, false, &BIG_CABIN))
}
pub fn ridden_gondola_big() -> Mesh {
    build_ridden(|s| draw_gondola_of(s, true, &BIG_CABIN), Seat::Cabin, &REAL, f64::NEG_INFINITY)
}
pub fn gondola_large() -> Mesh {
    build(|s| draw_gondola_of(s, false, &LARGE_CABIN))
}
pub fn ridden_gondola_large() -> Mesh {
    build_ridden(|s| draw_gondola_of(s, true, &LARGE_CABIN), Seat::Cabin, &REAL, f64::NEG_INFINITY)
}

/// The pylons and terminals of a lift whose lines run WIDE_GAP apart: six- and eight-seat chairs, a mixed lift.
pub fn pylon_wide() -> Mesh {
    build_with(-cable_height() + 3.5, 1.0, |s| draw_pylon_of(s, 6, 1.15, cable_gap() * WIDE_GAP))
}
pub fn station_wide() -> Mesh {
    build(|s| draw_terminal_of(s, -10.0, 20.0, &[0.0], cable_gap() * WIDE_GAP))
}
pub fn middle_station_wide() -> Mesh {
    let half = look().lift3d.middle_gap / 2.0;
    build(|s| draw_terminal_of(s, -half - 12.0, half + 12.0, &[-half, half], cable_gap() * WIDE_GAP))
}

/// An aerial tramway's cabin for sixty to a hundred and twenty standing: a carriage running on the
/// rope at the origin, a long hanger down to a wide cabin with glass all round, a red body and a
/// railed roof. You are in it, unseen, when you ride it: it is its own ridden carrier.
fn draw_tram_cabin(s: Shapes) {
    let (w, d) = (9.0, 12.0);
    let (roof, sill, floor) = (-14.0, -27.0, -33.0);
    // The carriage on the rope, its wheels in a row, and the hanger in two arms to the roof.
    s.bx([-1.8, -1.6, -8.5], [1.8, 1.0, 8.5], "liftDark", 0.4);
    for k in 0..6 {
        s.wheel([0.0, 0.2, -6.25 + 2.5 * f64::from(k)], [1.0, 0.0, 0.0], 1.1, 0.9, "liftSteel");
    }
    for z in [-5.0, 5.0] {
        s.rod([0.0, -1.4, z], [0.0, roof + 2.0, z * 0.5], 0.8, "liftSteel");
    }
    s.bx([-2.0, roof + 1.2, -4.0], [2.0, roof + 2.4, 4.0], "liftSteel", 0.4);
    // The roof with a railing round it, the glass, the red body and its silver skirt.
    s.bx([-w - 0.3, roof - 0.8, -d - 0.3], [w + 0.3, roof + 1.2, d + 0.3], "liftCabin", 1.6);
    for x in [-w + 0.4, w - 0.4] {
        s.bx([x - 0.15, roof + 1.2, -d + 0.4], [x + 0.15, roof + 2.6, d - 0.4], "liftSteel", 0.05);
    }
    s.bx([-w + 0.1, sill, -d + 0.1], [w - 0.1, roof - 0.6, d - 0.1], "liftGlass", 1.0);
    for x in [-w + 0.4, w - 0.4] {
        for z in [-d + 0.4, -d / 3.0, d / 3.0, d - 0.4] {
            s.bx([x - 0.35, sill, z - 0.35], [x + 0.35, roof, z + 0.35], "liftCabin", 0.15);
        }
    }
    s.bx([-w, floor, -d], [w, sill, d], "liftAccent", 1.4);
    s.bx([-w - 0.1, floor - 0.8, -d - 0.1], [w + 0.1, floor + 1.0, d + 0.1], "liftCabin", 0.4);
    // The doors' seams on both long sides.
    for x in [-w - 0.1, w + 0.1] {
        s.bx([x - 0.1, floor + 0.4, -2.2], [x + 0.1, roof - 1.0, 2.2], "liftDark", 0.05);
    }
}
pub fn tram_cabin() -> Mesh {
    build(draw_tram_cabin)
}

/// An aerial tramway's tower: a head with a shoe for each rope TRAM_GAP out, on four steel legs braced
/// under it and at the foot, whatever its height (its foot stretches down, as every pylon's).
fn draw_tram_tower(s: Shapes) {
    let foot = -cable_height();
    let gap = cable_gap() * TRAM_GAP;
    let (lx, lz) = (5.0, 3.6);
    // The head: a beam out to each rope, the shoes the ropes run over, a walkway.
    s.bx([-gap - 3.0, -4.6, -2.0], [gap + 3.0, -2.2, 2.0], "liftSteel", 0.3);
    s.bx([-gap - 3.2, -5.0, 2.0], [gap + 3.2, -4.6, 3.6], "liftDark", 0.1);
    for side in [-1.0, 1.0] {
        let x = side * gap;
        s.bx([x - 1.0, -2.2, -6.0], [x + 1.0, -0.6, 6.0], "liftDark", 0.4);
        s.rod([side * lx, -11.0, 0.0], [x, -4.4, 0.0], 0.5, "liftSteel");
    }
    for x in [-lx, lx] {
        for z in [-lz, lz] {
            s.rod_n([x, -3.0, z], [x * 1.25, foot, z * 1.25], 0.55, "liftSteel", 0.7, 8);
        }
    }
    // Bracing under the head: rings and crosses, and a ring at the foot on its concrete pads.
    for y in [-6.0, -12.0, -18.0] {
        for (a, b) in [([-lx, -lz], [lx, -lz]), ([-lx, lz], [lx, lz]), ([-lx, -lz], [-lx, lz]), ([lx, -lz], [lx, lz])] {
            s.rod([a[0], y, a[1]], [b[0], y, b[1]], 0.28, "liftSteel");
        }
    }
    for (y0, y1) in [(-6.0, -12.0), (-12.0, -18.0)] {
        for z in [-lz, lz] {
            s.rod([-lx, y0, z], [lx, y1, z], 0.25, "liftSteel");
            s.rod([lx, y0, z], [-lx, y1, z], 0.25, "liftSteel");
        }
    }
    for x in [-lx * 1.25, lx * 1.25] {
        for z in [-lz * 1.25, lz * 1.25] {
            s.bx([x - 1.4, foot - 1.0, z - 1.4], [x + 1.4, foot + 0.8, z + 1.4], "liftConcrete", 0.3);
        }
    }
    s.rod([-lx * 1.25, foot + 1.6, -lz * 1.25], [lx * 1.25, foot + 1.6, -lz * 1.25], 0.3, "liftSteel");
    s.rod([-lx * 1.25, foot + 1.6, lz * 1.25], [lx * 1.25, foot + 1.6, lz * 1.25], 0.3, "liftSteel");
}
pub fn tram_tower() -> Mesh {
    build_with(-cable_height() + 3.5, 1.0, draw_tram_tower)
}

/// An aerial tramway's station: a massive concrete hall behind (-z) a roofed bay the cabins stop in,
/// the ropes entering TRAM_HEIGHT times cableHeight up, TRAM_GAP each side of the middle.
fn draw_tram_station(s: Shapes) {
    let y = cable_height() * TRAM_HEIGHT;
    let gap = cable_gap() * TRAM_GAP;
    let half = gap + 12.0;
    s.bx([-half, -3.0, -44.0], [half, y + 12.0, -14.0], "liftConcrete", 0.8);
    s.bx([-half + 3.0, y - 6.0, -44.4], [half - 3.0, y + 4.0, -43.8], "liftGlass", 0.2);
    for x in [-half - 0.2, half + 0.2] {
        s.bx([x - 0.3, y - 2.0, -40.0], [x + 0.3, y + 6.0, -18.0], "liftGlass", 0.2);
    }
    // The bay: side walls, a floor at the cabins' doors, the roof over it all, snow on it.
    for side in [-1.0, 1.0] {
        s.bx([side * half - 1.2, -3.0, -14.0], [side * half + 1.2, y + 10.0, 14.0], "liftConcrete", 0.5);
    }
    s.bx([-half, -3.0, -14.0], [half, y - 33.4, 12.0], "liftConcrete", 0.4);
    // The roof, and the snow on it, in its lift's status.
    s.tint(true);
    s.bx([-half - 1.5, y + 10.0, -46.0], [half + 1.5, y + 13.0, 16.0], "liftCanopy", 0.6);
    s.bx([-half, y + 13.0, -44.0], [half, y + 14.0, 14.0], "snow", 0.6);
    s.tint(false);
    // The ropes' anchors at the back of the bay.
    for side in [-1.0, 1.0] {
        s.bx([side * gap - 2.0, y - 3.0, -15.0], [side * gap + 2.0, y + 2.0, -13.0], "liftDark", 0.3);
    }
}
pub fn tram_station() -> Mesh {
    build(draw_tram_station)
}

/// A funicular's car (or, `half` long, a railway's train), its rails' top at the origin, along +z,
/// tipped with the track: two bogies, a long body with glass, a red band, a grey roof.
fn draw_rail_car(s: Shapes, half: f64, body: &'static str, band: &'static str) {
    let w = 4.4;
    for z in [-half * 0.65, half * 0.65] {
        s.bx([-3.0, 0.0, z - 3.0], [3.0, 1.8, z + 3.0], "liftDark", 0.3);
        for dz in [-1.6, 1.6] {
            s.wheel([0.0, 0.8, z + dz], [1.0, 0.0, 0.0], 0.8, 2.8, "liftDark");
        }
    }
    s.bx([-w, 1.8, -half], [w, 5.0, half], body, 0.8);
    s.bx([-w - 0.1, 4.2, -half - 0.1], [w + 0.1, 5.0, half + 0.1], band, 0.2);
    s.bx([-w + 0.1, 5.0, -half + 0.1], [w - 0.1, 9.4, half - 0.1], "liftGlass", 0.6);
    let posts = (half / 3.0).round().max(2.0) as usize;
    for k in 0..=posts {
        let z = -half + 0.4 + (2.0 * half - 0.8) * k as f64 / posts as f64;
        for x in [-w + 0.3, w - 0.3] {
            s.bx([x - 0.3, 5.0, z - 0.3], [x + 0.3, 9.6, z + 0.3], body, 0.1);
        }
    }
    s.bx([-w - 0.2, 9.4, -half - 0.2], [w + 0.2, 10.6, half + 0.2], "liftCanopy", 0.8);
    // The windscreens at both ends, and a light.
    for side in [-1.0, 1.0] {
        s.bx([-w + 0.6, 5.4, side * half - 0.2], [w - 0.6, 9.0, side * (half + 0.15)], "liftGlass", 0.3);
        s.ball([0.0, 3.4, side * (half + 0.1)], 0.6, "liftCabin");
    }
}
pub fn funicular_car() -> Mesh {
    build(|s| draw_rail_car(s, 11.0, "liftCabin", "liftAccent"))
}
pub fn train() -> Mesh {
    build(|s| draw_rail_car(s, 20.0, "liftAccent", "liftCabin"))
}

/// A piece of a funicular's track, TRACK_PIECE long (a little more, to overlap the next), the rails'
/// top at the origin, RAIL_HEIGHT over the snow: ballast, sleepers and two rails.
fn draw_track_piece(s: Shapes) {
    let len = TRACK_PIECE / 2.0 + 0.3;
    s.bx([-3.6, -RAIL_HEIGHT - 0.6, -len], [3.6, -0.75, len], "liftConcrete", 0.3);
    for k in 0..6 {
        let z = -len + 1.2 + f64::from(k) * (2.0 * len - 2.4) / 5.0;
        s.bx([-3.0, -0.8, z - 0.5], [3.0, -0.45, z + 0.5], "spruceBark", 0.05);
    }
    for x in [-2.0, 2.0] {
        s.bx([x - 0.3, -0.5, -len], [x + 0.3, 0.0, len], "liftSteel", 0.05);
    }
}
pub fn track_piece() -> Mesh {
    build(draw_track_piece)
}

/// A funicular's station, on the ground at the origin: a platform beside the track, a long roofed
/// hall over the car stopped there (along +z), and a building behind; at a tunnel's end, its portal.
fn draw_rail_station(s: Shapes) {
    s.bx([-12.0, -2.0, -40.0], [12.0, 1.4, 16.0], "liftConcrete", 0.3);
    s.bx([-13.0, -2.0, -46.0], [13.0, 20.0, -22.0], "liftConcrete", 0.8);
    s.bx([-10.0, 9.0, -46.4], [10.0, 16.0, -45.8], "liftGlass", 0.2);
    for x in [-11.0, 11.0] {
        for z in [-20.0, -6.0, 8.0] {
            s.bx([x - 0.6, 1.4, z - 0.6], [x + 0.6, 16.0, z + 0.6], "liftSteel", 0.2);
        }
    }
    s.bx([10.4, 1.4, -21.0], [10.8, 15.0, 15.0], "liftGlass", 0.2);
    // The hall's roof and the building's, and the snow on them, in its lift's status.
    s.tint(true);
    s.bx_tilt([-13.0, 16.0, -24.0], [13.0, 17.6, 17.0], "liftCanopy", 0.5, 0.03);
    s.bx([-12.0, 17.4, -23.0], [12.0, 18.2, 16.0], "snow", 0.4);
    s.bx([-14.0, 20.0, -47.0], [14.0, 21.6, -21.0], "liftCanopy", 0.5);
    s.bx([-13.0, 21.6, -46.0], [13.0, 22.4, -22.0], "snow", 0.4);
    s.tint(false);
}
pub fn rail_station() -> Mesh {
    build(draw_rail_station)
}

/// Where a lift goes on past the land's edge: a tall post topped by a red arrow pointing on (+z) the
/// way it goes, its foot on the ground. The arrow is two, one flat and one upright, so it shows from
/// above and from the side, whichever way it's seen.
fn draw_lift_exit(s: Shapes) {
    const K: f64 = 1.7; // as big as a gondola's pylon, to be seen from the resort's wide view
    const TOP: f64 = 46.0 * K;
    let head = [[-11.0 * K, 5.0 * K], [11.0 * K, 5.0 * K], [0.0, 24.0 * K]];
    s.lathe([0.0, -1.0, 0.0], [0.0, 1.0, 0.0], &[[0.0, 0.0], [3.2 * K, 0.0], [3.2 * K, 2.2 * K], [0.0, 2.2 * K]], "liftConcrete", 12);
    s.rod([0.0, 0.0, 0.0], [0.0, TOP + 8.0 * K, 0.0], 1.1 * K, "liftSteel");
    // Flat: the shaft, and its head tipped down into the level.
    s.bx([-5.0 * K, TOP - 0.6, -18.0 * K], [5.0 * K, TOP + 0.6, 5.0 * K], "liftAccent", 0.6);
    s.turned(0.0, [0.0, TOP, 0.0], PI / 2.0).prism(&head, -0.6, 0.6, "liftAccent");
    // Upright: the same, stood on edge along it.
    s.bx([-0.6, TOP - 5.0 * K, -18.0 * K], [0.6, TOP + 5.0 * K, 5.0 * K], "liftAccent", 0.6);
    s.turned(-PI / 2.0, [0.0, TOP, 0.0], 0.0).prism(&[[5.0 * K, -11.0 * K], [24.0 * K, 0.0], [5.0 * K, 11.0 * K]], -0.6, 0.6, "liftAccent");
}
pub fn lift_exit() -> Mesh {
    build(draw_lift_exit)
}

/// A piste's tunnel's portal: a concrete mouth facing (+z) the piste, dark inside, its body going
/// back into the slope, its foot on the ground and a little under it. Bare concrete on top, so it
/// shows on the snow from above.
fn draw_tunnel_portal(s: Shapes) {
    const K: f64 = 1.5; // big enough to be seen from a resort's wide view
    let (half, high, deep, sunk, wall) = (13.0 * K, 19.0 * K, 34.0 * K, 6.0 * K, 2.6 * K);
    // The walls, the lintel, and the body behind, all one block of concrete round the opening.
    s.bx([-half - wall, -sunk, -deep], [-half, high, 0.0], "liftConcrete", 0.6);
    s.bx([half, -sunk, -deep], [half + wall, high, 0.0], "liftConcrete", 0.6);
    s.bx([-half - wall, high, -deep], [half + wall, high + wall, 0.0], "liftConcrete", 0.6);
    // A face round the opening, standing out a little, and wing walls holding back the slope.
    let face = wall + K;
    s.bx([-half - face, -sunk, -0.2], [-half, high + face, 1.5 * K], "liftConcrete", 0.4);
    s.bx([half, -sunk, -0.2], [half + face, high + face, 1.5 * K], "liftConcrete", 0.4);
    s.bx([-half, high, -0.2], [half, high + face, 1.5 * K], "liftConcrete", 0.4);
    for side in [-1.0, 1.0] {
        let x = side * (half + face - K);
        s.bx([x - K, -sunk, 1.5 * K], [x + K, high * 0.45, 10.0 * K], "liftConcrete", 0.4);
    }
    // Dark inside, a little back from the mouth.
    s.bx([-half, -sunk, -deep + 1.0], [half, high, -1.5], "liftDark", 0.2);
}
pub fn tunnel_portal() -> Mesh {
    build(draw_tunnel_portal)
}

/// A lift station's status, as a ball over it in its lift's status (open green, closed red: the whole of it tinted,
/// models.wgsl's stationPaint), its foot at the model's origin, radius 1, so an instance's size is its radius in
/// model units.
fn draw_status_ball(s: Shapes) {
    s.tint(true);
    // Rounder than a ball's usual eight steps pole to pole: it's seen whole, often big on the picture.
    let profile: Vec<[f64; 2]> = (0..=12).map(|i| PI * f64::from(12 - i) / 12.0).map(|a| [a.sin(), a.cos()]).collect();
    s.lathe_smooth([0.0, 1.0, 0.0], [0.0, 1.0, 0.0], &profile, "liftAccent", 20);
}
pub fn status_ball() -> Mesh {
    build(draw_status_ball)
}
