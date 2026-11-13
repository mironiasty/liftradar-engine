//! The realistic map's own models (docs/realistic-plan.md): a Norway spruce, slender, in many
//! drooping, slightly uneven tiers, dark blue-green, with snow lying in clumps on its branches if
//! `snowy`. As tall as the pine (PROP_SIZE, 12) with its foot at the origin, so the same spread of
//! trees fits it; far away it has fewer sides, as every model does (shapes.rs, `far`).

use super::scenery::{PROP_SIZE, SINK};
use super::shapes::{Mesh, Shapes, build};

/// Tiers of branches from the bottom up: each one's bottom and height, as parts of the size, and
/// its radius. Close together and overlapping, so the tree reads as one mass of branches.
const TIERS: [[f64; 3]; 11] = [
    [0.1, 0.16, 2.85],
    [0.17, 0.15, 2.65],
    [0.24, 0.15, 2.45],
    [0.31, 0.14, 2.2],
    [0.38, 0.14, 2.0],
    [0.45, 0.13, 1.75],
    [0.52, 0.13, 1.55],
    [0.59, 0.12, 1.3],
    [0.66, 0.12, 1.05],
    [0.73, 0.12, 0.8],
    [0.8, 0.2, 0.55],
];
const SIDES: usize = 10;
/// How far a tier's rim hangs below where it starts, as a part of its radius.
const DROOP: f64 = 0.22;

/// A fixed made-up number, 0 to 1, for tier `k`'s `n`th choice: every spruce is the same tree.
fn jitter(k: usize, n: usize) -> f64 {
    ((k as f64 * 12.9898 + n as f64 * 78.233).sin() * 43_758.545_3).rem_euclid(1.0)
}

fn draw_spruce(s: Shapes, snowy: bool) {
    let size = PROP_SIZE;
    s.rod_n([0.0, -SINK, 0.0], [0.0, size * 0.92, 0.0], 0.3, "spruceBark", 0.1, 6);
    for (k, [bottom, height, r]) in TIERS.into_iter().enumerate() {
        let (y, h) = (bottom * size, height * size);
        // Each tier a little off true, wider or narrower, so the outline is ragged, not stacked cones.
        let r = r * (0.9 + 0.2 * jitter(k, 0));
        let lean = [(jitter(k, 1) - 0.5) * 0.16, 1.0, (jitter(k, 2) - 0.5) * 0.16];
        // The lower tiers, deeper in the tree's own shade, a little darker.
        let color = if k < 3 { "spruceShade" } else { "spruce" };
        s.lathe_smooth(
            [0.0, y, 0.0],
            lean,
            &[[0.0, 0.0], [r, -r * DROOP], [r * 0.78, r * 0.02], [r * 0.3, h * 0.6], [0.0, h]],
            color,
            SIDES,
        );
        if !snowy || k == TIERS.len() - 1 {
            continue;
        }
        // Snow lying in clumps on the branches' upper side, not a ring: a few low mounds round the
        // tier, some missing, each its own size.
        let clumps = 3 + (jitter(k, 3) * 3.0) as usize;
        for n in 0..clumps {
            if jitter(k, 10 + n) < 0.2 {
                continue;
            }
            let a = jitter(k, 4) * std::f64::consts::TAU + n as f64 * std::f64::consts::TAU / clumps as f64;
            let out = r * (0.42 + 0.2 * jitter(k, 20 + n));
            // Smaller on the lowest tiers, so they don't stand out past the branches.
            let lump = r * (0.3 + 0.15 * jitter(k, 30 + n)) * if k < 3 { 0.75 } else { 1.0 };
            let at = [a.cos() * out, y + h * 0.12 - out * DROOP * 0.5, a.sin() * out];
            s.lathe_smooth(
                at,
                [0.0, 1.0, 0.0],
                &[[0.0, 0.0], [lump, -lump * 0.25], [lump * 0.6, lump * 0.35], [0.0, lump * 0.45]],
                "snow",
                7,
            );
        }
        // And a light dusting near the top of the tier, round the trunk.
        s.lathe_smooth([0.0, y + h * 0.42, 0.0], [0.0, 1.0, 0.0], &[[0.0, 0.0], [r * 0.38, -r * 0.05], [0.0, h * 0.4]], "snow", 8);
    }
    if snowy {
        s.lathe_smooth([0.0, size * 0.93, 0.0], [0.0, 1.0, 0.0], &[[0.0, 0.0], [0.42, 0.0], [0.0, size * 0.08]], "snow", 7);
    }
}

pub fn spruce() -> Mesh {
    build(|s| draw_spruce(s, false))
}
pub fn snowy_spruce() -> Mesh {
    build(|s| draw_spruce(s, true))
}
