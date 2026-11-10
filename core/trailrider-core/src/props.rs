//! What stands on the land around a day: trees and houses on a ride's street map, where the map has
//! forest and towns, and pines on a ski day's snow below the treeline. All clear of the route, the
//! lifts and the pistes; the same ones on every load, far ones first (web/src/animation/props.ts).
//! Places are the scene's, as for the lifts.

use crate::heights::HeightGrid;
use crate::look::look;
use crate::math::Vec3;
use crate::math::js_round;
use crate::ski::Piste;
use std::collections::HashMap;

/// How a ski day's pines are spread: how many, up to what height, sizes in pixels (look.json's `pines`).
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PineLook {
    pub count: usize,
    pub treeline_m: f64,
    pub size_px: f64,
    pub clearance_px: f64,
}

/// How a ride's props are spread: a grid `across` cells wide, at most `most` of them, sizes in pixels
/// (look.json's `rides.props`).
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PropLook {
    pub across: usize,
    pub most: f64,
    pub forest_chance: f64,
    pub town_chance: f64,
    pub tree_px: f64,
    pub house_px: f64,
    pub clearance_px: f64,
}

/// What may stand on a pixel of a ride's street map, as the map's bytes have it.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Land {
    None = 0,
    Forest = 1,
    House = 2,
}

impl Land {
    /// Any byte that isn't nothing or a house is forest.
    fn of_byte(byte: u8) -> Land {
        match byte {
            0 => Land::None,
            2 => Land::House,
            _ => Land::Forest,
        }
    }
}

/// What a prop is: a ski day's pine, or a ride's tree or house, with a shade (0 to 1) to tell them apart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PropKind {
    Pine,
    Tree { shade: f64 },
    House { shade: f64 },
}

/// A pine, a tree or a house: its foot, its size in pixels, and what it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prop {
    pub foot: Vec3,
    pub size: f64,
    pub kind: PropKind,
}

impl Prop {
    pub fn is_house(&self) -> bool {
        matches!(self.kind, PropKind::House { .. })
    }

    /// A ride's tree's or house's shade; None for a pine.
    pub fn shade(&self) -> Option<f64> {
        match self.kind {
            PropKind::Pine => None,
            PropKind::Tree { shade } | PropKind::House { shade } => Some(shade),
        }
    }

    /// As the web and the props fixtures have it: `x, y, z, size, house (1 or 0), shade (-1 for a pine)`.
    pub fn packed(&self) -> [f64; PROP_FLOATS] {
        let [x, y, z] = self.foot;
        [x, y, z, self.size, f64::from(u8::from(self.is_house())), self.shade().unwrap_or(-1.0)]
    }
}

/// Floats a prop packs into.
pub const PROP_FLOATS: usize = 6;

/// The same numbers on every load: a Park–Miller generator from 12345.
struct Random(u64);

impl Random {
    fn new() -> Random {
        Random(12345)
    }

    fn next(&mut self) -> f64 {
        self.0 = (self.0 * 16807) % 2_147_483_647;
        self.0 as f64 / 2_147_483_647.0
    }
}

/// Far ones first, as seen from the view the page opens with: sprites blend in that order.
fn far_first(props: &mut [Prop], view_yaw: f64) {
    let (ex, ez) = (view_yaw.sin(), view_yaw.cos());
    props.sort_by(|a, b| (a.foot[0] * ex + a.foot[2] * ez).total_cmp(&(b.foot[0] * ex + b.foot[2] * ez)));
}

const PISTE_CELL_M: f64 = 100.0; // the cells pistes are looked up by

enum PistePart {
    Segment { a: [f64; 2], b: [f64; 2], reach: f64 },
    Area { ring: Vec<[f64; 2]>, reach: f64 },
}

/// Whether a place, `x, z` metres from the day's centre, is on one of its pistes as the engine paints
/// them: within its painted width of a piste's line (look.json's `pistes.widthM`, wider where a harder piste shares
/// it), or inside or on the edge of its area. `pixel_m` is a pixel of the pistes' picture, in metres:
/// nothing painted is thinner than a pixel or two.
pub struct PisteTest {
    parts: Vec<PistePart>,
    cells: HashMap<(i64, i64), Vec<usize>>,
}

fn to_segment(x: f64, z: f64, [ax, az]: [f64; 2], [bx, bz]: [f64; 2]) -> f64 {
    let (dx, dz) = (bx - ax, bz - az);
    let len2 = dx * dx + dz * dz;
    let f = if len2 == 0.0 { 0.0 } else { (((x - ax) * dx + (z - az) * dz) / len2).clamp(0.0, 1.0) };
    (x - ax - dx * f).hypot(z - az - dz * f)
}

fn inside(x: f64, z: f64, ring: &[[f64; 2]]) -> bool {
    let mut hit = false;
    let mut j = ring.len().wrapping_sub(1);
    for i in 0..ring.len() {
        let ([ax, az], [bx, bz]) = (ring[i], ring[j]);
        if (az > z) != (bz > z) && x < (bx - ax) * (z - az) / (bz - az) + ax {
            hit = !hit;
        }
        j = i;
    }
    hit
}

impl PisteTest {
    pub fn new(pistes: &[Piste], centre: [f64; 2], ground_scale: f64, pixel_m: f64) -> PisteTest {
        let width_m = look().pistes.width_m;
        let metres = |[x, y]: [f64; 2]| [(x - centre[0]) * ground_scale, (y - centre[1]) * ground_scale];
        let mut test = PisteTest { parts: Vec::new(), cells: HashMap::new() };
        let cell_of = |v: f64| (v / PISTE_CELL_M).floor() as i64;
        let index = |test: &mut PisteTest, part: PistePart| {
            let (points, reach): (&[[f64; 2]], f64) = match &part {
                PistePart::Segment { a, b, reach } => (&[*a, *b], *reach),
                PistePart::Area { ring, reach } => (ring, *reach),
            };
            let lo = |k: usize| points.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min);
            let hi = |k: usize| points.iter().map(|p| p[k]).fold(f64::NEG_INFINITY, f64::max);
            let id = test.parts.len();
            for i in cell_of(lo(0) - reach)..=cell_of(hi(0) + reach) {
                for j in cell_of(lo(1) - reach)..=cell_of(hi(1) + reach) {
                    test.cells.entry((i, j)).or_default().push(id);
                }
            }
            test.parts.push(part);
        };
        for piste in pistes {
            if let Some(areas) = &piste.areas {
                let reach = pixel_m.max(width_m * if piste.also.is_some() { 0.25 } else { 0.08 }) / 2.0;
                for area in areas {
                    let ring: Vec<[f64; 2]> = area.iter().map(|&p| metres(p)).collect();
                    index(&mut test, PistePart::Area { ring, reach });
                }
            } else if let Some(line) = &piste.line {
                let reach = (2.0 * pixel_m).max(width_m * if piste.also.is_some() { 1.3 } else { 1.0 }) / 2.0;
                let line: Vec<[f64; 2]> = line.iter().map(|&p| metres(p)).collect();
                for k in 1..line.len() {
                    index(&mut test, PistePart::Segment { a: line[k - 1], b: line[k], reach });
                }
            }
        }
        test
    }

    pub fn on(&self, x: f64, z: f64) -> bool {
        let cell = ((x / PISTE_CELL_M).floor() as i64, (z / PISTE_CELL_M).floor() as i64);
        self.cells.get(&cell).is_some_and(|ids| {
            ids.iter().any(|&id| match &self.parts[id] {
                PistePart::Segment { a, b, reach } => to_segment(x, z, *a, *b) <= *reach,
                PistePart::Area { ring, reach } => {
                    inside(x, z, ring)
                        || (0..ring.len()).any(|k| to_segment(x, z, ring[if k == 0 { ring.len() - 1 } else { k - 1 }], ring[k]) <= *reach)
                }
            })
        })
    }
}

/// Marks the cells within `margin` of cell (`c`, `r`) in `blocked`, `across` cells a side.
fn block_around(blocked: &mut [bool], across: usize, (c, r): (i64, i64), margin: i64) {
    let last = across as i64 - 1;
    for a in (r - margin).max(0)..=(r + margin).min(last) {
        for b in (c - margin).max(0)..=(c + margin).min(last) {
            blocked[a as usize * across + b as usize] = true;
        }
    }
}

/// Trees where a ride's street map has forest and houses where it has towns, clear of the route, far
/// ones first. `land` is what may stand on each pixel of the map, `land_n` by `land_n`, north up.
pub fn scatter_props(
    grid: &HeightGrid,
    points: &[f32],
    land: &[u8],
    land_n: usize,
    ground_scale: f64,
    px_m: f64,
    view_yaw: f64,
) -> Vec<Prop> {
    let look = look().rides.props;
    let n = grid.n;
    let step = grid.step * ground_scale;
    let half = (n - 1) as f64 * step / 2.0;
    let across = look.across;
    let cell = 2.0 * half / across as f64;
    let mut blocked = vec![false; across * across];
    let margin = (look.clearance_px * px_m / cell).ceil() as i64;
    let cell_of = |v: f64| ((v + half) / cell).floor() as i64;
    for p in points.as_chunks::<4>().0 {
        block_around(&mut blocked, across, (cell_of(f64::from(p[0])), cell_of(f64::from(p[2]))), margin);
    }
    let prop_at = |u: f64, v: f64| {
        let at = |w: f64| ((w * land_n as f64).floor().max(0.0) as usize).min(land_n - 1);
        land[at(v) * land_n + at(u)]
    };
    let mut random = Random::new();
    let mut props = Vec::new();
    for r in 0..across {
        for c in 0..across {
            let x = -half + (c as f64 + random.next()) * cell;
            let z = -half + (r as f64 + random.next()) * cell;
            let there = Land::of_byte(prop_at((x + half) / (2.0 * half), (z + half) / (2.0 * half)));
            let house = there == Land::House;
            if blocked[r * across + c] || there == Land::None || random.next() > if house { look.town_chance } else { look.forest_chance } {
                continue;
            }
            let (gc, gr) = (js_round((x + half) / step) as usize, js_round((z + half) / step) as usize);
            let y = f64::from(grid.heights[gr.min(n - 1) * n + gc.min(n - 1)]);
            let size = if house { look.house_px } else { look.tree_px } * (0.8 + random.next() * 0.5);
            let shade = random.next();
            let kind = if house { PropKind::House { shade } } else { PropKind::Tree { shade } };
            props.push(Prop { foot: [x, y, z], size, kind });
        }
    }
    let keep = (look.most / props.len() as f64).min(1.0);
    let mut kept: Vec<Prop> = props.into_iter().filter(|_| random.next() < keep).collect();
    far_first(&mut kept, view_yaw);
    kept
}

const PINE_SPREAD: f64 = 0.98; // pines stand within this part of the land, clear of its very edge
const CLUMP_WAVES: [f64; 4] = [0.11, 0.17, 0.09, 0.23]; // the forest's waves, in parts of half the land
const CLEARING: f64 = 0.1; // where the waves come to less than this is a clearing
const THINNING_M: f64 = 300.0; // pines thin out to none over this far below the treeline

/// Forests on the snow: clumps of pines below the treeline, clear of your runs and lifts (`paths`,
/// the lifts' lines) and the pistes, far ones first.
pub fn scatter_pines(
    grid: &HeightGrid,
    points: &[f32],
    paths: &[Vec3],
    ground_scale: f64,
    px_m: f64,
    view_yaw: f64,
    on_piste: Option<&PisteTest>,
) -> Vec<Prop> {
    let look = look().pines;
    let n = grid.n;
    let step = grid.step * ground_scale;
    let half = (n - 1) as f64 * step / 2.0;
    let cell_of = |v: f64| js_round((v + half) / step) as i64;
    // Blocked cells: everywhere a run or lift goes, and a margin around it.
    let mut blocked = vec![false; n * n];
    let margin = (look.clearance_px * px_m / step).ceil() as i64;
    for p in points.as_chunks::<4>().0 {
        block_around(&mut blocked, n, (cell_of(f64::from(p[0])), cell_of(f64::from(p[2]))), margin);
    }
    for p in paths {
        block_around(&mut blocked, n, (cell_of(p[0]), cell_of(p[2])), margin);
    }
    let h = |r: usize, c: usize| f64::from(grid.heights[r * n + c]);
    let mut random = Random::new();
    let mut pines = Vec::new();
    let mut tries = 0;
    while tries < look.count * 12 && pines.len() < look.count {
        tries += 1;
        let x = (random.next() * 2.0 - 1.0) * half * PINE_SPREAD;
        let z = (random.next() * 2.0 - 1.0) * half * PINE_SPREAD;
        let (c, r) = (cell_of(x) as usize, cell_of(z) as usize);
        if blocked[r * n + c] || on_piste.is_some_and(|test| test.on(x, z)) {
            continue;
        }
        let y = h(r, c);
        let across = (h(r, (c + 1).min(n - 1)) - y).abs() / step;
        let down = (h((r + 1).min(n - 1), c) - y).abs() / step;
        if y > look.treeline_m || across.max(down) > 1.0 {
            continue;
        }
        // Soft waves of forest and clearing, so trees clump, thinning out toward the treeline.
        let [w0, w1, w2, w3] = CLUMP_WAVES;
        let clumps = (x / (half * w0) + (z / (half * w1)).sin() * 2.0).sin() + (z / (half * w2) - x / (half * w3)).sin();
        if clumps < CLEARING || random.next() > (look.treeline_m - y) / THINNING_M {
            continue;
        }
        pines.push(Prop { foot: [x, y, z], size: look.size_px * (0.75 + random.next() * 0.6), kind: PropKind::Pine });
    }
    far_first(&mut pines, view_yaw);
    pines
}
