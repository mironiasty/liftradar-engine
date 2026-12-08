//! The ski tiles around a day: which to fetch and where, and the lifts, areas and runs they hold,
//! merged (web/src/core/ski/data.ts). The platform fetches them; only the tiles' numbers leave the
//! device, never the route.

use super::geo::{Frame, sample_bounds};
use super::types::{SkiArea, SkiLift, SkiRun, Tile};
use crate::Day;
use crate::earth::{M_PER_DEG, to_mercator as mercator};
use std::collections::{HashMap, HashSet};

pub const SKI_BASE: &str = "https://tiles.liftradar.eu/ski/v1/";
pub const LIFTRADAR: &str = "https://liftradar.eu/";
pub(super) const ZOOM: u32 = 10;
const MAX_TILES: i64 = 9; // a ski day needs one to four; a longer route isn't a ski day
const MARGIN_M: f64 = 1000.0; // tiles this far around the route too, for a lift just outside it

/// The tiles' build and what they ask to be credited with (`meta.json`).
pub const META_URL: &str = "https://tiles.liftradar.eu/ski/v1/meta.json";

/// Where a tile is, for the tiles' `build` (meta.json's): fetching it again after a build is new.
pub fn tile_url([x, y]: [u32; 2], build: &str) -> String {
    format!("{SKI_BASE}{ZOOM}/{x}/{y}.json?b={}", encode_uri_component(build))
}

/// Where liftradar's resort `lr` is described, its name among it (`{"name": ...}`).
pub fn resort_json_url(lr: &str) -> String {
    format!("{LIFTRADAR}json/{lr}.json")
}

/// A resort's page on liftradar.eu.
pub fn resort_page(lr: &str) -> String {
    format!("{LIFTRADAR}resort.html?r={lr}")
}

/// JavaScript's encodeURIComponent.
fn encode_uri_component(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The zoom-10 tiles under the day, with a margin, or none for a route far too big for a ski day.
pub fn tiles_for(day: &Day) -> Vec<[u32; 2]> {
    let frame = Frame::of(day);
    let [x0, y0, x1, y1] = sample_bounds(day);
    if !x0.is_finite() {
        return Vec::new();
    }
    let [west, north] = frame.to_lon_lat([x0, y0]);
    let [east, south] = frame.to_lon_lat([x1, y1]);
    let pad = MARGIN_M / M_PER_DEG;
    let pad_lon = pad / ((north + south) / 2.0 * std::f64::consts::PI / 180.0).cos();
    let n = f64::from(1u32 << ZOOM);
    let tile = |lon: f64, lat: f64| {
        let [mx, my] = mercator(lon, lat);
        let at = |m: f64| (m * n).floor().clamp(0.0, n - 1.0) as i64;
        (at(mx), at(my))
    };
    let (tx0, ty0) = tile(west - pad_lon, north + pad);
    let (tx1, ty1) = tile(east + pad_lon, south - pad);
    if (tx1 - tx0 + 1) * (ty1 - ty0 + 1) > MAX_TILES {
        return Vec::new();
    }
    let mut out = Vec::new();
    for x in tx0..=tx1 {
        for y in ty0..=ty1 {
            out.push([x as u32, y as u32]);
        }
    }
    out
}

/// The tiles to fetch for a day: its tiles if it's a ski day (with lifts to find), else none.
pub fn ski_tiles(day: &Day) -> Vec<[u32; 2]> {
    if day.meta.kind.is_some() || day.meta.one_run { Vec::new() } else { tiles_for(day) }
}

/// A tile that isn't one (its JSON broken): the day is then read as if liftradar.eu were down.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileError;

/// The lifts, areas and runs of the tiles under a day, each once.
#[derive(Clone, Debug, PartialEq)]
pub struct SkiData {
    pub lifts: Vec<SkiLift>,
    pub areas: Vec<SkiArea>,
    pub runs: Vec<SkiRun>,
    pub attribution: String,
}

/// JavaScript's String(number) for the keys below: whole numbers without ".0".
fn js_number(v: f64) -> String {
    if v == v.trunc() && v.abs() < 1e21 { format!("{}", v as i64) } else { format!("{v}") }
}

impl SkiData {
    /// Merges the tiles' contents, as fetched: each tile's JSON text, or None where there was none
    /// (a 404: nothing in that tile). A tile of another version is left out; one whose JSON is
    /// broken fails all of them.
    pub fn merge(attribution: &str, tiles: &[Option<&str>]) -> Result<SkiData, TileError> {
        let mut data = SkiData { lifts: Vec::new(), areas: Vec::new(), runs: Vec::new(), attribution: attribution.to_owned() };
        let (mut area_keys, mut lift_keys, mut run_keys) = (HashMap::new(), HashSet::new(), HashSet::new());
        for (t, text) in tiles.iter().enumerate() {
            let Some(text) = text else { continue };
            let value: serde_json::Value = serde_json::from_str(text).map_err(|_| TileError)?;
            if value.get("v").and_then(serde_json::Value::as_u64) != Some(1) {
                continue;
            }
            let tile: Tile = serde_json::from_value(value).map_err(|_| TileError)?;
            // The same area in another tile is the same area, so a lift's areas compare equal.
            let own: Vec<usize> = tile
                .areas
                .into_iter()
                .map(|area| {
                    let key = area.osm.clone().unwrap_or_else(|| {
                        format!("{}@{},{}", area.name.as_deref().unwrap_or(""), js_number(area.p[0]), js_number(area.p[1]))
                    });
                    *area_keys.entry(key).or_insert_with(|| {
                        data.areas.push(area);
                        data.areas.len() - 1
                    })
                })
                .collect();
            for (k, lift) in tile.lifts.into_iter().enumerate() {
                let key = lift.osm.clone().unwrap_or_else(|| format!("{t}:{k}"));
                // A lift too short to be one leaves its key free.
                if lift.c.len() < 2 || !lift_keys.insert(key) {
                    continue;
                }
                data.lifts.push(SkiLift {
                    kind: lift.kind,
                    name: lift.name,
                    reference: lift.reference,
                    osm: lift.osm,
                    lr: lift.lr,
                    item: lift.item,
                    status: lift.status,
                    areas: lift.areas.iter().filter_map(|&i| own.get(i).copied()).collect(),
                    c: lift.c,
                    occupancy: lift.occupancy,
                    capacity: lift.capacity,
                    duration: lift.duration,
                    bubble: lift.bubble,
                    tunnel: lift.tunnel,
                });
            }
            // OpenSkiData cuts one way into several runs where it is shared with another piste, all
            // with its id: a run is its id and where it starts.
            for (k, run) in tile.runs.unwrap_or_default().into_iter().enumerate() {
                let start = run.c.as_ref().and_then(|c| c.first()).or_else(|| run.poly.as_ref().and_then(|p| p.first()?.first()));
                let key = match &run.osm {
                    Some(osm) => match start {
                        Some(p) => format!("{osm}@{},{}", js_number(p[0]), js_number(p[1])),
                        None => format!("{osm}@undefined"),
                    },
                    None => format!("{t}:{k}"),
                };
                if !run_keys.insert(key) {
                    continue;
                }
                data.runs.push(run);
            }
        }
        Ok(data)
    }
}
