//! The skier: rigid parts on a small skeleton (rig.rs), posed from crouch, lean, the upper body's
//! own direction and the slope. Dressed for the fantasy world (parts.rs) it is the same skier, part
//! for part: a hood, wooden skis and staffs, leather and wool. Ported from the engine's skierMesh.ts.

use super::parts::{Dress, FOREARM, SHIN, THIGH, TORSO, UPPER_ARM, head, hips, torso};
use super::rig::{Figure, FigurePose, M4, Rig, SIDES, about, along, clamp, mul, pitch_by, roll_by, shift, write, yaw_by};
use super::shapes::{Part, V3, build_parts};
use crate::look::look;

const FEET_APART: f64 = 1.7; // each leg from the middle
const ANKLE: f64 = 1.6; // above the snow
const SHOULDER: V3 = [2.7, 5.0, 0.0]; // on the torso, from the hip
const ELBOW: V3 = [0.9, -UPPER_ARM, 0.0]; // from the shoulder, so the hands stand out to the sides
const HAND: V3 = [0.9, -FOREARM, 0.0]; // from the elbow
const POLE_SPLAY: f64 = 0.15; // the poles lean out, so seen from the front they are not stilts
const MAX_TURN: f64 = 1.0; // the upper body turns at most this far from the skis
const LEAN: f64 = 0.4; // radians per unit of lean: the whole skier...
const LEAN_UPPER: f64 = 0.25; // ...then the upper body back

// Bones, each a rigid part; pairs are the left (-x) side, then the right.
const SKI: usize = 0;
const SHIN_B: usize = 2;
const THIGH_B: usize = 4;
const TORSO_B: usize = 6;
const HEAD_B: usize = 7;
const UPPER_ARM_B: usize = 8;
const FOREARM_B: usize = 10;
const POLE: usize = 12;
const BONES: usize = 14;

fn pole_length() -> f64 {
    look().skier_mesh.pole_length
}

pub fn skier(c: &Dress) -> Figure {
    let pole = pole_length();
    let mut parts = Vec::new();
    for (k, s) in SIDES.into_iter().enumerate() {
        // Skis and boots, from the snow under the ankle.
        parts.push(Part::new(SKI + k, move |sh| {
            sh.bx([-0.65, 0.0, -8.5], [0.65, 0.6, 9.5], c.ski, 0.25);
            sh.rod_n([0.0, 0.3, 9.4], [0.0, 1.7, 11.2], 0.55, c.ski, 0.3, 6);
            sh.bx([-1.3, 0.6, -2.0], [1.3, 3.0, 2.3], c.boot, 0.9);
        }));
        parts.push(Part::new(SHIN_B + k, move |sh| {
            sh.rod_to([0.0, 0.0, 0.0], [0.0, SHIN, 0.0], 1.3, c.leg, 1.4);
            sh.ball([0.0, SHIN, 0.0], 1.4, c.leg);
        }));
        parts.push(Part::new(THIGH_B + k, move |sh| {
            sh.rod_to([0.0, 0.0, 0.0], [0.0, THIGH, 0.0], 1.4, c.leg, 1.6);
            sh.ball([0.0, THIGH, 0.0], 1.6, c.leg);
        }));
        parts.push(Part::tinted(UPPER_ARM_B + k, move |sh| {
            sh.ball([0.0, 0.0, 0.0], 1.15, "torso");
            sh.rod_to([0.0, 0.0, 0.0], [s * ELBOW[0], ELBOW[1], 0.0], 1.05, "torso", 1.0);
            sh.ball([s * ELBOW[0], ELBOW[1], 0.0], 1.0, "torso");
        }));
        parts
            .push(Part::tinted(FOREARM_B + k, move |sh| sh.rod_to([0.0, 0.0, 0.0], [s * HAND[0], HAND[1] + 0.3, 0.0], 1.0, "torso", 0.95)));
        parts.push(Part::new(FOREARM_B + k, move |sh| sh.ball([s * HAND[0], HAND[1], 0.0], 1.15, c.glove)));
        parts.push(Part::new(POLE + k, move |sh| {
            sh.rod([0.0, 1.2, 0.0], [0.0, -pole, 0.0], 0.42, c.pole);
            sh.rod_n([0.0, -pole + 1.3, 0.0], [0.0, -pole + 1.6, 0.0], 1.0, c.basket, 1.0, 8);
        }));
    }
    parts.push(Part::new(TORSO_B, |sh| hips(sh, c.leg)));
    parts.push(Part::tinted(TORSO_B, torso));
    parts.push(Part::new(HEAD_B, |sh| head(sh, c.helmet())));
    Figure::new(build_parts(&parts), BONES, Rig::Skier, HEAD_B)
}

/// The skis lie on the slope and the body stands halfway between it and upright, so steep runs
/// don't look like a dive. In a turn the whole skier leans in and the upper body comes back part way.
pub fn pose(&FigurePose { crouch: c, lean, turn, slope, .. }: &FigurePose, out: &mut [f32]) {
    let pole = pole_length();
    let ski = -slope;
    let tip = ski * 0.5;
    let shin_a = 0.3 + 0.4 * c + tip;
    let thigh_a = -(0.35 + 0.65 * c) + tip;
    let torso_a = 0.3 + 0.5 * c + tip;
    let head_a = 0.1 + 0.15 * c + ski * 0.25;
    let upper_arm_a = torso_a - 0.85 - 0.2 * c;
    let forearm_a = torso_a - 1.6 - 0.1 * c;

    let mut bones: [M4; BONES] = [[0.0; 16]; BONES];
    let mut hip: V3 = [0.0; 3];
    for (k, s) in SIDES.into_iter().enumerate() {
        let ankle = along([s * FEET_APART, 0.0, 0.0], ski, [0.0, ANKLE, 0.0]);
        let knee = along(ankle, shin_a, [0.0, SHIN, 0.0]);
        let top = along(knee, thigh_a, [0.0, THIGH, 0.0]);
        hip = [0.0, top[1], top[2]];
        bones[SKI + k] = mul(&pitch_by(ski), &shift([s * FEET_APART, 0.0, 0.0]));
        bones[SHIN_B + k] = mul(&shift(ankle), &pitch_by(shin_a));
        bones[THIGH_B + k] = mul(&shift(knee), &pitch_by(thigh_a));
    }
    let upper = about(hip, &mul(&roll_by(-lean * LEAN_UPPER), &yaw_by(clamp(turn, MAX_TURN))));
    let neck = along(hip, torso_a, [0.0, TORSO, 0.0]);
    bones[TORSO_B] = mul(&upper, &mul(&shift(hip), &pitch_by(torso_a)));
    bones[HEAD_B] = mul(&upper, &mul(&shift(neck), &pitch_by(head_a)));
    for (k, s) in SIDES.into_iter().enumerate() {
        let shoulder = along(hip, torso_a, [s * SHOULDER[0], SHOULDER[1], SHOULDER[2]]);
        let elbow = along(shoulder, upper_arm_a, [s * ELBOW[0], ELBOW[1], 0.0]);
        let hand = along(elbow, forearm_a, [s * HAND[0], HAND[1], 0.0]);
        // The pole leans back until its tip reaches the snow behind, which is higher going downhill.
        let (mut lo, mut hi) = (0.0, 1.45);
        for _ in 0..20 {
            let a = (lo + hi) / 2.0;
            let tip_at = along(hand, a, [0.0, -pole, 0.0]);
            if tip_at[1] < -tip_at[2] * ski.tan() {
                lo = a;
            } else {
                hi = a;
            }
        }
        bones[UPPER_ARM_B + k] = mul(&upper, &mul(&shift(shoulder), &pitch_by(upper_arm_a)));
        bones[FOREARM_B + k] = mul(&upper, &mul(&shift(elbow), &pitch_by(forearm_a)));
        bones[POLE + k] = mul(&upper, &mul(&shift(hand), &mul(&pitch_by(hi), &roll_by(-s * POLE_SPLAY))));
    }
    write(&bones, &roll_by(lean * LEAN), out);
}
