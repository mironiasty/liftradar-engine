//! The realistic map's skier and snowboarder (docs/realistic-plan.md): the same skeletons and poses
//! as the cartoon ones (skier.rs, snowboarder.rs), so they move the same, with a grown-up's
//! proportions: a head about half the cartoon's, under a white helmet with mirrored goggles, a
//! slimmer body in a fitted jacket (the day's color, as every jacket) and dark ski trousers.

use super::parts::{FOREARM, SHIN, THIGH, UPPER_ARM, limb};
use super::rig::{Figure, Rig, SIDES};
use super::shapes::{Part, Shapes, build_parts};
use super::{skier as sk, snowboarder as sb};

/// The hips, in the trousers, from the hip joint.
pub(super) fn hips(s: Shapes) {
    s.ball([0.0, 0.0, -0.2], 2.15, "realTrousers");
}

/// The torso in a fitted jacket, wider at the shoulders, its collar up round the neck.
pub(super) fn torso(s: Shapes) {
    s.rod_n([0.0, 0.3, 0.0], [0.0, 4.9, 0.0], 2.05, "torso", 2.35, 12);
    s.ball([0.0, 4.9, 0.0], 2.35, "torso");
    s.lathe([0.0, 5.6, 0.1], [0.0, 1.0, 0.0], &[[0.0, 0.0], [1.35, 0.0], [1.25, 1.3], [0.0, 1.3]], "torso", 12);
}

/// A head on the neck, a grown-up's size: a white helmet, and goggles with a mirrored lens on its strap.
pub(super) fn head(s: Shapes) {
    let (y, z) = (2.6, 0.35);
    s.rod([0.0, -0.4, 0.0], [0.0, 1.4, 0.1], 0.85, "skin");
    s.ball([0.0, y, z], 1.85, "skin");
    s.ball_n([0.0, y + 0.3, z - 0.15], 2.15, "realHelmet", std::f64::consts::PI * 0.62, 14);
    s.lathe([0.0, y - 0.15, z - 0.1], [0.0, 1.0, 0.0], &[[0.0, 0.0], [2.08, 0.0], [2.08, 0.75], [0.0, 0.75]], "realStrap", 16);
    s.bx([-1.75, y - 0.5, z + 1.05], [1.75, y + 0.85, z + 2.1], "realStrap", 0.45);
    s.bx([-1.5, y - 0.3, z + 1.8], [1.5, y + 0.65, z + 2.3], "realLens", 0.3);
}

/// The middle both share: hips, the jacket (a tint part), the head.
fn trunk(torso_bone: usize, head_bone: usize) -> [Part<'static>; 3] {
    [Part::new(torso_bone, hips), Part::tinted(torso_bone, torso), Part::new(head_bone, head)]
}

/// An arm in the jacket, a glove at the end: the upper arm out to `elbow`, the forearm to `hand`.
fn arm<'a>(parts: &mut Vec<Part<'a>>, upper: usize, fore: usize, elbow: [f64; 2], hand: [f64; 2]) {
    parts.push(Part::tinted(upper, move |s| {
        s.ball([0.0, 0.0, 0.0], 0.95, "torso");
        s.rod_to([0.0, 0.0, 0.0], [elbow[0], elbow[1], 0.0], 0.85, "torso", 0.8);
        s.ball([elbow[0], elbow[1], 0.0], 0.8, "torso");
    }));
    parts.push(Part::tinted(fore, move |s| s.rod_to([0.0, 0.0, 0.0], [hand[0], hand[1] + 0.3, 0.0], 0.8, "torso", 0.75)));
    parts.push(Part::new(fore, move |s| s.ball([hand[0], hand[1], 0.0], 0.9, "realGlove")));
}

pub fn skier() -> Figure {
    let pole = sk::pole_length();
    let mut parts = Vec::new();
    for (k, s) in SIDES.into_iter().enumerate() {
        parts.push(Part::new(sk::SKI + k, move |sh| {
            sh.bx([-0.6, 0.0, -8.5], [0.6, 0.45, 9.5], "realSki", 0.2);
            sh.rod_n([0.0, 0.25, 9.4], [0.0, 1.4, 11.0], 0.5, "realSki", 0.25, 6);
            sh.bx([-0.55, 0.45, -1.4], [0.55, 0.7, 1.6], "realBinding", 0.1);
            sh.bx([-1.15, 0.6, -1.8], [1.15, 2.9, 2.1], "realBoot", 0.7);
        }));
        parts.push(Part::new(sk::SHIN_B + k, move |sh| limb(sh, SHIN, 1.1, 1.15, "realTrousers")));
        parts.push(Part::new(sk::THIGH_B + k, move |sh| limb(sh, THIGH, 1.15, 1.3, "realTrousers")));
        arm(&mut parts, sk::UPPER_ARM_B + k, sk::FOREARM_B + k, [s * sk::ELBOW[0], sk::ELBOW[1]], [s * sk::HAND[0], sk::HAND[1]]);
        parts.push(Part::new(sk::POLE + k, move |sh| {
            sh.rod([0.0, 1.0, 0.0], [0.0, -pole, 0.0], 0.3, "realPole");
            sh.rod_n([0.0, 1.0, 0.0], [0.0, -0.8, 0.0], 0.5, "realGlove", 0.45, 6);
            sh.rod_n([0.0, -pole + 1.3, 0.0], [0.0, -pole + 1.5, 0.0], 0.85, "realGlove", 0.85, 8);
        }));
    }
    parts.extend(trunk(sk::TORSO_B, sk::HEAD_B));
    Figure::new(build_parts(&parts), sk::BONES, Rig::Skier, sk::HEAD_B)
}

pub fn snowboarder() -> Figure {
    let mut parts = vec![Part::new(sb::BOARD, |s| {
        s.bx([-1.75, 0.0, -7.6], [1.75, 0.45, 7.6], "realBoard", 0.3);
        s.bx_tilt([-1.75, 0.08, 7.1], [1.75, 0.45, 9.8], "realBoard", 0.3, 0.32);
        s.bx_tilt([-1.75, 0.08, -9.8], [1.75, 0.45, -7.1], "realBoard", 0.3, -0.32);
        for z in [-sb::STANCE, sb::STANCE] {
            s.bx([-1.9, 0.45, z - 1.1], [2.0, 0.8, z + 1.1], "realBinding", 0.2);
            s.bx([-1.8, 0.6, z - 1.1], [1.9, 2.8, z + 1.1], "realBoot", 0.7);
        }
    })];
    for k in 0..2 {
        parts.push(Part::new(sb::THIGH_B + k, |s| limb(s, THIGH, 1.3, 1.15, "realTrousers")));
        parts.push(Part::new(sb::SHIN_B + k, |s| limb(s, SHIN, 1.15, 1.1, "realTrousers")));
        arm(&mut parts, sb::UPPER_ARM_B + k, sb::FOREARM_B + k, [0.0, UPPER_ARM], [0.0, FOREARM]);
    }
    parts.extend(trunk(sb::TORSO_B, sb::HEAD_B));
    Figure::new(build_parts(&parts), sb::BONES, Rig::Snowboarder, sb::HEAD_B)
}
