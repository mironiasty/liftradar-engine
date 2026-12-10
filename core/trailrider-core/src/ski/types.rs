//! What liftradar.eu's ski tiles hold, and what a ski day is recognised as (web/src/core/ski/types.ts).

use serde::{Deserialize, Serialize};

/// A point in the samples' units, or in ground metres, or [lon, lat]: whichever the code says.
pub(crate) type Point2 = [f64; 2];

/// liftradar's resort of a ski area.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AreaResort {
    pub id: String,
    pub name: String,
}

/// A ski area as a tile has it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SkiArea {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The liftradar resort most of its lifts belong to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lr: Option<AreaResort>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub osm: Option<String>,
    /// A point in it, [lon, lat].
    pub p: Point2,
    /// Outer rings, [lon, lat].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outline: Option<Vec<Vec<Point2>>>,
}

/// A lift as a tile has it, its areas as indices into the tile's.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(super) struct TileLift {
    #[serde(rename = "type", default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(rename = "ref", default)]
    pub reference: Option<String>,
    #[serde(default)]
    pub osm: Option<String>,
    #[serde(default)]
    pub lr: Option<String>,
    /// The lift in a liftradar resort's details file, `<country>/<id>/<item id>`, for its status.
    #[serde(default)]
    pub item: Option<String>,
    /// operating, disused or abandoned (the tiles leave out the ones not built yet).
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub areas: Vec<usize>,
    /// Bottom station first: [lon, lat] or [lon, lat, elevation].
    pub c: Vec<Vec<f64>>,
    /// Seats a chair, places a cabin (OpenSkiData's occupancy).
    #[serde(default)]
    pub occupancy: Option<u32>,
    /// People an hour.
    #[serde(default)]
    pub capacity: Option<f64>,
    /// The ride from station to station, in seconds.
    #[serde(default)]
    pub duration: Option<f64>,
    #[serde(default)]
    pub bubble: Option<bool>,
    /// Underground, or (a magic carpet) under a gallery.
    #[serde(default)]
    pub tunnel: Option<bool>,
}

/// A lift with its areas, as indices into the merged data's areas.
#[derive(Clone, Debug, PartialEq)]
pub struct SkiLift {
    pub kind: Option<String>,
    pub name: Option<String>,
    pub reference: Option<String>,
    pub osm: Option<String>,
    /// The liftradar resort, <country>/<id>.
    pub lr: Option<String>,
    /// The lift in a liftradar resort's details file, `<country>/<id>/<item id>`.
    pub item: Option<String>,
    /// operating, disused or abandoned.
    pub status: Option<String>,
    pub areas: Vec<usize>,
    pub c: Vec<Vec<f64>>,
    pub occupancy: Option<u32>,
    pub capacity: Option<f64>,
    pub duration: Option<f64>,
    pub bubble: Option<bool>,
    pub tunnel: Option<bool>,
}

impl SkiLift {
    pub fn bottom(&self) -> Point2 {
        [self.c[0][0], self.c[0][1]]
    }

    pub fn top(&self) -> Point2 {
        let last = &self.c[self.c.len() - 1];
        [last[0], last[1]]
    }
}

/// A lift as the web app has it, its areas written out.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SkiLiftOut<'a> {
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub kind: &'a Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: &'a Option<String>,
    #[serde(rename = "ref", skip_serializing_if = "Option::is_none")]
    pub reference: &'a Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub osm: &'a Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lr: &'a Option<String>,
    pub areas: Vec<&'a SkiArea>,
    pub c: &'a Vec<Vec<f64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub occupancy: &'a Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capacity: &'a Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration: &'a Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bubble: &'a Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tunnel: &'a Option<bool>,
}

/// A piste or trail as a tile has it: a line, or an area's rings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SkiRun {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uses: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub difficulty: Option<String>,
    /// The colour convention of `difficulty` when not Europe's: north_america or japan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conv: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Its number on the signs.
    #[serde(rename = "ref", default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub osm: Option<String>,
    /// The liftradar resort it belongs to, <country>/<id>.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lr: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub c: Option<Vec<Point2>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poly: Option<Vec<Vec<Point2>>>,
    /// Underground (OpenStreetMap's tunnel=yes on its way).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tunnel: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(super) struct Tile {
    pub v: u32,
    pub areas: Vec<SkiArea>,
    pub lifts: Vec<TileLift>,
    #[serde(default)]
    pub runs: Option<Vec<SkiRun>>,
}

/// A piste's colour on the signs: its difficulty in its country's convention (orange: freeride).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PisteColour {
    Green,
    Blue,
    Red,
    Black,
    Orange,
}

impl PisteColour {
    pub const ALL: [PisteColour; 5] = [PisteColour::Green, PisteColour::Blue, PisteColour::Red, PisteColour::Black, PisteColour::Orange];

    /// Easiest first.
    pub fn hardness(self) -> usize {
        self as usize
    }

    /// Its name, as serde writes it.
    pub fn as_str(self) -> &'static str {
        match self {
            PisteColour::Green => "green",
            PisteColour::Blue => "blue",
            PisteColour::Red => "red",
            PisteColour::Black => "black",
            PisteColour::Orange => "orange",
        }
    }
}

/// The kinds of lift the engine has models for. As a number (`kind as u8`), as the web's flat
/// arrays and the lifts fixtures have it: 0 chair, 1 gondola, 2 T-bar, 3 platter, 4 J-bar, 5 rope tow, 6 magic carpet, 7 aerial
/// tramway, 8 funicular (and railway).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[repr(u8)]
pub enum LiftKind {
    Chair = 0,
    Gondola = 1,
    Tbar = 2,
    /// A button lift: one pole with a disc between your legs.
    Platter = 3,
    /// A T-bar with its bar to one side only.
    Jbar = 4,
    /// A rope you hold, low over the snow on short posts.
    Ropetow = 5,
    /// A conveyor belt on the snow.
    Carpet = 6,
    /// An aerial tramway (OpenSkiData's cable_car): two big cabins shuttling on their own ropes.
    Tram = 7,
    /// A funicular or a railway: cars shuttling on a track on the ground, along the map's line.
    Funicular = 8,
}

impl LiftKind {
    pub const ALL: [LiftKind; 9] = [
        LiftKind::Chair,
        LiftKind::Gondola,
        LiftKind::Tbar,
        LiftKind::Platter,
        LiftKind::Jbar,
        LiftKind::Ropetow,
        LiftKind::Carpet,
        LiftKind::Tram,
        LiftKind::Funicular,
    ];

    /// Its name, as serde writes it.
    pub fn as_str(self) -> &'static str {
        match self {
            LiftKind::Chair => "chair",
            LiftKind::Gondola => "gondola",
            LiftKind::Tbar => "tbar",
            LiftKind::Platter => "platter",
            LiftKind::Jbar => "jbar",
            LiftKind::Ropetow => "ropetow",
            LiftKind::Carpet => "carpet",
            LiftKind::Tram => "tram",
            LiftKind::Funicular => "funicular",
        }
    }

    /// Pulled along on the snow, standing, by a strap that pays out to it: a T-bar, J-bar or platter.
    pub fn drags(self) -> bool {
        matches!(self, LiftKind::Tbar | LiftKind::Jbar | LiftKind::Platter)
    }

    /// On the ground rather than hanging from a cable over it.
    pub fn on_ground(self) -> bool {
        matches!(self, LiftKind::Ropetow | LiftKind::Carpet | LiftKind::Funicular)
    }

    /// Its cars go up and come back down the same way, stopping at each end, rather than round a loop.
    pub fn shuttles(self) -> bool {
        matches!(self, LiftKind::Tram | LiftKind::Funicular)
    }

    /// What a world with only the first three kinds draws it as (the cartoon and fantasy maps): a
    /// T-bar for every lift on the snow, a gondola for a tramway and a funicular. None for a magic
    /// carpet or a funicular nobody rode, left off as they always were.
    pub fn in_three_kinds(self, ridden: bool) -> Option<LiftKind> {
        match self {
            LiftKind::Chair | LiftKind::Gondola | LiftKind::Tbar => Some(self),
            LiftKind::Carpet | LiftKind::Funicular if !ridden => None,
            LiftKind::Tram | LiftKind::Funicular => Some(LiftKind::Gondola),
            _ => Some(LiftKind::Tbar),
        }
    }
}

/// A downhill piste, in the samples' units: a line along it, or the area it covers, as outer rings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Piste {
    pub colour: PisteColour,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<Vec<Point2>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub areas: Option<Vec<Vec<Point2>>>,
    /// A harder piste that runs along this one here (a stretch two pistes share): its edges.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub also: Option<PisteColour>,
    /// Through a tunnel, all or some of it (crate::tunnels finds where).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tunnel: Option<PisteTunnel>,
}

/// How a piste is known to go through a tunnel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PisteTunnel {
    /// The map says its way is underground: all of it is the tunnel.
    Whole,
    /// Its name says so ("Vronitunnel"), not where: the land over it does.
    Named,
}

/// What the map says a lift is, beyond the kind the engine draws it as: OpenSkiData's type, its
/// seats, whether it has a bubble or runs in a tunnel, and its speed. Unset where the map doesn't say.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LiftFacts {
    /// chair_lift, gondola, cable_car, platter, magic_carpet, funicular…
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub lift_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seats: Option<u32>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bubble: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tunnel: bool,
    /// Metres a second along it: its length (with the climb) over the map's ride time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed: Option<f64>,
    /// People an hour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capacity: Option<f64>,
}

/// A lift the engine draws: a ride's kind and line, in the samples' units.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RecognisedLift {
    pub from: usize,
    pub to: usize,
    pub kind: LiftKind,
    pub id: String,
    pub line: [Point2; 2],
    /// The whole line, bottom first, where it bends: a funicular's or railway's track (none for the others).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub path: Vec<Point2>,
    #[serde(flatten)]
    pub facts: LiftFacts,
}

/// A lift of the day's resort that no ride went up, drawn standing there with its chairs going
/// round, so the resort looks whole: its kind and line, bottom station first, in the samples' units.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResortLift {
    pub kind: LiftKind,
    pub id: String,
    pub line: [Point2; 2],
    /// The whole line, bottom first, where it bends: a funicular's or railway's track (none for the others).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub path: Vec<Point2>,
    #[serde(flatten)]
    pub facts: LiftFacts,
    /// The lifts in liftradar resorts' details files, `<country>/<id>/<item id>`, for its status: its own,
    /// and those of the twins and pieces drawn as it (two gondolas side by side are drawn as one).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<String>,
    /// The liftradar resorts, `<country>/<id>`, it and the twins and pieces drawn as it belong to (the tiles'
    /// `lr`), for whether its resort is closed (ResortView::set_status). Only the core's: `open` says it.
    #[serde(skip)]
    pub resorts: Vec<String>,
    /// Running (true: any of its items runs) or not (false: all of them are known not to, or every resort it
    /// belongs to is closed), as ResortView::set_status has it; none where nothing says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<bool>,
    /// Open only as in preparation (none of its items is open, and one is in preparation): `open` is true, as
    /// a way to a lift takes it, but it may not run yet. Its balls pulse, its chairs edge back and forth.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub preparation: bool,
}

/// What the map says of a lift for a page to show when it's picked (a resort seen on its own):
/// its name and number on the signs, how long it is (with the climb) and how far up it goes, in
/// metres, and its ride time, where the map has them. Its type, seats and capacity are its LiftFacts.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiftInfo {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(rename = "ref", skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    pub length_m: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rise_m: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_s: Option<f64>,
}

/// What the map says of a piste for a page to show when it's picked: its name and number on the
/// signs, its difficulty as the map has it (and the colour convention, when not Europe's), and its
/// length in metres when it's a line.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PisteInfo {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(rename = "ref", skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub difficulty: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conv: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub length_m: Option<f64>,
}

/// Where the day was: liftradar's resort when there is one, or OpenSkiData's area.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Resort {
    pub name: String,
    /// liftradar's id, <country>/<id>, and its page there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lr: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// A ride matched to a lift on the map: `lift` is its index in the merged data.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct LiftRide {
    pub from: usize,
    pub to: usize,
    pub lift: usize,
}

/// A stretch of a descent: on one piste (its index in the merged runs), or off them, and how far.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DescentStretch {
    pub from: usize,
    pub to: usize,
    pub run: Option<usize>,
    pub colour: Option<PisteColour>,
    pub metres: f64,
}

/// How far a day went on each colour, and off the pistes.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct ColourMetres {
    pub green: f64,
    pub blue: f64,
    pub red: f64,
    pub black: f64,
    pub orange: f64,
    pub off: f64,
}

impl ColourMetres {
    pub fn add(&mut self, colour: Option<PisteColour>, metres: f64) {
        *match colour {
            Some(PisteColour::Green) => &mut self.green,
            Some(PisteColour::Blue) => &mut self.blue,
            Some(PisteColour::Red) => &mut self.red,
            Some(PisteColour::Black) => &mut self.black,
            Some(PisteColour::Orange) => &mut self.orange,
            None => &mut self.off,
        } += metres;
    }
}

/// The day's descents piste by piste. As JSON, `stretches` and `metres`: what the web app and the
/// ski fixtures get (`stretch_at` goes to the web as its own array).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Descents {
    pub stretches: Vec<DescentStretch>,
    pub metres: ColourMetres,
    /// The stretch each sample is in, -1 off any descent (on a lift, a gap).
    #[serde(skip)]
    pub stretch_at: Vec<i32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_kinds_and_colours_as_serde_does() {
        for kind in LiftKind::ALL {
            assert_eq!(serde_json::to_value(kind).unwrap(), kind.as_str());
        }
        for colour in PisteColour::ALL {
            assert_eq!(serde_json::to_value(colour).unwrap(), colour.as_str());
        }
    }

    #[test]
    fn numbers_lift_kinds_as_the_web_does() {
        assert_eq!(LiftKind::ALL.map(|k| k as u8), [0, 1, 2, 3, 4, 5, 6, 7, 8]);
    }
}
