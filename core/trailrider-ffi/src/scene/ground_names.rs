//! The pistes' names written on the snow along them, as a map writes a road's name along the road, drawn in
//! the scene with the land (shared/shaders/ground_text.wgsl), so they lie on it as it moves.
//!
//! The phone draws the names' characters (`Scene::piste_name_characters`) in its own font into an atlas
//! (GlyphAtlas); `Scene::ground_text` turns it into a distance field and lays every name out once: each named
//! piste whose line is long and straight enough has its name along its middle, at each of GROUND_EMS_M (an
//! em in metres), and twice, reading each way. A glyph is an instance (GLYPH_FLOATS): the shader drapes it
//! on the land, shows the way that reads left to right on the picture and the size the frame asks for
//! (Frame's `ground_em`, the smallest at least GROUND_EM_PX on the picture), and hides the rest. A piste with
//! its name on the snow at that size has no pill.

use super::{LabelKind, ResortFrame};
use trailrider_core::ski::PisteColour;

/// The phone's font's glyphs for the names on the snow, white on transparent: `characters` in a grid of
/// `columns`, each in a cell `cell_w` × `cell_h` pixels, its origin (the baseline's left) `pad_px` in from
/// the cell's left and `baseline_px` down from its top, `em_px` an em; `advances` each's width, ems.
/// `alpha`: the atlas's coverage, a byte a pixel, rows from the top.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GlyphAtlas {
    pub characters: String,
    pub advances: Vec<f32>,
    pub columns: u32,
    pub cell_w: u32,
    pub cell_h: u32,
    pub em_px: f32,
    pub baseline_px: f32,
    pub pad_px: f32,
    pub alpha: Vec<u8>,
}

/// The names on the snow, to upload once: the atlas as a distance field (`field`, RGBA, `width` ×
/// `height`: 0.5 on a glyph's edge, more inside, `spread_px` atlas pixels from the edge 0 or 1), and
/// `count` glyphs, GLYPH_FLOATS f32s each (ground_text.wgsl's instance).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GroundText {
    pub width: u32,
    pub height: u32,
    pub field: Vec<u8>,
    pub spread_px: f32,
    pub em_px: f32,
    pub glyphs: Vec<u8>,
    pub count: u32,
}

/// A glyph's floats: its middle on the line and the way along (x, z, tx, tz); its box round that, ems
/// (u0, u1 along, v0, v1 up from the line); its cell in the atlas (s0, t0 top left, s1, t1); its edge's
/// colour and its em, metres, negative for the way back; the name's ends on the line (x, z each).
pub const GLYPH_FLOATS: usize = 20;

/// An em of the names on the snow, metres: each name laid out at each, the frame showing one.
const GROUND_EMS_M: [f64; 3] = [18.0, 36.0, 72.0];
/// The size shown: the smallest whose em is at least this many pixels at the camera's target.
const GROUND_EM_PX: f64 = 12.0;
/// Between the characters, ems.
const TRACKING: f64 = 0.04;
/// The line must be this many times the name's length: room at both ends.
const ROOM: f64 = 1.25;
/// The most the piste may turn under its name, radians: a sharper bend keeps the pill.
const MOST_TURN: f64 = 1.0;
/// The piste's line runs this far up a capital (ems): the letters straddle it.
const MIDDLE_EM: f64 = 0.35;
/// The same name isn't written again closer than this many of its ems (a piste in pieces).
const REPEAT_EMS: f64 = 30.0;

/// Which size of the names on the snow the frame shows, `metres_per_px` at the camera's target: its em in
/// metres, 0 for none (too far: the pills).
pub(super) fn ground_em(metres_per_px: f64) -> f64 {
    GROUND_EMS_M.iter().copied().find(|em| em / metres_per_px >= GROUND_EM_PX).unwrap_or(0.0)
}

/// The bit of `ground_em`'s size in ground_text's per-label bits; none for 0.
pub(super) fn em_bit(em: f64) -> u8 {
    GROUND_EMS_M.iter().position(|&e| e == em).map_or(0, |t| 1 << t)
}

/// The atlas as a distance field and every name laid out; and for each of `r.labels`, at which of
/// GROUND_EMS_M it's on the snow (a bit each). None when there's nothing to write.
pub(super) fn ground_text(r: &ResortFrame, atlas: &GlyphAtlas) -> Option<(GroundText, Vec<u8>)> {
    let chars: Vec<char> = atlas.characters.chars().collect();
    let (columns, cw, ch) = (atlas.columns.max(1) as usize, atlas.cell_w as usize, atlas.cell_h as usize);
    let rows = chars.len().div_ceil(columns);
    let (w, h) = (columns * cw, rows * ch);
    if chars.is_empty() || cw == 0 || ch == 0 || atlas.alpha.len() < w * h || atlas.em_px <= 0.0 {
        return None;
    }
    let spread = f64::from(atlas.pad_px).max(1.0);
    let field = distance_field(&atlas.alpha[..w * h], w, h, spread);
    let em_px = f64::from(atlas.em_px);
    let (pad, baseline) = (f64::from(atlas.pad_px), f64::from(atlas.baseline_px));
    let cell = |c: char| chars.iter().position(|&k| k == c);
    let advance = |c: char| cell(c).and_then(|i| atlas.advances.get(i)).map_or(0.6, |&a| f64::from(a)) + TRACKING;
    let mut glyphs: Vec<f32> = Vec::new();
    let mut on_ground = vec![0u8; r.labels.len()];
    for (t, &em_m) in GROUND_EMS_M.iter().enumerate() {
        let mut written: Vec<(&str, [f64; 2])> = Vec::new();
        for (k, label) in r.labels.iter().enumerate() {
            let (LabelKind::Piste, Some(line)) = (label.kind, label.line) else { continue };
            let Some(path) = r.piste_lines[line].as_deref().and_then(Path::of) else { continue };
            let long = label.name.chars().map(advance).sum::<f64>() * em_m;
            if path.length < long * ROOM {
                continue;
            }
            let (from, to) = ((path.length - long) / 2.0, (path.length + long) / 2.0);
            if path.turn(from, to) > MOST_TURN {
                continue;
            }
            let middle = path.at(path.length / 2.0);
            if written.iter().any(|&(n, at)| n == label.name && (at[0] - middle[0]).hypot(at[1] - middle[1]) < REPEAT_EMS * em_m) {
                continue;
            }
            written.push((&label.name, middle));
            on_ground[k] |= 1 << t;
            let (a, b) = (path.at(from), path.at(to));
            let edge = sign_colour(label.colour);
            for back in [false, true] {
                let mut gone = 0.0;
                for c in label.name.chars() {
                    let em = advance(c);
                    let along = from + (gone + em / 2.0) * em_m;
                    gone += em;
                    let Some(i) = cell(c).filter(|_| !c.is_whitespace()) else { continue };
                    let s = if back { path.length - along } else { along };
                    // The way along, smoothed over an em, the way it reads.
                    let (p0, p1) = (path.at(s - em_m / 2.0), path.at(s + em_m / 2.0));
                    let (dx, dz) = if back { (p0[0] - p1[0], p0[1] - p1[1]) } else { (p1[0] - p0[0], p1[1] - p0[1]) };
                    let len = dx.hypot(dz);
                    if len <= f64::EPSILON {
                        continue;
                    }
                    let at = path.at(s);
                    // Its box round its middle, ems: the cell, from the origin's pad and the baseline.
                    let adv_px = (em - TRACKING) * em_px;
                    let u0 = (-pad - adv_px / 2.0) / em_px;
                    let u1 = (cw as f64 - pad - adv_px / 2.0) / em_px;
                    let v1 = baseline / em_px - MIDDLE_EM;
                    let v0 = -(ch as f64 - baseline) / em_px - MIDDLE_EM;
                    let (col, row) = (i % columns, i / columns);
                    let s0 = (col * cw) as f64 / w as f64;
                    let t0 = (row * ch) as f64 / h as f64;
                    let s1 = ((col + 1) * cw) as f64 / w as f64;
                    let t1 = ((row + 1) * ch) as f64 / h as f64;
                    let em_signed = if back { -em_m } else { em_m };
                    let one = [at[0], at[1], dx / len, dz / len, u0, u1, v0, v1, s0, t0, s1, t1];
                    let two = [edge[0], edge[1], edge[2], em_signed, a[0], a[1], b[0], b[1]];
                    glyphs.extend(one.iter().chain(&two).map(|&v| v as f32));
                }
            }
        }
    }
    let count = (glyphs.len() / GLYPH_FLOATS) as u32;
    (count > 0).then(|| {
        let text = GroundText {
            width: w as u32,
            height: h as u32,
            field: field.iter().flat_map(|&v| [v, v, v, 255]).collect(),
            spread_px: spread as f32,
            em_px: atlas.em_px,
            glyphs: glyphs.iter().flat_map(|v| v.to_le_bytes()).collect(),
            count,
        };
        (text, on_ground)
    })
}

/// A piste's colour on the signs, 0 to 1 (the phones' pisteSignColor), for its name's edge.
fn sign_colour(colour: Option<PisteColour>) -> [f64; 3] {
    let hex: u32 = match colour {
        Some(PisteColour::Green) => 0x2E9E3F,
        Some(PisteColour::Blue) => 0x1F6FD1,
        Some(PisteColour::Red) => 0xD62828,
        Some(PisteColour::Orange) => 0xEF8A00,
        _ => 0x111111,
    };
    [(hex >> 16) & 0xFF, (hex >> 8) & 0xFF, hex & 0xFF].map(|c| f64::from(c) / 255.0)
}

/// A coverage image as a distance field, a byte a pixel: 0.5 (128) on the edge, up inside, down outside,
/// `spread` pixels away 255 or 0 (Felzenszwalb and Huttenlocher's exact distance transform, both ways).
fn distance_field(alpha: &[u8], w: usize, h: usize, spread: f64) -> Vec<u8> {
    let inside: Vec<bool> = alpha.iter().map(|&a| a >= 128).collect();
    let to_inside = edt(&inside, w, h);
    let outside: Vec<bool> = inside.iter().map(|&i| !i).collect();
    let to_outside = edt(&outside, w, h);
    (0..w * h)
        .map(|k| {
            // Signed: positive inside, half a pixel each side of the edge.
            let d = if inside[k] { to_outside[k].sqrt() - 0.5 } else { -(to_inside[k].sqrt() - 0.5) };
            ((0.5 + d / (2.0 * spread)).clamp(0.0, 1.0) * 255.0).round() as u8
        })
        .collect()
}

/// Each pixel's squared distance to the nearest `on` one.
fn edt(on: &[bool], w: usize, h: usize) -> Vec<f64> {
    const FAR: f64 = 1e20;
    let mut grid: Vec<f64> = on.iter().map(|&o| if o { 0.0 } else { FAR }).collect();
    let mut column = vec![0.0; h];
    for x in 0..w {
        for y in 0..h {
            column[y] = grid[y * w + x];
        }
        let d = edt_1d(&column);
        for y in 0..h {
            grid[y * w + x] = d[y];
        }
    }
    for y in 0..h {
        let d = edt_1d(&grid[y * w..(y + 1) * w]);
        grid[y * w..(y + 1) * w].copy_from_slice(&d);
    }
    grid
}

/// The 1D squared distance transform of `f` (the lower envelope of parabolas).
fn edt_1d(f: &[f64]) -> Vec<f64> {
    let n = f.len();
    if n == 0 {
        return Vec::new();
    }
    let mut v = vec![0usize; n];
    let mut z = vec![0.0; n + 1];
    let mut k = 0usize;
    z[0] = f64::NEG_INFINITY;
    z[1] = f64::INFINITY;
    let sq = |q: usize| (q * q) as f64;
    for q in 1..n {
        let mut s = ((f[q] + sq(q)) - (f[v[k]] + sq(v[k]))) / (2.0 * (q - v[k]) as f64);
        while s <= z[k] {
            if k == 0 {
                break;
            }
            k -= 1;
            s = ((f[q] + sq(q)) - (f[v[k]] + sq(v[k]))) / (2.0 * (q - v[k]) as f64);
        }
        if s <= z[k] {
            // k is 0: q's parabola is lower everywhere than the first.
            v[0] = q;
            z[1] = f64::INFINITY;
            continue;
        }
        k += 1;
        v[k] = q;
        z[k] = s;
        z[k + 1] = f64::INFINITY;
    }
    let mut d = vec![0.0; n];
    k = 0;
    for (q, out) in d.iter_mut().enumerate() {
        while z[k + 1] < q as f64 {
            k += 1;
        }
        let p = v[k];
        *out = (q as f64 - p as f64).powi(2) + f[p];
    }
    d
}

/// A piste's line on the snow (x, z), by how far along it is on the ground.
struct Path {
    points: Vec<[f64; 2]>,
    /// How far along each point is, metres.
    at: Vec<f64>,
    length: f64,
}

impl Path {
    fn of(points: &[[f64; 3]]) -> Option<Path> {
        if points.len() < 2 {
            return None;
        }
        let points: Vec<[f64; 2]> = points.iter().map(|p| [p[0], p[2]]).collect();
        let mut at = vec![0.0];
        for p in points.windows(2) {
            at.push(at[at.len() - 1] + (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]));
        }
        let length = at[at.len() - 1];
        (length > 0.0).then_some(Path { points, at, length })
    }

    /// The point `s` metres along, held at the ends.
    fn at(&self, s: f64) -> [f64; 2] {
        let s = s.clamp(0.0, self.length);
        let k = self.at.partition_point(|&a| a <= s).clamp(1, self.points.len() - 1);
        let (a, b) = (self.points[k - 1], self.points[k]);
        let leg = self.at[k] - self.at[k - 1];
        let f = if leg > 0.0 { (s - self.at[k - 1]) / leg } else { 0.0 };
        [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f]
    }

    /// How far the line turns, all told, between `from` and `to` metres along: its legs' headings' spread.
    fn turn(&self, from: f64, to: f64) -> f64 {
        let k0 = self.at.partition_point(|&a| a <= from).clamp(1, self.points.len() - 1);
        let k1 = self.at.partition_point(|&a| a < to).clamp(k0, self.points.len() - 1);
        let headings: Vec<f64> = (k0..=k1)
            .map(|k| {
                let (a, b) = (self.points[k - 1], self.points[k]);
                (b[1] - a[1]).atan2(b[0] - a[0])
            })
            .collect();
        let mut most: f64 = 0.0;
        for h in &headings {
            for g in &headings {
                let d = (h - g + std::f64::consts::PI).rem_euclid(2.0 * std::f64::consts::PI) - std::f64::consts::PI;
                most = most.max(d.abs());
            }
        }
        most
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_distance_field_is_half_on_the_edge_and_full_a_spread_inside() {
        // A 20-pixel square, 4 pixels from the image's edges.
        let (w, h) = (28, 28);
        let alpha: Vec<u8> = (0..w * h).map(|k| if (4..24).contains(&(k % w)) && (4..24).contains(&(k / w)) { 255 } else { 0 }).collect();
        let f = distance_field(&alpha, w, h, 4.0);
        assert_eq!(f[14 * w + 14], 255);
        assert_eq!(f[0], 0);
        // Just inside and just outside its left edge, either side of the middle.
        assert!(f[14 * w + 4] > 128 && f[14 * w + 4] < 170, "{}", f[14 * w + 4]);
        assert!(f[14 * w + 3] < 128 && f[14 * w + 3] > 86, "{}", f[14 * w + 3]);
    }

    #[test]
    fn the_size_shown_is_the_smallest_big_enough_on_the_picture() {
        assert_eq!(ground_em(0.5), 18.0);
        assert_eq!(ground_em(1.5), 18.0);
        assert_eq!(ground_em(2.0), 36.0);
        assert_eq!(ground_em(5.0), 72.0);
        assert_eq!(ground_em(7.0), 0.0);
        assert_eq!(em_bit(36.0), 2);
        assert_eq!(em_bit(0.0), 0);
    }
}
