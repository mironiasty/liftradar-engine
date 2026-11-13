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
    /// operating, disused or abandoned (the tiles leave out the ones not built yet).
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub areas: Vec<usize>,
    /// Bottom station first: [lon, lat] or [lon, lat, elevation].
    pub c: Vec<Vec<f64>>,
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
    /// operating, disused or abandoned.
    pub status: Option<String>,
    pub areas: Vec<usize>,
    pub c: Vec<Vec<f64>>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub c: Option<Vec<Point2>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poly: Option<Vec<Vec<Point2>>>,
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
/// arrays and the lifts fixtures have it: 0 chair, 1 gondola, 2 T-bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[repr(u8)]
pub enum LiftKind {
    Chair = 0,
    Gondola = 1,
    Tbar = 2,
}

impl LiftKind {
    pub const ALL: [LiftKind; 3] = [LiftKind::Chair, LiftKind::Gondola, LiftKind::Tbar];

    /// Its name, as serde writes it.
    pub fn as_str(self) -> &'static str {
        match self {
            LiftKind::Chair => "chair",
            LiftKind::Gondola => "gondola",
            LiftKind::Tbar => "tbar",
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
}

/// A lift the engine draws: a ride's kind and line, in the samples' units.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RecognisedLift {
    pub from: usize,
    pub to: usize,
    pub kind: LiftKind,
    pub id: String,
    pub line: [Point2; 2],
}

/// A lift of the day's resort that no ride went up, drawn standing there with its chairs going
/// round, so the resort looks whole: its kind and line, bottom station first, in the samples' units.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResortLift {
    pub kind: LiftKind,
    pub id: String,
    pub line: [Point2; 2],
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
        assert_eq!(LiftKind::ALL.map(|k| k as u8), [0, 1, 2]);
    }
}
