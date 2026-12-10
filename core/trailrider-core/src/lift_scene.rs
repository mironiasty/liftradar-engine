//! The lifts ridden on a ski day, built from its rides: their lines (the map's, when the lift was
//! recognised), stations, pylons, cables and chairs, and where the chairs and you are at any moment
//! (web/src/animation/lifts.ts). Positions are the scene's: x east, y up, z south, in metres around
//! the plan's centre.

use crate::DayMeta;
use crate::heights::HeightGrid;
use crate::look::look;
use crate::math::{Vec3, js_round};
use crate::models::carrier_reach;
use crate::samples::{Samples, lift_stretches};
use crate::ski::{LiftFacts, LiftKind, Piste, RecognisedLift};
use crate::tunnels;
use serde::Serialize;
use std::f64::consts::PI;

pub(crate) const MIN_LIFT_S: f64 = 60.0; // shorter "lift" stretches are misdetections
const MIN_LIFT_GAIN_M: f64 = 40.0;
const JOIN_M: f64 = 45.0; // rides whose cables run this close side by side are the same lift
const JOIN_FAR_M: f64 = 60.0; // ...and this close too, if they top out at the same height: GPS can drift that far,
const JOIN_TOP_M: f64 = 25.0; // but real neighboring lifts start at about 80 m apart, or end at different heights
const JOIN_DEG: f64 = 12.0; // ...and point the same way, within 12 degrees
const MIDDLE_M: f64 = 200.0; // a lift ending this close to where another starts, going on the same way,
const MIDDLE_DEG: f64 = 30.0; // ...within 30 degrees, shares a middle station with it
const MAP_MIDDLE_M: f64 = 70.0; // two lifts on the map share one only when their own stations are this close: further apart they are two
const LIFT_MPS: f64 = 5.0; // a chairlift's usual speed, for a lift whose rides and map give no speed
const QUICK_CHAIR_RATE: f64 = 28.0; // a lift nobody is on runs this many times its speed: calmer than the rides, never strobing
const QUICK_LIFT_JOIN_S: f64 = 0.15; // a lift you board shifts this fast to bring a chair under you, then runs at your speed
const QUICK_LIFT_RELEASE_S: f64 = 0.4; // ...and slows back to the idle speed this fast when you get off
const TRIAL_PERIOD_S: f64 = 10.0; // a lift in preparation edges forward and back once in this many seconds, pausing between,
const TRIAL_PHASE: f64 = 1.7; // ...each lift this much (radians) later round than the one before, not all in step
/// Straight pieces per cable, so it can clear the ground in between (the scene's LIFT_PIECES).
pub const LIFT_PIECES: usize = 24;
const SHUTTLE_WAIT_S: f64 = 40.0; // a tramway's or funicular's cars wait this long at each end, at its speed
const TRAM_TOWER: f64 = 2.4; // a tramway's towers this many times cable_height tall...
const TRAM_CLEAR: f64 = 0.8; // ...standing where its ropes would come closer than this many times it to the ground
const TRAM_TOWERS: usize = 8; // ...at most this many
const TRAM_SAG: f64 = 0.035; // its ropes sag this part of a span in the span's middle
const TRAM_SAMPLES: usize = 160; // where along it the ropes' clearance is looked at
const SAME_TUNNEL_M: f64 = 50.0; // two pistes' tunnels whose ends are this close are one
const EXIT_IN_M: f64 = 60.0; // a lift going on past the land's edge says so this far inside it
const HUNG_CLEAR: f64 = 1.5; // a chair's or cabin's lowest point keeps this many model units over the land (LiftStyle::follow_ground)
const HUNG_SAMPLE_M: f64 = 5.0; // ...looked at this many metres apart along the lift
const HUNG_NEAR: f64 = 2.0; // ...but not within this many times cable_height of a station, whose cable comes in as it is
const HUNG_TALLEST: f64 = 4.0; // where it wouldn't, the pylons either side are raised, up to this many times cable_height; past that a pylon is added
const HUNG_EXTRA: usize = 256; // ...at most this many times
const PASSING_HALF: f64 = 0.07; // a funicular's passing loop: this part of its line each side of the middle,
const PASSING_EASE: f64 = 0.05; // ...and this part either end of it, where its tracks part and meet again
const DASHES_M: f64 = 4.0; // a tunnel's dashes, this many times cable_height long (and the gaps between them)
const DASH_LIFT: f64 = 2.0; // ...this many cartoon units over the ground

/// The cosine of an angle in degrees, as the TypeScript works it out.
fn cos_deg(deg: f64) -> f64 {
    (deg * PI / 180.0).cos()
}

type Point = [f64; 2];

fn add(a: Point, b: Point) -> Point {
    [a[0] + b[0], a[1] + b[1]]
}
fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}
fn scale(a: Point, k: f64) -> Point {
    [a[0] * k, a[1] * k]
}
fn wrap(value: f64, size: f64) -> f64 {
    ((value % size) + size) % size
}
fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn cross(a: Point, b: Point) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
fn hypot(a: Point) -> f64 {
    a[0].hypot(a[1])
}
fn unit(a: Point) -> Point {
    let length = hypot(a);
    scale(a, 1.0 / if length == 0.0 { 1.0 } else { length })
}

/// The lifts' sizes, in metres; `model_cable_height` is the cable's height in the models' own units.
#[derive(Clone, Copy, Debug, PartialEq)]
struct LiftSizes {
    cable_height: f64,
    cable_gap: f64,
    pylon_spacing: f64,
    chair_spacing: f64,
    middle_gap: f64,
    model_cable_height: f64,
    /// The cable follows the ground from pylon to pylon (LiftStyle).
    follow_ground: bool,
    /// A lift nobody is on runs this many times its speed.
    idle_rate: f64,
    /// Metres a cartoon unit, for the sizes of lifts on the ground.
    px_m: f64,
    /// The pylons a set number of metres apart (LiftStyle::pylon_m): sizes are real ones, so the
    /// chairs are as far apart as the lift's capacity has them.
    metric: bool,
}

impl LiftSizes {
    /// look.json's lift, its cartoon sizes `px_m` metres each, as `style` has it.
    fn of(px_m: f64, style: LiftStyle) -> LiftSizes {
        let l = &look().lift3d;
        LiftSizes {
            cable_height: l.cable_height * px_m,
            cable_gap: l.cable_gap * px_m,
            pylon_spacing: style.pylon_m.unwrap_or(l.pylon_spacing * px_m),
            chair_spacing: l.chair_spacing * px_m,
            middle_gap: l.middle_gap * px_m,
            model_cable_height: l.cable_height,
            follow_ground: style.follow_ground,
            idle_rate: style.idle_rate.unwrap_or(QUICK_CHAIR_RATE),
            px_m,
            metric: style.pylon_m.is_some(),
        }
    }

    /// How high a kind's cable runs above the ground: a rope tow's at the hand of someone standing on
    /// the snow, a magic carpet's belt just over it.
    fn height(&self, kind: LiftKind) -> f64 {
        match kind {
            LiftKind::Ropetow => ROPE_TOW_HEIGHT * self.px_m,
            LiftKind::Carpet => CARPET_HEIGHT * self.px_m,
            LiftKind::Funicular => RAIL_HEIGHT * self.px_m,
            LiftKind::Tram => self.cable_height * TRAM_HEIGHT,
            _ => self.cable_height,
        }
    }

    /// How far each side of the middle a lift's two lines run: a magic carpet is one belt, and six-
    /// and eight-seat chairs (and a mixed lift's) need wider apart ones (WIDE_GAP).
    fn gap(&self, kind: LiftKind, variant: u8) -> f64 {
        match kind {
            LiftKind::Ropetow => ROPE_TOW_GAP * self.px_m,
            LiftKind::Carpet => 0.0,
            LiftKind::Funicular => PASSING_GAP * self.px_m,
            LiftKind::Tram => self.cable_gap * TRAM_GAP,
            _ if wide(kind, variant) => self.cable_gap * WIDE_GAP,
            _ => self.cable_gap,
        }
    }

    /// How far apart a kind's pylons stand: a rope tow's posts closer, a magic carpet's belt in pieces
    /// CARPET_PIECE long, a funicular's track in TRACK_PIECE ones (a tramway's towers are where its
    /// ropes need them: tram_knots). In metres (LiftStyle::pylon_m, a chairlift's), a gondola's further apart
    /// and a drag lift's closer, as they are.
    fn spacing(&self, kind: LiftKind) -> f64 {
        let real = |factor: f64| if self.metric { self.pylon_spacing * factor } else { self.pylon_spacing };
        match kind {
            LiftKind::Ropetow => self.pylon_spacing / 2.0,
            LiftKind::Carpet => CARPET_PIECE * self.px_m,
            LiftKind::Funicular => TRACK_PIECE * self.px_m,
            LiftKind::Gondola | LiftKind::Tram => real(1.6),
            LiftKind::Tbar | LiftKind::Jbar | LiftKind::Platter => real(0.55),
            LiftKind::Chair => self.pylon_spacing,
        }
    }
}

/// How much wider apart the two lines of a wide lift are (six- and eight-seat chairs, a mixed lift).
pub const WIDE_GAP: f64 = 1.95;

/// Which of its kind's carriers, pylons and stations a lift has (the models' kits list them in this
/// order), from what the map says of it. 0, a kind's first, is what a lift the map says nothing of
/// gets, and every lift on a map with only the first three kinds.
///
/// Chairs: 0 four seats with a bubble, 1 two seats, 2 three, 3 four, 4 six, 5 six with a bubble,
/// 6 eight, 7 eight with a bubble. Gondolas: 0 eight places, 1 four to six, 2 ten to twelve, 3 fifteen
/// or more, 4 a mixed lift (cabins among six-seat chairs). Funiculars: 0 two cars passing in the
/// middle, 1 a railway's train. Magic carpets: 0 in the open, 1 under a gallery (the map's tunnel).
/// The other kinds have one.
pub fn variant_of(kind: LiftKind, facts: Option<&LiftFacts>) -> u8 {
    let Some(facts) = facts else { return 0 };
    let bubble = u8::from(facts.bubble);
    match (kind, facts.lift_type.as_deref(), facts.seats) {
        (LiftKind::Gondola, Some("mixed_lift"), _) => 4,
        (LiftKind::Funicular, Some("railway"), _) => 1,
        (LiftKind::Carpet, _, _) => u8::from(facts.tunnel),
        (LiftKind::Gondola, _, Some(n)) if n <= 6 => 1,
        (LiftKind::Gondola, _, Some(9..=12)) => 2,
        (LiftKind::Gondola, _, Some(n)) if n >= 13 => 3,
        (LiftKind::Chair, _, Some(1 | 2)) => 1,
        (LiftKind::Chair, _, Some(3)) => 2,
        (LiftKind::Chair, _, Some(4)) => {
            if facts.bubble {
                0
            } else {
                3
            }
        }
        (LiftKind::Chair, _, Some(5 | 6)) => 4 + bubble,
        (LiftKind::Chair, _, Some(n)) if n >= 7 => 6 + bubble,
        _ => 0,
    }
}

/// Whether a lift's two lines run WIDE_GAP apart.
pub fn wide(kind: LiftKind, variant: u8) -> bool {
    matches!((kind, variant), (LiftKind::Chair, 4..=7) | (LiftKind::Gondola, 4))
}

/// A mixed lift's chair among its cabins: every MIXED_CABIN_EVERY-th place is a cabin.
const MIXED_CHAIR: u8 = 4;
const MIXED_CABIN_EVERY: usize = 4;

/// A rope tow's rope above the snow, in cartoon units: where the standing rider's hand is
/// (models/lift.rs: a hip 12 units up and the hand a little below it, at the rider's scale).
pub const ROPE_TOW_HEIGHT: f64 = 7.0;
/// Its rope's two lines, out and back, each this far from the middle.
pub const ROPE_TOW_GAP: f64 = 2.5;
/// A magic carpet's belt above the snow, and the length of each of its pieces (its pylons), in cartoon units.
pub const CARPET_HEIGHT: f64 = 0.8;
pub const CARPET_PIECE: f64 = 12.0;
/// How far apart the ribs across a magic carpet's belt are, in cartoon units: they move with it.
pub const CARPET_RIB: f64 = 3.0;
/// A funicular's rails above the ground, and the length of each piece of its track (its pylons), in cartoon units.
pub const RAIL_HEIGHT: f64 = 1.2;
pub const TRACK_PIECE: f64 = 16.0;
/// How far each side of the middle its two cars run where they pass, in cartoon units.
pub const PASSING_GAP: f64 = 6.0;
/// How much wider apart than cable_gap an aerial tramway's ropes are, each side of the middle: its cabins are wide.
pub const TRAM_GAP: f64 = 1.8;
/// Its ropes this many times cable_height over its stations: its cabins hang long.
pub const TRAM_HEIGHT: f64 = 1.5;

/// How the lifts are rigged, where it isn't a day's: a resort seen on its own (liftradar), with its
/// lifts at their real size. The default is a day's.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LiftStyle {
    /// The cable runs cable_height above the ground at every pylon, straight between them (never
    /// closer to the ground than half that), instead of straight from station to station and only
    /// lifted where the ground would meet it.
    pub follow_ground: bool,
    /// The pylons this far apart, in metres, instead of look.json's spacing in cartoon units.
    pub pylon_m: Option<f64>,
    /// A lift nobody is on runs this many times its speed (1: as fast as it really goes), instead of QUICK_CHAIR_RATE.
    pub idle_rate: Option<f64>,
    /// Every kind of lift as itself, as the realistic map has them; otherwise only the first three
    /// (LiftKind::in_three_kinds), as the cartoon and fantasy maps.
    pub all_kinds: bool,
}

/// A station: at a lift's end, or a middle one two lifts share (tipped to the slope between them).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Station {
    pub at: Vec3,
    pub yaw: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pitch: Option<f64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub middle: bool,
    pub kind: LiftKind,
    /// Which of its kind's (variant_of).
    #[serde(default, skip_serializing_if = "is_first")]
    pub variant: u8,
    /// Of a lift ridden that day: the wide view frames it. The resort's other lifts it doesn't.
    #[serde(skip)]
    pub ridden: bool,
    /// Its lift's status, painting its canopy: STATION_UNKNOWN, STATION_OPEN, STATION_CLOSED or STATION_PREPARATION.
    #[serde(default, skip_serializing_if = "is_first")]
    pub status: u8,
}

/// A station's status (Station::status): its lift's not known, running, not, or in preparation (it may run
/// soon, or already: green, pulsing).
pub const STATION_UNKNOWN: u8 = 0;
pub const STATION_OPEN: u8 = 1;
pub const STATION_CLOSED: u8 = 2;
pub const STATION_PREPARATION: u8 = 3;

/// A station's status from its lifts' (one at an end, two in a middle station), each `(open, preparation)`
/// (Line::open, Line::preparation): open where any runs, in preparation where none does but one is in
/// preparation, closed where all are known closed, else not known.
fn station_status(lines: &[(Option<bool>, bool)]) -> u8 {
    if lines.contains(&(Some(true), false)) {
        STATION_OPEN
    } else if lines.iter().any(|&(_, preparation)| preparation) {
        STATION_PREPARATION
    } else if !lines.is_empty() && lines.iter().all(|&(open, _)| open == Some(false)) {
        STATION_CLOSED
    } else {
        STATION_UNKNOWN
    }
}

/// A model standing on its own on a resort's land: where a lift goes on past its edge (LIFT_EXIT),
/// or a piste's tunnel's way in or out (TUNNEL_PORTAL), facing (+z) the way it says.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Mark {
    pub at: Vec3,
    pub yaw: f64,
    pub model: &'static str,
}

/// The models of the marks.
pub const LIFT_EXIT: &str = "realLiftExit";
pub const TUNNEL_PORTAL: &str = "realTunnelPortal";

/// A pylon between the stations, as tall as the cable is above the ground there; `side` is half the
/// way to a cable.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Pylon {
    pub foot: Vec3,
    pub top: Vec3,
    pub side: Vec3,
    pub yaw: f64,
    /// Tipped up the slope: a magic carpet's piece of belt, lying on the snow. Upright for the others.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub pitch: f64,
    pub kind: LiftKind,
    #[serde(default, skip_serializing_if = "is_first")]
    pub variant: u8,
}

fn is_first(v: &u8) -> bool {
    *v == 0
}

fn is_zero(x: &f64) -> bool {
    *x == 0.0
}

/// A chair to draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chair {
    pub at: Vec3,
    pub yaw: f64,
    pub pitch: f64,
    pub occupied: bool,
    pub kind: LiftKind,
    /// Which of its kind's carriers (variant_of).
    pub variant: u8,
    /// How much further down a T-bar reaches, in model units, to where the snow is.
    pub stretch: Option<f64>,
}

/// Floats a chair packs into.
pub const CHAIR_FLOATS: usize = 9;

impl Chair {
    /// As the web and the lifts fixtures have it: `x, y, z, yaw, pitch, occupied, kind (LiftKind as
    /// u8), stretch (NaN for none)`.
    pub fn packed(&self) -> [f64; CHAIR_FLOATS] {
        let [x, y, z] = self.at;
        let kind = f64::from(self.kind as u8);
        [x, y, z, self.yaw, self.pitch, f64::from(u8::from(self.occupied)), kind, self.stretch.unwrap_or(f64::NAN), f64::from(self.variant)]
    }
}

/// Where a rider is: on which lift (None for none) and how far up it, 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiderAt {
    pub lift: Option<usize>,
    pub f: f64,
}

struct Ride {
    lift: usize,
    person: usize,
    from: usize,
    to: usize,
    start: f64,
    end: f64,
    bottom: Point,
    top: Point,
    matched: Option<RecognisedLift>,
}

struct Line {
    group: Vec<usize>,
    kind: LiftKind,
    /// Which of its kind's (variant_of): 0 until the lifts are built in a world with every kind.
    variant: u8,
    axis: Point,
    bottom: Point,
    top: Point,
    middle_bottom: bool,
    middle_top: bool,
    usual_bottom: Point,
    usual_top: Point,
    /// The lift's own stations on the map, bottom first, when it is on the map.
    map: Option<[Point; 2]>,
    /// What the map says it is, when it is on the map.
    facts: Option<LiftFacts>,
    /// The map's whole line, bottom first, where it bends (a funicular's track): empty for a straight one.
    path: Vec<Point>,
    /// Under the ground (LiftStyle::all_kinds only): only its stations are drawn, and a dashed line between them.
    tunnel: bool,
    /// Which of meta.resort_lifts it is, for one of the resort's lifts nobody rode (standing_lines).
    resort: Option<usize>,
    /// Running or not, as that lift's resort says (ResortLift::open); none where it doesn't say.
    open: Option<bool>,
    /// Open only as in preparation (ResortLift::preparation).
    preparation: bool,
}

/// A line that bends, in local units: its points, and how far along it each is, 0 to 1.
struct Path {
    points: Vec<Point>,
    at: Vec<f64>,
    /// Its length, in local units.
    length: f64,
}

impl Path {
    /// None for fewer than three points, or no length.
    fn of(points: &[Point]) -> Option<Path> {
        if points.len() < 3 {
            return None;
        }
        let mut at = vec![0.0];
        for w in points.windows(2) {
            at.push(at[at.len() - 1] + hypot(sub(w[1], w[0])));
        }
        let length = at[at.len() - 1];
        if length <= 0.0 {
            return None;
        }
        Some(Path { points: points.to_vec(), at: at.into_iter().map(|a| a / length).collect(), length })
    }

    /// The point f along it, and which way it goes there (a unit).
    fn point(&self, f: f64) -> (Point, Point) {
        let k = self.at.partition_point(|&a| a <= f).clamp(1, self.points.len() - 1);
        let (a, b) = (self.points[k - 1], self.points[k]);
        let span = self.at[k] - self.at[k - 1];
        let t = if span > 0.0 { ((f - self.at[k - 1]) / span).clamp(0.0, 1.0) } else { 0.0 };
        (add(a, scale(sub(b, a), t)), unit(sub(b, a)))
    }

    /// How far along it, 0 to 1, the point on it nearest p is.
    fn f_of(&self, p: Point) -> f64 {
        let mut best = (f64::INFINITY, 0.0);
        for k in 1..self.points.len() {
            let (a, b) = (self.points[k - 1], self.points[k]);
            let ab = sub(b, a);
            let t = (dot(sub(p, a), ab) / dot(ab, ab).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
            let d = hypot(sub(p, add(a, scale(ab, t))));
            if d < best.0 {
                best = (d, self.at[k - 1] + (self.at[k] - self.at[k - 1]) * t);
            }
        }
        best.1
    }
}

struct Lift {
    kind: LiftKind,
    variant: u8,
    length: f64,
    speed: f64,
    yaw: f64,
    bottom: Point,
    top: Point,
    /// From bottom to top, not a unit.
    axis: Point,
    normal: Point,
    loop_length: f64,
    chair_gap: f64,
    hb: f64,
    ht: f64,
    /// Spans between its stations, pylons at each end of one.
    spans: usize,
    /// Its track, where it bends (Line::path).
    path: Option<Path>,
    /// Its cable's [f, height] at its stations and pylons, bottom first: an aerial tramway's ropes
    /// (tram_knots), or a chairlift's or gondola's following the ground (hung_knots). Empty for the others.
    knots: Vec<[f64; 2]>,
    /// How far its cable runs while a shuttle's cars wait at each end.
    wait: f64,
    tunnel: bool,
    /// Known not to run (Line::open): its cable stands still, unless someone rides it.
    stopped: bool,
    /// In preparation (Line::preparation): its cable edges back and forth, as on a trial run, unless someone rides it.
    trial: bool,
}

impl Lift {
    /// How fast its cable runs with nobody on it: calmly at its speed, or not at all where it's known not to run.
    fn idle_speed(&self, sizes: &LiftSizes) -> f64 {
        if self.stopped { 0.0 } else { self.speed * sizes.idle_rate }
    }

    /// As idle_speed, `clock` real seconds in, for the lift `index`: one in preparation goes forward, stops,
    /// and comes back as far, as on a trial run (at its idle speed at most, a sine's cube: pausing at each end).
    fn idle_speed_at(&self, sizes: &LiftSizes, index: usize, clock: f64) -> f64 {
        let speed = self.idle_speed(sizes);
        if !self.trial {
            return speed;
        }
        speed * (clock * 2.0 * PI / TRIAL_PERIOD_S + index as f64 * TRIAL_PHASE).sin().powi(3)
    }

    /// How far its cable has run at first: a shuttle in preparation's cars out of the stations by twice as far
    /// as its to and fro goes either way, so it's seen (a car waits in a station from 0 back); else 0.
    fn trial_start(&self, sizes: &LiftSizes) -> f64 {
        if !(self.trial && self.kind.shuttles()) {
            return 0.0;
        }
        // The sine's cube over half a turn: 4/3 a radian, TRIAL_PERIOD_S / 2π seconds a radian.
        let reach = self.idle_speed(sizes) * 4.0 / 3.0 * TRIAL_PERIOD_S / (2.0 * PI);
        (2.0 * reach).min(self.length / 2.0)
    }

    /// The point under its line f of the way up.
    fn point(&self, f: f64) -> Point {
        match &self.path {
            Some(path) => path.point(f).0,
            None => add(self.bottom, scale(sub(self.top, self.bottom), f)),
        }
    }

    /// Its normal at f: to the right of the way up.
    fn normal_at(&self, f: f64) -> Point {
        match &self.path {
            Some(path) => {
                let ahead = path.point(f).1;
                [-ahead[1], ahead[0]]
            }
            None => self.normal,
        }
    }

    /// Its yaw at f, up the line.
    fn yaw_at(&self, f: f64) -> f64 {
        match &self.path {
            Some(path) => {
                let ahead = path.point(f).1;
                ahead[0].atan2(ahead[1])
            }
            None => self.yaw,
        }
    }

    /// How far up it, 0 to 1, a point beside it is.
    fn f_of(&self, p: Point) -> f64 {
        match &self.path {
            Some(path) => path.f_of(p),
            None => (dot(sub(p, self.bottom), self.axis) / dot(self.axis, self.axis)).min(1.0),
        }
    }

    /// Where a shuttle's first car is, 0 to 1 up its line, when its cable has run `run`: waiting at
    /// the bottom, going up, waiting at the top, coming down. Its second is as far down as this one is up.
    fn shuttle_f(&self, run: f64) -> f64 {
        let (length, wait) = (self.length, self.wait);
        let p = wrap(run + wait, self.loop_length);
        if p < wait {
            0.0
        } else if p < wait + length {
            (p - wait) / length
        } else if p < 2.0 * wait + length {
            1.0
        } else {
            1.0 - (p - 2.0 * wait - length) / length
        }
    }

    /// Which way, and how far, from its line a shuttle's car `car` (0 the first) runs at f, as `at`'s
    /// `way`: a tramway's on its own rope, a funicular's out to its side of the passing loop, a train on the line.
    fn car_way(&self, f: f64, car: usize) -> f64 {
        let side = if car == 0 { 1.0 } else { -1.0 };
        match self.kind {
            LiftKind::Funicular if self.variant == 1 => 0.0,
            LiftKind::Funicular => side * passing(f),
            _ => side,
        }
    }

    /// How many cars a shuttle has: a tramway and a funicular two, a railway one; none in a tunnel.
    fn cars(&self) -> usize {
        match (self.tunnel, self.kind, self.variant) {
            (true, _, _) => 0,
            (_, LiftKind::Funicular, 1) => 1,
            _ => 2,
        }
    }
}

/// How far out to its side of a funicular's passing loop a car is at f: 1 in the loop, 0 on the single track.
fn passing(f: f64) -> f64 {
    let d = (f - 0.5).abs();
    let t = ((PASSING_HALF + PASSING_EASE - d) / PASSING_EASE).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A chair on a lift's loop: where round it, 0 to 1, when the cable hasn't run.
struct ChairSlot {
    lift: usize,
    round: f64,
    /// What it is: its lift's kind and variant, or a mixed lift's chair.
    kind: LiftKind,
    variant: u8,
}

/// A kind of lift there is, and how many chairs its lifts have.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KindChairs {
    pub kind: LiftKind,
    pub variant: u8,
    pub chairs: usize,
}

struct Cable {
    run: f64,
    velocity: f64,
    rider: Option<usize>,
    slot: f64,
    error: f64,
}

/// The day's lifts, and the state of their cables.
pub struct Lifts {
    sizes: LiftSizes,
    ground: HeightGrid,
    land: Land,
    centre: Point,
    ground_scale: f64,
    sample_s: f64,
    people: usize,
    rides: Vec<Ride>,
    lifts: Vec<Lift>,
    progress: Vec<Vec<f64>>,
    chairs: Vec<ChairSlot>,
    cables: Vec<Cable>,
    /// Real seconds the chairs have been placed for (place_chairs' dt), for the lifts in preparation's to and fro.
    clock: f64,
    /// Every station, middle ones first.
    pub stations: Vec<Station>,
    pub pylons: Vec<Pylon>,
    /// The cables, as the scene draws them: two points a piece, `x, y, z, 0` each; and a resort's
    /// pistes' tunnels, dashed over the land.
    pub cable_segments: Vec<f32>,
    /// Whose each piece of cable_segments is: its lift's index in meta.resort_lifts, for one of the resort's
    /// lifts nobody rode; none for a lift ridden, or a piste's tunnel.
    pub cable_lifts: Vec<Option<usize>>,
    /// A resort's (LiftStyle::follow_ground) marks: its lifts' ways off the land, its pistes' tunnels' portals.
    pub marks: Vec<Mark>,
    /// A resort's pistes as the snow shows them, when some go through tunnels (tunnels::open_pistes):
    /// paint these instead of the day's.
    pub open_pistes: Option<Vec<Piste>>,
}

impl Lifts {
    /// The lifts ridden that day. Rides whose cables run side by side in the same direction are one
    /// lift ridden several times, so they are joined: the lift spans everything its rides covered.
    /// Each lift is a cable loop (up on one side, down on the other) hanging cable_height above the
    /// stations and never dipping below it over the ground in between, with pylons and chairs that go
    /// all the way round, over the bullwheels. A lift ending where the next one starts shares a middle
    /// station with it, `middle_gap` long. A lift running off the land is cut at its edge, as the land is. Ride times are in replay seconds (since `day_start`). `s`
    /// are the plan's samples, `ground` the land, `centre` the plan's; the sizes are look.json's
    /// `lift3d`, `px_m` metres a cartoon unit (look::cartoon_unit).
    #[allow(clippy::too_many_arguments)]
    pub fn build(
        meta: &DayMeta,
        s: &[f32],
        altitude: &[f32],
        centre: Point,
        ground_scale: f64,
        ground: HeightGrid,
        day_start: f64,
        px_m: f64,
        people: usize,
    ) -> Lifts {
        Lifts::build_styled(meta, s, altitude, centre, ground_scale, ground, day_start, px_m, people, LiftStyle::default())
    }

    /// As `build`, rigged as `style` says.
    #[allow(clippy::too_many_arguments)]
    pub fn build_styled(
        meta: &DayMeta,
        s: &[f32],
        altitude: &[f32],
        centre: Point,
        ground_scale: f64,
        ground: HeightGrid,
        day_start: f64,
        px_m: f64,
        people: usize,
        style: LiftStyle,
    ) -> Lifts {
        let sizes = LiftSizes::of(px_m, style);
        let sample_s = f64::from(meta.sample_s);
        let mut rides = find_rides(meta, s, altitude, sample_s, day_start);
        let groups = group_rides(&rides, altitude, ground_scale);
        let mut lines: Vec<Line> = groups.into_iter().map(|group| fit_line(&rides, group)).collect();
        let land = Land::of(&ground, centre, ground_scale);
        let standing = standing_lines(meta, &lines, &land, centre, ground_scale);
        lines.extend(standing);
        if style.all_kinds {
            for line in &mut lines {
                line.variant = variant_of(line.kind, line.facts.as_ref());
                // A magic carpet "in a tunnel" is under a gallery, on the snow, so it is drawn.
                line.tunnel = line.kind != LiftKind::Carpet && line.facts.as_ref().is_some_and(|f| f.tunnel);
            }
        } else {
            lines.retain_mut(|line| match line.kind.in_three_kinds(!line.group.is_empty()) {
                Some(kind) => {
                    line.kind = kind;
                    true
                }
                None => false,
            });
        }
        let place = Place { ground: &ground, sizes: &sizes, centre, ground_scale, land };
        let mut stations = place_middle_stations(&mut lines, &place);
        let Rigging { lifts, mut pylons, chairs, mut segments, mut cable_lifts } = rig_lifts(&lines, &mut rides, &place, &mut stations);
        // Cut at the land's edge, as the land is: what stands off it is not drawn (nor framed), but a
        // resort's lift says where it goes on, and its pistes' tunnels show where they go under.
        let (mut marks, mut open_pistes) = (Vec::new(), None);
        if style.follow_ground {
            marks.extend(lifts.iter().filter_map(|lift| exit(lift, &place)));
            if let Some(pistes) = &meta.pistes {
                let found = tunnels::tunnels(pistes, &ground, ground_scale);
                // Two pistes through one tunnel show it once.
                let mut shown: Vec<[Point; 2]> = Vec::new();
                for tunnel in &found {
                    let ends = [tunnel.line[0], tunnel.line[tunnel.line.len() - 1]];
                    let near = |a: Point, b: Point| hypot(sub(a, b)) * ground_scale < SAME_TUNNEL_M;
                    if shown.iter().any(|s| ends.iter().all(|&e| near(e, s[0]) || near(e, s[1]))) {
                        continue;
                    }
                    shown.push(ends);
                    marks.extend(portals(&tunnel.line, &place));
                    dash_line(&tunnel.line, &place, &mut segments);
                }
                open_pistes = (!found.is_empty()).then(|| tunnels::open_pistes(pistes, &found));
            }
        }
        // The pistes' tunnels, after the lifts' cables: nobody's.
        cable_lifts.resize(segments.len() / 8, None);
        marks.retain(|m| land.holds(m.at));
        stations.retain(|st| land.holds(st.at));
        pylons.retain(|p| land.holds(p.foot));
        let progress = progress_of(&rides, &lifts, s);
        let cables = lifts
            .iter()
            .enumerate()
            .map(|(i, l)| Cable {
                run: l.trial_start(&sizes),
                velocity: l.idle_speed_at(&sizes, i, 0.0),
                rider: None,
                slot: 0.0,
                error: 0.0,
            })
            .collect();
        Lifts {
            sizes,
            ground,
            land,
            centre,
            ground_scale,
            sample_s,
            people,
            rides,
            lifts,
            progress,
            chairs,
            cables,
            clock: 0.0,
            stations,
            pylons,
            cable_segments: segments,
            cable_lifts,
            marks,
            open_pistes,
        }
    }

    /// The lift you are riding at replay time t, and how far up it you are, between samples too.
    pub fn rider_at(&self, t: f64, person: usize) -> RiderAt {
        let Some(index) = self.rides.iter().position(|r| r.person == person && r.start <= t && t < r.end) else {
            return RiderAt { lift: None, f: 0.0 };
        };
        let along = &self.progress[index];
        let now = ((t - self.rides[index].start) / self.sample_s).min((along.len() - 1) as f64);
        let k = now.floor() as usize;
        let next = along[(k + 1).min(along.len() - 1)];
        RiderAt { lift: Some(self.rides[index].lift), f: along[k] + (next - along[k]) * (now - k as f64) }
    }

    /// Where you are on a lift at replay time t, and which way it goes ([sin, cos] of its yaw), if you're on one.
    pub fn rider_place(&self, t: f64, person: usize) -> Option<(Vec3, [f64; 2])> {
        let rider = self.rider_at(t, person);
        let lift = &self.lifts[rider.lift?];
        let way = if lift.kind.shuttles() { lift.car_way(rider.f, 0) } else { 1.0 };
        let yaw = lift.yaw_at(rider.f);
        Some((self.at(lift, rider.f, way), [yaw.sin(), yaw.cos()]))
    }

    fn at(&self, lift: &Lift, f: f64, way: f64) -> Vec3 {
        at(&self.ground, &self.sizes, self.centre, self.ground_scale, lift, f, way)
    }

    /// Where round its loop a chair `distance` from the bottom bullwheel is: up one cable, round the top
    /// bullwheel, down the other, round the bottom one; its yaw, and how far along the lift (0 to 1).
    fn around(&self, lift: &Lift, distance: f64) -> (Vec3, f64, f64) {
        let gap = self.sizes.gap(lift.kind, lift.variant);
        let wheel_length = PI * gap;
        let length = lift.length;
        let on_wheel = |f: f64, angle: f64| {
            let (a, b) = (self.at(lift, f, 1.0), self.at(lift, f, -1.0));
            let (out_x, out_z) = ((a[0] - b[0]) / 2.0, (a[2] - b[2]) / 2.0);
            let (ahead_x, ahead_z) = (lift.yaw.sin() * gap, lift.yaw.cos() * gap);
            let (c, s) = (angle.cos(), angle.sin());
            (
                [(a[0] + b[0]) / 2.0 + out_x * c + ahead_x * s, a[1], (a[2] + b[2]) / 2.0 + out_z * c + ahead_z * s],
                (ahead_x * c - out_x * s).atan2(ahead_z * c - out_z * s),
                f,
            )
        };
        let d = wrap(distance, lift.loop_length);
        if d < length {
            return (self.at(lift, d / length, 1.0), lift.yaw, d / length);
        }
        if d < length + wheel_length {
            return on_wheel(1.0, (d - length) / gap);
        }
        if d < 2.0 * length + wheel_length {
            let f = 1.0 - (d - length - wheel_length) / length;
            return (self.at(lift, f, -1.0), lift.yaw + PI, f);
        }
        on_wheel(0.0, PI + (d - 2.0 * length - wheel_length) / gap)
    }

    /// How far the cable hangs above the ground at f, beyond cable_height: where a T-bar reaches down further.
    fn slack(&self, lift: &Lift, f: f64) -> f64 {
        let (p, h) = cable_line(&self.ground, &self.sizes, lift, f);
        (h - self.ground.at(p[0], p[1]) - self.sizes.height(lift.kind)).max(0.0)
    }

    /// How far each lift's cable has run. A lift normally idles at a calm pace, whatever the replay
    /// speed, so its chairs never strobe; while you ride it the whole cable goes at your speed, with you
    /// on one of its chairs: you can't overtake chairs on your own cable.
    fn move_cable(&mut self, index: usize, dt: f64, riders: &[(RiderAt, usize)], watched: usize) {
        let Lift { length, chair_gap, .. } = self.lifts[index];
        let idle = self.lifts[index].idle_speed_at(&self.sizes, index, self.clock);
        let cable = &mut self.cables[index];
        let on: Vec<&(RiderAt, usize)> = riders.iter().filter(|(r, _)| r.lift == Some(index)).collect();
        let rider = on.iter().find(|(_, person)| *person == watched).or(on.first());
        let before = cable.run;
        if let Some((at, person)) = rider {
            let yours = at.f * length;
            if cable.rider != Some(*person) {
                cable.rider = Some(*person);
                cable.slot = js_round((cable.run - yours) / chair_gap) * chair_gap; // the nearest chair
                cable.error = cable.run - yours - cable.slot;
            }
            cable.error *= (-dt / QUICK_LIFT_JOIN_S).exp();
            cable.run = yours + cable.slot + cable.error;
            if dt > 0.0 {
                cable.velocity = (cable.run - before) / dt;
            }
        } else {
            cable.rider = None;
            cable.velocity += (idle - cable.velocity) * (1.0 - (-dt / QUICK_LIFT_RELEASE_S).exp());
            cable.run += cable.velocity * dt;
        }
    }

    /// The chairs at replay time t, `dt` real seconds after the last frame. They are all empty, except
    /// yours while you are going up (when `skied`).
    pub fn place_chairs(&mut self, t: f64, watched: usize, sway_time: f64, skied: bool, dt: f64) -> Vec<Chair> {
        let sway = |f: f64, phase: f64| (0.04 + 0.2 * (1.0 - (f.min(1.0 - f) / 0.06).min(1.0))) * (sway_time * 2.2 + phase).sin();
        let riders: Vec<(RiderAt, usize)> = if skied {
            (0..self.people).map(|person| (self.rider_at(t, person), person)).filter(|(r, _)| r.lift.is_some()).collect()
        } else {
            Vec::new()
        };
        self.clock += dt.max(0.0);
        for index in 0..self.lifts.len() {
            self.move_cable(index, dt, &riders, watched);
        }
        let mut out = Vec::new();
        for (i, &ChairSlot { lift: lift_index, round: start, kind, variant }) in self.chairs.iter().enumerate() {
            let lift = &self.lifts[lift_index];
            let Cable { run, rider, .. } = self.cables[lift_index];
            if lift.kind.shuttles() {
                // A shuttle's cars: you, unseen, in its first, which your ride moves; the other comes the other way.
                let car = usize::from(start > 0.0);
                let up = lift.shuttle_f(run);
                let f = if car == 0 { up } else { 1.0 - up };
                out.push(self.car(lift, f, car, i as f64 * 1.7, &sway, car == 0 && rider.is_some()));
                continue;
            }
            if lift.kind == LiftKind::Carpet {
                // A rib across the belt, going up with it; back under it, unseen.
                let d = wrap(start * lift.loop_length + run, lift.loop_length);
                if d < lift.length {
                    let f = d / lift.length;
                    let at = self.at(lift, f, 0.0);
                    out.push(Chair { at, yaw: lift.yaw, pitch: self.slope(lift, f), occupied: false, kind, variant, stretch: None });
                }
                continue;
            }
            // Your chair takes the place of the empty one nearest to it. Anyone else on a lift that runs
            // at someone else's speed clears a little more room, not to be seen passing chairs.
            let distance = start * lift.loop_length + run;
            let taken = riders.iter().any(|(at, person)| {
                let from_you = wrap(distance - at.f * lift.length, lift.loop_length);
                let room = if Some(*person) == rider || rider.is_none() { 0.5 } else { 1.5 };
                at.lift == Some(lift_index) && from_you.min(lift.loop_length - from_you) < self.sizes.chair_spacing * room
            });
            if taken {
                continue;
            }
            let (at, yaw, f) = self.around(lift, distance);
            out.push(Chair { at, yaw, pitch: sway(f, i as f64 * 1.7), occupied: false, kind, variant, stretch: None });
        }
        let model_unit = self.sizes.cable_height / self.sizes.model_cable_height; // metres per model unit
        for (at, _) in &riders {
            let lift = &self.lifts[at.lift.expect("riders are on a lift")];
            if lift.kind.shuttles() || lift.tunnel {
                continue; // in a car, or under the ground: not seen
            }
            // On a T-bar you stand on the snow: its strap pays out however high the cable hangs.
            let stretch = lift.kind.drags().then(|| self.slack(lift, at.f) / model_unit);
            out.push(Chair {
                at: self.at(lift, at.f, 1.0),
                yaw: lift.yaw,
                pitch: sway(at.f, 0.0),
                occupied: true,
                kind: lift.kind,
                variant: lift.variant,
                stretch,
            });
        }
        out.retain(|chair| self.land.holds(chair.at));
        out
    }

    /// A shuttle's car `car` at f: hanging still from its rope but for a swing as it leaves and
    /// nears a station, or on its track, tipped as steep as it is.
    fn car(&self, lift: &Lift, f: f64, car: usize, phase: f64, sway: &dyn Fn(f64, f64) -> f64, occupied: bool) -> Chair {
        let at = self.at(lift, f, lift.car_way(f, car));
        let pitch = if lift.kind == LiftKind::Funicular { self.slope(lift, f) } else { 0.4 * sway(f, phase) };
        Chair { at, yaw: lift.yaw_at(f), pitch, occupied, kind: lift.kind, variant: lift.variant, stretch: None }
    }

    /// How steep a lift on the ground is at f, as a pitch up it.
    fn slope(&self, lift: &Lift, f: f64) -> f64 {
        let step = (2.0 * self.sizes.px_m / lift.length).min(0.01);
        let height = |f: f64| cable_line(&self.ground, &self.sizes, lift, f.clamp(0.0, 1.0)).1;
        let (f0, f1) = ((f - step).max(0.0), (f + step).min(1.0));
        (height(f1) - height(f0)).atan2((f1 - f0) * lift.length)
    }

    /// Every lift's line, sampled, so trees can keep clear of it: a track that bends, at every piece.
    pub fn paths(&self) -> Vec<Vec3> {
        self.lifts
            .iter()
            .flat_map(|lift| {
                let pieces = if lift.path.is_some() { (LIFT_PIECES * 2).max(lift.spans) } else { LIFT_PIECES * 2 };
                (0..=pieces).map(move |k| self.at(lift, k as f64 / pieces as f64, 0.0))
            })
            .collect()
    }

    /// The kinds of lift there are, each variant on its own, in the order they first come, with how many chairs each has.
    pub fn kinds(&self) -> Vec<KindChairs> {
        let mut kinds: Vec<KindChairs> = Vec::new();
        let mut note = |kind: LiftKind, variant: u8, chairs: usize| match kinds.iter_mut().find(|k| k.kind == kind && k.variant == variant)
        {
            Some(entry) => entry.chairs += chairs,
            None => kinds.push(KindChairs { kind, variant, chairs }),
        };
        for lift in &self.lifts {
            note(lift.kind, lift.variant, 0);
        }
        for chair in &self.chairs {
            note(chair.kind, chair.variant, 1);
        }
        kinds
    }
}

/// The cable's line at f, 0 to 1 up the lift: a point under it, and its height, its kind's height
/// above the stations and never less above the ground. Following the ground (as a rope tow and a
/// magic carpet always do), that high at every pylon and straight between them, never less than half
/// that above it (a lift on the ground: never less than all of it).
fn cable_line(ground: &HeightGrid, sizes: &LiftSizes, lift: &Lift, f: f64) -> (Point, f64) {
    let on = |f: f64| lift.point(f);
    let p = on(f);
    let below = ground.at(p[0], p[1]);
    let height = sizes.height(lift.kind);
    if lift.knots.len() >= 2 {
        let sag = if lift.kind == LiftKind::Tram { TRAM_SAG } else { 0.0 };
        return (p, sagging(&lift.knots, f, lift.length, sag).max(below + height / 2.0));
    }
    let on_ground = lift.kind.on_ground();
    if !sizes.follow_ground && !on_ground {
        return (p, (lift.hb + (lift.ht - lift.hb) * f).max(below + height));
    }
    let spans = lift.spans as f64;
    let span = (f * spans).floor().clamp(0.0, spans - 1.0);
    let (f0, f1) = (span / spans, (span + 1.0) / spans);
    let knot = |f: f64| {
        let q = on(f);
        ground.at(q[0], q[1]) + height
    };
    let k = (f - f0) / (f1 - f0);
    (p, (knot(f0) + (knot(f1) - knot(f0)) * k).max(below + if on_ground { height } else { height / 2.0 }))
}

/// A rope's height at f between its knots ([f, height], the first at 0 and the last at 1): straight
/// from tower to tower, sagging `sag` of a span in the span's middle (an aerial tramway's TRAM_SAG).
fn sagging(knots: &[[f64; 2]], f: f64, length: f64, sag: f64) -> f64 {
    let k = knots.partition_point(|k| k[0] <= f).clamp(1, knots.len() - 1);
    let ([f0, h0], [f1, h1]) = (knots[k - 1], knots[k]);
    let t = if f1 > f0 { ((f - f0) / (f1 - f0)).clamp(0.0, 1.0) } else { 0.0 };
    h0 + (h1 - h0) * t - sag * (f1 - f0) * length * 4.0 * t * (1.0 - t)
}

/// Where an aerial tramway's towers stand, as its ropes' knots: one wherever they would come closer
/// than TRAM_CLEAR to the ground, at the closest place (never right by another), TRAM_TOWER tall.
fn tram_knots(lift: &Lift, place: &Place) -> Vec<[f64; 2]> {
    let height = place.sizes.cable_height;
    let ground = |f: f64| place.ground_at(lift.point(f));
    let mut knots = vec![[0.0, lift.hb], [1.0, lift.ht]];
    for _ in 0..TRAM_TOWERS {
        let worst = (1..TRAM_SAMPLES)
            .map(|k| k as f64 / TRAM_SAMPLES as f64)
            .filter(|f| knots.iter().all(|k| (k[0] - f).abs() * lift.length > height * 2.0))
            .map(|f| (f, ground(f) + height * TRAM_CLEAR - sagging(&knots, f, lift.length, TRAM_SAG)))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        let Some((f, short)) = worst else { break };
        if short <= 0.0 {
            break;
        }
        knots.insert(knots.partition_point(|k| k[0] < f), [f, ground(f) + height * TRAM_TOWER]);
    }
    knots
}

/// A chairlift or gondola whose cable follows the ground (LiftStyle::follow_ground), its chairs or
/// cabins hanging from it: a drag lift's reach down to the snow, and a tramway has its own towers.
fn hangs(lift: &Lift, sizes: &LiftSizes) -> bool {
    sizes.follow_ground && !lift.tunnel && !lift.kind.on_ground() && !lift.kind.drags() && lift.kind != LiftKind::Tram
}

/// Where a hanging lift's pylons stand, as its cable's knots: every spacing, cable_height tall, and
/// raised wherever a chair or cabin (carrier_reach) would come closer than HUNG_CLEAR to the land
/// under either line, straight from pylon to pylon, as over a ridge or a knoll: the two either side
/// of it alike (the one, beside a station), up to HUNG_TALLEST; a pylon is added only where they'd
/// have to stand taller. Not by the stations, whose cables come in as they are.
fn hung_knots(lift: &Lift, place: &Place) -> Vec<[f64; 2]> {
    let sizes = place.sizes;
    let height = sizes.height(lift.kind);
    let clear = (carrier_reach(lift.kind, lift.variant) + HUNG_CLEAR) * sizes.px_m;
    let gap = sizes.gap(lift.kind, lift.variant) / place.ground_scale;
    let under = |f: f64| place.ground_at(lift.point(f));
    // As high as the land under either line, or between them, is, and clear of it.
    let need = |f: f64| {
        let (p, n) = (lift.point(f), lift.normal_at(f));
        [-1.0, 0.0, 1.0].map(|w| place.ground_at(add(p, scale(n, w * gap)))).into_iter().fold(f64::NEG_INFINITY, f64::max) + clear
    };
    let spans = lift.spans as f64;
    let mut knots: Vec<[f64; 2]> = (0..=lift.spans).map(|k| k as f64 / spans).map(|f| [f, under(f) + height]).collect();
    let last = knots.len() - 1;
    knots[0][1] = lift.hb;
    knots[last][1] = lift.ht;
    let near = HUNG_NEAR * sizes.cable_height / lift.length;
    let count = (lift.length / HUNG_SAMPLE_M).ceil().max(2.0) as usize;
    let samples: Vec<(f64, f64)> =
        (1..count).map(|k| k as f64 / count as f64).filter(|f| f.min(1.0 - f) > near).map(|f| (f, need(f))).collect();
    for _ in 0..HUNG_EXTRA {
        let worst = samples.iter().map(|&(f, need)| (f, need - sagging(&knots, f, lift.length, 0.0))).max_by(|a, b| a.1.total_cmp(&b.1));
        let Some((f, short)) = worst else { break };
        if short <= 0.0 {
            break;
        }
        let k = knots.partition_point(|k| k[0] <= f);
        let ([f0, _], [f1, _]) = (knots[k - 1], knots[k]);
        let t = (f - f0) / (f1 - f0);
        let station = |i: usize| i == 0 || i == knots.len() - 1;
        // Both pylons up by what's short (the line between them rises as much everywhere), or the one beside a station by what it takes.
        let raise: Vec<(usize, f64)> = match (station(k - 1), station(k)) {
            (false, false) => vec![(k - 1, short), (k, short)],
            (true, false) => vec![(k, short / t)],
            (false, true) => vec![(k - 1, short / (1.0 - t))],
            (true, true) => Vec::new(),
        };
        let fits = |&(i, by): &(usize, f64)| knots[i][1] + by - under(knots[i][0]) <= HUNG_TALLEST * height;
        if !raise.is_empty() && raise.iter().all(fits) {
            for (i, by) in raise {
                knots[i][1] += by;
            }
        } else {
            knots.insert(k, [f, (under(f) + height).max(need(f))]);
        }
    }
    knots
}

/// A point on a cable: `way` 1 the one going up, -1 the one coming down, 0 between them.
fn at(ground: &HeightGrid, sizes: &LiftSizes, centre: Point, ground_scale: f64, lift: &Lift, f: f64, way: f64) -> Vec3 {
    let (p, h) = cable_line(ground, sizes, lift, f);
    let q = add(p, scale(lift.normal_at(f), way * sizes.gap(lift.kind, lift.variant) / ground_scale));
    [(q[0] - centre[0]) * ground_scale, h, (q[1] - centre[1]) * ground_scale]
}

/// Where a lift with one end off the land goes on past its edge: EXIT_IN_M inside it, on the line, on
/// the ground, facing the way out. None for a lift on the land, or off it at both ends.
fn exit(lift: &Lift, place: &Place) -> Option<Mark> {
    let on = |f: f64| place.land.holds(place.world(lift.point(f), 0.0));
    let (inside, outside) = match (on(0.0), on(1.0)) {
        (true, false) => (0.0, 1.0),
        (false, true) => (1.0, 0.0),
        _ => return None,
    };
    let (mut a, mut b) = (inside, outside);
    for _ in 0..40 {
        let m = (a + b) / 2.0;
        if on(m) { a = m } else { b = m }
    }
    let f = a + (inside - a).signum() * (EXIT_IN_M / lift.length).min((a - inside).abs());
    let p = lift.point(f);
    let out = if outside > inside { 0.0 } else { PI };
    Some(Mark { at: place.world(p, place.ground_at(p)), yaw: lift.yaw_at(f) + out, model: LIFT_EXIT })
}

/// A piste's tunnel's portals, from its line down the piste: the way in facing back up it, the way
/// out facing on down it, each on the ground, its opening on the piste's way.
fn portals(line: &[Point], place: &Place) -> [Mark; 2] {
    let way = |a: Point, b: Point| (b[0] - a[0]).atan2(b[1] - a[1]);
    let (n, first, last) = (line.len(), line[0], line[line.len() - 1]);
    let on = |p: Point, yaw: f64| Mark { at: place.world(p, place.ground_at(p)), yaw, model: TUNNEL_PORTAL };
    [on(first, way(first, line[1]) + PI), on(last, way(line[n - 2], last))]
}

/// A line's dashes over the land, as maps draw a tunnel (cable_segments).
fn dash_line(line: &[Point], place: &Place, segments: &mut Vec<f32>) {
    let at: Vec<f64> = std::iter::once(0.0)
        .chain(line.windows(2).scan(0.0, |s, w| {
            *s += hypot(sub(w[1], w[0]));
            Some(*s)
        }))
        .collect();
    let length = at[at.len() - 1];
    if length <= 0.0 {
        return;
    }
    let over = |f: f64| {
        let s = f * length;
        let k = at.partition_point(|&a| a <= s).clamp(1, line.len() - 1);
        let span = at[k] - at[k - 1];
        let t = if span > 0.0 { ((s - at[k - 1]) / span).clamp(0.0, 1.0) } else { 0.0 };
        let p = add(line[k - 1], scale(sub(line[k], line[k - 1]), t));
        place.world(p, place.ground_at(p) + DASH_LIFT * place.sizes.px_m)
    };
    dashed(&over, length * place.ground_scale, place, segments);
}

/// Dashes along `over` (0 to 1 along, a point in the scene), `length_m` long: a few straight pieces
/// each, cut at the land's edge.
fn dashed(over: &dyn Fn(f64) -> Vec3, length_m: f64, place: &Place, segments: &mut Vec<f32>) {
    let dashes = 3_usize.max(js_round(length_m / (place.sizes.cable_height * DASHES_M) / 2.0) as usize);
    let (count, bits) = (2 * dashes - 1, 4);
    for k in (0..count).step_by(2) {
        for b in 0..bits {
            let f = |i: usize| (k as f64 + i as f64 / bits as f64) / count as f64;
            if let Some((a, b)) = place.land.clip(over(f(b)), over(f(b + 1))) {
                for p in [a, b] {
                    segments.extend([p[0] as f32, p[1] as f32, p[2] as f32, 0.0]);
                }
            }
        }
    }
}

/// Where the lifts go: the land under them, their sizes, and the scene's centre and scale.
struct Place<'a> {
    ground: &'a HeightGrid,
    sizes: &'a LiftSizes,
    centre: Point,
    ground_scale: f64,
    land: Land,
}

impl Place<'_> {
    fn ground_at(&self, p: Point) -> f64 {
        self.ground.at(p[0], p[1])
    }

    /// A point in local units, `h` up, in the scene.
    fn world(&self, p: Point, h: f64) -> Vec3 {
        [(p[0] - self.centre[0]) * self.ground_scale, h, (p[1] - self.centre[1]) * self.ground_scale]
    }
}

/// The square of land, in the scene's x and z: lifts are cut at its edge, as the land is.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Land {
    x: [f64; 2],
    z: [f64; 2],
}

impl Land {
    fn of(ground: &HeightGrid, centre: Point, ground_scale: f64) -> Land {
        let far = (ground.n as f64 - 1.0) * ground.step;
        let across = |from: f64, middle: f64| [(from - middle) * ground_scale, (from + far - middle) * ground_scale];
        Land { x: across(ground.x0, centre[0]), z: across(ground.y0, centre[1]) }
    }

    fn holds(&self, p: Vec3) -> bool {
        (self.x[0]..=self.x[1]).contains(&p[0]) && (self.z[0]..=self.z[1]).contains(&p[2])
    }

    /// The part of a straight piece from a to b over the land, if any (Liang–Barsky).
    fn clip(&self, a: Vec3, b: Vec3) -> Option<(Vec3, Vec3)> {
        let (mut from, mut to) = (0.0_f64, 1.0_f64);
        for (axis, [lo, hi]) in [(0, self.x), (2, self.z)] {
            let d = b[axis] - a[axis];
            for (p, q) in [(-d, a[axis] - lo), (d, hi - a[axis])] {
                if p == 0.0 {
                    if q < 0.0 {
                        return None;
                    }
                } else if p < 0.0 {
                    from = from.max(q / p);
                } else {
                    to = to.min(q / p);
                }
            }
        }
        let point = |f: f64| [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f, a[2] + (b[2] - a[2]) * f];
        (from < to).then(|| (point(from), point(to)))
    }
}

/// Every ride: bottom and top in local units, when it happened, and the lift on the map it was, if known.
fn find_rides(meta: &DayMeta, s: &[f32], altitude: &[f32], sample_s: f64, day_start: f64) -> Vec<Ride> {
    let height = |i: usize| f64::from(altitude[i]);
    let mut rides: Vec<Ride> = Vec::new();
    for (i, j) in lift_stretches(&meta.activities, s, sample_s, MIN_LIFT_S) {
        if height(j) - height(i) < MIN_LIFT_GAIN_M {
            continue;
        }
        let a = meta.activities.iter().find(|a| i >= a.offset && i < a.offset + a.count).expect("a stretch is in an activity");
        let start = a.start_tod + (i - a.offset) as f64 * sample_s - day_start;
        rides.push(Ride {
            lift: 0,
            person: 0,
            from: i,
            to: j,
            start,
            end: start + (j - i) as f64 * sample_s,
            bottom: s.xy(i),
            top: s.xy(j),
            matched: meta.lifts.as_ref().and_then(|lifts| lifts.iter().find(|l| l.from <= j && l.to >= i).cloned()),
        });
    }
    rides
}

fn root_of(parent: &mut [usize], i: usize) -> usize {
    if parent[i] != i {
        parent[i] = root_of(parent, parent[i]);
    }
    parent[i]
}

/// Rides on the same lift, joined (union-find over every pair): each group's rides, in the order
/// the groups first come.
fn group_rides(rides: &[Ride], altitude: &[f32], ground_scale: f64) -> Vec<Vec<usize>> {
    let height = |i: usize| f64::from(altitude[i]);
    let mut parent: Vec<usize> = (0..rides.len()).collect();
    let same_lift = |a: &Ride, b: &Ride| {
        if let (Some(ma), Some(mb)) = (&a.matched, &b.matched) {
            return ma.id == mb.id; // the map knows
        }
        let (axis, other) = (unit(sub(a.top, a.bottom)), unit(sub(b.top, b.bottom)));
        if dot(axis, other) < cos_deg(JOIN_DEG) {
            return false;
        }
        let len = hypot(sub(a.top, a.bottom));
        let along = [b.bottom, b.top].map(|p| dot(sub(p, a.bottom), axis));
        let across = [b.bottom, b.top].map(|p| cross(axis, sub(p, a.bottom)).abs() * ground_scale);
        let across = across[0].max(across[1]);
        let same_top = (height(a.to) - height(b.to)).abs() < JOIN_TOP_M;
        (across < JOIN_M || (across < JOIN_FAR_M && same_top)) && along[0].min(along[1]) < len && along[0].max(along[1]) > 0.0
    };
    for i in 0..rides.len() {
        for j in i + 1..rides.len() {
            if same_lift(&rides[i], &rides[j]) || same_lift(&rides[j], &rides[i]) {
                let (ri, rj) = (root_of(&mut parent, i), root_of(&mut parent, j));
                parent[ri] = rj;
            }
        }
    }
    let mut groups: Vec<(usize, Vec<usize>)> = Vec::new();
    for i in 0..rides.len() {
        let root = root_of(&mut parent, i);
        match groups.iter_mut().find(|(r, _)| *r == root) {
            Some((_, group)) => group.push(i),
            None => groups.push((root, vec![i])),
        }
    }
    groups.into_iter().map(|(_, group)| group).collect()
}

/// The resort's lifts nobody rode (meta.resort_lifts), between their own stations on the map: no
/// group, so no rides. Those wholly off the land are left out, and any running alongside a lift
/// ridden (one the map didn't know it was) too.
fn standing_lines(meta: &DayMeta, ridden: &[Line], land: &Land, centre: Point, ground_scale: f64) -> Vec<Line> {
    let world = |p: Point| [(p[0] - centre[0]) * ground_scale, 0.0, (p[1] - centre[1]) * ground_scale];
    let alongside = |bottom: Point, top: Point| {
        let axis = unit(sub(top, bottom));
        ridden.iter().any(|line| {
            let len = hypot(sub(line.top, line.bottom));
            let along = [bottom, top].map(|p| dot(sub(p, line.bottom), line.axis));
            let across = [bottom, top].map(|p| cross(line.axis, sub(p, line.bottom)).abs() * ground_scale);
            dot(axis, line.axis) >= cos_deg(JOIN_DEG)
                && across[0].max(across[1]) < JOIN_M
                && along[0].min(along[1]) < len
                && along[0].max(along[1]) > 0.0
        })
    };
    let Some(lifts) = &meta.resort_lifts else { return Vec::new() };
    lifts
        .iter()
        .enumerate()
        .filter(|(_, lift)| {
            let [bottom, top] = lift.line;
            hypot(sub(top, bottom)) > 0.0 && land.clip(world(bottom), world(top)).is_some() && !alongside(bottom, top)
        })
        .map(|(index, lift)| {
            let [bottom, top] = lift.line;
            Line {
                group: Vec::new(),
                kind: lift.kind,
                variant: 0,
                axis: unit(sub(top, bottom)),
                bottom,
                top,
                middle_bottom: false,
                middle_top: false,
                usual_bottom: bottom,
                usual_top: top,
                map: Some(lift.line),
                facts: Some(lift.facts.clone()),
                path: lift.path.clone(),
                tunnel: false,
                resort: Some(index),
                open: lift.open,
                preparation: lift.preparation,
            }
        })
        .collect()
}

/// A group's lift line. A lift found on the map runs between its own stations. (Should rides on
/// different lifts have been joined through one that wasn't found, the lift most of them were on.)
fn fit_line(rides: &[Ride], group: Vec<usize>) -> Line {
    let ids: Vec<&str> = group.iter().filter_map(|&r| rides[r].matched.as_ref().map(|m| m.id.as_str())).collect();
    let mut by_count = ids.clone();
    by_count.sort_by_key(|id| std::cmp::Reverse(ids.iter().filter(|x| *x == id).count())); // stable, as JavaScript's
    let matched = by_count.first().and_then(|id| group.iter().find_map(|&r| rides[r].matched.as_ref().filter(|m| m.id == *id)));
    match matched {
        Some(m) => matched_line(rides, group, m),
        None => fitted_line(rides, group),
    }
}

/// On the lift's own line, between where its rides began and ended: its stations are where you
/// board and get off, which the map's line can overshoot (into the station, past a middle one).
fn matched_line(rides: &[Ride], group: Vec<usize>, m: &RecognisedLift) -> Line {
    let [start, end] = m.line;
    let axis = unit(sub(end, start));
    let along = |p: Point| dot(sub(p, start), axis);
    let on_line = |f: f64| add(start, scale(axis, f));
    let ats = |points: Vec<Point>| {
        let mut v: Vec<f64> = points.into_iter().map(along).collect();
        v.sort_by(f64::total_cmp);
        v
    };
    let bottoms = ats(group.iter().map(|&r| rides[r].bottom).collect());
    let tops = ats(group.iter().map(|&r| rides[r].top).collect());
    // A track that bends runs all of the map's line: its stations are where the track ends.
    let bends = m.path.len() >= 3;
    Line {
        kind: m.kind,
        variant: 0,
        axis,
        bottom: if bends { start } else { on_line(bottoms[0]) },
        top: if bends { end } else { on_line(tops[tops.len() - 1]) },
        middle_bottom: false,
        middle_top: false,
        usual_bottom: on_line(bottoms[bottoms.len() >> 1]),
        usual_top: on_line(tops[tops.len() >> 1]),
        map: Some(m.line),
        facts: Some(m.facts.clone()),
        path: m.path.clone(),
        tunnel: false,
        resort: None,
        open: None,
        preparation: false,
        group,
    }
}

/// A lift not on the map: the average direction, through the average sideways position, spanning
/// from the lowest bottom to the highest top any ride reached.
fn fitted_line(rides: &[Ride], group: Vec<usize>) -> Line {
    let axis = unit(group.iter().fold([0.0, 0.0], |acc, &r| add(acc, unit(sub(rides[r].top, rides[r].bottom)))));
    let ends: Vec<Point> = group.iter().flat_map(|&r| [rides[r].bottom, rides[r].top]).collect();
    let origin = rides[group[0]].bottom;
    let along: Vec<f64> = ends.iter().map(|&p| dot(sub(p, origin), axis)).collect();
    let across = ends.iter().fold(0.0, |sum, &p| sum + cross(axis, sub(p, origin))) / ends.len() as f64;
    let base = add(origin, scale([-axis[1], axis[0]], -across));
    // Where rides usually start and end: one ride can begin early, and that would hide a middle station.
    let usual = |mut points: Vec<Point>| {
        points.sort_by(|a, b| (dot(*a, axis) - dot(*b, axis)).total_cmp(&0.0));
        points[points.len() >> 1]
    };
    let lowest = along.iter().copied().fold(f64::INFINITY, f64::min);
    let highest = along.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    Line {
        kind: LiftKind::Chair,
        variant: 0,
        axis,
        usual_bottom: usual(group.iter().map(|&r| rides[r].bottom).collect()),
        usual_top: usual(group.iter().map(|&r| rides[r].top).collect()),
        bottom: add(base, scale(axis, lowest)),
        top: add(base, scale(axis, highest)),
        middle_bottom: false,
        middle_top: false,
        map: None,
        facts: None,
        path: Vec::new(),
        tunnel: false,
        resort: None,
        open: None,
        preparation: false,
        group,
    }
}

/// Middle stations: both lifts now end at their bullwheel in it, on one straight line.
fn place_middle_stations(lines: &mut [Line], place: &Place) -> Vec<Station> {
    let (sizes, ground_scale) = (place.sizes, place.ground_scale);
    let mut stations: Vec<Station> = Vec::new();
    for lower in 0..lines.len() {
        let upper = (0..lines.len()).find(|&l| {
            l != lower
                && !lines[l].middle_bottom
                && !lines[l].kind.on_ground()
                && !lines[lower].kind.on_ground()
                && !lines[l].kind.shuttles()
                && !lines[lower].kind.shuttles()
                && dot(lines[l].axis, lines[lower].axis) > cos_deg(MIDDLE_DEG)
                && match (lines[lower].map, lines[l].map) {
                    (Some([_, top]), Some([bottom, _])) => hypot(sub(bottom, top)) * ground_scale < MAP_MIDDLE_M,
                    _ => hypot(sub(lines[l].usual_bottom, lines[lower].usual_top)) * ground_scale < MIDDLE_M,
                }
        });
        let Some(upper) = upper else { continue };
        let middle = scale(add(lines[lower].usual_top, lines[upper].usual_bottom), 0.5);
        let way = unit(add(lines[lower].axis, lines[upper].axis));
        lines[lower].top = sub(middle, scale(way, sizes.middle_gap / 2.0 / ground_scale));
        lines[upper].bottom = add(middle, scale(way, sizes.middle_gap / 2.0 / ground_scale));
        lines[lower].middle_top = true;
        lines[upper].middle_bottom = true;
        let (low, high) = (place.ground_at(lines[lower].top), place.ground_at(lines[upper].bottom));
        stations.push(Station {
            at: place.world(middle, (low + high) / 2.0),
            yaw: way[0].atan2(way[1]),
            pitch: Some((high - low).atan2(sizes.middle_gap)),
            middle: true,
            kind: lines[lower].kind,
            variant: lines[lower].variant,
            ridden: !lines[lower].group.is_empty() || !lines[upper].group.is_empty(),
            status: station_status(&[(lines[lower].open, lines[lower].preparation), (lines[upper].open, lines[upper].preparation)]),
        });
    }
    stations
}

/// The lifts built on their lines, with what the scene draws of them.
struct Rigging {
    lifts: Vec<Lift>,
    pylons: Vec<Pylon>,
    chairs: Vec<ChairSlot>,
    segments: Vec<f32>,
    /// Whose each piece of segments is (Lifts::cable_lifts).
    cable_lifts: Vec<Option<usize>>,
}

/// Each line's lift, its cables, pylons, end stations (after the middle ones) and chairs; each ride
/// learns its lift.
fn rig_lifts(lines: &[Line], rides: &mut [Ride], place: &Place, stations: &mut Vec<Station>) -> Rigging {
    let mut out = Rigging { lifts: Vec::new(), pylons: Vec::new(), chairs: Vec::new(), segments: Vec::new(), cable_lifts: Vec::new() };
    for line in lines {
        let index = out.lifts.len();
        for &r in &line.group {
            rides[r].lift = index;
        }
        let (lift, chairs_round) = lift_on(line, rides, place);
        cable_segments(&lift, place, &mut out.segments);
        out.cable_lifts.resize(out.segments.len() / 8, line.resort);
        pylons_of(&lift, place, &mut out.pylons);
        if !line.middle_bottom {
            stations.push(Station {
                at: place.world(lift.bottom, place.ground_at(lift.bottom)),
                yaw: lift.yaw,
                pitch: None,
                middle: false,
                kind: line.kind,
                variant: line.variant,
                ridden: !line.group.is_empty(),
                status: station_status(&[(line.open, line.preparation)]),
            });
        }
        if !line.middle_top {
            stations.push(Station {
                at: place.world(lift.top, place.ground_at(lift.top)),
                yaw: lift.yaw + PI,
                pitch: None,
                middle: false,
                kind: line.kind,
                variant: line.variant,
                ridden: !line.group.is_empty(),
                status: station_status(&[(line.open, line.preparation)]),
            });
        }
        // A shuttle's cars, the first at 0 and the second at 0.5.
        if lift.kind.shuttles() {
            for car in 0..lift.cars() {
                out.chairs.push(ChairSlot { lift: index, round: car as f64 / 2.0, kind: lift.kind, variant: lift.variant });
            }
            out.lifts.push(lift);
            continue;
        }
        if lift.tunnel {
            out.lifts.push(lift);
            continue;
        }
        // Chairs evenly spaced round the loop.
        // On a mixed lift, a cabin every MIXED_CABIN_EVERY-th place, chairs between.
        for k in 0..chairs_round as usize {
            let chair = lift.kind == LiftKind::Gondola && lift.variant == 4 && k % MIXED_CABIN_EVERY != 0;
            let (kind, variant) = if chair { (LiftKind::Chair, MIXED_CHAIR) } else { (lift.kind, lift.variant) };
            out.chairs.push(ChairSlot { lift: index, round: k as f64 / chairs_round, kind, variant });
        }
        out.lifts.push(lift);
    }
    out
}

/// The lift on a line, and how many chairs go round it.
fn lift_on(line: &Line, rides: &[Ride], place: &Place) -> (Lift, f64) {
    let (sizes, ground_scale) = (place.sizes, place.ground_scale);
    let (bottom, top) = (line.bottom, line.top);
    let axis = unit(sub(top, bottom));
    let normal = [-axis[1], axis[0]];
    let path = Path::of(&line.path);
    let length = path.as_ref().map_or(hypot(sub(top, bottom)), |p| p.length) * ground_scale;
    let yaw = axis[0].atan2(axis[1]);
    let hb = place.ground_at(bottom) + sizes.height(line.kind);
    let ht = place.ground_at(top) + sizes.height(line.kind);
    // The lift's speed: how far you went along it per second, over all your rides of it.
    let ridden = line.group.iter().fold(0.0, |sum, &r| sum + dot(sub(rides[r].top, rides[r].bottom), axis) * ground_scale);
    let seconds = line.group.iter().fold(0.0, |sum, &r| sum + (rides[r].end - rides[r].start));
    let speed = if ridden > 0.0 && seconds > 0.0 {
        ridden / seconds
    } else {
        line.facts.as_ref().map_or(LIFT_MPS, |facts| facts.speed.unwrap_or_else(|| usual_speed(facts.lift_type.as_deref())))
    };
    let wheel_length = PI * sizes.gap(line.kind, line.variant);
    // A shuttle's cable runs up and back down, waiting at each end; a loop's goes round its wheels.
    let wait = if line.kind.shuttles() { speed * SHUTTLE_WAIT_S } else { 0.0 };
    let loop_length = if line.kind.shuttles() { 2.0 * (length + wait) } else { 2.0 * (length + wheel_length) };
    // At real sizes, as far apart as the lift's capacity has them (its seats over its people a second,
    // at its speed), never closer than half the usual spacing, so they don't touch.
    let spacing = match (sizes.metric, line.facts.as_ref()) {
        (true, Some(LiftFacts { seats: Some(seats), capacity: Some(capacity), .. })) => {
            (speed * 3600.0 * f64::from(*seats) / capacity).clamp(sizes.chair_spacing * 0.5, sizes.chair_spacing * 8.0)
        }
        _ => sizes.chair_spacing,
    };
    // A rope tow's rope and a magic carpet's belt carry no chairs: only you, when you ride them.
    // A rope tow's rope carries no chairs (only you, when you ride it), a magic carpet's belt its ribs.
    let chairs_round = match line.kind {
        LiftKind::Carpet => 4.0_f64.max(js_round(loop_length / (CARPET_RIB * sizes.px_m))),
        _ if line.kind.on_ground() || line.kind.shuttles() => 0.0,
        _ => 4.0_f64.max(js_round(loop_length / spacing)),
    };
    let spans = 1.0_f64.max(js_round(length / sizes.spacing(line.kind))) as usize;
    let mut lift = Lift {
        kind: line.kind,
        variant: line.variant,
        length,
        speed,
        yaw,
        bottom,
        top,
        axis: sub(top, bottom),
        normal,
        loop_length,
        chair_gap: if chairs_round > 0.0 { loop_length / chairs_round } else { loop_length },
        hb,
        ht,
        spans,
        path,
        knots: Vec::new(),
        wait,
        tunnel: line.tunnel,
        stopped: line.open == Some(false),
        trial: line.preparation,
    };
    if lift.kind == LiftKind::Tram {
        lift.knots = tram_knots(&lift, place);
        lift.spans = lift.knots.len() - 1;
    } else if hangs(&lift, sizes) {
        lift.knots = hung_knots(&lift, place);
        lift.spans = lift.knots.len() - 1;
    }
    (lift, chairs_round)
}

/// How fast a lift of OpenSkiData's `lift_type` usually goes, in m/s, for one whose map gives no ride time.
fn usual_speed(lift_type: Option<&str>) -> f64 {
    match lift_type {
        Some("magic_carpet") => 0.5,
        Some("rope_tow" | "platter" | "t-bar" | "j-bar" | "drag_lift") => 3.0,
        Some("gondola" | "mixed_lift") => 5.5,
        Some("cable_car" | "funicular" | "railway") => 10.0,
        _ => LIFT_MPS,
    }
}

/// Two cables, a little apart, LIFT_PIECES straight pieces each; following the ground, at least a
/// piece a span, so they bend at the pylons.
fn cable_segments(lift: &Lift, place: &Place, segments: &mut Vec<f32>) {
    if lift.kind == LiftKind::Carpet {
        return; // a belt, drawn by its pieces
    }
    let mut piece = |a: Vec3, b: Vec3| {
        if let Some((a, b)) = place.land.clip(a, b) {
            for p in [a, b] {
                segments.extend([p[0] as f32, p[1] as f32, p[2] as f32, 0.0]);
            }
        }
    };
    if lift.tunnel {
        // Dashes over the ground along it, a few straight pieces each, as maps draw a tunnel.
        let over = |f: f64| {
            let p = lift.point(f);
            place.world(p, place.ground_at(p) + DASH_LIFT * place.sizes.px_m)
        };
        dashed(&over, lift.length, place, segments);
        return;
    }
    let on = |f: f64, way: f64| at(place.ground, place.sizes, place.centre, place.ground_scale, lift, f, way);
    if lift.kind == LiftKind::Funicular {
        // Its track, as one line along the middle, a piece for each of the track's.
        let pieces = lift.spans.max(LIFT_PIECES);
        for k in 0..pieces {
            piece(on(k as f64 / pieces as f64, 0.0), on((k + 1) as f64 / pieces as f64, 0.0));
        }
        return;
    }
    // Where it bends: a hanging lift's cable at each pylon, wherever they stand, and a few times between.
    let fs: Vec<f64> = if hangs(lift, place.sizes) {
        let between = LIFT_PIECES.div_ceil(lift.spans).max(1);
        let mut fs: Vec<f64> = lift
            .knots
            .windows(2)
            .flat_map(|w| (0..between).map(move |k| w[0][0] + (w[1][0] - w[0][0]) * k as f64 / between as f64))
            .collect();
        fs.push(1.0);
        fs
    } else {
        let pieces = if lift.kind == LiftKind::Tram {
            lift.spans * LIFT_PIECES
        } else if place.sizes.follow_ground {
            lift.spans * LIFT_PIECES.div_ceil(lift.spans).max(1)
        } else {
            LIFT_PIECES
        };
        (0..=pieces).map(|k| k as f64 / pieces as f64).collect()
    };
    for way in [1.0, -1.0] {
        for w in fs.windows(2) {
            let Some((a, b)) = place.land.clip(on(w[0], way), on(w[1], way)) else {
                continue;
            };
            for p in [a, b] {
                segments.extend([p[0] as f32, p[1] as f32, p[2] as f32, 0.0]);
            }
        }
    }
}

/// Pylons between the stations, as tall as the cable is above the ground there. A magic carpet's are
/// its belt: a piece in the middle of each span, lying on the snow, tipped up the slope.
fn pylons_of(lift: &Lift, place: &Place, pylons: &mut Vec<Pylon>) {
    if lift.tunnel {
        return;
    }
    let sizes = place.sizes;
    let spans = lift.spans as f64;
    let gap = sizes.gap(lift.kind, lift.variant);
    let side = [lift.normal[0] * gap, 0.0, lift.normal[1] * gap];
    let mut put_at = |f: f64, pitch: f64, way: f64| {
        let (p, h) = cable_line(place.ground, sizes, lift, f);
        let p = add(p, scale(lift.normal_at(f), way * gap / place.ground_scale));
        pylons.push(Pylon {
            foot: place.world(p, place.ground_at(p)),
            top: place.world(p, h),
            side,
            yaw: lift.yaw_at(f),
            pitch,
            kind: lift.kind,
            variant: lift.variant,
        });
    };
    if lift.kind == LiftKind::Funicular {
        // Its track, a piece in the middle of each span, tipped up the slope: two through the passing
        // loop, where the cars go either side.
        let piece = lift.length / spans;
        for k in 0..lift.spans {
            let ground = |f: f64| cable_line(place.ground, sizes, lift, f).1;
            let (f0, f1) = (k as f64 / spans, (k as f64 + 1.0) / spans);
            let (f, pitch) = ((f0 + f1) / 2.0, (ground(f1) - ground(f0)).atan2(piece));
            let out = if lift.variant == 1 { 0.0 } else { passing(f) };
            if out > 0.5 {
                put_at(f, pitch, out);
                put_at(f, pitch, -out);
            } else {
                put_at(f, pitch, 0.0);
            }
        }
        return;
    }
    if !lift.knots.is_empty() {
        for knot in &lift.knots[1..lift.knots.len() - 1] {
            put_at(knot[0], 0.0, 0.0);
        }
        return;
    }
    let mut put = |f: f64, pitch: f64| put_at(f, pitch, 0.0);
    if lift.kind == LiftKind::Carpet {
        let piece = lift.length / spans;
        for k in 0..lift.spans {
            let ground = |f: f64| cable_line(place.ground, sizes, lift, f).1;
            let (f0, f1) = (k as f64 / spans, (k as f64 + 1.0) / spans);
            put((f0 + f1) / 2.0, (ground(f1) - ground(f0)).atan2(piece));
        }
        return;
    }
    for k in 1..lift.spans {
        put(k as f64 / spans, 0.0);
    }
}

/// How far up its lift each sample of a ride is. A chair never rolls back, whatever the GPS says.
fn progress_of(rides: &[Ride], lifts: &[Lift], s: &[f32]) -> Vec<Vec<f64>> {
    rides
        .iter()
        .map(|ride| {
            let lift = &lifts[ride.lift];
            let mut highest: f64 = 0.0;
            (ride.from..=ride.to)
                .map(|i| {
                    highest = highest.max(lift.f_of(s.xy(i)));
                    highest
                })
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_station_is_open_where_any_lift_runs_and_closed_where_all_are_known_closed() {
        let (open, closed, preparation, unknown) = ((Some(true), false), (Some(false), false), (Some(true), true), (None, false));
        assert_eq!(station_status(&[open]), STATION_OPEN);
        assert_eq!(station_status(&[closed, open]), STATION_OPEN);
        assert_eq!(station_status(&[closed, closed]), STATION_CLOSED);
        assert_eq!(station_status(&[closed, unknown]), STATION_UNKNOWN);
        assert_eq!(station_status(&[unknown]), STATION_UNKNOWN);
        // In preparation where none runs but one is in preparation.
        assert_eq!(station_status(&[preparation]), STATION_PREPARATION);
        assert_eq!(station_status(&[closed, preparation]), STATION_PREPARATION);
        assert_eq!(station_status(&[preparation, unknown]), STATION_PREPARATION);
        assert_eq!(station_status(&[preparation, open]), STATION_OPEN);
    }

    fn shuttle(length: f64, wait: f64) -> Lift {
        Lift {
            kind: LiftKind::Tram,
            variant: 0,
            length,
            speed: 10.0,
            yaw: 0.0,
            bottom: [0.0, 0.0],
            top: [0.0, 1.0],
            axis: [0.0, 1.0],
            normal: [-1.0, 0.0],
            loop_length: 2.0 * (length + wait),
            chair_gap: 2.0 * (length + wait),
            hb: 0.0,
            ht: 0.0,
            spans: 1,
            path: None,
            knots: Vec::new(),
            wait,
            tunnel: false,
            stopped: false,
            trial: false,
        }
    }

    #[test]
    fn a_lift_in_preparation_edges_back_and_forth_and_a_closed_one_stands_still() {
        let sizes = LiftSizes::of(0.6, LiftStyle { follow_ground: true, pylon_m: None, idle_rate: Some(1.0), all_kinds: true });
        let open = shuttle(1000.0, 0.0);
        let trial = Lift { trial: true, ..shuttle(1000.0, 0.0) };
        let closed = Lift { stopped: true, ..shuttle(1000.0, 0.0) };
        assert_eq!(open.idle_speed_at(&sizes, 0, 3.0), 10.0);
        assert_eq!(closed.idle_speed_at(&sizes, 0, 3.0), 0.0);
        // Forward for half its period, back for the other half: no further on, at most at its idle speed.
        let (steps, dt) = (1000, TRIAL_PERIOD_S / 1000.0);
        let speeds: Vec<f64> = (0..steps).map(|k| trial.idle_speed_at(&sizes, 0, k as f64 * dt)).collect();
        assert!(speeds[..steps / 2].iter().all(|&v| (0.0..=10.0).contains(&v)));
        assert!(speeds[steps / 2 + 1..].iter().all(|&v| (-10.0..=0.0).contains(&v)));
        assert!(speeds.iter().map(|v| v * dt).sum::<f64>().abs() < 1e-9);
        assert!(speeds[..steps / 2].iter().sum::<f64>() * dt > 0.5 * 10.0);
    }

    #[test]
    fn a_shuttle_goes_up_waits_and_comes_back() {
        let lift = shuttle(1000.0, 400.0);
        assert_eq!(lift.shuttle_f(0.0), 0.0); // a ride's start: at the bottom, setting off
        assert_eq!(lift.shuttle_f(500.0), 0.5);
        assert_eq!(lift.shuttle_f(1000.0), 1.0);
        assert_eq!(lift.shuttle_f(1300.0), 1.0); // waiting at the top
        assert_eq!(lift.shuttle_f(1000.0 + 400.0 + 250.0), 0.75); // on the way down
        assert_eq!(lift.shuttle_f(-200.0), 0.0); // waiting at the bottom
        assert_eq!(lift.shuttle_f(2800.0 + 500.0), 0.5); // a whole round later
    }

    #[test]
    fn a_funiculars_cars_part_only_to_pass() {
        assert_eq!(passing(0.0), 0.0);
        assert_eq!(passing(0.3), 0.0);
        assert_eq!(passing(0.5), 1.0);
        assert_eq!(passing(0.5 + PASSING_HALF), 1.0);
        assert!(passing(0.5 + PASSING_HALF + PASSING_EASE / 2.0) > 0.0);
        assert_eq!(passing(1.0), 0.0);
    }

    #[test]
    fn a_tramways_ropes_sag_between_towers() {
        let knots = [[0.0, 100.0], [0.5, 300.0], [1.0, 100.0]];
        assert_eq!(sagging(&knots, 0.0, 2000.0, TRAM_SAG), 100.0);
        assert_eq!(sagging(&knots, 0.5, 2000.0, TRAM_SAG), 300.0);
        // In the middle of a 1000 m span, TRAM_SAG of it below the straight line.
        assert!((sagging(&knots, 0.25, 2000.0, TRAM_SAG) - (200.0 - TRAM_SAG * 1000.0)).abs() < 1e-9);
    }

    #[test]
    fn a_gondolas_cabins_clear_a_ridge() {
        // Land rising north to south, metres a unit, with a sharp ridge across it halfway up.
        let (n, step) = (201, 10.0);
        let ground_at = |y: f64| 0.3 * y + 60.0 * (-((y - 1000.0) / 80.0).powi(2)).exp();
        let heights = (0..n * n).map(|i| ground_at((i / n) as f64 * step) as f32).collect();
        let ground = HeightGrid { n, heights, x0: 0.0, y0: 0.0, step };
        let style = LiftStyle { follow_ground: true, pylon_m: Some(150.0), idle_rate: Some(1.0), all_kinds: true };
        let sizes = LiftSizes::of(0.6, style);
        let centre = [1000.0, 1000.0];
        let place = Place { ground: &ground, sizes: &sizes, centre, ground_scale: 1.0, land: Land::of(&ground, centre, 1.0) };
        let (bottom, top) = ([1000.0, 100.0], [1000.0, 1900.0]);
        let line = Line {
            group: Vec::new(),
            kind: LiftKind::Gondola,
            variant: 3,
            axis: unit(sub(top, bottom)),
            bottom,
            top,
            middle_bottom: false,
            middle_top: false,
            usual_bottom: bottom,
            usual_top: top,
            map: None,
            facts: None,
            path: Vec::new(),
            tunnel: false,
            resort: None,
            open: None,
            preparation: false,
        };
        let (lift, _) = lift_on(&line, &[], &place);
        let reach = carrier_reach(LiftKind::Gondola, 3) * sizes.px_m;
        for k in 1..400 {
            let f = k as f64 / 400.0;
            let (p, h) = cable_line(&ground, &sizes, &lift, f);
            assert!(h - ground.at(p[0], p[1]) >= reach, "a cabin in the land at {f}");
        }
    }

    #[test]
    fn a_path_is_followed_and_found_again() {
        let path = Path::of(&[[0.0, 0.0], [0.0, 10.0], [10.0, 10.0]]).unwrap();
        assert_eq!(path.point(0.5).0, [0.0, 10.0]);
        assert_eq!(path.point(0.75), ([5.0, 10.0], [1.0, 0.0]));
        assert!((path.f_of([5.0, 11.0]) - 0.75).abs() < 1e-12);
        assert!(Path::of(&[[0.0, 0.0], [1.0, 1.0]]).is_none());
    }
}
