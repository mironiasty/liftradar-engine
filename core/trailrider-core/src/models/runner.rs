//! The runner: the skier's face with dark hair under a pink headband and slim glasses, a
//! short-sleeved shirt, shorts with bare legs, rust shoes. Legs and arms swing with `phase`, a
//! longer stride the faster they go (`crouch`), and the lowest foot always stands on the ground,
//! which gives the bounce. The shoulders swing against the hips. Dressed for the fantasy world it is
//! the same runner, part for part: a hood, a tunic with sleeves to the elbow, trousers and boots.
//! Ported from the engine's runnerMesh.ts.

use super::parts::{Dress, FOREARM, Head, SHIN, THIGH, TORSO, UPPER_ARM, head, hips, limb, torso};
use super::rig::{Figure, FigurePose, M4, Rig, SIDES, about, aim, apply, clamp, mul, roll_by, write, yaw_by};
use super::shapes::{Part, V3, add, build_parts, times};
use std::f64::consts::PI;

const SOLE: f64 = 1.1; // the ankle above the bottom of the shoe
const HIP_APART: f64 = 1.5;
const MAX_TURN: f64 = 0.6;
const LEAN: f64 = 0.3; // radians per unit of lean

const THIGH_B: usize = 0;
const SHIN_B: usize = 2;
const TORSO_B: usize = 4;
const HEAD_B: usize = 5;
const UPPER_ARM_B: usize = 6;
const FOREARM_B: usize = 8;
const BONES: usize = 10;

pub fn runner(c: &Dress) -> Figure {
    let fantasy = c.fantasy;
    let mut parts = Vec::new();
    for k in 0..2 {
        parts.push(Part::new(THIGH_B + k, |s| limb(s, THIGH, 1.55, 1.3, c.leg)));
        parts.push(Part::new(SHIN_B + k, |s| {
            limb(s, SHIN, 1.15, 1.0, c.shin);
            s.bx([-1.1, SHIN - 0.4, -1.3], [1.1, SHIN + 1.0, 2.6], c.shoe, 0.7);
        }));
        parts.push(Part::tinted(UPPER_ARM_B + k, |s| {
            s.ball([0.0, 0.0, 0.0], 1.15, "torso");
            limb(s, UPPER_ARM * 0.55, 1.1, 1.0, "torso");
        }));
        // The bare upper arm below the sleeve; in the fantasy world the sleeve goes down to the elbow.
        let arm = Part {
            bone: UPPER_ARM_B + k,
            tint: fantasy,
            draw: Box::new(move |s| limb(s, UPPER_ARM, 0.85, 0.85, if fantasy { "torso" } else { "skin" })),
        };
        parts.push(arm);
        parts.push(Part::new(FOREARM_B + k, |s| {
            s.rod_to([0.0, 0.0, 0.0], [0.0, FOREARM - 0.3, 0.0], 0.85, "skin", 0.8);
            s.ball([0.0, FOREARM, 0.0], 0.95, "skin");
        }));
    }
    parts.push(Part::new(TORSO_B, |s| hips(s, c.leg)));
    parts.push(Part::tinted(TORSO_B, torso));
    parts.push(Part::new(HEAD_B, move |s| head(s, if fantasy { Head::Hood } else { Head::Band })));
    Figure::new(build_parts(&parts), BONES, Rig::Runner, HEAD_B)
}

pub fn pose(&FigurePose { crouch: c, lean, turn, phase, .. }: &FigurePose, out: &mut [f32]) {
    let stride = 0.45 + 0.35 * c;
    let legs = SIDES.map(|s| {
        let p = phase + if s < 0.0 { 0.0 } else { PI };
        let thigh = stride * p.sin(); // forward of straight down
        let fold = 0.2 + (1.0 + 0.5 * c) * p.cos().max(0.0); // the knee folds most as the leg swings through
        let hip_side: V3 = [s * HIP_APART, 0.0, 0.0];
        let knee = add(hip_side, times([0.0, -thigh.cos(), thigh.sin()], THIGH));
        let ankle = add(knee, times([0.0, -(thigh - fold).cos(), (thigh - fold).sin()], SHIN));
        (hip_side, knee, ankle)
    });
    // Stand the lowest foot on the ground.
    let lift: V3 = [0.0, SOLE - legs[0].2[1].min(legs[1].2[1]), 0.0];
    let mut bones: [M4; BONES] = [[0.0; 16]; BONES];
    for (k, (hip_side, knee, ankle)) in legs.into_iter().enumerate() {
        bones[THIGH_B + k] = aim(add(hip_side, lift), add(knee, lift), [0.0, 0.0, 1.0]);
        bones[SHIN_B + k] = aim(add(knee, lift), add(ankle, lift), [0.0, 0.0, 1.0]);
    }
    let hip = lift;
    let forward = 0.12 + 0.15 * c;
    let neck = add(hip, times([0.0, forward.cos(), forward.sin()], TORSO));
    let upper = about(hip, &yaw_by(-0.15 * phase.sin() + clamp(turn, MAX_TURN) * 0.5));
    let torso_m = aim(hip, neck, [0.0, -forward.sin(), forward.cos()]);
    bones[TORSO_B] = mul(&upper, &torso_m);
    bones[HEAD_B] = mul(&upper, &aim(neck, add(neck, [0.0, 1.0, 0.05]), [0.0, 0.0, 1.0]));
    for (k, s) in SIDES.into_iter().enumerate() {
        // Each arm swings against the leg on its side, the elbow bent about square.
        let q = phase + if s < 0.0 { PI } else { 0.0 };
        let swing = 0.1 + 0.9 * stride * q.sin();
        let shoulder = apply(&torso_m, [s * 2.7, 5.0, 0.0]);
        let elbow = add(shoulder, times([s * 0.2, -swing.cos(), swing.sin()], UPPER_ARM));
        let hand = add(elbow, times([-s * 0.25, -(swing + 1.45).cos(), (swing + 1.45).sin()], FOREARM));
        bones[UPPER_ARM_B + k] = mul(&upper, &aim(shoulder, elbow, [0.0, 0.0, 1.0]));
        bones[FOREARM_B + k] = mul(&upper, &aim(elbow, hand, [0.0, 0.0, 1.0]));
    }
    write(&bones, &roll_by(lean * LEAN), out);
}
