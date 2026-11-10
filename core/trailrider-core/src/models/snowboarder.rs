//! The snowboarder: the skier's face and outfit, standing sideways on a board, knees bent, arms out
//! for balance, looking toward the nose. Posed from the same values as the skier: crouch (deeper at
//! speed), lean (onto the toe or heel edge in a turn), the upper body's own direction, and the
//! slope. The board runs along z, the rider faces +x (the toe edge), left foot forward. Ported from
//! the engine's snowboarderMesh.ts.

use super::parts::{Dress, FOREARM, SHIN, THIGH, TORSO, UPPER_ARM, head, hips, limb, torso};
use super::rig::{Figure, FigurePose, M4, Rig, SIDES, about, aim, apply, clamp, joint, mul, pitch_by, roll_by, write, yaw_by};
use super::shapes::{Part, V3, add, build_parts, times, unit};

const STANCE: f64 = 2.8; // each foot from the middle of the board
const ANKLE: f64 = 2.0; // above the snow
const HIP_APART: f64 = 1.6; // each leg from the middle of the hips
const SHOULDER: V3 = [2.7, 5.0, 0.0]; // on the torso, from the hip
const OPEN: f64 = 0.35; // the shoulders open this far toward the nose
const MAX_TURN: f64 = 0.6;
const LEAN: f64 = 0.4; // radians per unit of lean: the whole rider...
const LEAN_UPPER: f64 = 0.2; // ...then the upper body back

const BOARD: usize = 0;
const SHIN_B: usize = 1;
const THIGH_B: usize = 3;
const TORSO_B: usize = 5;
const HEAD_B: usize = 6;
const UPPER_ARM_B: usize = 7;
const FOREARM_B: usize = 9;
const BONES: usize = 11;

pub fn snowboarder(c: &Dress) -> Figure {
    let mut parts = vec![
        // A twin-tip board, both ends turned up, with a boot in its binding at each foot.
        Part::new(BOARD, |s| {
            s.bx([-1.8, 0.0, -7.6], [1.8, 0.6, 7.6], c.board, 0.3);
            s.bx_tilt([-1.8, 0.1, 7.1], [1.8, 0.6, 10.0], c.board, 0.3, 0.35);
            s.bx_tilt([-1.8, 0.1, -10.0], [1.8, 0.6, -7.1], c.board, 0.3, -0.35);
            for z in [-STANCE, STANCE] {
                s.bx([-2.0, 0.6, z - 1.25], [2.1, 2.9, z + 1.25], c.boot, 0.9);
            }
        }),
    ];
    for k in 0..2 {
        parts.push(Part::new(THIGH_B + k, |s| limb(s, THIGH, 1.6, 1.4, c.leg)));
        parts.push(Part::new(SHIN_B + k, |s| limb(s, SHIN, 1.4, 1.3, c.leg)));
        parts.push(Part::tinted(UPPER_ARM_B + k, |s| {
            s.ball([0.0, 0.0, 0.0], 1.15, "torso");
            limb(s, UPPER_ARM, 1.05, 1.0, "torso");
        }));
        parts.push(Part::tinted(FOREARM_B + k, |s| s.rod_to([0.0, 0.0, 0.0], [0.0, FOREARM - 0.3, 0.0], 1.0, "torso", 0.95)));
        parts.push(Part::new(FOREARM_B + k, |s| s.ball([0.0, FOREARM, 0.0], 1.15, c.glove)));
    }
    parts.push(Part::new(TORSO_B, |s| hips(s, c.leg)));
    parts.push(Part::tinted(TORSO_B, torso));
    parts.push(Part::new(HEAD_B, |s| head(s, c.helmet())));
    Figure::new(build_parts(&parts), BONES, Rig::Snowboarder, HEAD_B)
}

/// The board lies on the slope and the rider stands upright over it, sitting back toward the heel
/// edge as they crouch. In a turn the whole rider tips onto an edge and the upper body comes back
/// part way. The torso's +x is the board's tail, so the left side (-1) is the front foot.
pub fn pose(&FigurePose { crouch: c, lean, turn, slope, .. }: &FigurePose, out: &mut [f32]) {
    let board = pitch_by(-slope);
    let ankles = [apply(&board, [0.0, ANKLE, STANCE]), apply(&board, [0.0, ANKLE, -STANCE])];
    let mid = times(add(ankles[0], ankles[1]), 0.5);
    let hip: V3 = [-0.4 - 0.9 * c, mid[1] + (THIGH + SHIN) * (0.86 - 0.24 * c), mid[2]];

    let mut bones: [M4; BONES] = [[0.0; 16]; BONES];
    bones[BOARD] = board;
    for (k, s) in SIDES.into_iter().enumerate() {
        let hip_side = add(hip, [0.0, 0.0, -s * HIP_APART]);
        let knee = joint(hip_side, ankles[k], THIGH, SHIN, [1.0, 0.0, -s * 0.35]);
        bones[THIGH_B + k] = aim(hip_side, knee, [1.0, 0.0, 0.0]);
        bones[SHIN_B + k] = aim(knee, ankles[k], [1.0, 0.0, 0.0]);
    }

    let lean0 = 0.15 + 0.3 * c;
    let neck = add(hip, times([lean0.sin(), lean0.cos(), 0.0], TORSO));
    let torso_m = aim(hip, neck, [1.0, 0.0, 0.0]);
    let upper = about(hip, &mul(&roll_by(-lean * LEAN_UPPER), &yaw_by(-OPEN + clamp(turn, MAX_TURN) * 0.5)));
    bones[TORSO_B] = mul(&upper, &torso_m);
    // The head turns further, to look down the board.
    bones[HEAD_B] = mul(&upper, &aim(neck, add(neck, [0.2, 1.0, 0.1]), unit([0.9, -0.1, 1.0])));
    let across: V3 = [torso_m[0], torso_m[1], torso_m[2]];
    let up: V3 = [torso_m[4], torso_m[5], torso_m[6]];
    let chest: V3 = [torso_m[8], torso_m[9], torso_m[10]];
    for (k, s) in SIDES.into_iter().enumerate() {
        // Arms out to the sides for balance, the front one a little higher, elbows bent forward.
        let shoulder = apply(&torso_m, [s * SHOULDER[0], SHOULDER[1], SHOULDER[2]]);
        let drop = if s < 0.0 { 0.45 } else { 0.7 };
        let elbow = add(shoulder, times(unit(add(add(times(across, s * 0.75), times(up, -drop)), times(chest, 0.25))), UPPER_ARM));
        let hand = add(elbow, times(unit(add(add(times(across, s * 0.6), times(up, -0.15)), times(chest, 0.6))), FOREARM));
        bones[UPPER_ARM_B + k] = mul(&upper, &aim(shoulder, elbow, chest));
        bones[FOREARM_B + k] = mul(&upper, &aim(elbow, hand, chest));
    }
    write(&bones, &roll_by(lean * LEAN), out);
}
