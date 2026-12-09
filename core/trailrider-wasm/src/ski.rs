//! Ski days (core/trailrider-core/src/ski): web/src/core/ski/index.ts fetches, this reads.

use crate::boundary::{day_of, to_json};
use serde::Serialize;
use serde_json::{Map, Value};
use trailrider_core::ski::{self, Descents, LiftRide, Piste, RecognisedLift, Resort, ResortLift, SkiArea, SkiData, SkiLiftOut, SkiRun};
use wasm_bindgen::prelude::*;

fn flat(tiles: Vec<[u32; 2]>) -> Vec<u32> {
    tiles.into_iter().flatten().collect()
}

/// The zoom-10 tiles under a day, `x, y` after each other.
#[wasm_bindgen(js_name = tilesFor)]
pub fn tiles_for(meta: &str, samples: &[f32], altitude: &[f32]) -> Result<Vec<u32>, JsError> {
    Ok(flat(ski::tiles_for(&day_of(meta, samples, altitude)?)))
}

/// The liftradar resort `lr` (<country>/<id>) in the ski tiles' resorts.geojson, as JSON (`id`, `name`,
/// its `outline` as [lon, lat] points), or undefined when it isn't there; throws when the file isn't JSON.
#[wasm_bindgen(js_name = findResort)]
pub fn find_resort(resorts: &str, lr: &str) -> Result<Option<String>, JsError> {
    let place = ski::find_resort(resorts, lr).map_err(|e| JsError::new(&format!("resorts.geojson: {e}")))?;
    Ok(place.map(|p| to_json(&p)))
}

/// The zoom-10 tiles under a resort found by findResort (its JSON), `x, y` after each other.
#[wasm_bindgen(js_name = resortTiles)]
pub fn resort_tiles(place: &str) -> Result<Vec<u32>, JsError> {
    let place: ski::ResortPlace = serde_json::from_str(place).map_err(|e| JsError::new(&e.to_string()))?;
    Ok(flat(ski::outline_tiles(&place.outline)))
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
    ski::lift_kind(kind.as_deref()).as_str().to_owned()
}

/// A piste's colour on the signs, or undefined.
#[wasm_bindgen(js_name = pisteColour)]
pub fn piste_colour(difficulty: Option<String>, conv: Option<String>) -> Option<String> {
    ski::piste_colour(difficulty.as_deref(), conv.as_deref()).map(|c| c.as_str().to_owned())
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
        occupancy: &lift.occupancy,
        capacity: &lift.capacity,
        duration: &lift.duration,
        bubble: &lift.bubble,
        tunnel: &lift.tunnel,
    }
}

/// SkiData in types.ts: the merged tiles, their lifts' areas written out.
#[derive(Serialize)]
struct TilesOut<'a> {
    lifts: Vec<SkiLiftOut<'a>>,
    areas: &'a [SkiArea],
    runs: &'a [SkiRun],
    attribution: &'a str,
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
        let data = &self.data;
        to_json(&TilesOut {
            lifts: (0..data.lifts.len()).map(|k| lift_out(data, k)).collect(),
            areas: &data.areas,
            runs: &data.runs,
            attribution: &data.attribution,
        })
    }

    /// A liftradar resort's lifts (`lr`, <country>/<id>) with no day, as JSON (ResortLift in
    /// animation-api.d.ts): in the units of `origin` and `unit_m`, as a day's meta has them, at latitude `lat`.
    #[wasm_bindgen(js_name = resortLifts)]
    pub fn resort_lifts(&self, lr: &str, origin: &[f64], unit_m: f64, lat: f64) -> Result<String, JsError> {
        let [x, y] = origin else { return Err(JsError::new("origin is x, y")) };
        Ok(to_json(&ski::lifts_of_resort(&self.data, lr, [*x, *y], unit_m, lat)))
    }

    /// A resort found by findResort (its JSON) on these tiles, `margin_m` of land round its outline,
    /// as JSON (ResortViewData in resort.ts): its land, outline, lifts and pistes. Undefined for no outline.
    #[wasm_bindgen(js_name = resortView)]
    pub fn resort_view(&self, place: &str, margin_m: f64) -> Result<Option<String>, JsError> {
        let place: ski::ResortPlace = serde_json::from_str(place).map_err(|e| JsError::new(&e.to_string()))?;
        Ok(ski::resort_view(&self.data, &place, margin_m).map(|view| to_json(&view)))
    }

    /// `resortView`, each lift with its status from liftradar's details files (`json/<country>/<id>.details.json`:
    /// the resort's and its linked area's members'), and every lift of the resorts in `closed` (`<country>/<id>`,
    /// liftradar's closed ones) closed whatever its file says, as ResortView::set_status reads them (the phones'
    /// ResortLoader.provideStatus): the lifts' `open`, and a closed lift's cable stands still.
    #[wasm_bindgen(js_name = resortViewWithStatus)]
    pub fn resort_view_with_status(
        &self,
        place: &str,
        margin_m: f64,
        details: Vec<String>,
        closed: Vec<String>,
    ) -> Result<Option<String>, JsError> {
        let place: ski::ResortPlace = serde_json::from_str(place).map_err(|e| JsError::new(&e.to_string()))?;
        Ok(ski::resort_view(&self.data, &place, margin_m).map(|mut view| {
            view.set_status(&details, &closed);
            to_json(&view)
        }))
    }

    /// What the day is recognised as on these tiles.
    pub fn recognise(&self, meta: &str, samples: &[f32], altitude: &[f32]) -> Result<SkiRecognition, JsError> {
        let day = day_of(meta, samples, altitude)?;
        let mut found = ski::recognise(&day, &self.data);
        // The lifts and runs it points to, written out now: they don't wait on the resort.
        let mut lifts = Map::new();
        for ride in &found.rides {
            lifts.entry(ride.lift.to_string()).or_insert_with(|| to_value(lift_out(&self.data, ride.lift)));
        }
        let mut runs = Map::new();
        for run in found.descents.iter().flat_map(|d| &d.stretches).filter_map(|s| s.run) {
            runs.entry(run.to_string()).or_insert_with(|| to_value(&self.data.runs[run]));
        }
        Ok(SkiRecognition {
            lookup: found.resort.lookup().map(str::to_owned),
            // Moved out: `finish` writes neither.
            samples: std::mem::take(&mut found.samples),
            stretch_at: found.descents.as_mut().map(|d| std::mem::take(&mut d.stretch_at)).unwrap_or_default(),
            found,
            lifts,
            runs,
            attribution: self.data.attribution.clone(),
        })
    }
}

fn to_value(v: impl Serialize) -> Value {
    serde_json::to_value(v).expect("plain data")
}

/// A recognised ski day: ask for `lookup`'s name if there is one, then `finish`. Free it after.
#[wasm_bindgen(getter_with_clone)]
pub struct SkiRecognition {
    /// The liftradar resort (<country>/<id>) whose name is to be looked up, at resortJsonUrl.
    #[wasm_bindgen(readonly)]
    pub lookup: Option<String>,
    /// The day's samples, its rides' flat ends on their lift too.
    #[wasm_bindgen(readonly)]
    pub samples: Vec<f32>,
    /// Each sample's descent stretch, -1 for none; empty without descents.
    #[wasm_bindgen(readonly, js_name = stretchAt)]
    pub stretch_at: Vec<i32>,
    found: ski::Recognition,
    lifts: Map<String, Value>,
    runs: Map<String, Value>,
    attribution: String,
}

/// What `finish` writes: Finished in web/src/core/ski/index.ts.
#[derive(Serialize)]
struct Finished<'a> {
    rides: &'a [LiftRide],
    lifts: &'a Map<String, Value>,
    runs: &'a Map<String, Value>,
    recognised: &'a [RecognisedLift],
    resort_lifts: &'a [ResortLift],
    pistes: &'a [Piste],
    descents: Option<&'a Descents>,
    attribution: Option<&'a str>,
    resort: Option<Resort>,
}

#[wasm_bindgen]
impl SkiRecognition {
    /// Everything else, as JSON, with the looked-up name (or none, when it wasn't found): `rides`
    /// and descents' `stretches` point into `lifts` and `runs` by index.
    pub fn finish(&self, name: Option<String>) -> String {
        let found = &self.found;
        let resort = found.resort.with_name(name.as_deref());
        to_json(&Finished {
            rides: &found.rides,
            lifts: &self.lifts,
            runs: &self.runs,
            recognised: &found.lifts,
            resort_lifts: &found.resort_lifts,
            pistes: &found.pistes,
            descents: found.descents.as_ref(),
            attribution: found.credits(resort.as_ref()).then_some(self.attribution.as_str()),
            resort,
        })
    }
}

/// What a tap on piste `k` in the resort's 3D view picks (ski::piste_run): the pieces to mark (those with its
/// name, number and colour) and the longest way down through them, metres. `pistes` and `info` as
/// resortView has them (JSON), `lines` each piste's line on the land (`x, height, z` after each other, in
/// metres), `counts` how many points each has (0 for none). As JSON: `{ pieces, downM }`, downM null for none.
#[wasm_bindgen(js_name = pisteRun)]
pub fn piste_run(pistes: &str, info: &str, lines: &[f64], counts: &[u32], k: u32) -> Result<String, JsError> {
    let pistes: Vec<Piste> = serde_json::from_str(pistes).map_err(|e| JsError::new(&e.to_string()))?;
    let info: Vec<ski::PisteInfo> = serde_json::from_str(info).map_err(|e| JsError::new(&e.to_string()))?;
    let mut at = 0;
    let lines: Vec<Option<Vec<[f64; 3]>>> = counts
        .iter()
        .map(|&n| {
            let n = n as usize;
            let points = lines.get(at * 3..(at + n) * 3).map(|flat| flat.as_chunks::<3>().0.to_vec());
            at += n;
            points.filter(|_| n > 0)
        })
        .collect();
    let run = ski::piste_run(&pistes, &info, &lines, k as usize);
    Ok(serde_json::json!({ "pieces": run.pieces, "downM": run.down_m }).to_string())
}
