//! What the realistic map knows of the land, worked out once when a day loads (docs/realistic-plan.md,
//! stage 1): a texture over the terrain square, `n` × `n` texels for an `n` × `n` height grid, RGBA8:
//!
//! - r: how open to the sky a spot is (1 open, lower where the land around rises: ambient occlusion),
//!   from the highest horizon in `AO_DIRECTIONS` directions, out to `AO_REACH` doublings of a grid step;
//! - g: how hollow it is close by, b: wider around (0.5 flat, above in a gully, below on a ridge);
//! - a: how dense the forest is, from where the trees stand (each counts for look.json's
//!   `realistic.forest.reachM` around it, `perTree` at its foot, fading to nothing at that reach).
//!
//! Also the detail finer than the grid, one small tile for every day (`detail_texture`).
//!
//! The shader decides snow, rock and forest from these per pixel (web/src/animation/terrainLayer.ts),
//! as its thresholds are still being tuned. Texel (i, j) covers the terrain square's
//! ((i + 0.5) / n, (j + 0.5) / n), as a texture sampled at the land's uv does; the grid's corner points
//! are at its edges. x runs east by column, z south by row, in metres from the square's middle.

use crate::look::look;
use std::f64::consts::PI;

/// Directions the horizon is looked for in.
pub const AO_DIRECTIONS: usize = 8;
/// Distances along each, doubling from one grid step.
pub const AO_REACH: usize = 7;
/// The hollow close by is measured this many grid steps either way, the wider one this many.
const NEAR_STEPS: f64 = 2.0;
const FAR_STEPS: f64 = 6.0;
/// How strongly a hollow's depth (as a slope over its reach) moves g and b off 0.5.
const HOLLOW_GAIN: f64 = 1.5;

/// How the realistic map spreads its forest (look.json's `realistic.forest`).
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForestLook {
    pub reach_m: f64,
    pub per_tree: f64,
}

/// The texture for a grid of `n` × `n` `heights` (row by row, as HeightGrid holds them) over a square
/// `size_m` metres a side, with trees standing at `trees` (x, z metres from the square's middle).
pub fn terrain_look(heights: &[f32], n: usize, size_m: f64, trees: &[[f64; 2]]) -> Vec<u8> {
    assert_eq!(heights.len(), n * n, "an n x n grid");
    let step = size_m / (n - 1) as f64;
    // Height at a place in grid units (column, row), bilinear, each corner clamped to the grid as the
    // shader clamps it.
    let at = |fx: f64, fz: f64| {
        let top = n as i64 - 1;
        let (c, r) = (fx.floor(), fz.floor());
        let (tx, tz) = (fx - c, fz - r);
        let h = |cc: i64, rr: i64| f64::from(heights[(rr.clamp(0, top) * (top + 1) + cc.clamp(0, top)) as usize]);
        let (c, r) = (c as i64, r as i64);
        let upper = h(c, r) * (1.0 - tx) + h(c + 1, r) * tx;
        let lower = h(c, r + 1) * (1.0 - tx) + h(c + 1, r + 1) * tx;
        upper * (1.0 - tz) + lower * tz
    };
    let directions: Vec<[f64; 2]> = (0..AO_DIRECTIONS)
        .map(|i| {
            let a = (i as f64 + 0.37) * (2.0 * PI / AO_DIRECTIONS as f64);
            [a.cos(), a.sin()]
        })
        .collect();
    let scale = (n - 1) as f64 / n as f64; // texel centres to grid units
    let mut out = vec![0u8; n * n * 4];
    for j in 0..n {
        for i in 0..n {
            let (fx, fz) = ((i as f64 + 0.5) * scale, (j as f64 + 0.5) * scale);
            let h0 = at(fx, fz);
            let mut occlusion = 0.0;
            for [dx, dz] in &directions {
                let mut best: f64 = 0.0;
                let mut r = 1.0;
                for _ in 0..AO_REACH {
                    best = best.max((at(fx + dx * r, fz + dz * r) - h0) / (r * step));
                    r *= 2.0;
                }
                occlusion += best / (1.0 + best * best).sqrt();
            }
            let hollow = |k: f64| {
                let around = (at(fx + k, fz) + at(fx - k, fz) + at(fx, fz + k) + at(fx, fz - k)) * 0.25 - h0;
                0.5 + around / (k * step) * HOLLOW_GAIN
            };
            let o = (j * n + i) * 4;
            out[o] = unit_byte(1.0 - occlusion / AO_DIRECTIONS as f64);
            out[o + 1] = unit_byte(hollow(NEAR_STEPS));
            out[o + 2] = unit_byte(hollow(FAR_STEPS));
        }
    }
    let forest = forest_density(n, size_m, trees, look().realistic.forest);
    for (k, density) in forest.iter().enumerate() {
        out[k * 4 + 3] = unit_byte(*density);
    }
    out
}

/// The forest's density per texel, 0 to 1.
fn forest_density(n: usize, size_m: f64, trees: &[[f64; 2]], forest: ForestLook) -> Vec<f64> {
    let mut density = vec![0.0; n * n];
    let texel_m = size_m / n as f64;
    let reach = forest.reach_m / texel_m; // in texels
    for &[x, z] in trees {
        // The tree's place in texels, where texel i's centre is at i + 0.5.
        let (tx, tz) = ((x + size_m / 2.0) / texel_m, (z + size_m / 2.0) / texel_m);
        let (i0, i1) = (((tx - reach).floor().max(0.0)) as usize, ((tx + reach).ceil().min(n as f64)) as usize);
        let (j0, j1) = (((tz - reach).floor().max(0.0)) as usize, ((tz + reach).ceil().min(n as f64)) as usize);
        for j in j0..j1 {
            for i in i0..i1 {
                let d = ((i as f64 + 0.5 - tx).powi(2) + (j as f64 + 0.5 - tz).powi(2)).sqrt();
                if d < reach {
                    density[j * n + i] += forest.per_tree * (1.0 - d / reach);
                }
            }
        }
    }
    density
}

/// The detail texture's side, in texels; it repeats seamlessly.
pub const DETAIL_SIZE: usize = 256;
/// Lattice cells of its coarsest noise across it: the shaders take one cell for a set number of
/// metres (web/src/animation/terrainLayer.ts).
pub const DETAIL_CELLS: usize = 32;
/// How strongly the noise's slope moves g and b off 0.5, per cell.
pub const DETAIL_SLOPE_GAIN: f64 = 0.25;

/// The realistic map's detail finer than the height grid, the same on every platform, so no shader
/// hashes its own noise (cheaper on a phone's GPU, and the same in every engine): DETAIL_SIZE ×
/// DETAIL_SIZE RGBA8, repeating, where
///
/// - r is smooth noise in three octaves (DETAIL_CELLS cells across, then twice and four times as
///   fine), about 0 to 1;
/// - g and b are its slope east and south, per cell, 0.5 + slope × DETAIL_SLOPE_GAIN (for small
///   relief: wind ripples, rock ribs);
/// - a is white noise, a new value every texel (for sparkle, and where poles stand).
pub fn detail_texture() -> Vec<u8> {
    let n = DETAIL_SIZE;
    let per_cell = (n / DETAIL_CELLS) as f64; // texels per coarsest cell
    let fbm: Vec<f64> = (0..n * n)
        .map(|k| {
            let (x, y) = ((k % n) as f64 / per_cell, (k / n) as f64 / per_cell);
            0.55 * value_noise(x, y, DETAIL_CELLS, 0)
                + 0.3 * value_noise(x * 2.0, y * 2.0, DETAIL_CELLS * 2, 1)
                + 0.15 * value_noise(x * 4.0, y * 4.0, DETAIL_CELLS * 4, 2)
        })
        .collect();
    let at = |i: usize, j: usize| fbm[(j % n) * n + (i % n)];
    let mut out = vec![0u8; n * n * 4];
    for j in 0..n {
        for i in 0..n {
            let o = (j * n + i) * 4;
            // Central differences, wrapping round the tile, per cell.
            let east = (at(i + 1, j) - at(i + n - 1, j)) / 2.0 * per_cell;
            let south = (at(i, j + 1) - at(i, j + n - 1)) / 2.0 * per_cell;
            out[o] = unit_byte(at(i, j));
            out[o + 1] = unit_byte(0.5 + east * DETAIL_SLOPE_GAIN);
            out[o + 2] = unit_byte(0.5 + south * DETAIL_SLOPE_GAIN);
            out[o + 3] = (hash(i as u32, j as u32, 7) >> 24) as u8;
        }
    }
    out
}

/// Smooth value noise at (x, y) in lattice cells, repeating every `period` cells.
fn value_noise(x: f64, y: f64, period: usize, seed: u32) -> f64 {
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (x - ix, y - iy);
    let (ux, uy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let p = period as i64;
    let corner = |dx: i64, dy: i64| {
        let (cx, cy) = ((ix as i64 + dx).rem_euclid(p), (iy as i64 + dy).rem_euclid(p));
        f64::from(hash(cx as u32, cy as u32, seed)) / f64::from(u32::MAX)
    };
    let top = corner(0, 0) * (1.0 - ux) + corner(1, 0) * ux;
    let bottom = corner(0, 1) * (1.0 - ux) + corner(1, 1) * ux;
    top * (1.0 - uy) + bottom * uy
}

/// An integer hash of a lattice point (PCG's output step over a mix of the three), so the noise is
/// the same on every platform, with no floating point in it.
fn hash(x: u32, y: u32, seed: u32) -> u32 {
    let mut v = x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77) ^ seed.wrapping_mul(0xC2B2_AE3D);
    v = v.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    let word = ((v >> ((v >> 28) + 4)) ^ v).wrapping_mul(277_803_737);
    (word >> 22) ^ word
}

/// 0 to 1 as a byte, rounded, clamped.
fn unit_byte(v: f64) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    const N: usize = 33;

    fn texel(t: &[u8], i: usize, j: usize) -> [u8; 4] {
        let o = (j * N + i) * 4;
        [t[o], t[o + 1], t[o + 2], t[o + 3]]
    }

    #[test]
    fn the_detail_repeats_and_its_slope_follows_its_noise() {
        let t = detail_texture();
        let n = DETAIL_SIZE;
        let px = |i: usize, j: usize, c: usize| f64::from(t[((j % n) * n + (i % n)) * 4 + c]);
        // Across the seam the noise goes on as smoothly as anywhere else.
        let seam = (0..n).map(|j| (px(0, j, 0) - px(n - 1, j, 0)).abs()).fold(0.0, f64::max);
        let inside = (0..n).map(|j| (px(100, j, 0) - px(99, j, 0)).abs()).fold(0.0, f64::max);
        assert!(seam <= inside + 2.0, "seam {seam}, inside {inside}");
        // Where the noise rises east, g is above the middle.
        let (i, j) = (0..n * n).map(|k| (k % n, k / n)).max_by_key(|&(i, j)| (px(i + 1, j, 0) - px(i + n - 1, j, 0)) as i64).unwrap();
        assert!(px(i, j, 1) > 140.0, "g {}", px(i, j, 1));
        // The white noise covers the bytes evenly enough.
        let high = (0..n * n).filter(|&k| t[k * 4 + 3] >= 247).count() as f64 / (n * n) as f64;
        assert!((0.02..0.045).contains(&high), "{high}");
    }

    #[test]
    fn flat_land_is_open_and_level() {
        let t = terrain_look(&vec![1000.0; N * N], N, 640.0, &[]);
        assert_eq!(texel(&t, 16, 16), [255, 128, 128, 0]);
    }

    #[test]
    fn a_valley_floor_is_hollow_and_shut_in_and_a_ridge_is_not() {
        // A valley running north-south: the land rises east and west of the middle column.
        let valley: Vec<f32> = (0..N * N).map(|k| ((k % N) as f32 - 16.0).abs() * 15.0).collect();
        let t = terrain_look(&valley, N, 640.0, &[]);
        let floor = texel(&t, 16, 16);
        assert!(floor[0] < 200, "the floor sees less sky: {floor:?}");
        assert!(floor[1] > 128 && floor[2] > 128, "the floor is hollow: {floor:?}");
        let ridge: Vec<f32> = valley.iter().map(|h| 300.0 - h).collect();
        let top = texel(&terrain_look(&ridge, N, 640.0, &[]), 16, 16);
        assert_eq!(top[0], 255, "a ridge sees the whole sky");
        assert!(top[1] < 128 && top[2] < 128, "a ridge is not hollow: {top:?}");
    }

    #[test]
    fn the_forest_is_densest_at_a_tree_and_gone_past_its_reach() {
        let forest = look().realistic.forest;
        let t = terrain_look(&vec![0.0; N * N], N, 640.0, &[[0.0, 0.0]]);
        let at_foot = texel(&t, 16, 16)[3];
        assert!(f64::from(at_foot) > forest.per_tree * 255.0 * 0.9, "{at_foot}");
        let texel_m = 640.0 / N as f64;
        let past = ((forest.reach_m / texel_m).ceil() as usize + 1).min(16);
        assert_eq!(texel(&t, 16 + past, 16)[3], 0);
    }
}
