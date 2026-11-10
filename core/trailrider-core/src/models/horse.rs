//! The fantasy world's riders, in place of the cyclists, posed from the same values: a hooded rider
//! on a horse, each part of the bike swapped for its counterpart and nothing added. The frame is the
//! horse's body, the wheels its legs, the handlebar the reins, the pedals the stirrups, the saddle a
//! saddle. `phase` (the pedals' turn) is the horse's stride, a trot, longer the faster it goes
//! (`crouch`), its lowest hoof always on the ground, which gives the bob. In a turn horse and rider
//! lean in together; on a slope the whole horse tips with the ground. Ported from the engine's horseMesh.ts.
//!   HORSE: a bay horse, for the road cyclist.
//!   PONY: a sturdier dun pony, shorter in the leg, for the mountain biker.

use super::parts::{FANTASY, FOREARM, Head, SHIN, THIGH, TORSO, UPPER_ARM, head, hips, limb, torso};
use super::rig::{Figure, FigurePose, M4, Rig, SIDES, about, aim, apply, joint, mul, pitch_by, roll_by, shift, write};
use super::shapes::{Color, Part, V3, add, build_parts, times};
use std::f64::consts::PI;

const LEAN: f64 = 0.5; // radians per unit of lean, as the cyclists

const BODY: usize = 0;
const NECK: usize = 1;
const TAIL: usize = 2;
/// The legs' upper pieces, front left and right, then hind; then their lower pieces.
const UPPER: usize = 3;
const LOWER: usize = 7;
const THIGH_B: usize = 11;
const SHIN_B: usize = 13;
const TORSO_B: usize = 15;
const HEAD_B: usize = 16;
const UPPER_ARM_B: usize = 17;
const FOREARM_B: usize = 19;
const BONES: usize = 21;
/// Each leg: front or hind, and its side.
const LEGS: [(bool, f64); 4] = [(true, -1.0), (true, 1.0), (false, -1.0), (false, 1.0)];

/// A kind of horse.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kind {
    coat: Color,
    /// Each of the leg's two pieces, so the withers stand at about 2 × leg + 2.
    leg: f64,
    /// The barrel's radius.
    girth: f64,
    /// From the rump to the chest.
    length: f64,
}

pub const HORSE: Kind = Kind { coat: "horse", leg: 6.2, girth: 4.3, length: 19.0 };
pub const PONY: Kind = Kind { coat: "pony", leg: 5.2, girth: 4.6, length: 17.0 };

/// Where things are on a horse of a kind.
struct Body {
    barrel_y: f64,
    back: f64,
    hip_z: f64,
    shoulder_z: f64,
    leg_x: f64,
    saddle_top: f64,
    neck_at: V3,
}

impl Body {
    fn of(&Kind { leg, girth, length, .. }: &Kind) -> Body {
        let back = 2.0 * leg + girth + 0.6; // the top of the barrel
        let barrel_y = back - girth; // its middle
        Body {
            barrel_y,
            back,
            hip_z: -length / 2.0 + 2.6, // where the legs meet it
            shoulder_z: length / 2.0 - 3.0,
            leg_x: girth * 0.48,
            saddle_top: back + 1.0,
            neck_at: [0.0, barrel_y + girth * 0.55, length / 2.0 - 1.6],
        }
    }
    // The stirrups hang on either side, the reins come back to the rider's hands from the bit.
    fn stirrup(&self, girth: f64, s: f64) -> V3 {
        [s * (girth + 0.9), self.barrel_y - girth * 0.45, 1.2]
    }
    fn hand_at(&self, s: f64) -> V3 {
        [s * 1.4, self.saddle_top + 2.6, 5.8]
    }
    fn bit_at(&self, s: f64) -> V3 {
        [s * 1.1, self.neck_at[1] + 2.4, self.neck_at[2] + 8.0]
    }
}

pub fn rider(kind: Kind) -> Figure {
    let c = FANTASY;
    let Kind { coat, leg, girth, length } = kind;
    let b = Body::of(&kind);
    let b = &b;
    let mut parts = vec![
        // The frame: the barrel, chest and rump, saddle, stirrups and reins.
        Part::new(BODY, |s| {
            s.lathe_smooth(
                [0.0, b.barrel_y, -length / 2.0],
                [0.0, 0.0, 1.0],
                &[[0.0, 0.0], [girth * 0.7, 0.4], [girth, 3.0], [girth, length - 4.0], [girth * 0.8, length - 1.0], [0.0, length]],
                coat,
                14,
            );
            s.ball_n([0.0, b.barrel_y + 0.5, -length / 2.0 + 2.8], girth * 0.95, coat, PI, 12); // the rump
            s.ball_n([0.0, b.barrel_y + 0.3, length / 2.0 - 3.0], girth * 0.9, coat, PI, 12); // the chest
            s.bx([-girth * 0.75, b.back - 0.4, -3.4], [girth * 0.75, b.saddle_top, 3.0], c.boot, 0.6);
            s.bx([-1.6, b.saddle_top - 0.2, -3.6], [1.6, b.saddle_top + 1.1, -2.2], c.boot, 0.4); // the cantle
            for side in [-1.0, 1.0] {
                let stirrup = b.stirrup(girth, side);
                s.rod_n([side * girth * 0.85, b.back - 0.6, 0.6], add(stirrup, [0.0, 0.8, 0.0]), 0.22, "mane", 0.22, 4);
                s.bx(add(stirrup, [-0.9, -0.3, -1.0]), add(stirrup, [0.9, 0.5, 1.0]), c.boot, 0.2);
                s.rod_n(b.bit_at(side), b.hand_at(side), 0.2, "saddle", 0.2, 4);
            }
        }),
        // The neck and head, nodding with the stride.
        Part::new(NECK, |s| {
            s.rod_n([0.0, 0.0, 0.0], [0.0, 5.6, 3.4], girth * 0.55, coat, girth * 0.4, 10);
            s.rod_n([0.0, 5.6, 3.4], [0.0, 3.6, 8.6], girth * 0.42, coat, girth * 0.3, 10);
            s.ball_n([0.0, 3.4, 8.8], girth * 0.32, coat, PI, 10); // the muzzle
            for side in [-1.0, 1.0] {
                s.rod_n([side * 0.9, 6.6, 3.2], [side * 1.1, 8.4, 2.8], 0.5, coat, 0.15, 5); // an ear
                s.ball_n([side * 1.4, 5.6, 5.2], 0.35, "eye", PI, 8);
            }
            s.bx_tilt([-0.5, 0.4, -1.6], [0.5, 7.0, 1.2], "mane", 0.4, -0.55);
        }),
        Part::new(TAIL, |s| s.rod_n([0.0, 0.0, 0.0], [0.0, 7.0, 0.0], 0.9, "mane", 0.45, 6)),
    ];
    // The legs, each in two pieces down to a dark hoof.
    for (i, (front, _)) in LEGS.into_iter().enumerate() {
        parts.push(Part::new(UPPER + i, move |s| limb(s, leg, if front { 1.25 } else { 1.5 }, 0.9, coat)));
        parts.push(Part::new(LOWER + i, move |s| {
            s.rod_n([0.0, 0.0, 0.0], [0.0, leg - 0.6, 0.0], 0.75, coat, 0.7, 7);
            s.bx([-0.95, leg - 0.9, -0.9], [0.95, leg + 0.3, 1.1], "mane", 0.35);
        }));
    }
    // The rider: the cyclist's parts, dressed as the fantasy runner.
    for k in 0..2 {
        parts.push(Part::new(THIGH_B + k, |s| limb(s, THIGH, 1.55, 1.3, c.leg)));
        parts.push(Part::new(SHIN_B + k, |s| {
            limb(s, SHIN, 1.15, 1.0, c.shin);
            s.bx([-1.1, SHIN - 0.4, -1.3], [1.1, SHIN + 1.0, 2.6], c.shoe, 0.7);
        }));
        parts.push(Part::tinted(UPPER_ARM_B + k, |s| {
            s.ball([0.0, 0.0, 0.0], 1.15, "torso");
            limb(s, UPPER_ARM, 1.05, 0.95, "torso");
        }));
        parts.push(Part::new(FOREARM_B + k, |s| {
            s.rod_to([0.0, 0.0, 0.0], [0.0, FOREARM - 0.3, 0.0], 0.85, "skin", 0.8);
            s.ball([0.0, FOREARM, 0.0], 1.05, c.glove);
        }));
    }
    parts.push(Part::new(TORSO_B, |s| hips(s, c.leg)));
    parts.push(Part::tinted(TORSO_B, torso));
    parts.push(Part::new(HEAD_B, |s| head(s, Head::Hood)));
    Figure::new(build_parts(&parts), BONES, Rig::Rider(kind), HEAD_B)
}

pub fn pose(kind: &Kind, &FigurePose { crouch: speed, lean, slope, phase, .. }: &FigurePose, out: &mut [f32]) {
    let Kind { leg, girth, length, .. } = *kind;
    let b = Body::of(kind);
    let mut bones: [M4; BONES] = [[0.0; 16]; BONES];
    // A trot: diagonal pairs swing together, the front ones folding back at the knee, the hind
    // ones at the hock, most as each leg swings through.
    let stride = 0.32 + 0.3 * speed;
    let legs = LEGS.map(|(front, s)| {
        let diagonal = if front == (s < 0.0) { 0.0 } else { PI };
        let p = phase + diagonal;
        let swing = stride * p.sin();
        let fold = (if front { 1.0 } else { -0.7 }) * (0.15 + (0.8 + 0.4 * speed) * p.cos().max(0.0));
        let top: V3 = [s * b.leg_x, b.barrel_y - girth * 0.35, if front { b.shoulder_z } else { b.hip_z }];
        let knee = add(top, times([0.0, -swing.cos(), swing.sin()], leg));
        let hoof = add(knee, times([0.0, -(swing - fold).cos(), (swing - fold).sin()], leg));
        (top, knee, hoof)
    });
    let lowest = legs.iter().map(|l| l.2[1]).fold(f64::INFINITY, f64::min);
    let lift: V3 = [0.0, 0.3 - lowest, 0.0];
    for (i, (top, knee, hoof)) in legs.into_iter().enumerate() {
        bones[UPPER + i] = aim(add(top, lift), add(knee, lift), [0.0, 0.0, 1.0]);
        bones[LOWER + i] = aim(add(knee, lift), add(hoof, lift), [0.0, 0.0, 1.0]);
    }
    bones[BODY] = shift(lift);
    bones[NECK] = mul(&shift(add(b.neck_at, lift)), &pitch_by(0.05 * (2.0 * phase).sin()));
    // The tail hangs back.
    bones[TAIL] = mul(&shift(add([0.0, b.barrel_y + girth * 0.6, -length / 2.0 + 0.4], lift)), &pitch_by(-PI * 0.86 + 0.1 * phase.sin()));

    // The rider sits the trot, feet in the stirrups, hands on the reins, leaning on at speed.
    let hip = add([0.0, b.saddle_top + 1.1, -0.8], lift);
    for (k, s) in SIDES.into_iter().enumerate() {
        let ankle = add(add(b.stirrup(girth, s), [0.0, 1.2, -0.4]), lift);
        let hip_side = add(hip, [s * 1.8, 0.0, 0.0]);
        let knee = joint(hip_side, ankle, THIGH, SHIN, [s * 1.2, 0.0, 1.0]);
        bones[THIGH_B + k] = aim(hip_side, knee, [0.0, 0.0, 1.0]);
        bones[SHIN_B + k] = aim(knee, ankle, [0.0, 0.0, 1.0]);
    }
    let bend = 0.15 + 0.25 * speed;
    let neck = add(hip, times([0.0, bend.cos(), bend.sin()], TORSO));
    let torso_m = aim(hip, neck, [0.0, -bend.sin(), bend.cos()]);
    bones[TORSO_B] = torso_m;
    bones[HEAD_B] = aim(neck, add(neck, [0.0, 1.0, 0.1]), [0.0, 0.0, 1.0]);
    for (k, s) in SIDES.into_iter().enumerate() {
        let shoulder = apply(&torso_m, [s * 2.7, 5.0, 0.0]);
        let hand = add(b.hand_at(s), lift);
        let elbow = joint(shoulder, hand, UPPER_ARM, FOREARM, [s, -0.5, -0.5]);
        bones[UPPER_ARM_B + k] = aim(shoulder, elbow, [0.0, 0.0, 1.0]);
        bones[FOREARM_B + k] = aim(elbow, hand, [0.0, 0.0, 1.0]);
    }
    // Horse and rider tip together: onto the slope, then into the turn.
    write(&bones, &mul(&roll_by(lean * LEAN), &about([0.0, 0.0, 0.0], &pitch_by(-slope))), out);
}
