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

/// A liftradar resort's details file (`json/<country>/<id>.details.json`), as far as the lifts' statuses go.
#[derive(Deserialize)]
struct Details {
    country: String,
    id: String,
    #[serde(default)]
    lifts: Vec<DetailsLift>,
}

/// A lift's status in a details file, as far as it's known.
#[derive(Clone, Copy, PartialEq)]
enum Said {
    Open,
    Preparation,
    Closed,
}

#[derive(Deserialize)]
struct DetailsLift {
    id: String,
    #[serde(default)]
    status: Option<String>,
}

impl ResortView {
    /// Each lift's status from liftradar's details files (the resort's, and those of its linked area's
    /// members, whose lifts it may show too), by the item the tiles link it to: open runs, closed doesn't,
    /// and preparation counts as open (the way to a lift takes it) but is marked so (ResortLift::preparation)
    /// where no item of the lift is open. A status it doesn't know, a lift no file lists and a file it can't
    /// read say nothing. Called again, it starts anew from the files given. As `set_status` with no resort closed.
    pub fn set_details(&mut self, files: &[String]) {
        self.set_status(files, &[]);
    }

    /// As `set_details`, and every lift of the resorts `closed` (`<country>/<id>`: those liftradar says are
    /// closed) is closed too, whatever their files say: a lift is closed when every resort it belongs to
    /// is. A lift of no resort the tiles name goes by its files alone.
    pub fn set_status(&mut self, files: &[String], closed: &[String]) {
        let mut state = std::collections::HashMap::new();
        for file in files {
            let Ok(details) = serde_json::from_str::<Details>(file) else { continue };
            for lift in details.lifts {
                let said = match lift.status.as_deref() {
                    Some("open") => Said::Open,
                    Some("preparation") => Said::Preparation,
                    Some("closed") => Said::Closed,
                    _ => continue,
                };
                state.insert(format!("{}/{}/{}", details.country, details.id, lift.id), said);
            }
        }
        for lift in &mut self.lifts {
            lift.preparation = false;
            if !lift.resorts.is_empty() && lift.resorts.iter().all(|r| closed.contains(r)) {
                lift.open = Some(false);
                continue;
            }
            let said: Vec<Said> = lift.items.iter().filter_map(|item| state.get(item).copied()).collect();
            lift.open = if said.contains(&Said::Open) {
                Some(true)
            } else if said.contains(&Said::Preparation) {
                lift.preparation = true;
                Some(true)
            } else if !said.is_empty() && said.len() == lift.items.len() {
                Some(false)
            } else {
                None
            };
        }
    }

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ski::types::{LiftFacts, LiftKind};

    fn lift(items: &[&str]) -> ResortLift {
        ResortLift {
            kind: LiftKind::Gondola,
            id: "1".into(),
            line: [[0.0, 0.0], [1.0, 1.0]],
            path: Vec::new(),
            facts: LiftFacts::default(),
            items: items.iter().map(|&i| i.to_owned()).collect(),
            resorts: Vec::new(),
            open: None,
            preparation: false,
        }
    }

    fn view(lifts: Vec<ResortLift>) -> ResortView {
        let land = ResortLand { origin: [0.0; 2], unit_m: 1.0, centre: [0.0; 2], half_m: 1.0, ground_scale: 1.0, lat: 47.0, lng: 11.0 };
        ResortView {
            name: "Hintertux".into(),
            land,
            outline: Vec::new(),
            lifts,
            pistes: Vec::new(),
            lift_info: Vec::new(),
            piste_info: Vec::new(),
        }
    }

    #[test]
    fn a_lift_runs_when_any_of_its_items_does_or_is_in_preparation_and_is_closed_only_when_all_are() {
        let details = r#"{"country": "at", "id": "hintertux", "lifts": [
            {"id": "L_1", "name": "Gletscherbus 1", "status": "open"},
            {"id": "L_2", "name": "8er Sommerberg", "status": "closed"},
            {"id": "L_3", "name": "Schlegeis", "status": "preparation"},
            {"id": "L_4", "name": "Babylift", "status": "something new"}
        ]}"#;
        let mut v = view(vec![
            lift(&["at/hintertux/L_2", "at/hintertux/L_1"]),
            lift(&["at/hintertux/L_2", "at/hintertux/L_3"]),
            lift(&["at/hintertux/L_2", "at/hintertux/L_9"]),
            lift(&["at/hintertux/L_4"]),
            lift(&[]),
        ]);
        v.set_details(&["not json".into(), details.into()]);
        let open: Vec<Option<bool>> = v.lifts.iter().map(|l| l.open).collect();
        assert_eq!(open, [Some(true), Some(true), None, None, None]);
        // Open as in preparation only where none of its items is open.
        let preparation: Vec<bool> = v.lifts.iter().map(|l| l.preparation).collect();
        assert_eq!(preparation, [false, true, false, false, false]);
        // Again without files: nothing is known any more.
        v.set_details(&[]);
        assert!(v.lifts.iter().all(|l| l.open.is_none() && !l.preparation));
    }

    #[test]
    fn every_lift_of_a_closed_resort_is_closed_whatever_its_file_says() {
        let details = r#"{"country": "it", "id": "kronplatz", "lifts": [{"id": "L_1", "status": "open"}]}"#;
        let of = |items: &[&str], resorts: &[&str]| ResortLift { resorts: resorts.iter().map(|&r| r.to_owned()).collect(), ..lift(items) };
        let mut v = view(vec![
            of(&["it/kronplatz/L_1"], &["it/kronplatz"]),
            of(&[], &["it/kronplatz"]),
            // Shared with a resort that isn't closed: its file says.
            of(&["it/kronplatz/L_1"], &["it/kronplatz", "it/gitschberg"]),
            of(&[], &[]),
        ]);
        v.set_status(&[details.into()], &["it/kronplatz".into()]);
        let open: Vec<Option<bool>> = v.lifts.iter().map(|l| l.open).collect();
        assert_eq!(open, [Some(false), Some(false), Some(true), None]);
        // None closed: as set_details.
        v.set_status(&[details.into()], &[]);
        let open: Vec<Option<bool>> = v.lifts.iter().map(|l| l.open).collect();
        assert_eq!(open, [Some(true), None, Some(true), None]);
    }
}
