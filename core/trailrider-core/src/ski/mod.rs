//! The lifts and ski areas around a ski day, from liftradar.eu's ski tiles (OpenSkiData cut into
//! zoom-10 tiles): which lift each ride went up, so the animation shows it where it really is and as
//! what it is, the resort the day was in, and its pistes, to paint on the snow
//! (web/src/core/ski/). The platform fetches: `ski_tiles` says which tiles, `tile_url` where, and
//! `SkiData::merge` reads them; `recognise` does the rest, and may ask for one more lookup.

mod data;
mod geo;
mod lift_match;
mod piste_run;
mod pistes;
mod resort;
mod resort_view;
mod route;
mod types;

pub use data::{LIFTRADAR, META_URL, SKI_BASE, SkiData, TileError, resort_json_url, resort_page, ski_tiles, tile_url, tiles_for};
pub use lift_match::{lift_kind, lifts_of_resort};
pub use piste_run::{PisteRun, piste_run};
pub use pistes::piste_colour;
pub use resort::ResortFinding;
pub use resort_view::{ResortPlace, ResortView, find_resort, outline_tiles, resort_view};
pub use route::{Leg, LegWhat, NetLift, NetWay, Network, Route, RouteError, RouteKind, RouteOptions, RouteStart, SNAP_M};
pub use types::{
    AreaResort, ColourMetres, DescentStretch, Descents, LiftFacts, LiftInfo, LiftKind, LiftRide, Piste, PisteColour, PisteInfo,
    PisteTunnel, RecognisedLift, Resort, ResortLift, SkiArea, SkiLift, SkiLiftOut, SkiRun,
};

use crate::Day;

/// What a ski day was recognised as. `resort` may want a lookup first (see ResortFinding).
#[derive(Clone, Debug, PartialEq)]
pub struct Recognition {
    /// The day's samples, the recognised rides' flat ends marked as on their lift too.
    pub samples: Vec<f32>,
    /// The rides matched to a lift (`lift`: its index in the data's lifts).
    pub rides: Vec<LiftRide>,
    /// The engine's view of them: kind and line (meta.lifts).
    pub lifts: Vec<RecognisedLift>,
    /// The resort's other lifts, standing (meta.resort_lifts).
    pub resort_lifts: Vec<ResortLift>,
    /// The pistes to paint (meta.pistes).
    pub pistes: Vec<Piste>,
    /// None when there are no pistes around.
    pub descents: Option<Descents>,
    pub resort: ResortFinding,
}

impl Recognition {
    /// Whether the map's data is to be credited, once the resort is known.
    pub fn credits(&self, resort: Option<&Resort>) -> bool {
        !self.rides.is_empty() || resort.is_some() || !self.pistes.is_empty()
    }
}

/// The day's rides matched to its lifts, their lifts' resort, and its pistes and descents.
pub fn recognise(day: &Day, data: &SkiData) -> Recognition {
    let matched = lift_match::match_rides(day, &data.lifts);
    let resort = resort::resort_of(day, &matched, data);
    let (samples, rides) = lift_match::extend_rides(day, &data.lifts, &matched);
    let recognised = lift_match::recognised_lifts(day, &data.lifts, &rides);
    let resort_lifts = lift_match::resort_lifts(day, data, &rides, &resort);
    let painted = pistes::pistes_of(day, &data.runs);
    let descents = (!painted.is_empty()).then(|| pistes::match_descents(day, &samples, &data.runs));
    Recognition { samples, rides, lifts: recognised, resort_lifts, pistes: painted, descents, resort }
}
