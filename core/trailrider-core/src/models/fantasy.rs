//! The fantasy world's models: a rope lift for the ski days (swing benches, cabins or T-bars), and an
//! old countryside of thatched cottages, a watchtower, a castle keep, a windmill, a well and a
//! roadside shrine, with oaks, birches, firs, a dead tree and standing stones. Built from the same
//! solid shapes as the lift, in model units: a pixel of the wide view, with the pines PROP_SIZE (12)
//! tall. Each stands on the origin, its front toward +z, and goes a little into the ground, for
//! slopes. Ported from the engine's fantasyModel.ts.

use super::lift::{
    CABIN, Cabin, SEAT_Y, SINK, Seat, TBAR_EMPTY, TBAR_RIDDEN, TBAR_STRETCH_BELOW, TBarColors, build_ridden, draw_deck, draw_t_bar,
};
use super::parts::FANTASY;
use super::shapes::{Color, Mesh, Shapes, V3, build, build_with};
use crate::look::look;
use std::f64::consts::PI;

const AS_DRAWN: V3 = [0.0, 0.0, 0.0];

/// A roof of two slabs from eaves at `eave_y`, `half_depth` out from the middle, up to a ridge along x.
fn slab_roof(s: Shapes, half_width: f64, half_depth: f64, eave_y: f64, ridge_y: f64, color: Color, thick: f64) {
    let slope = (ridge_y - eave_y).atan2(half_depth);
    let length = super::shapes::hypot(&[ridge_y - eave_y, half_depth]) + thick * 0.7;
    for side in [-1.0, 1.0] {
        // Centred on its slope, lifted by half its thickness, then leant to the slope.
        let (z, y) = ((side * half_depth) / 2.0, (eave_y + ridge_y) / 2.0);
        let (nz, ny) = (side * slope.sin(), slope.cos());
        let (cz, cy) = (z + (nz * thick) / 2.0, y + (ny * thick) / 2.0);
        // A positive lean lifts the +z end, so the front slab leans back toward the ridge.
        s.bx_tilt(
            [-half_width, cy - thick / 2.0, cz - length / 2.0],
            [half_width, cy + thick / 2.0, cz + length / 2.0],
            color,
            0.5,
            -side * slope,
        );
    }
}

/// A thatched cottage: white walls in a dark timber frame on a stone footing, lit windows, a chimney.
/// The house's counterpart, about as tall, its thatch in place of the roof's color.
fn draw_cottage(s: Shapes, roof: Color) {
    let (w, d, h, ridge) = (6.0, 4.4, 6.4, 12.6);
    s.bx([-w - 0.4, -SINK, -d - 0.4], [w + 0.4, 0.7, d + 0.4], "stone", 0.5);
    s.bx([-w, 0.0, -d], [w, h, d], "plaster", 0.3);
    // The timber frame: corner posts, a rail at sill height, a beam under the eaves, braces.
    for x in [-w, w] {
        for z in [-d, d] {
            s.bx([x - 0.45, 0.4, z - 0.45], [x + 0.45, h + 0.2, z + 0.45], "timber", 0.2);
        }
    }
    for z in [-d, d] {
        s.bx([-w, 2.9, z - 0.35], [w, 3.5, z + 0.35], "timber", 0.15);
        s.bx([-w, h - 0.6, z - 0.35], [w, h, z + 0.35], "timber", 0.15);
    }
    for side in [-1.0, 1.0] {
        s.rod_n([side * w, 3.2, d + 0.1], [side * (w - 2.4), h - 0.3, d + 0.1], 0.3, "timber", 0.3, 6);
    }
    // The door and two windows with shutters at the front, one at the back.
    s.bx([-1.1, 0.4, d - 0.2], [1.1, 4.8, d + 0.35], "timber", 0.2);
    for x in [-3.6, 3.6] {
        s.bx([x - 0.9, 3.7, d - 0.2], [x + 0.9, 5.4, d + 0.3], "lamp", 0.15);
        for side in [-1.0, 1.0] {
            s.bx([x + side * 1.5 - 0.5, 3.6, d + 0.2], [x + side * 1.5 + 0.5, 5.5, d + 0.5], "timber", 0.15);
        }
    }
    s.bx([-0.9, 3.7, -d - 0.3], [0.9, 5.4, -d + 0.2], "lamp", 0.15);
    // The gables, in plaster under the thatch, each with a king post.
    for side in [-1.0, 1.0] {
        s.turned(PI / 2.0, AS_DRAWN, 0.0).prism(
            &[[-d, h - 0.1], [d, h - 0.1], [0.0, ridge - 0.8]],
            if side > 0.0 { w - 0.3 } else { -w - 0.1 },
            if side > 0.0 { w + 0.1 } else { -w + 0.3 },
            "plaster",
        );
        s.rod_n([side * (w + 0.15), h, 0.0], [side * (w + 0.15), ridge - 1.4, 0.0], 0.35, "timber", 0.35, 6);
    }
    // A thick thatch, its edge darker, and a stone chimney through it.
    slab_roof(s, w + 1.3, d + 1.6, h - 0.6, ridge, roof, 1.8);
    s.bx([-w - 1.3, ridge - 0.5, -0.9], [w + 1.3, ridge + 0.6, 0.9], if roof == "thatchDark" { "timber" } else { "thatchDark" }, 0.5);
    s.bx([w - 3.2, 4.0, -2.4], [w - 1.4, ridge + 2.6, -0.6], "stone", 0.3);
    s.bx([w - 3.4, ridge + 2.2, -2.6], [w - 1.2, ridge + 2.9, -0.4], "stoneDark", 0.2);
}

/// The cottages, by the house they stand for: fresh thatch, mossy, weathered, as the houses' three roofs.
pub const COTTAGE_ROOFS: [Color; 3] = ["thatch", "moss", "thatchDark"];
pub fn cottage(roof: Color) -> Mesh {
    build(|s| draw_cottage(s, roof))
}

/// A wooden watchtower on four splayed legs, braced, with a railed lookout under a pointed roof.
pub fn watchtower() -> Mesh {
    build(|s| {
        let (deck, foot, top) = (16.0, 3.4, 2.4);
        let legs: [[f64; 2]; 4] = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
        for [x, z] in legs {
            s.rod_n([x * foot, -SINK, z * foot], [x * top, deck, z * top], 0.55, "timber", 0.5, 6);
        }
        // Cross braces on each side, in two storeys.
        for (k, [x, z]) in legs.into_iter().enumerate() {
            let [x2, z2] = legs[(k + 1) % 4];
            let at = |lx: f64, lz: f64, y: f64| -> V3 {
                let r = foot + ((top - foot) * (y + SINK)) / (deck + SINK);
                [lx * r, y, lz * r]
            };
            for (y0, y1) in [(1.0, 8.0), (8.0, 15.0)] {
                s.rod_n(at(x, z, y0), at(x2, z2, y1), 0.28, "timber", 0.28, 5);
                s.rod_n(at(x2, z2, y0), at(x, z, y1), 0.28, "timber", 0.28, 5);
            }
        }
        s.bx([-4.0, deck, -4.0], [4.0, deck + 1.0, 4.0], "timber", 0.3);
        // A breastwork of planks, open above, then posts up to the roof.
        for side in [-1.0, 1.0] {
            s.bx([-3.8, deck + 1.0, side * 3.8 - 0.25], [3.8, deck + 2.6, side * 3.8 + 0.25], "deadWood", 0.15);
            s.bx([side * 3.8 - 0.25, deck + 1.0, -3.8], [side * 3.8 + 0.25, deck + 2.6, 3.8], "deadWood", 0.15);
        }
        for [x, z] in legs {
            s.rod_n([x * 3.5, deck + 1.0, z * 3.5], [x * 3.5, deck + 5.6, z * 3.5], 0.3, "timber", 0.3, 5);
        }
        // The roof: a square pyramid of shingles, turned square to the deck, with a pennant on top.
        s.turned(PI / 4.0, AS_DRAWN, 0.0).lathe([0.0, deck + 5.4, 0.0], [0.0, 1.0, 0.0], &[[0.0, 0.0], [7.0, 0.0], [0.0, 6.4]], "slate", 4);
        s.rod_n([0.0, deck + 11.0, 0.0], [0.0, deck + 14.5, 0.0], 0.18, "timber", 0.18, 5);
        s.bx([0.1, deck + 13.0, -0.12], [3.0, deck + 14.3, 0.12], "banner", 0.05);
    })
}

/// A round stone keep under a tall slate cone, crenellated, with a stub of curtain wall and a banner.
pub fn keep() -> Mesh {
    build(|s| {
        let (r, top) = (7.0, 22.0);
        s.lathe(
            [0.0, -SINK, 0.0],
            [0.0, 1.0, 0.0],
            &[[0.0, 0.0], [r + 0.8, 0.0], [r + 0.4, 3.2], [r, 4.0], [r - 0.4, top], [0.0, top]],
            "stone",
            14,
        );
        // The wall walk sticks out on corbels, with merlons round it.
        s.lathe(
            [0.0, top - 1.0, 0.0],
            [0.0, 1.0, 0.0],
            &[[0.0, 0.0], [r - 0.3, 0.0], [r + 0.9, 1.4], [r + 0.9, 3.2], [0.0, 3.2]],
            "stone",
            14,
        );
        for k in 0..10 {
            let yaw = (f64::from(k) * 2.0 * PI) / 10.0;
            s.turned(yaw, AS_DRAWN, 0.0).bx([-1.0, top + 2.0, r - 0.2], [1.0, top + 4.2, r + 0.9], "stone", 0.25);
        }
        s.lathe([0.0, top + 1.8, 0.0], [0.0, 1.0, 0.0], &[[0.0, 0.0], [r - 1.2, 0.0], [0.0, 13.0]], "slate", 14);
        s.rod_n([0.0, top + 14.0, 0.0], [0.0, top + 19.0, 0.0], 0.22, "timber", 0.22, 5);
        s.bx([0.1, top + 16.4, -0.15], [4.2, top + 18.6, 0.15], "banner", 0.05);
        // Arrow slits and the door, toward the front.
        for (yaw, y) in [(0.0, 10.0), (0.8, 15.0), (-0.8, 15.0), (0.0, 17.0)] {
            s.turned(yaw, AS_DRAWN, 0.0).bx([-0.35, y, r - 0.6], [0.35, y + 2.6, r + 0.1], "timber", 0.15);
        }
        s.bx([-1.6, 0.0, r - 0.6], [1.6, 5.6, r + 0.5], "timber", 0.3);
        s.rod_n([-1.6, 5.6, r + 0.1], [1.6, 5.6, r + 0.1], 0.5, "stoneDark", 0.5, 6);
        // A length of curtain wall off to the side, with its own merlons.
        s.bx([r - 1.0, -SINK, -2.2], [r + 13.0, 10.0, 2.2], "stone", 0.4);
        let mut x = r + 0.5;
        while x < r + 13.0 {
            s.bx([x, 10.0, -2.2], [x + 1.6, 12.0, 2.2], "stone", 0.25);
            x += 2.8;
        }
        s.bx([r - 1.0, 8.2, -2.6], [r + 13.0, 8.8, 2.6], "stoneDark", 0.2);
    })
}

/// The windmill's tower: a tapering plastered tower on a stone footing, with a thatched cap.
pub fn windmill() -> Mesh {
    build(|s| {
        s.lathe([0.0, -SINK, 0.0], [0.0, 1.0, 0.0], &[[0.0, 0.0], [5.6, 0.0], [5.4, 3.2], [0.0, 3.2]], "stone", 8);
        s.lathe([0.0, 0.6, 0.0], [0.0, 1.0, 0.0], &[[0.0, 0.0], [4.8, 0.0], [3.4, 16.0], [0.0, 16.0]], "plaster", 8);
        s.lathe([0.0, 16.2, 0.0], [0.0, 1.0, 0.0], &[[0.0, 0.0], [4.4, 0.0], [3.8, 1.6], [1.4, 4.6], [0.0, 5.0]], "thatch", 8);
        s.bx([-1.0, 0.6, 3.8], [1.0, 4.6, 4.9], "timber", 0.2);
        s.bx([-0.7, 8.6, 3.2], [0.7, 10.2, 4.3], "lamp", 0.15);
        s.bx([-0.6, 15.6, 3.2], [0.6, 18.2, 6.2], "timber", 0.2); // the windshaft's housing
    })
}

/// Where the sails' hub sits on the windmill's tower, which faces +z.
pub const WINDMILL_HUB: V3 = [0.0, 17.0, 6.4];

/// The windmill's four sails round their hub at the origin, facing +x and turning about it, so an
/// instance's pitch turns them. Placed on a windmill, an instance is turned a quarter less than it.
pub fn windmill_sails() -> Mesh {
    build(|s| {
        s.ball([0.0, 0.0, 0.0], 1.0, "timber");
        for k in 0..4 {
            // Each sail drawn pointing up, then turned into place round the hub.
            let sail = s.turned(0.0, AS_DRAWN, (f64::from(k) * PI) / 2.0);
            sail.rod_n([0.3, 0.0, 0.0], [0.3, 14.0, 0.0], 0.35, "timber", 0.3, 6);
            sail.bx([0.1, 3.0, 0.4], [0.5, 13.6, 3.4], "sail", 0.15);
            for y in [5.5, 8.5, 11.5] {
                sail.bx([0.4, y - 0.15, 0.2], [0.7, y + 0.15, 3.6], "timber", 0.05);
            }
        }
    })
}

/// A stone well under a little shingled roof, with its bucket.
pub fn well() -> Mesh {
    build(|s| {
        s.lathe([0.0, -SINK, 0.0], [0.0, 1.0, 0.0], &[[2.6, 0.0], [3.2, 0.0], [3.2, SINK + 2.4], [2.6, SINK + 2.4]], "stone", 10);
        s.lathe([0.0, -SINK, 0.0], [0.0, 1.0, 0.0], &[[0.0, SINK + 1.6], [2.7, SINK + 1.6], [0.0, SINK + 1.6]], "stoneDark", 10);
        for side in [-1.0, 1.0] {
            s.rod_n([side * 2.9, 1.5, 0.0], [side * 2.9, 7.4, 0.0], 0.3, "timber", 0.3, 6);
        }
        s.rod_n([-3.3, 6.2, 0.0], [3.3, 6.2, 0.0], 0.22, "timber", 0.22, 6);
        s.rod_n([0.0, 6.2, 0.0], [0.0, 4.2, 0.0], 0.06, "stoneDark", 0.06, 4);
        s.lathe([0.0, 3.2, 0.0], [0.0, 1.0, 0.0], &[[0.0, 0.0], [0.7, 0.0], [0.8, 1.1], [0.0, 1.1]], "timber", 8);
        s.turned(PI / 2.0, AS_DRAWN, 0.0).prism(&[[-2.4, 7.0], [2.4, 7.0], [0.0, 9.4]], -3.8, 3.8, "slate");
    })
}

/// A roadside shrine: a small roofed niche with a lamp in it, on a post.
pub fn shrine() -> Mesh {
    build(|s| {
        s.bx([-0.45, -SINK, -0.45], [0.45, 4.6, 0.45], "timber", 0.15);
        s.bx([-1.5, 4.4, -1.1], [1.5, 7.2, 1.1], "timber", 0.25);
        s.bx([-1.0, 4.9, 0.6], [1.0, 6.7, 1.25], "plaster", 0.15);
        s.bx([-0.35, 5.2, 1.0], [0.35, 6.2, 1.4], "lamp", 0.1);
        s.turned(PI / 2.0, AS_DRAWN, 0.0).prism(&[[-1.9, 7.0], [1.9, 7.0], [0.0, 8.8]], -2.0, 2.0, "slate");
        s.rod_n([0.0, 8.6, 0.0], [0.0, 9.8, 0.0], 0.15, "timber", 0.15, 4);
    })
}

/// A broad oak: a thick, forked trunk under a crown of round clumps.
pub fn oak() -> Mesh {
    build(|s| {
        s.rod_n([0.0, -SINK, 0.0], [0.0, 6.0, 0.0], 1.5, "timber", 1.0, 8);
        s.pipe(&[[0.0, 5.0, 0.0], [2.8, 8.0, 0.6], [4.4, 9.4, 1.0]], 0.6, "timber");
        s.pipe(&[[0.0, 5.4, 0.0], [-2.6, 8.4, -0.8], [-4.0, 9.6, -1.2]], 0.6, "timber");
        let clumps: [(V3, f64, Color); 6] = [
            ([0.0, 11.0, 0.0], 5.0, "leaf"),
            ([4.0, 9.6, 1.2], 3.6, "leafDark"),
            ([-4.0, 10.0, -1.0], 3.8, "leafDark"),
            ([1.0, 14.0, -1.2], 3.4, "leaf"),
            ([-1.6, 9.2, 3.2], 3.2, "leaf"),
            ([2.0, 9.6, -3.0], 3.0, "leafDark"),
        ];
        for (at, r, color) in clumps {
            s.ball_n(at, r, color, PI, 10);
        }
    })
}

/// A slim birch: a white trunk with dark marks, and a small, light crown.
pub fn birch() -> Mesh {
    build(|s| {
        s.rod_n([0.0, -SINK, 0.0], [0.4, 12.0, 0.0], 0.6, "birch", 0.35, 7);
        for (y, side) in [(1.6, 1.0), (3.4, -1.0), (5.6, 1.0), (7.4, -1.0)] {
            s.bx([side * 0.2 - 0.45, y, 0.3], [side * 0.2 + 0.45, y + 0.35, 0.65], "birchMark", 0.1);
        }
        for (at, r) in [([0.3, 9.4, 0.0], 2.8), ([0.9, 11.6, 0.5], 2.2), ([-0.6, 12.6, -0.4], 1.7), ([1.4, 8.6, -1.0], 1.6)] {
            s.ball_n(at, r, "birchLeaf", PI, 9);
        }
    })
}

/// A dark fir, narrow, in four tiers, with snow on the top two if `snowy`: the pine's counterpart,
/// as tall as it (PROP_SIZE, 12).
fn draw_fir(s: Shapes, snowy: bool) {
    s.rod_n([0.0, -SINK, 0.0], [0.0, 2.0, 0.0], 0.45, "timber", 0.45, 6);
    // Each tier's bottom, height and radius.
    let tiers: [[f64; 3]; 4] = [[1.1, 5.0, 3.4], [3.5, 4.9, 2.8], [5.9, 4.5, 2.1], [8.0, 4.0, 1.45]];
    for [bottom, height, r] in tiers {
        s.lathe([0.0, bottom, 0.0], [0.0, 1.0, 0.0], &[[0.0, 0.0], [r, 0.0], [0.0, height]], "fir", 7);
    }
    if !snowy {
        return;
    }
    for [bottom, height, r] in &tiers[2..] {
        let from = bottom + height * 0.45;
        let cap = r * 0.55 * 1.08;
        s.lathe([0.0, from, 0.0], [0.0, 1.0, 0.0], &[[0.0, 0.0], [cap, 0.0], [0.0, bottom + height - from + 0.25]], "snow", 7);
    }
}
pub fn fir() -> Mesh {
    build(|s| draw_fir(s, false))
}
pub fn snowy_fir() -> Mesh {
    build(|s| draw_fir(s, true))
}

/// A dead tree, bare and crooked, for the darker woods.
pub fn dead_tree() -> Mesh {
    build(|s| {
        s.rod_n([0.0, -SINK, 0.0], [0.6, 5.0, 0.2], 1.1, "deadWood", 0.7, 7);
        s.pipe(&[[0.6, 5.0, 0.2], [-0.4, 8.6, -0.3], [0.8, 11.6, 0.4]], 0.6, "deadWood");
        s.pipe(&[[0.4, 6.0, 0.1], [3.0, 7.6, 0.8], [4.6, 10.0, 0.4], [5.8, 10.6, 0.8]], 0.38, "deadWood");
        s.pipe(&[[-0.2, 7.6, -0.2], [-3.0, 9.4, -1.0], [-3.8, 11.8, -0.6]], 0.34, "deadWood");
        s.pipe(&[[0.2, 9.8, 0.0], [1.8, 12.4, -1.4]], 0.26, "deadWood");
    })
}

/// Three standing stones, leaning a little, moss on their tops.
pub fn standing_stones() -> Mesh {
    build(|s| {
        // Each stone's x, z, height, lean and turn.
        let stones: [[f64; 5]; 3] = [[-4.0, 0.0, 7.0, 0.1, 0.2], [1.0, -2.0, 9.0, -0.06, -0.3], [4.6, 2.4, 5.6, 0.14, 0.9]];
        for [x, z, h, tilt, yaw] in stones {
            let stone = s.turned(yaw, [x, 0.0, z], 0.0);
            stone.bx_tilt([-1.2, -SINK, -0.8], [1.2, h, 0.8], "stoneDark", 0.6, tilt);
            stone.bx_tilt([-1.05, h - 0.6, -0.65], [1.05, h + 0.25, 0.65], "moss", 0.4, tilt);
        }
    })
}

/*
 * The rope lift: the steel lift's parts remade in timber and rope, to the same measurements, so it
 * runs the same way: hemp rope over wooden pulleys on A-frame towers, wooden carriers hanging from
 * it (below), and terminals with a wooden bullwheel under a thatched roof. Everything that holds a
 * wheel up stands behind it, out of the way of the carriers swinging round.
 */

fn cable_height() -> f64 {
    look().lift3d.cable_height
}
fn cable_gap() -> f64 {
    look().lift3d.cable_gap
}

/// A wooden bullwheel at z, at rope height: a rim on spokes round an iron-banded hub.
fn wooden_wheel(s: Shapes, z: f64) {
    let (y, r) = (cable_height(), cable_gap());
    s.lathe(
        [0.0, y, z],
        [0.0, 1.0, 0.0],
        &[[r - 1.8, -1.0], [r + 0.4, -1.0], [r, 0.0], [r + 0.4, 1.0], [r - 1.8, 1.0], [r - 1.8, -1.0]],
        "timber",
        20,
    );
    for k in 0..8 {
        let a = (f64::from(k) * PI) / 4.0;
        s.rod_n([0.0, y, z], [(r - 1.2) * a.cos(), y, z + (r - 1.2) * a.sin()], 0.6, "deadWood", 0.5, 6);
    }
    s.lathe([0.0, y - 2.0, z], [0.0, 1.0, 0.0], &[[0.0, 0.0], [2.0, 0.0], [2.0, 1.4], [1.4, 2.2], [1.4, 5.0], [0.0, 5.0]], "stoneDark", 12);
}

/// A thatched hood over a wheel from z0 to z1, on a ceiling of planks, ridge front to back.
fn hood(s: Shapes, half: f64, z0: f64, z1: f64) {
    let y = cable_height();
    s.bx([-half + 0.6, y + 2.4, z0 + 0.6], [half - 0.6, y + 3.6, z1 - 0.6], "timber", 0.4);
    let along = s.turned(PI / 2.0, [0.0, 0.0, (z0 + z1) / 2.0], 0.0);
    slab_roof(along, (z1 - z0) / 2.0 + 1.0, half + 1.6, y + 3.2, y + 10.5, "thatch", 1.8);
    along.bx([-(z1 - z0) / 2.0 - 1.0, y + 9.9, -1.0], [(z1 - z0) / 2.0 + 1.0, y + 11.2, 1.0], "thatchDark", 0.5);
}

/// A tower: an A-frame of two timber legs on stone footings, a crossbeam, a pulley under each rope.
pub fn rope_tower() -> Mesh {
    let (foot, gap) = (-cable_height(), cable_gap());
    build_with(foot + 3.5, 1.0, |s| {
        let leg_at = |y: f64| 7.0 + ((y - foot) * (2.6 - 7.0)) / (-4.5 - foot); // the leg's x at height y
        for side in [-1.0, 1.0] {
            s.lathe(
                [side * 7.0, foot - 1.0, 0.0],
                [0.0, 1.0, 0.0],
                &[[0.0, 0.0], [2.4, 0.0], [2.4, 2.2], [1.7, 3.0], [0.0, 3.0]],
                "stone",
                8,
            );
            s.rod_n([side * 7.0, foot, 0.0], [side * 2.6, -4.5, 0.0], 1.0, "timber", 0.8, 7);
            // A prop fore and aft keeps it standing against the pull of the rope.
            for z in [-1.0, 1.0] {
                s.rod_n([side * 5.6, foot, z * 5.0], [side * leg_at(-12.0), -12.0, 0.0], 0.55, "timber", 0.5, 6);
            }
        }
        for (a, b) in [(-20.0, -10.0), (-10.0, -20.0)] {
            s.rod_n([-leg_at(a), a, 0.0], [leg_at(b), b, 0.0], 0.45, "timber", 0.45, 6);
        }
        s.bx([-gap - 2.8, -5.8, -1.2], [gap + 2.8, -3.4, 1.2], "timber", 0.4);
        for side in [-1.0, 1.0] {
            let x = side * gap;
            // Rope lashed round where the leg meets the beam, then the pulley in its cheeks.
            s.ball_n([side * 2.8, -4.6, 0.0], 1.2, "rope", PI, 8);
            s.bx([x - 1.05, -3.8, -1.0], [x - 0.65, -0.8, 1.0], "timber", 0.15);
            s.bx([x + 0.65, -3.8, -1.0], [x + 1.05, -0.8, 1.0], "timber", 0.15);
            s.wheel([x, -1.8, 0.0], [1.0, 0.0, 0.0], 1.8, 0.55, "deadWood");
            s.ball([x, -1.8, 0.0], 0.5, "stoneDark");
        }
        // A lantern hanging from the middle of the beam.
        s.rod_n([0.0, -5.8, 0.0], [0.0, -7.6, 0.0], 0.08, "stoneDark", 0.08, 4);
        s.bx([-0.6, -9.2, -0.6], [0.6, -7.6, 0.6], "lamp", 0.2);
        s.bx([-0.8, -7.8, -0.8], [0.8, -7.4, 0.8], "stoneDark", 0.15);
    })
}

/// A terminal: the wheel under a thatched hood on a timber post, the winch hut and its treadwheel behind.
pub fn rope_station() -> Mesh {
    build(|s| {
        let (y, gap) = (cable_height(), cable_gap());
        let (half, back, front) = (gap + 3.0, -22.0, gap + 3.0);
        draw_deck(s, -10.0, 20.0, "stone", "timber", "timber");
        wooden_wheel(s, 0.0);
        s.lathe([0.0, -1.0, -19.5], [0.0, 1.0, 0.0], &[[0.0, 0.0], [4.4, 0.0], [4.4, 2.2], [3.4, 3.2], [0.0, 3.2]], "stone", 10);
        s.rod_n([0.0, 0.0, -19.5], [0.0, y + 3.0, -19.5], 2.4, "timber", 2.1, 10);
        s.rod_n([0.0, y - 6.0, -19.5], [0.0, y + 2.5, -8.0], 0.8, "timber", 0.8, 6); // a brace up to the hood
        hood(s, half, back, front);

        // The winch hut, timber-framed under thatch.
        let (h0, h1) = (-37.0, -24.0);
        s.bx([-8.5, -SINK, h0 - 1.0], [8.5, 0.6, h1 + 1.0], "stone", 0.6);
        s.bx([-7.5, 0.0, h0], [7.5, 9.5, h1], "plaster", 0.4);
        for x in [-7.5, 7.5] {
            for z in [h0, h1] {
                s.bx([x - 0.5, 0.4, z - 0.5], [x + 0.5, 9.7, z + 0.5], "timber", 0.2);
            }
        }
        s.bx([-7.5, 4.4, h1 - 0.35], [7.5, 5.0, h1 + 0.35], "timber", 0.15);
        s.bx([-1.6, 0.4, h1 - 0.2], [1.6, 6.6, h1 + 0.4], "timber", 0.3);
        s.bx([3.4, 5.6, h1 - 0.2], [5.4, 7.6, h1 + 0.3], "lamp", 0.15);
        slab_roof(s.turned(0.0, [0.0, 0.0, (h0 + h1) / 2.0], 0.0), 9.2, (h1 - h0) / 2.0 + 1.6, 8.8, 15.6, "thatch", 1.8);

        // The treadwheel beside it, that winds the rope: a tall wheel on an axle between two trestles.
        let wheel_at: V3 = [-14.0, 9.0, -30.0];
        let r = 8.0;
        s.lathe(wheel_at, [1.0, 0.0, 0.0], &[[r - 1.2, -1.8], [r, -1.8], [r, 1.8], [r - 1.2, 1.8], [r - 1.2, -1.8]], "timber", 22);
        for k in 0..6 {
            let a = (f64::from(k) * PI) / 3.0;
            s.rod_n(
                [wheel_at[0], wheel_at[1], wheel_at[2]],
                [wheel_at[0], wheel_at[1] + (r - 0.6) * a.sin(), wheel_at[2] + (r - 0.6) * a.cos()],
                0.45,
                "deadWood",
                0.4,
                5,
            );
        }
        s.rod_n([wheel_at[0] - 3.0, wheel_at[1], wheel_at[2]], [wheel_at[0] + 6.5, wheel_at[1], wheel_at[2]], 0.7, "stoneDark", 0.7, 8);
        for dx in [-3.0, 3.0] {
            for dz in [-4.0, 4.0] {
                s.rod_n([wheel_at[0] + dx, -SINK, wheel_at[2] + dz], [wheel_at[0] + dx, wheel_at[1], wheel_at[2]], 0.6, "timber", 0.5, 6);
            }
        }
    })
}

/// Where two lifts meet: a wheel for each under one long hood, its posts beside the middle, a hut to the side.
pub fn rope_middle_station() -> Mesh {
    build(|s| {
        let (y, gap) = (cable_height(), cable_gap());
        let half = look().lift3d.middle_gap / 2.0;
        let hood_half = gap + 2.5;
        let end = half + gap + 3.0;
        draw_deck(s, -half - 12.0, half + 12.0, "stone", "timber", "timber");
        wooden_wheel(s, -half);
        wooden_wheel(s, half);
        for side in [-1.0, 1.0] {
            s.lathe(
                [side * hood_half, -1.0, 0.0],
                [0.0, 1.0, 0.0],
                &[[0.0, 0.0], [3.4, 0.0], [3.4, 2.2], [2.6, 3.2], [0.0, 3.2]],
                "stone",
                10,
            );
            s.rod_n([side * hood_half, 0.0, 0.0], [side * hood_half, y + 3.0, 0.0], 2.1, "timber", 1.8, 10);
        }
        hood(s, hood_half + 0.5, -end, end);
        s.bx([15.5, -SINK, -7.5], [29.0, 0.6, 7.5], "stone", 0.6);
        s.bx([16.0, 0.0, -6.5], [28.0, 9.5, 6.5], "plaster", 0.4);
        for x in [16.0, 28.0] {
            for z in [-6.5, 6.5] {
                s.bx([x - 0.5, 0.4, z - 0.5], [x + 0.5, 9.7, z + 0.5], "timber", 0.2);
            }
        }
        s.bx([15.7, 0.4, -1.8], [16.4, 6.6, 1.8], "timber", 0.3);
        s.bx([20.0, 5.4, 6.2], [24.0, 7.6, 6.8], "lamp", 0.15);
        s.turned(PI / 2.0, [22.0, 0.0, 0.0], 0.0).prism(&[[-8.0, 9.2], [8.0, 9.2], [0.0, 15.0]], -7.4, 7.4, "thatch");
    })
}

/// The rope through the points, round in a closed loop.
pub fn rope_loop(points: &[V3]) -> Mesh {
    super::lift::cable_loop(points, "rope", 0.55)
}

/*
 * The rope lift's other carriers, each the counterpart of a steel one, to its measurements: a swing
 * bench for the chair, a little timber-framed cabin for the gondola, a wooden T-bar on a spool of
 * rope. Their riders are the fantasy skier, hooded, on wooden skis.
 */

/// A swing bench, its grip on the rope at the origin: hung on four ropes from a yoke, a blanket on the seat.
fn draw_rope_chair(s: Shapes) {
    let seat = SEAT_Y;
    s.bx([-1.1, -1.4, -2.2], [1.1, 1.4, 2.2], "timber", 0.5);
    s.rod_n([0.0, -1.0, 0.0], [0.0, -3.4, 0.0], 0.4, "stoneDark", 0.4, 6); // an iron hook down to the yoke
    s.bx([-6.8, -4.6, -0.8], [6.8, -3.2, 0.8], "timber", 0.4);
    s.ball_n([0.0, -3.9, 0.0], 1.1, "rope", PI, 8);
    for side in [-1.0, 1.0] {
        let x = side * 6.3;
        for z in [-3.0, 3.0] {
            s.rod_n([x, -3.9, 0.0], [x, seat - 0.8, z], 0.32, "rope", 0.32, 6);
        }
        s.ball_n([x, -3.9, 0.0], 0.75, "rope", PI, 8);
        // The backrest's posts, leaning back.
        s.rod_n([side * 5.9, seat - 0.8, -3.2], [side * 5.9, seat + 6.0, -4.3], 0.42, "timber", 0.42, 6);
    }
    s.bx([-6.6, seat - 1.7, -3.4], [6.6, seat - 0.4, 3.6], "timber", 0.4);
    s.bx([-5.6, seat - 0.6, -3.1], [5.6, seat, 3.3], "banner", 0.5);
    s.bx_tilt([-6.2, seat + 1.4, -4.2], [6.2, seat + 2.8, -3.3], "timber", 0.4, 0.12);
    s.bx_tilt([-6.2, seat + 3.8, -4.5], [6.2, seat + 5.2, -3.6], "timber", 0.4, 0.12);
    // The bar across the front, lashed to the front ropes where they pass, with a plank for the skis under it.
    let bar_y = -13.8;
    let bar_z = (3.0 * (-3.9 - bar_y)) / (-3.9 - seat + 0.8);
    s.rod_n([-6.3, bar_y, bar_z], [6.3, bar_y, bar_z], 0.45, "deadWood", 0.45, 8);
    for side in [-1.0, 1.0] {
        s.ball_n([side * 6.3, bar_y, bar_z], 0.65, "rope", PI, 8);
        s.rod_n([side * 5.2, bar_y, bar_z], [side * 5.2, -22.0, 3.2], 0.2, "rope", 0.2, 5);
    }
    s.bx([-5.6, -22.6, 2.2], [5.6, -21.9, 4.2], "timber", 0.25);
}

pub fn rope_chair() -> Mesh {
    build(draw_rope_chair)
}
pub fn ridden_rope_chair() -> Mesh {
    build_ridden(draw_rope_chair, Seat::Chair, &FANTASY, f64::NEG_INFINITY)
}

/// A cabin, its grip on the rope at the origin, built like the cottages: plaster walls to the sill
/// in a timber frame, open windows above, a slate roof with its ridge along the rope, a lantern at
/// the front, wooden skis in the rack at the back.
fn draw_rope_cabin(s: Shapes, skis: bool) {
    let Cabin { half: w, depth: d, floor, sill, .. } = CABIN;
    let (eave, ridge) = (-6.4, -3.2);
    let sign = |z: f64| {
        if z > 0.0 {
            1.0
        } else if z < 0.0 {
            -1.0
        } else {
            z
        }
    };
    s.bx([-1.1, -1.4, -2.2], [1.1, 1.4, 2.2], "timber", 0.5);
    s.rod_n([0.0, -1.0, 0.0], [0.0, ridge, 0.0], 0.5, "stoneDark", 0.5, 6);
    s.ball_n([0.0, -1.6, 0.0], 0.8, "stoneDark", PI, 8);
    // The walls, the frame round them, and a plank ceiling.
    s.bx([-w, floor - 1.4, -d], [w, sill, d], "plaster", 0.3);
    s.bx([-w - 0.3, floor - 1.9, -d - 0.3], [w + 0.3, floor - 0.8, d + 0.3], "timber", 0.25);
    s.bx([-w - 0.3, sill - 0.3, -d - 0.3], [w + 0.3, sill + 0.5, d + 0.3], "timber", 0.25);
    s.bx([-w - 0.3, eave - 0.6, -d - 0.3], [w + 0.3, eave + 0.2, d + 0.3], "timber", 0.25);
    for x in [-w, w] {
        for z in [-d, d] {
            s.bx([x - 0.55, floor - 1.4, z - 0.55], [x + 0.55, eave, z + 0.55], "timber", 0.2);
        }
    }
    for z in [-d, d] {
        s.bx([-0.4, sill, z - 0.4], [0.4, eave, z + 0.4], "timber", 0.15);
        for side in [-1.0, 1.0] {
            s.rod_n([side * w, floor - 0.6, z + sign(z) * 0.1], [side * (w - 3.0), sill, z + sign(z) * 0.1], 0.3, "timber", 0.3, 6);
        }
        // The gable, in plaster under the slates, with its king post.
        let (z0, z1) = if z > 0.0 { (d - 0.3, d + 0.1) } else { (-d - 0.1, -d + 0.3) };
        s.prism(&[[-w, eave], [w, eave], [0.0, ridge - 0.5]], z0, z1, "plaster");
        s.rod_n([0.0, eave, z + sign(z) * 0.2], [0.0, ridge - 0.6, z + sign(z) * 0.2], 0.3, "timber", 0.3, 6);
    }
    slab_roof(s.turned(PI / 2.0, AS_DRAWN, 0.0), d + 1.1, w + 1.3, eave, ridge, "slate", 1.2);
    s.turned(PI / 2.0, AS_DRAWN, 0.0).bx([-d - 1.1, ridge + 0.2, -0.8], [d + 1.1, ridge + 1.3, 0.8], "stoneDark", 0.4);
    // The door on the right, hung on iron, and a ring to pull it.
    s.bx([w - 0.1, floor - 0.8, -2.2], [w + 0.35, sill - 0.4, 2.2], "timber", 0.2);
    for y in [floor + 0.4, sill - 1.8] {
        s.bx([w + 0.2, y, -2.0], [w + 0.5, y + 0.5, 0.6], "stoneDark", 0.1);
    }
    s.ball_n([w + 0.5, floor + 3.0, 1.4], 0.35, "stoneDark", PI, 6);
    // A lantern on a bracket from the front gable.
    s.rod_n([0.0, eave + 0.8, d + 0.2], [0.0, eave + 0.8, d + 1.8], 0.18, "stoneDark", 0.18, 4);
    s.rod_n([0.0, eave + 0.8, d + 1.8], [0.0, eave - 0.6, d + 1.8], 0.08, "stoneDark", 0.08, 4);
    s.bx([-0.55, eave - 2.2, d + 1.25], [0.55, eave - 0.7, d + 2.35], "lamp", 0.2);
    s.bx([-0.75, eave - 0.9, d + 1.05], [0.75, eave - 0.5, d + 2.55], "stoneDark", 0.15);
    // Two benches facing each other, a blanket on yours.
    for side in [-1.0, 1.0] {
        let (z0, z1) = if side < 0.0 { (-d + 0.6, -1.2) } else { (3.4, d - 0.6) };
        s.bx([-w + 0.6, SEAT_Y - 1.6, z0], [w - 0.6, SEAT_Y - 0.5, z1], "timber", 0.3);
        s.bx([-w + 0.6, SEAT_Y - 0.5, side * (d - 0.6)], [w - 0.6, SEAT_Y + 4.5, side * (d - 1.4)], "timber", 0.3);
    }
    s.bx([0.4, SEAT_Y - 0.6, -d + 0.8], [w - 0.8, SEAT_Y, -1.3], "banner", 0.4);
    // The rack at the back: two pegs on a rail, and your wooden skis.
    s.bx([-3.8, sill - 3.4, -d - 1.1], [3.8, sill - 2.8, -d - 0.3], "timber", 0.2);
    for x in [-2.6, 3.4] {
        s.rod_n([x, floor, -d - 0.3], [x, floor, -d - 1.6], 0.35, "timber", 0.35, 5);
    }
    if skis {
        for x in [1.2, 2.5] {
            s.bx([x - 0.42, floor - 0.4, -d - 1.6], [x + 0.42, floor + 10.4, -d - 1.2], "woodSki", 0.15);
            s.rod_n([x, floor + 10.2, -d - 1.4], [x, floor + 11.4, -d - 2.2], 0.36, "woodSki", 0.2, 6);
        }
    }
}

pub fn rope_cabin() -> Mesh {
    build(|s| draw_rope_cabin(s, false))
}
pub fn ridden_rope_cabin() -> Mesh {
    build_ridden(|s| draw_rope_cabin(s, true), Seat::Cabin, &FANTASY, f64::NEG_INFINITY)
}

/// The T-bar in wood: a spool of rope in iron cheeks, a staff for the stem, a pole wrapped in leather.
const WOODEN_T_BAR: TBarColors = TBarColors {
    grip: "timber",
    drum: "deadWood",
    hub: "stoneDark",
    strap: "rope",
    stem: "staff",
    sleeve: "rope",
    bar: "timber",
    pad: "glove",
};

pub fn rope_t_bar() -> Mesh {
    build(|s| draw_t_bar(s, TBAR_EMPTY, &WOODEN_T_BAR))
}
pub fn ridden_rope_t_bar() -> Mesh {
    build_ridden(|s| draw_t_bar(s, TBAR_RIDDEN, &WOODEN_T_BAR), Seat::Standing, &FANTASY, TBAR_STRETCH_BELOW)
}

/// The gondola's tower, the steel one's counterpart: a tapering stone pier, banded, mossy on top, with
/// a timber beam across it and two pulleys under each rope, and a lantern on its front.
pub fn stone_pier() -> Mesh {
    let (foot, gap) = (-cable_height(), cable_gap());
    let top = -6.6;
    build_with(foot + 3.5, 1.0, |s| {
        s.lathe([0.0, foot - 1.0, 0.0], [0.0, 1.0, 0.0], &[[0.0, 0.0], [5.6, 0.0], [5.6, 2.6], [4.2, 3.4], [0.0, 3.4]], "stoneDark", 8);
        s.lathe([0.0, foot, 0.0], [0.0, 1.0, 0.0], &[[0.0, 0.0], [3.8, 0.0], [2.7, top - foot], [0.0, top - foot]], "stone", 8);
        for y in [-19.0, -12.0] {
            let r = 3.8 + ((2.7 - 3.8) * (y - foot)) / (top - foot) + 0.25;
            s.lathe([0.0, y, 0.0], [0.0, 1.0, 0.0], &[[0.0, 0.0], [r, 0.0], [r, 0.9], [0.0, 0.9]], "stoneDark", 8);
        }
        s.lathe([0.0, top - 0.4, 0.0], [0.0, 1.0, 0.0], &[[0.0, 0.0], [3.2, 0.0], [3.0, 1.2], [0.0, 1.4]], "moss", 8);
        s.bx([-gap + 1.6, -5.6, -1.4], [gap - 1.6, -3.4, 1.4], "timber", 0.4);
        for side in [-1.0, 1.0] {
            let x = side * gap;
            s.rod_n([side * 2.4, -13.0, 0.0], [side * (gap - 2.6), -5.4, 0.0], 0.55, "timber", 0.5, 6);
            s.bx([side * (gap - 1.8), -4.8, -1.2], [x - side * 0.8, -2.4, 1.2], "timber", 0.3);
            s.bx([x - 1.1, -3.6, -4.2], [x - 0.7, -0.8, 4.2], "timber", 0.15);
            s.bx([x + 0.7, -3.6, -4.2], [x + 1.1, -0.8, 4.2], "timber", 0.15);
            for z in [-2.0, 2.0] {
                s.wheel([x, -1.7, z], [1.0, 0.0, 0.0], 1.7, 0.5, "deadWood");
                s.ball([x, -1.7, z], 0.45, "stoneDark");
            }
        }
        s.rod_n([0.0, -10.0, 2.6], [0.0, -10.0, 4.4], 0.16, "stoneDark", 0.16, 4);
        s.bx([-0.6, -12.2, 3.8], [0.6, -10.6, 5.0], "lamp", 0.2);
        s.bx([-0.8, -10.8, 3.6], [0.8, -10.3, 5.2], "stoneDark", 0.15);
    })
}

/// The T-bar's tower: one timber post on a stone footing, a braced beam, a pulley under each rope, a little roof on top.
pub fn rope_post() -> Mesh {
    let (foot, gap) = (-cable_height(), cable_gap());
    build_with(foot + 3.5, 1.0, |s| {
        s.lathe([0.0, foot - 1.0, 0.0], [0.0, 1.0, 0.0], &[[0.0, 0.0], [3.0, 0.0], [3.0, 2.4], [2.2, 3.2], [0.0, 3.2]], "stone", 8);
        s.rod_n([0.0, foot, 0.0], [0.0, -2.4, 0.0], 1.2, "timber", 0.95, 8);
        s.lathe([0.0, -2.6, 0.0], [0.0, 1.0, 0.0], &[[0.0, 0.0], [1.9, 0.0], [0.0, 2.6]], "slate", 6);
        s.bx([-gap + 1.6, -4.4, -1.0], [gap - 1.6, -2.6, 1.0], "timber", 0.4);
        s.ball_n([0.0, -3.5, 0.0], 1.5, "rope", PI, 8);
        for side in [-1.0, 1.0] {
            let x = side * gap;
            s.rod_n([side * 0.8, -11.0, 0.0], [side * (gap - 3.0), -4.4, 0.0], 0.45, "timber", 0.4, 6);
            s.bx([side * (gap - 1.8), -4.0, -0.9], [x - side * 0.7, -2.2, 0.9], "timber", 0.3);
            s.bx([x - 1.05, -3.6, -1.0], [x - 0.65, -0.8, 1.0], "timber", 0.15);
            s.bx([x + 0.65, -3.6, -1.0], [x + 1.05, -0.8, 1.0], "timber", 0.15);
            s.wheel([x, -1.8, 0.0], [1.0, 0.0, 0.0], 1.8, 0.55, "deadWood");
            s.ball([x, -1.8, 0.0], 0.5, "stoneDark");
        }
    })
}
