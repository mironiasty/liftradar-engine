//! The pistes' names written on the snow along them, as a map writes a road's name along the road: closer
//! than GROUND_NAMES_ZOOM, each named piste with a line long and straight enough for its name has it laid
//! out along its middle, glyph by glyph, an em GROUND_EM_M or GROUND_EM_PX on the picture, the bigger: from
//! further the names grow till they no longer fit on their pistes, which then have their pills again. Each glyph comes with where its middle is on
//! the picture and how an em along the piste, and an em across it, look there, so the phone draws it as if
//! printed on the slope: foreshortened, turning with the piste. A name reads left to right on the picture
//! whichever way its piste goes; a glyph behind a hill is left out. The rest of the pistes keep their pills.

use super::{LABEL_FAR, LABEL_REPEAT_PX, LABEL_STEPS, LabelKind, ResortFrame, View, eye_of, view_projection};
use std::collections::HashMap;
use trailrider_core::camera::FOVY;

/// A piste's name on the snow: its colour on the signs, for the ink, and its glyphs in reading order.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GroundName {
    pub colour: Option<String>,
    pub glyphs: Vec<GroundGlyph>,
}

/// One character of a name on the snow (density-independent pixels, as `frame`'s size): its middle at `x`,
/// `y` (half its advance along, half a cap height up from its baseline), and one em of the font along the
/// piste (`along_x`, `along_y`, the way the text reads) and one em up from the baseline across it (`up_x`,
/// `up_y`), as the picture shows them there. The phone draws the glyph in that frame: a point `u`, `v` ems
/// from its middle (v up) at `x + u·along + v·up`.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GroundGlyph {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub along_x: f32,
    pub along_y: f32,
    pub up_x: f32,
    pub up_y: f32,
}

/// The zoom (metres a pixel at the camera's target) closer than which the pistes' names are on the snow
/// where they fit (the pills' LABEL_ZOOM_PISTES).
const GROUND_NAMES_ZOOM: f64 = 5.0;
/// An em of the names on the snow, in metres: their capitals about two thirds of it, well inside a piste
/// as the snow paints it (look.json's pistes.widthM, 40); and never less than this many pixels at the
/// camera's target, to be read.
const GROUND_EM_M: f64 = 18.0;
const GROUND_EM_PX: f64 = 13.0;
/// Between the characters, ems.
const GROUND_TRACKING: f64 = 0.06;
/// A character the phone hasn't measured, ems.
const UNMEASURED_EM: f64 = 0.6;
/// The line must be this many times the name's length: room at both ends.
const ROOM: f64 = 1.25;
/// The most the piste may turn under its name, radians: a sharper bend keeps the pill.
const MOST_TURN: f64 = 1.0;
/// Over the snow, metres, not to sink into it between the line's points.
const LIFT_M: f64 = 0.5;

/// The names on the snow this frame, and which of `r.labels` they are (no pill for those).
pub(super) fn ground_names(r: &ResortFrame, view: &View, w: f64, h: f64, advances: &HashMap<char, f64>) -> (Vec<GroundName>, Vec<usize>) {
    let metres_per_px = view.distance * 2.0 * (FOVY / 2.0).tan() / h;
    // Only for a phone that writes them (it measured their characters, Scene's set_glyph_advances): the others keep the pills.
    if metres_per_px >= GROUND_NAMES_ZOOM || r.labels.is_empty() || advances.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let picture = Picture { m: view_projection(view, w / h), eye: eye_of(view), w, h };
    let far = view.distance * LABEL_FAR;
    let em_m = GROUND_EM_M.max(GROUND_EM_PX * metres_per_px);
    let (mut names, mut which) = (Vec::new(), Vec::new());
    let mut middles: Vec<(&str, f64, f64)> = Vec::new();
    for (k, label) in r.labels.iter().enumerate() {
        let (LabelKind::Piste, Some(line)) = (label.kind, label.line) else { continue };
        let Some(points) = r.piste_lines[line].as_ref() else { continue };
        let Some(path) = Path::of(points) else { continue };
        let ems: Vec<f64> = label.name.chars().map(|c| advances.get(&c).copied().unwrap_or(UNMEASURED_EM) + GROUND_TRACKING).collect();
        let long = ems.iter().sum::<f64>() * em_m;
        if path.length < long * ROOM {
            continue;
        }
        let (from, to) = ((path.length - long) / 2.0, (path.length + long) / 2.0);
        if path.turn(from, to) > MOST_TURN {
            continue;
        }
        let middle = path.at(path.length / 2.0, r);
        if dist(middle, picture.eye) > far {
            continue;
        }
        // Read left to right: the way along the line that goes right on the picture.
        let (Some(a), Some(b)) = (picture.project(path.at(from, r)), picture.project(path.at(to, r))) else { continue };
        let forward = b[0] >= a[0];
        let Some(centre) = picture.project(middle) else { continue };
        if middles.iter().any(|&(n, x, y)| n == label.name && (x - centre[0]).hypot(y - centre[1]) < LABEL_REPEAT_PX) {
            continue;
        }
        let mut glyphs = Vec::new();
        let mut gone = 0.0;
        for (c, em) in label.name.chars().zip(&ems) {
            let at = from + (gone + em / 2.0) * em_m;
            gone += em;
            if c.is_whitespace() {
                continue;
            }
            let s = if forward { at } else { path.length - at };
            if let Some(glyph) = glyph(&picture, r, &path, s, forward, c, em_m) {
                glyphs.push(glyph);
            }
        }
        if glyphs.is_empty() {
            continue;
        }
        middles.push((&label.name, centre[0], centre[1]));
        names.push(GroundName { colour: label.colour.map(|c| c.as_str().to_owned()), glyphs });
        which.push(k);
    }
    (names, which)
}

/// The glyph `c` with its middle `s` metres along the path, reading the way it goes (`forward`) or against.
fn glyph(picture: &Picture, r: &ResortFrame, path: &Path, s: f64, forward: bool, c: char, em_m: f64) -> Option<GroundGlyph> {
    let p = path.at(s, r);
    if picture.hidden(p, r) {
        return None;
    }
    let here = picture.project(p)?;
    // The way along, flat, smoothed over an em: then an em along it and an em across it, on the snow.
    let [x0, _, z0] = path.at(s - em_m / 2.0, r);
    let [x1, _, z1] = path.at(s + em_m / 2.0, r);
    let sign = if forward { 1.0 } else { -1.0 };
    let (dx, dz) = ((x1 - x0) * sign, (z1 - z0) * sign);
    let len = dx.hypot(dz);
    if len <= f64::EPSILON {
        return None;
    }
    let (tx, tz) = (dx / len, dz / len);
    let on_snow = |x: f64, z: f64| [x, r.ground(x, z) + LIFT_M, z];
    let ahead = picture.project(on_snow(p[0] + tx * em_m, p[2] + tz * em_m))?;
    let along = [ahead[0] - here[0], ahead[1] - here[1]];
    // Across: the side the picture's up is on, reading along (up is `along` turned a quarter left, y down).
    let mut side = picture.project(on_snow(p[0] - tz * em_m, p[2] + tx * em_m))?;
    if (side[0] - here[0]) * along[1] - (side[1] - here[1]) * along[0] < 0.0 {
        side = picture.project(on_snow(p[0] + tz * em_m, p[2] - tx * em_m))?;
    }
    let up = [side[0] - here[0], side[1] - here[1]];
    // Its middle half a cap height (about a third of an em) up from where the line is.
    let mid = [here[0] + up[0] * 0.35, here[1] + up[1] * 0.35];
    Some(GroundGlyph {
        text: c.to_string(),
        x: mid[0] as f32,
        y: mid[1] as f32,
        along_x: along[0] as f32,
        along_y: along[1] as f32,
        up_x: up[0] as f32,
        up_y: up[1] as f32,
    })
}

/// The camera's picture: where a point in the scene is on it.
struct Picture {
    m: [f64; 16],
    eye: [f64; 3],
    w: f64,
    h: f64,
}

impl Picture {
    /// Where `p` is on the picture, pixels; none behind the camera or well off its edges.
    fn project(&self, p: [f64; 3]) -> Option<[f64; 2]> {
        let m = &self.m;
        let cw = m[3] * p[0] + m[7] * p[1] + m[11] * p[2] + m[15];
        if cw <= 1e-6 {
            return None;
        }
        let x = ((m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12]) / cw + 1.0) / 2.0 * self.w;
        let y = (1.0 - (m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13]) / cw) / 2.0 * self.h;
        let margin = self.w.max(self.h) * 0.25;
        ((-margin..=self.w + margin).contains(&x) && (-margin..=self.h + margin).contains(&y)).then_some([x, y])
    }

    /// Behind the land from the camera: a step of the way to the eye under the ground (as the names' test).
    fn hidden(&self, p: [f64; 3], r: &ResortFrame) -> bool {
        let e = self.eye;
        (1..LABEL_STEPS).any(|k| {
            let t = f64::from(k) / f64::from(LABEL_STEPS);
            let q = [p[0] + (e[0] - p[0]) * t, p[1] + (e[1] - p[1]) * t, p[2] + (e[2] - p[2]) * t];
            r.ground(q[0], q[2]) > q[1]
        })
    }
}

/// A piste's line on the snow, by how far along it is on the ground.
struct Path<'a> {
    points: &'a [[f64; 3]],
    /// How far along each point is, metres.
    at: Vec<f64>,
    length: f64,
}

impl<'a> Path<'a> {
    fn of(points: &'a [[f64; 3]]) -> Option<Path<'a>> {
        if points.len() < 2 {
            return None;
        }
        let mut at = vec![0.0];
        for p in points.windows(2) {
            at.push(at[at.len() - 1] + (p[1][0] - p[0][0]).hypot(p[1][2] - p[0][2]));
        }
        let length = at[at.len() - 1];
        (length > 0.0).then_some(Path { points, at, length })
    }

    /// The point `s` metres along (held at the ends), on the snow.
    fn at(&self, s: f64, r: &ResortFrame) -> [f64; 3] {
        let s = s.clamp(0.0, self.length);
        let k = self.at.partition_point(|&a| a <= s).clamp(1, self.points.len() - 1);
        let (a, b) = (self.points[k - 1], self.points[k]);
        let leg = self.at[k] - self.at[k - 1];
        let f = if leg > 0.0 { (s - self.at[k - 1]) / leg } else { 0.0 };
        let (x, z) = (a[0] + (b[0] - a[0]) * f, a[2] + (b[2] - a[2]) * f);
        [x, r.ground(x, z) + LIFT_M, z]
    }

    /// How far the line turns, all told, between `from` and `to` metres along: its legs' headings' spread.
    fn turn(&self, from: f64, to: f64) -> f64 {
        let k0 = self.at.partition_point(|&a| a <= from).clamp(1, self.points.len() - 1);
        let k1 = self.at.partition_point(|&a| a < to).clamp(k0, self.points.len() - 1);
        let headings: Vec<f64> = (k0..=k1)
            .map(|k| {
                let (a, b) = (self.points[k - 1], self.points[k]);
                (b[2] - a[2]).atan2(b[0] - a[0])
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

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2])
}
