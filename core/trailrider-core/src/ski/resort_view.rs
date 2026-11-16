//! A liftradar resort on its own, with no day (liftradar's docs/3d-engine-plan.md, step 1): where it
//! is (its outline in the ski tiles' resorts.geojson), which tiles it's in, its land, and its lifts
//! and pistes there, for the engine to draw as it draws a day's.

use super::SkiData;
use super::data::ZOOM;
use super::geo::Frame;
use super::lift_match::lifts_and_info_of_resort;
use super::pistes::pistes_of_resort;
use super::types::{LiftInfo, Piste, PisteInfo, Point2, ResortLift};
use crate::DayMeta;
use crate::earth::to_mercator;
use crate::plan::{ResortLand, plan_resort};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A resort as resorts.geojson has it: its liftradar id (<country>/<id>), name, and every
/// [lon, lat] of its outline's rings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResortPlace {
    pub id: String,
    pub name: String,
    pub outline: Vec<Point2>,
}

/// The resort `lr` in resorts.geojson's text, if it's there with an outline; its name is its
/// `name`, else its first ski area's, else its id. An error when the text isn't JSON.
pub fn find_resort(resorts: &str, lr: &str) -> Result<Option<ResortPlace>, serde_json::Error> {
    let all: Value = serde_json::from_str(resorts)?;
    let Some(feature) = all["features"].as_array().and_then(|fs| fs.iter().find(|f| f["properties"]["id"].as_str() == Some(lr))) else {
        return Ok(None);
    };
    let geometry = &feature["geometry"];
    let polygons: Vec<&Value> = match geometry["type"].as_str() {
        Some("MultiPolygon") => geometry["coordinates"].as_array().map(|ps| ps.iter().collect()).unwrap_or_default(),
        Some("Polygon") => vec![&geometry["coordinates"]],
        _ => Vec::new(),
    };
    let outline: Vec<Point2> = polygons
        .iter()
        .filter_map(|p| p.as_array())
        .flatten()
        .filter_map(|ring| ring.as_array())
        .flatten()
        .filter_map(|p| Some([p.get(0)?.as_f64()?, p.get(1)?.as_f64()?]))
        .collect();
    if outline.is_empty() {
        return Ok(None);
    }
    let properties = &feature["properties"];
    let name = properties["name"].as_str().or_else(|| properties["areas"][0].as_str()).unwrap_or(lr).to_owned();
    Ok(Some(ResortPlace { id: lr.to_owned(), name, outline }))
}

/// The zoom-10 ski tiles under an outline's box, column by column.
pub fn outline_tiles(outline: &[Point2]) -> Vec<[u32; 2]> {
    if outline.is_empty() {
        return Vec::new();
    }
    let n = f64::from(1u32 << ZOOM);
    let tile = |lon: f64, lat: f64| {
        let [mx, my] = to_mercator(lon, lat);
        let at = |m: f64| (m * n).floor().clamp(0.0, n - 1.0) as u32;
        [at(mx), at(my)]
    };
    let lon = |f: fn(f64, f64) -> f64| outline.iter().map(|p| p[0]).fold(outline[0][0], f);
    let lat = |f: fn(f64, f64) -> f64| outline.iter().map(|p| p[1]).fold(outline[0][1], f);
    let [x0, y0] = tile(lon(f64::min), lat(f64::max));
    let [x1, y1] = tile(lon(f64::max), lat(f64::min));
    (x0..=x1).flat_map(|x| (y0..=y1).map(move |y| [x, y])).collect()
}

/// A resort to draw: its land, its outline on it (local units), and its lifts and pistes, with what
/// the map says of each (`lift_info`, `piste_info`, in the same order) for when one is picked.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResortView {
    pub name: String,
    pub land: ResortLand,
    pub outline: Vec<Point2>,
    pub lifts: Vec<ResortLift>,
    pub pistes: Vec<Piste>,
    pub lift_info: Vec<LiftInfo>,
    pub piste_info: Vec<PisteInfo>,
}

impl ResortView {
    /// As a day's meta, with no samples, for the engine: on `date` (YYYY-MM-DD, for the sun) with the
    /// local clock `utc_offset_s` from UTC, its lifts as the resort's lifts nobody rode.
    pub fn meta(&self, date: &str, utc_offset_s: i32) -> DayMeta {
        DayMeta {
            date: date.to_owned(),
            utc_offset_s,
            origin: self.land.origin,
            unit_m: self.land.unit_m,
            sample_s: 3,
            samples: 0,
            activities: Vec::new(),
            kind: None,
            one_run: false,
            lifts: None,
            resort_lifts: (!self.lifts.is_empty()).then(|| self.lifts.clone()),
            pistes: (!self.pistes.is_empty()).then(|| self.pistes.clone()),
        }
    }
}

/// The resort at `place` on the tiles' data, `margin_m` of land around its outline: its lifts as a
/// day's resort has them (lifts_of_resort) and its pistes. None for an outline with no points.
pub fn resort_view(data: &SkiData, place: &ResortPlace, margin_m: f64) -> Option<ResortView> {
    let land = plan_resort(&place.outline, margin_m)?;
    let frame = Frame::at(land.origin, land.unit_m, land.lat);
    let (lifts, lift_info) = lifts_and_info_of_resort(data, &place.id, &frame).into_iter().unzip();
    let (pistes, piste_info) = pistes_of_resort(&frame, &data.runs, &place.id).into_iter().unzip();
    Some(ResortView {
        name: place.name.clone(),
        land,
        outline: place.outline.iter().map(|&[lon, lat]| frame.local(lon, lat)).collect(),
        lifts,
        pistes,
        lift_info,
        piste_info,
    })
}
