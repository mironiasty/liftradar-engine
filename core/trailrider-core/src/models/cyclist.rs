//! The cyclists: the skier's face, a short-sleeved jersey, shorts with bare shins, on a bike with
//! dark tyres and an orange crank. The pedals turn with `phase` and the feet stay on them; the hands
//! stay on the bars. In a turn the bike and rider lean in together, and on a slope the whole bike
//! tips with the ground. Ported from the engine's cyclistMesh.ts.
//!   ROAD: a road bike in rust, a bike helmet with a white stripe, bent low over the bars.
//!   MOUNTAIN: an orange mountain bike with fat tyres and a wide flat bar, sitting more upright,
//!   in a full-face helmet with goggles.

use super::parts::{FOREARM, Head, SHIN, THIGH, TORSO, UPPER_ARM, head, hips, limb, torso};
use super::rig::{Figure, FigurePose, IDENTITY, M4, Rig, SIDES, about, aim, apply, joint, mul, pitch_by, roll_by, write};
use super::shapes::{Color, Part, Shapes, V3, add, build_parts, times};
use std::f64::consts::PI;

const WHEEL: f64 = 5.0; // radius
const REAR: V3 = [0.0, WHEEL, -8.5]; // hubs
const FRONT: V3 = [0.0, WHEEL, 9.5];
const CRANK_AT: V3 = [0.0, WHEEL, 0.0]; // the bottom bracket
const SEAT_TOP: V3 = [0.0, 12.0, -2.4];
const HEAD_TOP: V3 = [0.0, 12.2, 7.0];
const SADDLE: V3 = [0.0, 13.0, -3.2];
const CRANK: f64 = 2.2; // crank length
const PEDAL_OUT: f64 = 1.9; // each pedal from the middle
const LEAN: f64 = 0.5; // radians per unit of lean

const BIKE: usize = 0;
const CRANK_B: usize = 1;
const THIGH_B: usize = 2;
const SHIN_B: usize = 4;
const TORSO_B: usize = 6;
const HEAD_B: usize = 7;
const UPPER_ARM_B: usize = 8;
const FOREARM_B: usize = 10;
const BONES: usize = 12;

/// A kind of bike, and how its rider sits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kind {
    frame: Color,
    /// Half the tyre's thickness.
    tyre: f64,
    /// The middle of the handlebar.
    bar: V3,
    bar_half: f64,
    /// The torso forward of upright, more as they go faster.
    bend: f64,
    helmet: Head,
}

pub const ROAD: Kind = Kind { frame: "frame", tyre: 0.8, bar: [0.0, 14.4, 7.2], bar_half: 2.4, bend: 1.1, helmet: Head::Bike };
pub const MOUNTAIN: Kind = Kind { frame: "mtbFrame", tyre: 1.3, bar: [0.0, 15.4, 6.6], bar_half: 3.1, bend: 0.9, helmet: Head::FullFace };

/// A tyre round the x axis through `at`.
fn tyre(s: Shapes, at: V3, thick: f64) {
    const STEPS: usize = 14;
    let ring: Vec<[f64; 2]> = (0..=STEPS)
        .map(|i| {
            let t = -PI / 2.0 + (2.0 * PI * i as f64) / STEPS as f64;
            [WHEEL - thick + thick * t.cos(), thick * t.sin()]
        })
        .collect();
    s.lathe_smooth(at, [1.0, 0.0, 0.0], &ring, "tyre", 28);
    s.ball(at, 0.7, "steel");
}

pub fn cyclist(kind: Kind) -> Figure {
    let Kind { bar, bar_half, .. } = kind;
    let mut parts = vec![
        Part::new(BIKE, |s| {
            tyre(s, REAR, kind.tyre);
            tyre(s, FRONT, kind.tyre);
            let tube = |a: V3, b: V3| s.rod(a, b, 0.55, kind.frame);
            tube(REAR, CRANK_AT);
            tube(CRANK_AT, HEAD_TOP);
            tube(CRANK_AT, SEAT_TOP);
            tube(SEAT_TOP, HEAD_TOP);
            tube(REAR, SEAT_TOP);
            tube(HEAD_TOP, FRONT);
            tube(SEAT_TOP, SADDLE);
            tube(HEAD_TOP, bar);
            s.bx([-1.0, SADDLE[1], SADDLE[2] - 2.0], [1.0, SADDLE[1] + 0.8, SADDLE[2] + 1.6], "gear", 0.35);
            s.rod([-bar_half, bar[1], bar[2]], [bar_half, bar[1], bar[2]], 0.5, "gear");
        }),
        // The chainring and two crank arms with their pedals, turning about the bottom bracket.
        Part::new(CRANK_B, |s| {
            s.rod_n([0.6, 0.0, 0.0], [1.1, 0.0, 0.0], 1.9, "crank", 1.9, 16);
            s.rod([-PEDAL_OUT + 0.6, 0.0, 0.0], [-PEDAL_OUT + 0.6, CRANK, 0.0], 0.4, "crank");
            s.rod([PEDAL_OUT - 0.6, 0.0, 0.0], [PEDAL_OUT - 0.6, -CRANK, 0.0], 0.4, "crank");
            s.bx([-PEDAL_OUT - 0.7, CRANK - 0.3, -0.8], [-PEDAL_OUT + 0.5, CRANK + 0.3, 0.8], "gear", 0.2);
            s.bx([PEDAL_OUT - 0.5, -CRANK - 0.3, -0.8], [PEDAL_OUT + 0.7, -CRANK + 0.3, 0.8], "gear", 0.2);
        }),
    ];
    for k in 0..2 {
        parts.push(Part::new(THIGH_B + k, |s| limb(s, THIGH, 1.55, 1.3, "leg")));
        parts.push(Part::new(SHIN_B + k, |s| {
            limb(s, SHIN, 1.1, 1.0, "skin");
            s.bx([-1.0, SHIN - 0.3, -1.2], [1.0, SHIN + 1.0, 2.4], "gear", 0.6);
        }));
        parts.push(Part::tinted(UPPER_ARM_B + k, |s| {
            s.ball([0.0, 0.0, 0.0], 1.15, "torso");
            limb(s, UPPER_ARM * 0.6, 1.1, 1.0, "torso");
        }));
        parts.push(Part::new(UPPER_ARM_B + k, |s| limb(s, UPPER_ARM, 0.85, 0.85, "skin")));
        parts.push(Part::new(FOREARM_B + k, |s| {
            s.rod_to([0.0, 0.0, 0.0], [0.0, FOREARM - 0.3, 0.0], 0.85, "skin", 0.8);
            s.ball([0.0, FOREARM, 0.0], 1.05, "gear");
        }));
    }
    parts.push(Part::new(TORSO_B, |s| hips(s, "leg")));
    parts.push(Part::tinted(TORSO_B, torso));
    parts.push(Part::new(HEAD_B, |s| head(s, kind.helmet)));
    Figure::new(build_parts(&parts), BONES, Rig::Cyclist(kind), HEAD_B)
}

pub fn pose(kind: &Kind, &FigurePose { crouch: c, lean, slope, phase, .. }: &FigurePose, out: &mut [f32]) {
    let mut bones: [M4; BONES] = [[0.0; 16]; BONES];
    bones[BIKE] = IDENTITY;
    bones[CRANK_B] =
        mul(&[1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, CRANK_AT[0], CRANK_AT[1], CRANK_AT[2], 1.0], &pitch_by(phase));
    let hip = add(SADDLE, [0.0, 1.3, -0.3]);
    for (k, s) in SIDES.into_iter().enumerate() {
        // The left pedal at `phase` (0 at the top, going forward), the right one opposite.
        let a = phase + if s < 0.0 { 0.0 } else { PI };
        let pedal: V3 = [s * PEDAL_OUT, CRANK_AT[1] + CRANK * a.cos(), CRANK_AT[2] + CRANK * a.sin()];
        let ankle = add(pedal, [0.0, 1.0, -0.6]);
        let hip_side = add(hip, [s * 1.5, 0.0, 0.0]);
        let knee = joint(hip_side, ankle, THIGH, SHIN, [s * 0.15, 0.2, 1.0]);
        bones[THIGH_B + k] = aim(hip_side, knee, [0.0, 0.0, 1.0]);
        bones[SHIN_B + k] = aim(knee, ankle, [0.0, 0.0, 1.0]);
    }
    let bend = kind.bend + 0.15 * c;
    let neck = add(hip, times([0.0, bend.cos(), bend.sin()], TORSO));
    let torso_m = aim(hip, neck, [0.0, -bend.sin(), bend.cos()]);
    bones[TORSO_B] = torso_m;
    bones[HEAD_B] = aim(neck, add(neck, [0.0, 1.0, 0.55]), [0.0, -0.3, 1.0]);
    for (k, s) in SIDES.into_iter().enumerate() {
        let shoulder = apply(&torso_m, [s * 2.7, 5.0, 0.0]);
        let hand: V3 = [s * (kind.bar_half - 0.4), kind.bar[1] + 0.6, kind.bar[2]];
        let elbow = joint(shoulder, hand, UPPER_ARM, FOREARM, [s, -0.4, -0.4]);
        bones[UPPER_ARM_B + k] = aim(shoulder, elbow, [0.0, 0.0, 1.0]);
        bones[FOREARM_B + k] = aim(elbow, hand, [0.0, 0.0, 1.0]);
    }
    // Bike and rider tip together: onto the slope, then into the turn.
    write(&bones, &mul(&roll_by(lean * LEAN), &about([0.0, 0.0, 0.0], &pitch_by(-slope))), out);
}
