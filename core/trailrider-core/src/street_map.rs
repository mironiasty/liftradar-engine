//! A ride's street map, from OpenStreetMap's tiles (web/src/animation/streetMap.ts): which tiles make
//! the picture and where each is drawn, and the picture repainted in flat cartoon colors, its water
//! marked and what may stand on each pixel. The platform fetches the tiles, decodes them and draws
//! them where this says; the rest is here.
//!
//! The distances are kept as float32, as the TypeScript's `Float32Array`s keep them, so the
//! WebAssembly paints the same bytes.

use crate::look::{RideLand, look};
use crate::props::Land;
use std::collections::HashMap;
use std::f64::consts::SQRT_2;

const TILE_SIZE: f64 = 256.0;
/// The deepest zoom of OpenStreetMap's tiles the map is made of.
const MAX_ZOOM: f64 = 16.0;
/// Where OpenStreetMap's tiles are. Its policy (https://operations.osmfoundation.org/policies/tiles/)
/// asks for visible credit, and only the tiles being looked at, never areas loaded ahead or saved
/// for offline use.
pub const TILE_URL: &str = "https://tile.openstreetmap.org/{z}/{x}/{y}.png";
/// The picture's color under the tiles, where none was drawn.
pub const BACKGROUND: [u8; 3] = [0xee, 0xf0, 0xe6];

const MAP_WATER: [i32; 3] = [170, 211, 223]; // the color OpenStreetMap paints water
const WATER_MATCH: i32 = 36;
const WATER_GAP_PX: f32 = 2.0; // ferry lines this thin on the water are ignored: much more drowns land between ponds
const LABEL_LAND_SHARE: f64 = 0.3; // a patch inside the water with less of its area in land colors is a label
const AREA_MATCH: i32 = 300; // squared distance in color: anything further off is text, a halo or a thin line
const SPECK_RADIUS: usize = 2; // an area's smallest pieces are smoothed away over this many pixels
/// Not one of the areas: text, a halo, a thin line.
const UNKNOWN: u8 = 255;
const FAR: f32 = 1e6;

/// What is on the ground, as the look colors it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Area {
    Ground,
    Field,
    Meadow,
    Forest,
    Scrub,
    Park,
    Town,
    Roofs,
    Works,
    Beach,
    Road,
    BigRoad,
}

impl Area {
    fn paint(self, land: &RideLand) -> [u8; 3] {
        match self {
            Area::Ground => land.ground,
            Area::Field => land.field,
            Area::Meadow => land.meadow,
            Area::Forest => land.forest,
            Area::Scrub => land.scrub,
            Area::Park => land.park,
            Area::Town => land.town,
            Area::Roofs => land.roofs,
            Area::Works => land.works,
            Area::Beach => land.beach,
            Area::Road => land.road,
            Area::BigRoad => land.big_road,
        }
    }

    fn props(self) -> Land {
        match self {
            Area::Town | Area::Roofs => Land::House,
            Area::Forest => Land::Forest,
            _ => Land::None,
        }
    }
}

/// OpenStreetMap's colors for what's on the ground, which area each is, and whether it is a line: a
/// line is kept as it is, and everything else thin goes.
const MAP_AREAS: [([i32; 3], Area, bool); 22] = [
    ([242, 239, 233], Area::Ground, false),
    ([238, 240, 213], Area::Field, false),
    ([205, 235, 176], Area::Meadow, false),
    ([223, 240, 205], Area::Meadow, false),
    ([214, 217, 159], Area::Scrub, false),
    ([200, 215, 171], Area::Scrub, false),
    ([173, 209, 158], Area::Forest, false),
    ([157, 202, 138], Area::Forest, false),
    ([174, 223, 163], Area::Forest, false),
    ([200, 250, 204], Area::Park, false),
    ([181, 227, 181], Area::Park, false),
    ([224, 223, 223], Area::Town, false),
    ([242, 218, 217], Area::Town, false),
    ([255, 214, 209], Area::Town, false),
    ([235, 219, 232], Area::Works, false),
    ([217, 208, 201], Area::Roofs, false),
    ([255, 241, 186], Area::Beach, false),
    ([234, 216, 189], Area::Beach, false),
    ([232, 146, 162], Area::BigRoad, true),
    ([249, 178, 156], Area::BigRoad, true),
    ([252, 214, 164], Area::BigRoad, true),
    ([247, 250, 191], Area::Road, true),
];

fn miss(rgb: [i32; 3], area: [i32; 3]) -> i32 {
    (0..3).map(|c| (rgb[c] - area[c]).pow(2)).sum()
}

fn rgb_at(rgba: &[u8], k: usize) -> [i32; 3] {
    [i32::from(rgba[k * 4]), i32::from(rgba[k * 4 + 1]), i32::from(rgba[k * 4 + 2])]
}

fn is_land_color(rgb: [i32; 3]) -> bool {
    MAP_AREAS.iter().any(|(area, _, _)| miss(rgb, *area) < AREA_MATCH)
}

/// The neighbours a sweep from `start` by `step` looks back at: (rows, columns, cost).
fn behind(step: isize) -> [(isize, isize, f64); 4] {
    [(-step, 0, 1.0), (0, -step, 1.0), (-step, -step, SQRT_2), (-step, step, SQRT_2)]
}

/// Visits every cell of an `n` by `n` square twice, forwards then backwards, with each one's
/// neighbours already visited in that sweep: `visit(cell, neighbour, cost)`.
fn sweeps(n: usize, mut visit: impl FnMut(usize, usize, f64)) {
    let n_i = n as isize;
    for step in [1isize, -1] {
        let start = if step == 1 { 0 } else { n_i - 1 };
        let mut r = start;
        while (0..n_i).contains(&r) {
            let mut c = start;
            while (0..n_i).contains(&c) {
                for (dr, dc, cost) in behind(step) {
                    let (rr, cc) = (r + dr, c + dc);
                    if (0..n_i).contains(&rr) && (0..n_i).contains(&cc) {
                        visit((r * n_i + c) as usize, (rr * n_i + cc) as usize, cost);
                    }
                }
                c += step;
            }
            r += step;
        }
    }
}

/// How far every cell of a square is from the nearest set cell, in cells: two sweeps across it.
fn distance_to(set: &[bool], n: usize) -> Vec<f32> {
    let mut far: Vec<f32> = set.iter().map(|&s| if s { 0.0 } else { FAR }).collect();
    sweeps(n, |k, from, cost| {
        // In float64, then kept as float32, as a Float32Array keeps it.
        far[k] = far[k].min((f64::from(far[from]) + cost) as f32);
    });
    far
}

/// Writes each pixel's distance from land into the map's alpha, up to 255: 0 is land.
fn mark_water(rgba: &mut [u8], n: usize) {
    let water: Vec<bool> =
        (0..n * n).map(|k| (0..3).map(|c| (rgb_at(rgba, k)[c] - MAP_WATER[c]).abs()).sum::<i32>() < WATER_MATCH).collect();
    // Close up lines on the water: grow it over thin things, then shrink it back.
    let grown: Vec<bool> = distance_to(&water, n).iter().map(|&d| d > WATER_GAP_PX).collect();
    let mut shrunk: Vec<bool> = distance_to(&grown, n).iter().map(|&d| d <= WATER_GAP_PX).collect();
    // What's left inside the water is a label or an island. Only an island has the colors of land.
    let mut seen = vec![false; n * n];
    for k in 0..n * n {
        if seen[k] || !shrunk[k] {
            continue;
        }
        let mut patch = vec![k];
        seen[k] = true;
        let (mut lands, mut edge) = (0usize, false);
        let mut i = 0;
        while i < patch.len() {
            let at = patch[i];
            i += 1;
            let (r, c) = (at / n, at % n);
            if is_land_color(rgb_at(rgba, at)) {
                lands += 1;
            }
            edge |= r == 0 || c == 0 || r == n - 1 || c == n - 1;
            let next = [(c > 0).then(|| at - 1), (c < n - 1).then(|| at + 1), (r > 0).then(|| at - n), (r < n - 1).then(|| at + n)];
            for next in next.into_iter().flatten() {
                if shrunk[next] && !seen[next] {
                    seen[next] = true;
                    patch.push(next);
                }
            }
        }
        if !edge && (lands as f64) < patch.len() as f64 * LABEL_LAND_SHARE {
            for &at in &patch {
                shrunk[at] = false;
            }
        }
    }
    let from_land = distance_to(&shrunk, n);
    for (k, d) in from_land.iter().enumerate() {
        // JavaScript's Math.round, of a distance that is never negative.
        rgba[k * 4 + 3] = (f64::from(*d) + 0.5).floor().min(255.0) as u8;
    }
}

/// Repaints the map's areas in flat cartoon colors. Water stays marked in the alpha.
fn paint_land(rgba: &mut [u8], n: usize) -> Vec<u8> {
    let land = &look().rides.land;
    let mut known: HashMap<[i32; 3], u8> = HashMap::new();
    let mut kinds: Vec<u8> = (0..n * n)
        .map(|k| {
            let rgb = rgb_at(rgba, k);
            *known.entry(rgb).or_insert_with(|| {
                let (mut best, mut found) = (AREA_MATCH, UNKNOWN);
                for (index, (area, _, _)) in MAP_AREAS.iter().enumerate() {
                    let miss = miss(rgb, *area);
                    if miss < best {
                        best = miss;
                        found = index as u8;
                    }
                }
                found
            })
        })
        .collect();

    // What couldn't be placed takes the nearest area that could.
    let mut far: Vec<f32> = kinds.iter().map(|&kind| if kind == UNKNOWN { FAR } else { 0.0 }).collect();
    sweeps(n, |k, from, cost| {
        let through = f64::from(far[from]) + cost;
        if through < f64::from(far[k]) {
            far[k] = through as f32;
            kinds[k] = kinds[from];
        }
    });

    let area = |kind: u8| MAP_AREAS.get(usize::from(kind));
    let is_line = |kind: u8| area(kind).is_some_and(|(_, _, line)| *line);
    // The commonest area around each pixel, so what's left of labels doesn't show as specks.
    let mut smooth = kinds.clone();
    let mut count = [0u16; MAP_AREAS.len()];
    for r in SPECK_RADIUS..n.saturating_sub(SPECK_RADIUS) {
        for c in SPECK_RADIUS..n - SPECK_RADIUS {
            let k = r * n + c;
            if is_line(kinds[k]) {
                continue;
            }
            count.fill(0);
            let (mut top, mut most) = (kinds[k], 0u16);
            for rr in r - SPECK_RADIUS..=r + SPECK_RADIUS {
                for cc in c - SPECK_RADIUS..=c + SPECK_RADIUS {
                    let kind = kinds[rr * n + cc];
                    // Unplaced (only where nothing on the map was placed) counts for nothing.
                    if is_line(kind) || area(kind).is_none() {
                        continue;
                    }
                    let seen = &mut count[usize::from(kind)];
                    *seen += 1;
                    if *seen > most {
                        most = *seen;
                        top = kind;
                    }
                }
            }
            smooth[k] = top;
        }
    }
    let mut props = vec![Land::None as u8; n * n];
    for (k, &kind) in smooth.iter().enumerate() {
        let area = area(kind).map(|(_, area, _)| *area);
        let paint = area.unwrap_or(Area::Ground).paint(land);
        rgba[k * 4..k * 4 + 3].copy_from_slice(&paint);
        // What may stand on each pixel: trees in forests, houses in towns, nothing on water or elsewhere.
        let water = rgba[k * 4 + 3] > 0;
        props[k] = if water { Land::None } else { area.unwrap_or(Area::Ground).props() } as u8;
    }
    props
}

/// Repaints a street map, `n` by `n` RGBA pixels north up, in place: flat cartoon colors (look.json's
/// `rides.land`), and in the alpha each pixel's distance from land, up to 255 (0 is land). Gives what
/// may stand on each pixel, as `Land`'s bytes.
pub fn paint_street_map(rgba: &mut [u8], n: usize) -> Vec<u8> {
    assert_eq!(rgba.len(), n * n * 4, "a street map is n by n RGBA pixels");
    mark_water(rgba, n);
    paint_land(rgba, n)
}

/// A tile of the street map, and where it is drawn on the picture: from `left`, `top`, `size`
/// pixels a side (a pixel more than it covers, so neighbours meet without a seam).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapTile {
    pub x: u32,
    pub y: u32,
    pub left: f64,
    pub top: f64,
    pub size: f64,
}

/// The tiles that make the street map of a square, half-width `half` around (cx, cy) in a day's
/// samples' units (its meta's `origin` and `unit_m`), as a picture `size` pixels wide: their zoom,
/// and each tile.
pub fn map_tiles(origin: [f64; 2], unit_m: f64, cx: f64, cy: f64, half: f64, size: f64) -> (u32, Vec<MapTile>) {
    let span = (2.0 * half) / unit_m; // of the whole world
    let zoom = (size / TILE_SIZE / span).log2().floor().min(MAX_ZOOM);
    let scale = zoom.exp2();
    let world_px = |x: f64, offset: f64| (offset + x / unit_m) * scale * TILE_SIZE;
    let (x0, y0) = (world_px(cx - half, origin[0]), world_px(cy - half, origin[1]));
    let shrink = size / (span * scale * TILE_SIZE);
    let across = span * scale * TILE_SIZE;
    let (first, last) = ((x0 / TILE_SIZE).floor() as u32, ((x0 + across) / TILE_SIZE).floor() as u32);
    let (top, bottom) = ((y0 / TILE_SIZE).floor() as u32, ((y0 + across) / TILE_SIZE).floor() as u32);
    let place = |t: u32, from: f64| (f64::from(t) * TILE_SIZE - from) * shrink;
    let tiles = (first..=last)
        .flat_map(|x| (top..=bottom).map(move |y| (x, y)))
        .map(|(x, y)| MapTile { x, y, left: place(x, x0), top: place(y, y0), size: TILE_SIZE * shrink + 1.0 })
        .collect();
    (zoom as u32, tiles)
}

/// Where a street map's tile is.
pub fn tile_url(zoom: u32, x: u32, y: u32) -> String {
    TILE_URL.replace("{z}", &zoom.to_string()).replace("{x}", &x.to_string()).replace("{y}", &y.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn water_is_marked_from_the_land() {
        // A pond in the middle of a field, 32 by 32.
        let n = 32;
        let mut rgba = Vec::with_capacity(n * n * 4);
        for k in 0..n * n {
            let (r, c) = ((k / n) as f64, (k % n) as f64);
            let pond = (r - 16.0).hypot(c - 16.0) < 8.0;
            let rgb = if pond { [170, 211, 223] } else { [238, 240, 213] };
            rgba.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
        }
        let props = paint_street_map(&mut rgba, n);
        assert_eq!(rgba[3], 0, "the field is land");
        assert!(rgba[(16 * n + 16) * 4 + 3] >= 7, "the pond's middle is far from land");
        assert_eq!(&rgba[0..3], &look().rides.land.field);
        assert!(props.iter().all(|&p| p == Land::None as u8));
    }

    #[test]
    fn names_its_tiles() {
        assert_eq!(tile_url(13, 4548, 2801), "https://tile.openstreetmap.org/13/4548/2801.png");
    }
}
