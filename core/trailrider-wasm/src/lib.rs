//! The core for the web app, as WebAssembly (web/src/core/gpx.ts and prepare.ts wrap it). Only flat
//! arrays and JSON cross: points as float64 `lat, lon, ele, time` (NaN where missing), samples as
//! float32, summaries and the day's meta as JSON in the shapes the TypeScript types describe.

use trailrider_core::ski::{self, SkiData, SkiLiftOut};
use trailrider_core::{Activity, TimeZone, TrackPoint};
use wasm_bindgen::prelude::*;

/// The zone by name, as `Intl.DateTimeFormat().resolvedOptions().timeZone` gives it. A name the
/// bundled database doesn't know (none should) reads as UTC rather than failing the file.
fn zone(name: &str) -> TimeZone {
    TimeZone::get(name).unwrap_or(TimeZone::UTC)
}

fn activity(name: &str) -> Result<Activity, JsError> {
    serde_json::from_value(serde_json::Value::from(name)).map_err(|_| JsError::new(&format!("unknown activity {name}")))
}

/// What `parseGpx` read: copy both out, then `free()` it.
#[wasm_bindgen]
pub struct ParsedGpx {
    summary: String,
    points: Vec<f64>,
}

#[wasm_bindgen]
impl ParsedGpx {
    /// GpxTrack without its points, as JSON.
    #[wasm_bindgen(getter)]
    pub fn summary(&self) -> String {
        self.summary.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn points(&self) -> Vec<f64> {
        self.points.clone()
    }
}

/// Reads a GPX file; throws an Error with the GpxError message when it isn't one.
#[wasm_bindgen(js_name = parseGpx)]
pub fn parse_gpx(text: &str, file_name: &str, time_zone: &str) -> Result<ParsedGpx, JsError> {
    let track = trailrider_core::parse_gpx(text, file_name, &zone(time_zone)).map_err(|e| JsError::new(e.0))?;
    let points = track.points.iter().flat_map(|p| [p.lat, p.lon, p.ele.unwrap_or(f64::NAN), p.time.unwrap_or(f64::NAN)]).collect();
    Ok(ParsedGpx { summary: serde_json::to_string(&track).expect("plain data"), points })
}

/// Maps a GPX `<type>` value to an activity, or undefined.
#[wasm_bindgen(js_name = detectActivity)]
pub fn detect_activity(kind: &str) -> Option<String> {
    trailrider_core::detect_activity(kind).map(|a| serde_json::to_value(a).expect("plain data").as_str().unwrap_or_default().to_owned())
}

/// What `prepare` made: copy all three out, then `free()` it.
#[wasm_bindgen]
pub struct PreparedDay {
    meta: String,
    samples: Vec<f32>,
    altitude: Vec<f32>,
}

#[wasm_bindgen]
impl PreparedDay {
    /// DayMeta, as JSON.
    #[wasm_bindgen(getter)]
    pub fn meta(&self) -> String {
        self.meta.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn samples(&self) -> Vec<f32> {
        self.samples.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn altitude(&self) -> Vec<f32> {
        self.altitude.clone()
    }
}

/// The day the animation plays, from points packed as `parseGpx` gives them; throws an Error with
/// the PrepareError message when there is too little to play.
#[wasm_bindgen]
pub fn prepare(points: &[f64], sport: &str, time_zone: &str) -> Result<PreparedDay, JsError> {
    let missing = |v: f64| (!v.is_nan()).then_some(v);
    let points: Vec<TrackPoint> =
        points.as_chunks::<4>().0.iter().map(|p| TrackPoint { lat: p[0], lon: p[1], ele: missing(p[2]), time: missing(p[3]) }).collect();
    let day = trailrider_core::prepare(&points, activity(sport)?, &zone(time_zone)).map_err(|e| JsError::new(e.0))?;
    Ok(PreparedDay { meta: serde_json::to_string(&day.meta).expect("plain data"), samples: day.samples, altitude: day.altitude })
}

// Ski days (core/trailrider-core/src/ski): web/src/core/ski/index.ts fetches, this reads.

/// The day as the web app has it: its meta as JSON (more than DayMeta is fine), and its arrays.
fn day_of(meta: &str, samples: &[f32], altitude: &[f32]) -> Result<trailrider_core::Day, JsError> {
    let meta = serde_json::from_str(meta).map_err(|e| JsError::new(&format!("not a day's meta: {e}")))?;
    Ok(trailrider_core::Day { meta, samples: samples.to_vec(), altitude: altitude.to_vec() })
}

fn flat(tiles: Vec<[u32; 2]>) -> Vec<u32> {
    tiles.into_iter().flatten().collect()
}

/// The zoom-10 tiles under a day, `x, y` after each other.
#[wasm_bindgen(js_name = tilesFor)]
pub fn tiles_for(meta: &str, samples: &[f32], altitude: &[f32]) -> Result<Vec<u32>, JsError> {
    Ok(flat(ski::tiles_for(&day_of(meta, samples, altitude)?)))
}

/// The tiles to fetch for a day: none unless it's a ski day.
#[wasm_bindgen(js_name = skiTiles)]
pub fn ski_tiles(meta: &str, samples: &[f32], altitude: &[f32]) -> Result<Vec<u32>, JsError> {
    Ok(flat(ski::ski_tiles(&day_of(meta, samples, altitude)?)))
}

#[wasm_bindgen(js_name = skiBase)]
pub fn ski_base() -> String {
    ski::SKI_BASE.to_owned()
}

#[wasm_bindgen(js_name = skiMetaUrl)]
pub fn ski_meta_url() -> String {
    ski::META_URL.to_owned()
}

#[wasm_bindgen(js_name = skiTileUrl)]
pub fn ski_tile_url(x: u32, y: u32, build: &str) -> String {
    ski::tile_url([x, y], build)
}

#[wasm_bindgen(js_name = resortJsonUrl)]
pub fn resort_json_url(lr: &str) -> String {
    ski::resort_json_url(lr)
}

/// The engine's kind of lift for OpenSkiData's type.
#[wasm_bindgen(js_name = liftKind)]
pub fn lift_kind(kind: Option<String>) -> String {
    serde_json::to_value(ski::lift_kind(kind.as_deref())).expect("plain data").as_str().unwrap_or_default().to_owned()
}

/// A piste's colour on the signs, or undefined.
#[wasm_bindgen(js_name = pisteColour)]
pub fn piste_colour(difficulty: Option<String>, conv: Option<String>) -> Option<String> {
    ski::piste_colour(difficulty.as_deref(), conv.as_deref())
        .map(|c| serde_json::to_value(c).expect("plain data").as_str().unwrap_or_default().to_owned())
}

fn lift_out<'a>(data: &'a SkiData, k: usize) -> SkiLiftOut<'a> {
    let lift = &data.lifts[k];
    SkiLiftOut {
        kind: &lift.kind,
        name: &lift.name,
        reference: &lift.reference,
        osm: &lift.osm,
        lr: &lift.lr,
        areas: lift.areas.iter().map(|&a| &data.areas[a]).collect(),
        c: &lift.c,
    }
}

/// The tiles under a day, merged: then `recognise` the day on them. Free it after.
#[wasm_bindgen]
pub struct SkiTiles {
    data: SkiData,
}

/// Merges the tiles as fetched (their JSON text, "" for a 404); throws when one is broken.
#[wasm_bindgen(js_name = mergeSkiTiles)]
pub fn merge_ski_tiles(attribution: &str, tiles: Vec<String>) -> Result<SkiTiles, JsError> {
    let tiles: Vec<Option<&str>> = tiles.iter().map(|t| (!t.is_empty()).then_some(t.as_str())).collect();
    let data = SkiData::merge(attribution, &tiles).map_err(|_| JsError::new("a ski tile is broken"))?;
    Ok(SkiTiles { data })
}

#[wasm_bindgen]
impl SkiTiles {
    /// All of it, as SkiData in types.ts: lifts (their areas written out), areas, runs, attribution.
    pub fn json(&self) -> String {
        let lifts: Vec<_> = (0..self.data.lifts.len()).map(|k| lift_out(&self.data, k)).collect();
        serde_json::to_string(&serde_json::json!({
            "lifts": lifts, "areas": self.data.areas, "runs": self.data.runs, "attribution": self.data.attribution,
        }))
        .expect("plain data")
    }

    /// What the day is recognised as on these tiles.
    pub fn recognise(&self, meta: &str, samples: &[f32], altitude: &[f32]) -> Result<SkiRecognition, JsError> {
        let day = day_of(meta, samples, altitude)?;
        let found = ski::recognise(&day, &self.data);
        // The lifts and runs it points to, written out now: they don't wait on the resort.
        let mut lifts = serde_json::Map::new();
        for ride in &found.rides {
            lifts
                .entry(ride.lift.to_string())
                .or_insert_with(|| serde_json::to_value(lift_out(&self.data, ride.lift)).expect("plain data"));
        }
        let mut runs = serde_json::Map::new();
        for run in found.descents.iter().flat_map(|d| &d.stretches).filter_map(|s| s.run) {
            runs.entry(run.to_string()).or_insert_with(|| serde_json::to_value(&self.data.runs[run]).expect("plain data"));
        }
        Ok(SkiRecognition { found, lifts, runs, attribution: self.data.attribution.clone() })
    }
}

/// A recognised ski day: ask for `lookup`'s name if there is one, then `finish`. Free it after.
#[wasm_bindgen]
pub struct SkiRecognition {
    found: ski::Recognition,
    lifts: serde_json::Map<String, serde_json::Value>,
    runs: serde_json::Map<String, serde_json::Value>,
    attribution: String,
}

#[wasm_bindgen]
impl SkiRecognition {
    /// The liftradar resort (<country>/<id>) whose name is to be looked up, at resortJsonUrl.
    #[wasm_bindgen(getter)]
    pub fn lookup(&self) -> Option<String> {
        self.found.resort.lookup().map(str::to_owned)
    }

    /// The day's samples, its rides' flat ends on their lift too.
    #[wasm_bindgen(getter)]
    pub fn samples(&self) -> Vec<f32> {
        self.found.samples.clone()
    }

    /// Each sample's descent stretch, -1 for none; empty without descents.
    #[wasm_bindgen(getter, js_name = stretchAt)]
    pub fn stretch_at(&self) -> Vec<i32> {
        self.found.descents.as_ref().map(|d| d.stretch_at.clone()).unwrap_or_default()
    }

    /// Everything else, as JSON, with the looked-up name (or none, when it wasn't found): `rides`
    /// and descents' `stretches` point into `lifts` and `runs` by index.
    pub fn finish(&self, name: Option<String>) -> String {
        let resort = self.found.resort.with_name(name.as_deref());
        let descents = self.found.descents.as_ref().map(|d| serde_json::json!({ "stretches": d.stretches, "metres": d.metres }));
        serde_json::to_string(&serde_json::json!({
            "rides": self.found.rides,
            "lifts": self.lifts,
            "runs": self.runs,
            "recognised": self.found.lifts,
            "pistes": self.found.pistes,
            "descents": descents,
            "attribution": self.found.credits(resort.as_ref()).then_some(&self.attribution),
            "resort": resort,
        }))
        .expect("plain data")
    }
}

// The day as the animation plays it (core/trailrider-core/src/plan.rs): web/src/animation/plan.ts.

/// A day's plan: copy it out, then `free()` it.
#[wasm_bindgen]
pub struct DayPlan {
    plan: trailrider_core::plan::DayPlan,
}

#[wasm_bindgen]
impl DayPlan {
    /// The samples, the gaps inside runs bridged.
    #[wasm_bindgen(getter)]
    pub fn samples(&self) -> Vec<f32> {
        self.plan.samples.clone()
    }

    #[wasm_bindgen(getter, js_name = trackX)]
    pub fn track_x(&self) -> Vec<f64> {
        self.plan.track.x.clone()
    }

    #[wasm_bindgen(getter, js_name = trackY)]
    pub fn track_y(&self) -> Vec<f64> {
        self.plan.track.y.clone()
    }

    /// The rest, as JSON: runs, centre, lngLat, groundScale, halfM, dayStart, leaps, stops.
    pub fn json(&self) -> String {
        let p = &self.plan;
        serde_json::to_string(&serde_json::json!({
            "runs": p.runs, "centre": p.centre, "lngLat": p.lng_lat, "groundScale": p.ground_scale,
            "halfM": p.half_m, "dayStart": p.day_start, "leaps": p.track.leaps, "stops": p.track.stops,
        }))
        .expect("plain data")
    }
}

/// The day as the animation plays it; undefined for a day with no run to show.
#[wasm_bindgen(js_name = planDay)]
pub fn plan_day(meta: &str, samples: &[f32], altitude: &[f32]) -> Result<Option<DayPlan>, JsError> {
    Ok(trailrider_core::plan::plan_day(&day_of(meta, samples, altitude)?).map(|plan| DayPlan { plan }))
}

/// The sun's elevation and azimuth, in degrees, for a date, place and local time of day.
#[wasm_bindgen(js_name = sunPosition)]
pub fn sun_position(date: &str, lat: f64, lng: f64, local_seconds: f64, utc_offset_h: f64) -> Result<Vec<f64>, JsError> {
    let sun = trailrider_core::plan::sun_position(date, lat, lng, local_seconds, utc_offset_h)
        .ok_or_else(|| JsError::new(&format!("not a date: {date}")))?;
    Ok(vec![sun.elevation, sun.azimuth])
}

// The land's heights (core/trailrider-core/src/heights.rs): web/src/animation/heights.ts.

/// Builds a height grid from the elevation tiles it asks for. Free it after.
#[wasm_bindgen]
pub struct HeightGridBuilder {
    builder: trailrider_core::heights::HeightGridBuilder,
}

#[wasm_bindgen]
impl HeightGridBuilder {
    #[wasm_bindgen(constructor)]
    /// The grid over half-width `half` around (cx, cy), in a day's samples' units: its meta's `origin` and `unit_m`.
    pub fn new(origin: &[f64], unit_m: f64, cx: f64, cy: f64, half: f64, n: usize, zoom: u32) -> HeightGridBuilder {
        HeightGridBuilder {
            builder: trailrider_core::heights::HeightGridBuilder::new([origin[0], origin[1]], unit_m, cx, cy, half, n, zoom),
        }
    }

    /// The tiles it still wants, `zoom, x, y` after each other.
    pub fn wanted(&self) -> Vec<u32> {
        self.builder.wanted().into_iter().flatten().collect()
    }

    /// A tile's pixels, RGBA, 256 by 256.
    pub fn provide(&mut self, zoom: u32, x: u32, y: u32, rgba: Vec<u8>) {
        self.builder.provide([zoom, x, y], rgba);
    }

    /// The grid's heights, row by row; `x0`, `y0`, `step` and `n` from `grid`.
    pub fn build(&self) -> HeightGrid {
        HeightGrid { grid: self.builder.build() }
    }
}

/// A built height grid: copy it out, then `free()` it.
#[wasm_bindgen]
pub struct HeightGrid {
    grid: trailrider_core::heights::HeightGrid,
}

#[wasm_bindgen]
impl HeightGrid {
    #[wasm_bindgen(getter)]
    pub fn heights(&self) -> Vec<f32> {
        self.grid.heights.clone()
    }

    /// n, x0, y0, step.
    #[wasm_bindgen(getter)]
    pub fn frame(&self) -> Vec<f64> {
        vec![self.grid.n as f64, self.grid.x0, self.grid.y0, self.grid.step]
    }
}

/// Where a Terrarium tile is.
#[wasm_bindgen(js_name = heightTileUrl)]
pub fn height_tile_url(zoom: u32, x: u32, y: u32) -> String {
    trailrider_core::heights::height_tile_url([zoom, x, y])
}

/// The grid for a day's land: n, zoom, half.
#[wasm_bindgen(js_name = terrainSize)]
pub fn terrain_size(half_m: f64, ground_scale: f64) -> Vec<f64> {
    let size = trailrider_core::heights::size_for(half_m, ground_scale);
    vec![size.n as f64, f64::from(size.zoom), size.half]
}

/// Flat land made taller, up to `most` times, in place.
#[wasm_bindgen(js_name = raiseFlatLand)]
pub fn raise_flat_land(heights: &mut [f32], most: f64) {
    trailrider_core::heights::raise_flat_land(heights, most);
}

// The day's lifts (core/trailrider-core/src/lifts.rs): web/src/animation/lifts.ts.

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct LiftSettings {
    centre: [f64; 2],
    ground_scale: f64,
    day_start: f64,
    people: usize,
    /// cableHeight, cableGap, pylonSpacing, chairSpacing, middleGap, the model's cable height.
    sizes: [f64; 6],
    /// The land's n, x0, y0, step.
    grid: [f64; 4],
}

/// The day's lifts, and their cables as they run. Free it when the scene goes.
#[wasm_bindgen]
pub struct Lifts {
    lifts: trailrider_core::lifts::Lifts,
}

fn kind_name(kind: ski::LiftKind) -> String {
    serde_json::to_value(kind).expect("plain data").as_str().unwrap_or_default().to_owned()
}

const KINDS: [ski::LiftKind; 3] = [ski::LiftKind::Chair, ski::LiftKind::Gondola, ski::LiftKind::Tbar];

/// The lifts of a day: its meta, its plan's samples, its heights, the land's heights (row by row),
/// and `settings` as JSON (LiftSettings).
#[wasm_bindgen(js_name = buildLifts)]
pub fn build_lifts(meta: &str, samples: &[f32], altitude: &[f32], land: Vec<f32>, settings: &str) -> Result<Lifts, JsError> {
    let day = day_of(meta, samples, altitude)?;
    let s: LiftSettings = serde_json::from_str(settings).map_err(|e| JsError::new(&format!("lift settings: {e}")))?;
    let [n, x0, y0, step] = s.grid;
    let ground = trailrider_core::heights::HeightGrid { n: n as usize, heights: land, x0, y0, step };
    let [cable_height, cable_gap, pylon_spacing, chair_spacing, middle_gap, model_cable_height] = s.sizes;
    let sizes = trailrider_core::lifts::LiftSizes { cable_height, cable_gap, pylon_spacing, chair_spacing, middle_gap, model_cable_height };
    let lifts = trailrider_core::lifts::Lifts::build(
        &day.meta,
        &day.samples,
        &day.altitude,
        s.centre,
        s.ground_scale,
        ground,
        s.day_start,
        sizes,
        s.people,
    );
    Ok(Lifts { lifts })
}

#[wasm_bindgen]
impl Lifts {
    /// The stations and pylons, with their kinds, and each kind's chair count, in the order the kinds first come, as JSON.
    pub fn json(&self) -> String {
        let kinds: Vec<(String, usize)> = self.lifts.kinds().into_iter().map(|(k, chairs)| (kind_name(k), chairs)).collect();
        serde_json::to_string(&serde_json::json!({ "stations": self.lifts.stations, "pylons": self.lifts.pylons, "kinds": kinds }))
            .expect("plain data")
    }

    /// The cables: two points a piece, `x, y, z, 0` each.
    pub fn cables(&self) -> Vec<f32> {
        self.lifts.cable_segments.clone()
    }

    /// Every lift's line, sampled, `x, y, z` each.
    pub fn paths(&self) -> Vec<f64> {
        self.lifts.paths().into_iter().flatten().collect()
    }

    /// The chairs at replay time t: `x, y, z, yaw, pitch, occupied, kind (0 chair, 1 gondola, 2 T-bar), stretch (NaN for none)` each.
    #[wasm_bindgen(js_name = placeChairs)]
    pub fn place_chairs(&mut self, t: f64, watched: usize, sway_time: f64, skied: bool, dt: f64) -> Vec<f64> {
        self.lifts
            .place_chairs(t, watched, sway_time, skied, dt)
            .into_iter()
            .flat_map(|c| {
                let kind = KINDS.iter().position(|k| *k == c.kind).unwrap_or(0) as f64;
                [c.at[0], c.at[1], c.at[2], c.yaw, c.pitch, f64::from(u8::from(c.occupied)), kind, c.stretch.unwrap_or(f64::NAN)]
            })
            .collect()
    }

    /// The lift `person` rides at replay time t (-1 for none), and how far up it.
    #[wasm_bindgen(js_name = riderAt)]
    pub fn rider_at(&self, t: f64, person: usize) -> Vec<f64> {
        let at = self.lifts.rider_at(t, person);
        vec![at.lift.map_or(-1.0, |l| l as f64), at.f]
    }

    /// Where `person` is on a lift at replay time t, `x, y, z`, and which way it goes; undefined off them.
    #[wasm_bindgen(js_name = riderPlace)]
    pub fn rider_place(&self, t: f64, person: usize) -> Option<Vec<f64>> {
        self.lifts.rider_place(t, person).map(|(at, [hx, hz])| vec![at[0], at[1], at[2], hx, hz])
    }
}
