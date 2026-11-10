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
    /// A cartoon size unit, in metres (cartoonUnit): the lifts are look.json's.
    px_m: f64,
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
    let lifts = trailrider_core::lifts::Lifts::build(
        &day.meta,
        &day.samples,
        &day.altitude,
        s.centre,
        s.ground_scale,
        ground,
        s.day_start,
        s.px_m,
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

// The day in motion (core/trailrider-core/src/motion.rs): web/src/animation/motion.ts.

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct MotionSettings {
    /// A cartoon size unit, in metres.
    px_m: f64,
    /// The land's n, x0, y0, step.
    grid: [f64; 4],
}

/// The day in motion, over its land, with its lifts. Free it when the scene goes.
#[wasm_bindgen]
pub struct Motion {
    motion: trailrider_core::motion::Motion,
}

const PARTS: [trailrider_core::motion::Part; 4] = [
    trailrider_core::motion::Part::Highlight,
    trailrider_core::motion::Part::Run,
    trailrider_core::motion::Part::Lift,
    trailrider_core::motion::Part::Rest,
];

/// The day in motion: its meta and samples, the land's heights (row by row), `settings` as JSON
/// (MotionSettings), and its lifts.
#[wasm_bindgen(js_name = createMotion)]
pub fn create_motion(
    meta: &str,
    samples: &[f32],
    altitude: &[f32],
    land: Vec<f32>,
    settings: &str,
    lifts: &Lifts,
) -> Result<Motion, JsError> {
    let day = day_of(meta, samples, altitude)?;
    let s: MotionSettings = serde_json::from_str(settings).map_err(|e| JsError::new(&format!("motion settings: {e}")))?;
    let plan = trailrider_core::plan::plan_day(&day).ok_or_else(|| JsError::new("no run to show"))?;
    let [n, x0, y0, step] = s.grid;
    let ground = trailrider_core::heights::HeightGrid { n: n as usize, heights: land, x0, y0, step };
    let motion = trailrider_core::motion::Motion::build(&day.meta, &plan, ground, &lifts.lifts, s.px_m);
    Ok(Motion { motion })
}

#[wasm_bindgen]
impl Motion {
    /// viewYaw, meanY, duration, longestRun and the packed runs, as JSON.
    pub fn json(&self) -> String {
        let m = &self.motion;
        serde_json::to_string(&serde_json::json!({
            "viewYaw": m.view_yaw, "meanY": m.mean_y, "duration": m.duration, "longestRun": m.longest_run, "packed": m.packed,
        }))
        .expect("plain data")
    }

    /// The runs' samples on the land: `x, y, z, km/h` each.
    pub fn points(&self) -> Vec<f32> {
        self.motion.points.clone()
    }

    /// The places the wide view fits: `x, y, z` each.
    pub fn framed(&self) -> Vec<f64> {
        self.motion.framed.iter().flatten().copied().collect()
    }

    /// The run under way at replay time t, -1 for none.
    #[wasm_bindgen(js_name = runAt)]
    pub fn run_at(&self, t: f64) -> i32 {
        self.motion.run_at(t).map_or(-1, |r| r as i32)
    }

    /// Where you are at replay time t: `x, y, z`.
    #[wasm_bindgen(js_name = placeOf)]
    pub fn place_of(&self, lifts: &Lifts, t: f64) -> Vec<f64> {
        self.motion.place_of(&lifts.lifts, t).to_vec()
    }

    /// Who the camera follows: `x, y, z`, and the heading's `x, z`.
    pub fn followed(&mut self, lifts: &Lifts, t: f64) -> Vec<f64> {
        let (at, [hx, hz]) = self.motion.followed(&lifts.lifts, t);
        vec![at[0], at[1], at[2], hx, hz]
    }

    /// The figures: `x, y, z, yaw, body, pitch, lean, crouch, r, g, b, day (-1 for none), phase` each.
    #[wasm_bindgen(js_name = placeFigures)]
    pub fn place_figures(&mut self, lifts: &Lifts, t: f64, dt: f64, rate: f64, phase: f64) -> Vec<f64> {
        self.motion
            .place_figures(&lifts.lifts, t, dt, rate, phase)
            .into_iter()
            .flat_map(|f| {
                let [x, y, z] = f.at;
                let [r, g, b] = f.tint;
                [x, y, z, f.yaw, f.body, f.pitch, f.lean, f.crouch, r, g, b, f.day.map_or(-1.0, |d| d as f64), f.phase]
            })
            .collect()
    }

    /// The part of the day at replay time t: 0 highlight, 1 run, 2 lift, 3 rest.
    #[wasm_bindgen(js_name = partOfDay)]
    pub fn part_of_day(&self, lifts: &Lifts, t: f64) -> u8 {
        let part = self.motion.part_of_day(&lifts.lifts, t);
        PARTS.iter().position(|p| *p == part).unwrap_or(1) as u8
    }

    #[wasm_bindgen(js_name = metresAt)]
    pub fn metres_at(&self, lifts: &Lifts, t: f64) -> f64 {
        self.motion.metres_at(&lifts.lifts, t)
    }

    #[wasm_bindgen(js_name = hopAt)]
    pub fn hop_at(&self, lifts: &Lifts, t: f64) -> f64 {
        self.motion.hop_at(&lifts.lifts, t)
    }

    /// A set-length replay of `seconds`, hold included.
    pub fn pace(&self, lifts: &Lifts, seconds: f64) -> Pace {
        Pace { pace: self.motion.pace(&lifts.lifts, seconds) }
    }

    /// The planned camera for `pace`, in a picture `aspect` wide to high, tuned (each left out for its default).
    pub fn shot(&self, lifts: &Lifts, pace: &Pace, aspect: f64, zoom: Option<f64>, reach_s: Option<f64>, frame: Option<f64>) -> Shot {
        let d = trailrider_core::motion::ShotTuning::default();
        let tuning = trailrider_core::motion::ShotTuning {
            zoom: zoom.unwrap_or(d.zoom),
            reach_s: reach_s.unwrap_or(d.reach_s),
            frame: frame.unwrap_or(d.frame),
        };
        Shot { shot: self.motion.shot(&lifts.lifts, &pace.pace, aspect, tuning) }
    }

    #[wasm_bindgen(js_name = doneAt)]
    pub fn done_at(&self, t: f64) -> f64 {
        self.motion.done_at(t)
    }

    #[wasm_bindgen(js_name = sampleAt)]
    pub fn sample_at(&self, t: f64) -> usize {
        self.motion.sample_at(t)
    }
}

/// The hold on the finished picture of a set-length replay of `seconds`.
#[wasm_bindgen(js_name = holdOf)]
pub fn hold_of(seconds: f64) -> f64 {
    trailrider_core::motion::Motion::hold_of(seconds)
}

/// A set-length replay's pace. Free it when the scene goes.
#[wasm_bindgen]
pub struct Pace {
    pace: trailrider_core::motion::Pace,
}

#[wasm_bindgen]
impl Pace {
    #[wasm_bindgen(getter)]
    pub fn total(&self) -> f64 {
        self.pace.total
    }

    #[wasm_bindgen(js_name = rateAt)]
    pub fn rate_at(&self, t: f64) -> f64 {
        self.pace.rate_at(t)
    }

    #[wasm_bindgen(js_name = clipAt)]
    pub fn clip_at(&self, t: f64) -> f64 {
        self.pace.clip_at(t)
    }

    #[wasm_bindgen(js_name = timeAt)]
    pub fn time_at(&self, clip: f64) -> f64 {
        self.pace.time_at(clip)
    }
}

/// A set-length replay's planned camera. Free it when the scene goes.
#[wasm_bindgen]
pub struct Shot {
    shot: trailrider_core::motion::Shot,
}

#[wasm_bindgen]
impl Shot {
    /// The camera `clip` real seconds in: `target x, y, z, yaw, zoom, reach`.
    pub fn at(&self, clip: f64) -> Vec<f64> {
        let at = self.shot.at(clip);
        vec![at.target[0], at.target[1], at.target[2], at.yaw, at.zoom, at.reach]
    }
}

// What stands around a day (core/trailrider-core/src/props.rs): web/src/animation/props.ts.

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct PisteSpec {
    pistes: Vec<ski::Piste>,
    centre: [f64; 2],
    ground_scale: f64,
    pixel_m: f64,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct PineSettings {
    grid: [f64; 4],
    ground_scale: f64,
    px_m: f64,
    view_yaw: f64,
    pistes: Option<PisteSpec>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct PropSettings {
    grid: [f64; 4],
    ground_scale: f64,
    px_m: f64,
    view_yaw: f64,
    land_n: usize,
}

fn piste_test(spec: &PisteSpec) -> trailrider_core::props::PisteTest {
    trailrider_core::props::PisteTest::new(&spec.pistes, spec.centre, spec.ground_scale, spec.pixel_m)
}

fn grid_of(heights: Vec<f32>, [n, x0, y0, step]: [f64; 4]) -> trailrider_core::heights::HeightGrid {
    trailrider_core::heights::HeightGrid { n: n as usize, heights, x0, y0, step }
}

fn props_out(props: Vec<trailrider_core::props::Prop>) -> Vec<f64> {
    props
        .into_iter()
        .flat_map(|p| [p.foot[0], p.foot[1], p.foot[2], p.size, f64::from(u8::from(p.house)), p.shade.unwrap_or(-1.0)])
        .collect()
}

/// Whether places are on a day's pistes. Free it after.
#[wasm_bindgen]
pub struct PisteTest {
    test: trailrider_core::props::PisteTest,
}

#[wasm_bindgen]
impl PisteTest {
    /// The test for `spec` as JSON: pistes, centre, groundScale, pixelM (their width is look.json's).
    #[wasm_bindgen(constructor)]
    pub fn new(spec: &str) -> Result<PisteTest, JsError> {
        let spec: PisteSpec = serde_json::from_str(spec).map_err(|e| JsError::new(&format!("piste test: {e}")))?;
        Ok(PisteTest { test: piste_test(&spec) })
    }

    /// Whether `x, z` metres from the day's centre is on a piste.
    pub fn on(&self, x: f64, z: f64) -> bool {
        self.test.on(x, z)
    }
}

/// A ski day's pines: `x, y, z, size, house, shade` each, far ones first. `settings` as JSON (PineSettings).
#[wasm_bindgen(js_name = scatterPines)]
pub fn scatter_pines(land: Vec<f32>, points: &[f32], paths: &[f64], settings: &str) -> Result<Vec<f64>, JsError> {
    let s: PineSettings = serde_json::from_str(settings).map_err(|e| JsError::new(&format!("pine settings: {e}")))?;
    let grid = grid_of(land, s.grid);
    let paths: Vec<[f64; 3]> = paths.as_chunks::<3>().0.to_vec();
    let test = s.pistes.as_ref().map(piste_test);
    Ok(props_out(trailrider_core::props::scatter_pines(&grid, points, &paths, s.ground_scale, s.px_m, s.view_yaw, test.as_ref())))
}

/// A ride's trees and houses on its street map (what may stand on each pixel, `landN` a side): `x, y,
/// z, size, house, shade` each, far ones first. `settings` as JSON (PropSettings).
#[wasm_bindgen(js_name = scatterProps)]
pub fn scatter_props(land: Vec<f32>, points: &[f32], map: &[u8], settings: &str) -> Result<Vec<f64>, JsError> {
    let s: PropSettings = serde_json::from_str(settings).map_err(|e| JsError::new(&format!("prop settings: {e}")))?;
    let grid = grid_of(land, s.grid);
    Ok(props_out(trailrider_core::props::scatter_props(&grid, points, map, s.land_n, s.ground_scale, s.px_m, s.view_yaw)))
}

// The look and the core's own tuning (core/trailrider-core/src/look.rs).

/// A cartoon size unit in metres, for a day whose land is `half_m` either side of its centre;
/// `figure_scale` overrides look.json's (?scale=).
#[wasm_bindgen(js_name = cartoonUnit)]
pub fn cartoon_unit(half_m: f64, figure_scale: Option<f64>) -> f64 {
    trailrider_core::look::cartoon_unit(half_m, figure_scale)
}

/// The core's numbers the engine draws by, as JSON: the wide view's and the follow camera's
/// `widePitch` and `followPitch`, the `holdS` on the finished picture of a replay at a set speed,
/// and the figures' beat `cycleRate` (radians a real second).
#[wasm_bindgen]
pub fn tuning() -> String {
    serde_json::to_string(&serde_json::json!({
        "widePitch": trailrider_core::camera::WIDE_PITCH,
        "followPitch": trailrider_core::camera::FOLLOW_PITCH,
        "holdS": trailrider_core::motion::HOLD_S,
        "cycleRate": trailrider_core::motion::CYCLE_RATE,
    }))
    .expect("plain data")
}

// The camera (core/trailrider-core/src/camera.rs): web/src/animation/camera.ts. A view is
// `target x, y, z, distance, yaw, pitch`.

fn view_of(v: &[f64]) -> trailrider_core::camera::View {
    trailrider_core::camera::View { target: [v[0], v[1], v[2]], distance: v[3], yaw: v[4], pitch: v[5] }
}

fn view_out(v: trailrider_core::camera::View) -> Vec<f64> {
    vec![v.target[0], v.target[1], v.target[2], v.distance, v.yaw, v.pitch]
}

/// How far back the wide view must be for every place in `framed` (`x, y, z` each) to fit a `w` by `h` picture.
#[wasm_bindgen(js_name = fitDistance)]
pub fn fit_distance(wide: &[f64], framed: &[f64], w: f64, h: f64) -> f64 {
    trailrider_core::camera::fit_distance(&view_of(wide), framed.as_chunks::<3>().0, w, h)
}

/// A view's view-projection matrix, column-major, for a picture `aspect` wide to high.
#[wasm_bindgen(js_name = viewProjection)]
pub fn view_projection(view: &[f64], aspect: f64) -> Vec<f64> {
    trailrider_core::camera::view_projection(&view_of(view), aspect).to_vec()
}

/// The camera from frame to frame. Free it when the scene goes.
#[wasm_bindgen]
pub struct CameraRig {
    rig: trailrider_core::camera::Rig,
}

impl Default for CameraRig {
    fn default() -> CameraRig {
        CameraRig::new()
    }
}

#[wasm_bindgen]
impl CameraRig {
    #[wasm_bindgen(constructor)]
    pub fn new() -> CameraRig {
        CameraRig { rig: trailrider_core::camera::Rig::new() }
    }

    /// The planned view: `shot` is `target x, y, z, yaw, zoom, reach`.
    pub fn planned(&mut self, cam: &[f64], wide: &[f64], shot: &[f64], clip: f64, total: f64, dt: f64) -> Vec<f64> {
        let shot = trailrider_core::motion::ShotAt { target: [shot[0], shot[1], shot[2]], yaw: shot[3], zoom: shot[4], reach: shot[5] };
        view_out(self.rig.planned(&view_of(cam), &view_of(wide), &shot, clip, total, dt))
    }

    /// Following you, `at` (`x, y, z`) heading `hx, hz`.
    pub fn follow(&mut self, cam: &[f64], at: &[f64], hx: f64, hz: f64, dt: f64) -> Vec<f64> {
        view_out(self.rig.follow(&view_of(cam), [at[0], at[1], at[2]], [hx, hz], dt))
    }
}

// The solid models (core/trailrider-core/src/models): what web/src/animation/models.ts draws. A
// mesh is MESH_FLOATS (16) floats a vertex, three vertices a triangle; its colors are indices into
// the palette.

/// The models' colors in order, `[[name, "#rrggbb"], ...]`, as JSON.
#[wasm_bindgen(js_name = modelPalette)]
pub fn model_palette() -> String {
    serde_json::to_string(trailrider_core::look::model_palette()).expect("plain data")
}

/// A model by name (trailrider_core::models::MESHES).
#[wasm_bindgen(js_name = modelMesh)]
pub fn model_mesh(name: &str) -> Result<Vec<f32>, JsError> {
    Ok(trailrider_core::models::mesh(name).ok_or_else(|| JsError::new(&format!("no model is called {name}")))?.data)
}

/// A lift's cable round a closed loop of points (`x, y, z` each): steel, or the fantasy world's rope.
#[wasm_bindgen(js_name = cableMesh)]
pub fn cable_mesh(points: &[f64], rope: bool) -> Vec<f32> {
    let points: Vec<[f64; 3]> = points.as_chunks::<3>().0.to_vec();
    trailrider_core::models::cable_loop(&points, rope).data
}

/// How tall a tree or house is in its own units; an instance's size scales it.
#[wasm_bindgen(js_name = propSize)]
pub fn prop_size() -> f64 {
    trailrider_core::models::PROP_SIZE
}

/// A posable figure (trailrider_core::models::FIGURES). Free it when the scene goes.
#[wasm_bindgen]
pub struct FigureModel {
    figure: trailrider_core::models::Figure,
}

#[wasm_bindgen]
impl FigureModel {
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str) -> Result<FigureModel, JsError> {
        let figure = trailrider_core::models::figure(name).ok_or_else(|| JsError::new(&format!("no figure is called {name}")))?;
        Ok(FigureModel { figure })
    }

    #[wasm_bindgen(getter)]
    pub fn mesh(&self) -> Vec<f32> {
        self.figure.mesh.data.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn bones(&self) -> usize {
        self.figure.bones
    }

    /// Its height at a middling pose, in scaled model units.
    #[wasm_bindgen(getter)]
    pub fn height(&self) -> f64 {
        self.figure.height
    }

    /// Each bone's matrix at the pose, 16 floats a bone, column-major, into `out`.
    pub fn pose(&self, crouch: f64, lean: f64, turn: f64, slope: f64, phase: f64, out: &mut [f32]) {
        self.figure.pose(&trailrider_core::models::FigurePose { crouch, lean, turn, slope, phase }, out);
    }
}
