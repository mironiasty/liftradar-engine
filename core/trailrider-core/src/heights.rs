//! The land's heights over the square around a day, from the free Terrarium elevation tiles (height
//! = R * 256 + G + B / 256 - 32768 metres) (web/src/animation/heights.ts). The platform fetches and
//! decodes the tiles a HeightGridBuilder asks for, hands it their pixels, and builds the grid once
//! it wants no more.

use crate::earth::{mercator_lat, mercator_lon};
use std::collections::HashMap;
use std::f64::consts::PI;

const TILE_SIZE: i64 = 256;
const SPIKE_M: f64 = 150.0; // a pixel this far below all its neighbours is bad data
const MAX_FALLBACK: u32 = 4; // an empty elevation tile looks this many zooms up for heights
const SEAM_REACH_PX: f64 = 4.0; // how far either side of a whole degree the elevation data can't be trusted
const GRID_M: f64 = 20.0; // metres between terrain points, as long as MAX_GRID_N allows it
const MIN_GRID_N: usize = 320; // terrain points along one side
const MAX_GRID_N: usize = 640;
const RIDE_DETAIL_M: f64 = 14000.0; // a scene this wide can use the finest elevation tiles
const HILL_RELIEF_M: f64 = 300.0; // land rising less than this, top to bottom, gets taller hills on the street map

/// A tile: zoom, x, y.
pub type TileId = [u32; 3];

/// Where a Terrarium tile is.
pub fn height_tile_url([z, x, y]: TileId) -> String {
    format!("https://s3.amazonaws.com/elevation-tiles-prod/terrarium/{z}/{x}/{y}.png")
}

/// The grid for a day's land: `n` points a side, from tiles at `zoom`, over half-width `half` (the
/// samples' units) around its middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TerrainSize {
    pub n: usize,
    pub zoom: u32,
    pub half: f64,
}

/// The land for half-width `half_m` in ground metres, `ground_scale` ground metres a sample unit: a
/// long ride covers far more ground than a ski day, so coarser tiles, or thousands of them.
pub fn size_for(half_m: f64, ground_scale: f64) -> TerrainSize {
    let n = ((2.0 * half_m / GRID_M).ceil() as usize + 1).clamp(MIN_GRID_N, MAX_GRID_N);
    let zoom = crate::math::js_round(14.0 - (2.0 * half_m / RIDE_DETAIL_M).max(1.0).log2()).clamp(9.0, 14.0) as u32;
    TerrainSize { n, zoom, half: half_m / ground_scale }
}

impl TerrainSize {
    /// The coarsest tiles, no finer than `zoom`, whose pixels are still no wider than the grid's step, for land
    /// `unit_m` sample units a Mercator unit: finer tiles add nothing the grid keeps, only bytes to fetch (a resort
    /// on the phones, ~20 m apart, needs zoom 13's ~13 m pixels in the Alps, not zoom 14's 4× as many).
    pub fn coarsest(self, unit_m: f64) -> TerrainSize {
        let step = 2.0 * self.half / (self.n as f64 - 1.0);
        let wanted = (unit_m / (TILE_SIZE as f64 * step)).log2().ceil();
        let zoom = if wanted.is_finite() { (wanted as i64).clamp(9, i64::from(self.zoom)) as u32 } else { self.zoom };
        TerrainSize { zoom, ..self }
    }
}

/// A grid of heights: `n` × `n`, row by row (row = local y, south; column = local x, east), its
/// first point at (x0, y0) in the samples' units, `step` apart.
#[derive(Clone, Debug, PartialEq)]
pub struct HeightGrid {
    pub n: usize,
    pub heights: Vec<f32>,
    pub x0: f64,
    pub y0: f64,
    pub step: f64,
}

impl HeightGrid {
    /// Bilinear height at a local position (clamped to the grid).
    pub fn at(&self, x: f64, y: f64) -> f64 {
        let top = self.n as f64 - 1.001;
        let fx = ((x - self.x0) / self.step).max(0.0).min(top);
        let fy = ((y - self.y0) / self.step).max(0.0).min(top);
        let (c, r) = (fx.floor() as usize, fy.floor() as usize);
        let (tx, ty) = (fx - c as f64, fy - r as f64);
        let h = |rr: usize, cc: usize| f64::from(self.heights[rr * self.n + cc]);
        (h(r, c) * (1.0 - tx) + h(r, c + 1) * tx) * (1.0 - ty) + (h(r + 1, c) * (1.0 - tx) + h(r + 1, c + 1) * tx) * ty
    }
}

/// A tile with no heights: every pixel black, which decodes to -32768 m.
fn is_empty_tile(data: &[u8]) -> bool {
    data.as_chunks::<4>().0.iter().all(|p| p[0] == 0 && p[1] == 0 && p[2] == 0)
}

/// Builds a height grid from the tiles it asks for. Some tiles of the dataset are empty, all black
/// (two at zoom 14 by Kasprowy Wierch, on 20°E): it then asks for the coarser tile above, up to
/// MAX_FALLBACK zooms up, and fills the empty one from it, each pixel doubled rather than blended, as
/// blending would scramble the heights packed in the colors.
pub struct HeightGridBuilder {
    origin: [f64; 2],
    unit_m: f64,
    cx: f64,
    cy: f64,
    half: f64,
    n: usize,
    zoom: u32,
    scale: f64,
    tx: [i64; 2],
    ty: [i64; 2],
    tiles: HashMap<TileId, Vec<u8>>,
    asked: Vec<TileId>,
}

impl HeightGridBuilder {
    /// The grid over half-width `half` around (cx, cy), in a day's samples' units (`origin`, `unit_m`).
    pub fn new(origin: [f64; 2], unit_m: f64, cx: f64, cy: f64, half: f64, n: usize, zoom: u32) -> HeightGridBuilder {
        let scale = f64::from(1u32 << zoom);
        let to_merc = |x: f64, y: f64| [origin[0] + x / unit_m, origin[1] + y / unit_m];
        let [mx0, my0] = to_merc(cx - half, cy - half);
        let [mx1, my1] = to_merc(cx + half, cy + half);
        let tx = [(mx0 * scale).floor() as i64, (mx1 * scale).floor() as i64];
        let ty = [(my0 * scale).floor() as i64, (my1 * scale).floor() as i64];
        let mut asked = Vec::new();
        for y in ty[0]..=ty[1] {
            for x in tx[0]..=tx[1] {
                asked.push([zoom, x as u32, y as u32]);
            }
        }
        HeightGridBuilder { origin, unit_m, cx, cy, half, n, zoom, scale, tx, ty, tiles: HashMap::new(), asked }
    }

    fn to_merc(&self, x: f64, y: f64) -> [f64; 2] {
        [self.origin[0] + x / self.unit_m, self.origin[1] + y / self.unit_m]
    }

    /// The tiles it still wants, in the order it asked for them.
    pub fn wanted(&self) -> Vec<TileId> {
        self.asked.iter().copied().filter(|id| !self.tiles.contains_key(id)).collect()
    }

    /// A tile's pixels, RGBA, 256 by 256. An empty one asks for the tile above it.
    pub fn provide(&mut self, id: TileId, rgba: Vec<u8>) {
        let [z, x, y] = id;
        if is_empty_tile(&rgba) && self.zoom - z < MAX_FALLBACK && z > 0 {
            let parent = [z - 1, x >> 1, y >> 1];
            if !self.asked.contains(&parent) {
                self.asked.push(parent);
            }
        }
        self.tiles.insert(id, rgba);
    }

    /// A tile's pixels, an empty one filled from the tile above.
    fn resolved(&self, id: TileId) -> Vec<u8> {
        let own = &self.tiles[&id];
        let [z, x, y] = id;
        if !is_empty_tile(own) || self.zoom - z >= MAX_FALLBACK || z == 0 {
            return own.clone();
        }
        let parent = self.resolved([z - 1, x >> 1, y >> 1]);
        let mut data = own.clone();
        let half = TILE_SIZE as usize / 2;
        let (ox, oy) = ((x as usize & 1) * half, (y as usize & 1) * half);
        let size = TILE_SIZE as usize;
        for py in 0..size {
            for px in 0..size {
                let from = ((oy + (py >> 1)) * size + ox + (px >> 1)) * 4;
                let to = (py * size + px) * 4;
                data[to..to + 4].copy_from_slice(&parent[from..from + 4]);
            }
        }
        data
    }

    /// The grid, once it wants no more tiles (a tile still wanted reads as empty).
    pub fn build(&self) -> HeightGrid {
        let (n, half, cx, cy, scale) = (self.n, self.half, self.cx, self.cy, self.scale);
        let [tx0, tx1] = self.tx;
        let [ty0, ty1] = self.ty;
        let empty = vec![0u8; (TILE_SIZE * TILE_SIZE * 4) as usize];
        let mut tiles: HashMap<(i64, i64), Vec<u8>> = HashMap::new();
        for ty in ty0..=ty1 {
            for tx in tx0..=tx1 {
                let id = [self.zoom, tx as u32, ty as u32];
                let pixels = if self.tiles.contains_key(&id) { self.resolved(id) } else { empty.clone() };
                tiles.insert((tx, ty), pixels);
            }
        }
        let [mx0, my0] = self.to_merc(cx - half, cy - half);
        let [mx1, my1] = self.to_merc(cx + half, cy + half);

        // The elevation data was built in 1 degree squares, and some of their seams are narrow false
        // trenches, 60 m deep along 20°E. Pixels on a whole degree are bridged from the good ones beside them.
        let world_px = scale * TILE_SIZE as f64;
        let degrees_between = |from: f64, to: f64| (from.floor() as i64..=to.ceil() as i64).map(|d| d as f64).collect::<Vec<_>>();
        let (lng_of, lat_of) = (mercator_lon, mercator_lat);
        let seam_columns: Vec<f64> = degrees_between(lng_of(mx0), lng_of(mx1)).iter().map(|lng| (lng + 180.0) / 360.0 * world_px).collect();
        let seam_rows: Vec<f64> = degrees_between(lat_of(my1), lat_of(my0))
            .iter()
            .map(|lat| {
                let s = (lat * PI / 180.0).sin();
                (0.5 - ((1.0 + s) / (1.0 - s)).ln() / (4.0 * PI)) * world_px
            })
            .collect();
        let mosaic = Mosaic { tiles, tx: self.tx, ty: self.ty, seam_columns, seam_rows };

        // Bilinear between pixels: nearest-pixel sampling makes flat terraces that show as stripes.
        let mut heights = vec![0f32; n * n];
        let step = 2.0 * half / (n - 1) as f64;
        for row in 0..n {
            for col in 0..n {
                let [mx, my] = self.to_merc(cx - half + col as f64 * step, cy - half + row as f64 * step);
                let (fx, fy) = (mx * scale * TILE_SIZE as f64 - 0.5, my * scale * TILE_SIZE as f64 - 0.5);
                let (x, y) = (fx.floor(), fy.floor());
                let (tx, ty) = (fx - x, fy - y);
                let (x, y) = (x as i64, y as i64);
                let p = |gx: i64, gy: i64| mosaic.pixel(gx, gy);
                heights[row * n + col] = ((p(x, y) * (1.0 - tx) + p(x + 1, y) * tx) * (1.0 - ty)
                    + (p(x, y + 1) * (1.0 - tx) + p(x + 1, y + 1) * tx) * ty) as f32;
            }
        }
        HeightGrid { n, heights, x0: cx - half, y0: cy - half, step }
    }
}

/// The tiles' pixels as one picture, `tx` and `ty` the first and last tiles across and down, and the
/// whole degrees' seams through it (global pixels across, and down).
struct Mosaic {
    tiles: HashMap<(i64, i64), Vec<u8>>,
    tx: [i64; 2],
    ty: [i64; 2],
    seam_columns: Vec<f64>,
    seam_rows: Vec<f64>,
}

impl Mosaic {
    /// Height at a global pixel of the tile mosaic (clamped to the tiles we have).
    fn raw_pixel(&self, gx: i64, gy: i64) -> f64 {
        let ([tx0, tx1], [ty0, ty1]) = (self.tx, self.ty);
        let gx = gx.clamp(tx0 * TILE_SIZE, (tx1 + 1) * TILE_SIZE - 1);
        let gy = gy.clamp(ty0 * TILE_SIZE, (ty1 + 1) * TILE_SIZE - 1);
        let tile = &self.tiles[&(gx.div_euclid(TILE_SIZE), gy.div_euclid(TILE_SIZE))];
        let o = ((gy.rem_euclid(TILE_SIZE) * TILE_SIZE + gx.rem_euclid(TILE_SIZE)) * 4) as usize;
        f64::from(tile[o]) * 256.0 + f64::from(tile[o + 1]) + f64::from(tile[o + 2]) / 256.0 - 32768.0
    }

    /// The elevation data has odd pixels kilometres deep (one at -5330 m on Kasprowy Wierch), doubled
    /// into little blocks where a tile was filled from a coarser one: a pixel far below the pixels two
    /// away on all four sides takes their middle height instead.
    fn sound(&self, gx: i64, gy: i64) -> f64 {
        let h = self.raw_pixel(gx, gy);
        let mut around = [self.raw_pixel(gx - 2, gy), self.raw_pixel(gx + 2, gy), self.raw_pixel(gx, gy - 2), self.raw_pixel(gx, gy + 2)];
        around.sort_by(f64::total_cmp);
        if h < around[0] - SPIKE_M { (around[1] + around[2]) / 2.0 } else { h }
    }

    /// Height at a global pixel, with seams bridged.
    fn pixel(&self, gx: i64, gy: i64) -> f64 {
        if let Some(column) = seam_near(gx, &self.seam_columns) {
            return across_seam(column, gx, |x| self.pixel(x, gy));
        }
        if let Some(row) = seam_near(gy, &self.seam_rows) {
            return across_seam(row, gy, |y| self.pixel(gx, y));
        }
        self.sound(gx, gy)
    }
}

/// The seam `v` (a global pixel column or row) is near, if any.
fn seam_near(v: i64, seams: &[f64]) -> Option<f64> {
    seams.iter().copied().find(|seam| (v as f64 - seam).abs() <= SEAM_REACH_PX)
}

/// The height at `v`, near `seam`, bridged between the good pixels either side of it (`height` along the same line).
fn across_seam(seam: f64, v: i64, height: impl Fn(i64) -> f64) -> f64 {
    let (a, b) = ((seam - SEAM_REACH_PX - 1.0).floor() as i64, (seam + SEAM_REACH_PX + 1.0).ceil() as i64);
    let (pa, pb) = (height(a), height(b));
    pa + (pb - pa) * (v - a) as f64 / (b - a) as f64
}

/// Flat land gets taller hills, from the lowest ground up so water stays where it is, up to `most`
/// times: a ride on a street map. Only flat land: real mountains made taller would hide the rider.
pub fn raise_flat_land(heights: &mut [f32], most: f64) {
    let lowest = heights.iter().copied().fold(heights[0], f32::min);
    let relief = f64::from(heights.iter().copied().fold(heights[0], f32::max)) - f64::from(lowest);
    let taller = most.min((HILL_RELIEF_M / relief.max(1.0)).max(1.0));
    let lowest = f64::from(lowest);
    for h in heights.iter_mut() {
        *h = (lowest + (f64::from(*h) - lowest) * taller) as f32;
    }
}
