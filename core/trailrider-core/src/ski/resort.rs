//! The resort the day was in: liftradar.eu's, else the ski area's (web/src/core/ski/resort.ts).

use super::data::{SkiData, resort_page};
use super::geo::{Frame, inside};
use super::types::{LiftRide, P, Resort, SkiArea};
use crate::Day;

const AREA_NEAR_M: f64 = 3000.0; // a day with no lift recognised is at a resort whose point is this close...
const AREA_SHARE: f64 = 0.3; // ...unless this much of the route is inside one resort's outline

/// What the tiles say of the day's resort. A liftradar resort they name no area for has to be
/// looked up by its id (`resort_json_url`): its name, if the lookup finds one, else `otherwise`.
#[derive(Clone, Debug, PartialEq)]
pub enum ResortFinding {
    Found(Option<Resort>),
    LookUp { lr: String, otherwise: Option<Resort> },
}

impl ResortFinding {
    /// The resort, with the looked-up name (if one was needed and found).
    pub fn with_name(&self, looked_up: Option<&str>) -> Option<Resort> {
        match self {
            ResortFinding::Found(resort) => resort.clone(),
            ResortFinding::LookUp { lr, otherwise } => match looked_up.filter(|name| !name.is_empty()) {
                Some(name) => Some(Resort { name: name.to_owned(), lr: Some(lr.clone()), url: Some(resort_page(lr)) }),
                None => otherwise.clone(),
            },
        }
    }

    /// The liftradar resort to look up, if any.
    pub fn lookup(&self) -> Option<&str> {
        match self {
            ResortFinding::LookUp { lr, .. } => Some(lr),
            ResortFinding::Found(_) => None,
        }
    }
}

/// The resort the day was at: liftradar's, of most of the rides' lifts; else OpenSkiData's area of
/// most of them; else the area most of the route is inside, or whose point is nearest, within
/// AREA_NEAR_M. A liftradar resort a tile names no area for is looked up by its id.
pub fn resort_of(day: &Day, rides: &[LiftRide], data: &SkiData) -> ResortFinding {
    let lr = most_common(rides.iter().filter_map(|r| data.lifts[r.lift].lr.clone().filter(|lr| !lr.is_empty())));
    let otherwise = || by_area(day, rides, data);
    match lr {
        Some(lr) => match data.areas.iter().find_map(|a| a.lr.as_ref().filter(|r| r.id == lr)) {
            Some(resort) => {
                ResortFinding::Found(Some(Resort { name: resort.name.clone(), lr: Some(lr.clone()), url: Some(resort_page(&lr)) }))
            }
            None => ResortFinding::LookUp { lr, otherwise: otherwise() },
        },
        None => ResortFinding::Found(otherwise()),
    }
}

/// An area with a name: its own, or its liftradar resort's (an empty name is none).
fn named(area: &SkiArea) -> bool {
    area.name.as_deref().is_some_and(|n| !n.is_empty()) || area.lr.is_some()
}

/// The resort by the rides' areas, or else by where the route is.
fn by_area(day: &Day, rides: &[LiftRide], data: &SkiData) -> Option<Resort> {
    let area = most_common(rides.iter().filter_map(|r| data.lifts[r.lift].areas.iter().copied().find(|&a| named(&data.areas[a]))));
    if let Some(area) = area {
        return area_resort(&data.areas[area]);
    }

    // No lift recognised: where the route is.
    let frame = Frame::of(day);
    let n = day.meta.samples;
    let step = (n / 300).max(1);
    let route: Vec<P> =
        (0..n).step_by(step).map(|i| frame.to_lon_lat(f64::from(day.samples[i * 4]), f64::from(day.samples[i * 4 + 1]))).collect();
    let named: Vec<usize> = (0..data.areas.len()).filter(|&a| named(&data.areas[a])).collect();
    let inside_of: Vec<usize> = route
        .iter()
        .filter_map(|&p| {
            named.iter().copied().find(|&a| data.areas[a].outline.as_ref().is_some_and(|rings| rings.iter().any(|ring| inside(p, ring))))
        })
        .collect();
    if let Some(within) = most_common(inside_of.iter().copied())
        && inside_of.iter().filter(|&&a| a == within).count() as f64 >= AREA_SHARE * route.len() as f64
    {
        return area_resort(&data.areas[within]);
    }
    // Else the area nearest the day's highest point (a day's top is on its resort's lifts), or the
    // route's nearest one.
    let mut top = 0;
    for i in 1..n {
        if day.altitude[i] > day.altitude[top] {
            top = i;
        }
    }
    let highest = frame.to_lon_lat(f64::from(day.samples[top * 4]), f64::from(day.samples[top * 4 + 1]));
    let metres = |a: P, b: P| ((a[0] - b[0]) * (a[1] * std::f64::consts::PI / 180.0).cos()).hypot(a[1] - b[1]) * 111_320.0;
    let nearest_to = |points: &[P]| {
        let mut nearest: Option<(usize, f64)> = None;
        for &area in &named {
            let d = points.iter().map(|&p| metres(p, data.areas[area].p)).fold(f64::INFINITY, f64::min);
            if d <= AREA_NEAR_M && nearest.is_none_or(|(_, best)| d < best) {
                nearest = Some((area, d));
            }
        }
        nearest.map(|(area, _)| area)
    };
    let found = nearest_to(&[highest]).or_else(|| nearest_to(&route))?;
    area_resort(&data.areas[found])
}

fn area_resort(area: &SkiArea) -> Option<Resort> {
    match (&area.lr, &area.name) {
        (Some(lr), _) => Some(Resort { name: lr.name.clone(), lr: Some(lr.id.clone()), url: Some(resort_page(&lr.id)) }),
        (None, Some(name)) if !name.is_empty() => Some(Resort { name: name.clone(), lr: None, url: None }),
        (None, _) => None,
    }
}

/// The most common of `values`, the first one seen on a tie; None for none.
fn most_common<T: PartialEq>(values: impl IntoIterator<Item = T>) -> Option<T> {
    let mut counts: Vec<(T, usize)> = Vec::new();
    for v in values {
        match counts.iter_mut().find(|(seen, _)| *seen == v) {
            Some((_, count)) => *count += 1,
            None => counts.push((v, 1)),
        }
    }
    let mut best: Option<(T, usize)> = None;
    for (v, count) in counts {
        if best.as_ref().is_none_or(|(_, most)| count > *most) {
            best = Some((v, count));
        }
    }
    best.map(|(v, _)| v)
}
