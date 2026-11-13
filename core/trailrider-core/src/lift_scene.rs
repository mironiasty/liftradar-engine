//! The lifts ridden on a ski day, built from its rides: their lines (the map's, when the lift was
//! recognised), stations, pylons, cables and chairs, and where the chairs and you are at any moment
//! (web/src/animation/lifts.ts). Positions are the scene's: x east, y up, z south, in metres around
//! the plan's centre.

use crate::DayMeta;
use crate::heights::HeightGrid;
use crate::look::look;
use crate::math::{Vec3, js_round};
use crate::samples::{Samples, lift_stretches};
use crate::ski::{LiftKind, RecognisedLift};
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
const LIFT_MPS: f64 = 5.0; // a chairlift's usual speed, for a lift whose rides give no speed
const QUICK_CHAIR_RATE: f64 = 28.0; // a lift nobody is on runs this many times its speed: calmer than the rides, never strobing
const QUICK_LIFT_JOIN_S: f64 = 0.15; // a lift you board shifts this fast to bring a chair under you, then runs at your speed
const QUICK_LIFT_RELEASE_S: f64 = 0.4; // ...and slows back to the idle speed this fast when you get off
/// Straight pieces per cable, so it can clear the ground in between (the scene's LIFT_PIECES).
pub const LIFT_PIECES: usize = 24;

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
}

impl LiftSizes {
    /// look.json's lift, its cartoon sizes `px_m` metres each.
    fn of(px_m: f64) -> LiftSizes {
        let l = &look().lift3d;
        LiftSizes {
            cable_height: l.cable_height * px_m,
            cable_gap: l.cable_gap * px_m,
            pylon_spacing: l.pylon_spacing * px_m,
            chair_spacing: l.chair_spacing * px_m,
            middle_gap: l.middle_gap * px_m,
            model_cable_height: l.cable_height,
        }
    }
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
    /// Of a lift ridden that day: the wide view frames it. The resort's other lifts it doesn't.
    #[serde(skip)]
    pub ridden: bool,
}

/// A pylon between the stations, as tall as the cable is above the ground there; `side` is half the
/// way to a cable.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Pylon {
    pub foot: Vec3,
    pub top: Vec3,
    pub side: Vec3,
    pub yaw: f64,
    pub kind: LiftKind,
}

/// A chair to draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chair {
    pub at: Vec3,
    pub yaw: f64,
    pub pitch: f64,
    pub occupied: bool,
    pub kind: LiftKind,
    /// How much further down a T-bar reaches, in model units, to where the snow is.
    pub stretch: Option<f64>,
}

/// Floats a chair packs into.
pub const CHAIR_FLOATS: usize = 8;

impl Chair {
    /// As the web and the lifts fixtures have it: `x, y, z, yaw, pitch, occupied, kind (LiftKind as
    /// u8), stretch (NaN for none)`.
    pub fn packed(&self) -> [f64; CHAIR_FLOATS] {
        let [x, y, z] = self.at;
        let kind = f64::from(self.kind as u8);
        [x, y, z, self.yaw, self.pitch, f64::from(u8::from(self.occupied)), kind, self.stretch.unwrap_or(f64::NAN)]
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
    axis: Point,
    bottom: Point,
    top: Point,
    middle_bottom: bool,
    middle_top: bool,
    usual_bottom: Point,
    usual_top: Point,
    /// The lift's own stations on the map, bottom first, when it is on the map.
    map: Option<[Point; 2]>,
}

struct Lift {
    kind: LiftKind,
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
}

/// A chair on a lift's loop: where round it, 0 to 1, when the cable hasn't run.
struct ChairSlot {
    lift: usize,
    round: f64,
}

/// A kind of lift there is, and how many chairs its lifts have.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KindChairs {
    pub kind: LiftKind,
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
    /// Every station, middle ones first.
    pub stations: Vec<Station>,
    pub pylons: Vec<Pylon>,
    /// The cables, as the scene draws them: two points a piece, `x, y, z, 0` each.
    pub cable_segments: Vec<f32>,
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
        let sizes = LiftSizes::of(px_m);
        let sample_s = f64::from(meta.sample_s);
        let mut rides = find_rides(meta, s, altitude, sample_s, day_start);
        let groups = group_rides(&rides, altitude, ground_scale);
        let mut lines: Vec<Line> = groups.into_iter().map(|group| fit_line(&rides, group)).collect();
        let land = Land::of(&ground, centre, ground_scale);
        let standing = standing_lines(meta, &lines, &land, centre, ground_scale);
        lines.extend(standing);
        let place = Place { ground: &ground, sizes: &sizes, centre, ground_scale, land };
        let mut stations = place_middle_stations(&mut lines, &place);
        let Rigging { lifts, mut pylons, chairs, segments } = rig_lifts(&lines, &mut rides, &place, &mut stations);
        // Cut at the land's edge, as the land is: what stands off it is not drawn (nor framed).
        stations.retain(|st| land.holds(st.at));
        pylons.retain(|p| land.holds(p.foot));
        let progress = progress_of(&rides, &lifts, s);
        let cables =
            lifts.iter().map(|l| Cable { run: 0.0, velocity: l.speed * QUICK_CHAIR_RATE, rider: None, slot: 0.0, error: 0.0 }).collect();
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
            stations,
            pylons,
            cable_segments: segments,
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
        Some((self.at(lift, rider.f, 1.0), [lift.yaw.sin(), lift.yaw.cos()]))
    }

    fn at(&self, lift: &Lift, f: f64, way: f64) -> Vec3 {
        at(&self.ground, &self.sizes, self.centre, self.ground_scale, lift, f, way)
    }

    /// Where round its loop a chair `distance` from the bottom bullwheel is: up one cable, round the top
    /// bullwheel, down the other, round the bottom one; its yaw, and how far along the lift (0 to 1).
    fn around(&self, lift: &Lift, distance: f64) -> (Vec3, f64, f64) {
        let gap = self.sizes.cable_gap;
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
        (h - self.ground.at(p[0], p[1]) - self.sizes.cable_height).max(0.0)
    }

    /// How far each lift's cable has run. A lift normally idles at a calm pace, whatever the replay
    /// speed, so its chairs never strobe; while you ride it the whole cable goes at your speed, with you
    /// on one of its chairs: you can't overtake chairs on your own cable.
    fn move_cable(&mut self, index: usize, dt: f64, riders: &[(RiderAt, usize)], watched: usize) {
        let Lift { length, speed, chair_gap, .. } = self.lifts[index];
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
            cable.velocity += (speed * QUICK_CHAIR_RATE - cable.velocity) * (1.0 - (-dt / QUICK_LIFT_RELEASE_S).exp());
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
        for index in 0..self.lifts.len() {
            self.move_cable(index, dt, &riders, watched);
        }
        let mut out = Vec::new();
        for (i, &ChairSlot { lift: lift_index, round: start }) in self.chairs.iter().enumerate() {
            let lift = &self.lifts[lift_index];
            let Cable { run, rider, .. } = self.cables[lift_index];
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
            out.push(Chair { at, yaw, pitch: sway(f, i as f64 * 1.7), occupied: false, kind: lift.kind, stretch: None });
        }
        let model_unit = self.sizes.cable_height / self.sizes.model_cable_height; // metres per model unit
        for (at, _) in &riders {
            let lift = &self.lifts[at.lift.expect("riders are on a lift")];
            // On a T-bar you stand on the snow: its strap pays out however high the cable hangs.
            let stretch = (lift.kind == LiftKind::Tbar).then(|| self.slack(lift, at.f) / model_unit);
            out.push(Chair {
                at: self.at(lift, at.f, 1.0),
                yaw: lift.yaw,
                pitch: sway(at.f, 0.0),
                occupied: true,
                kind: lift.kind,
                stretch,
            });
        }
        out.retain(|chair| self.land.holds(chair.at));
        out
    }

    /// Every lift's line, sampled, so trees can keep clear of it.
    pub fn paths(&self) -> Vec<Vec3> {
        let pieces = LIFT_PIECES * 2;
        self.lifts.iter().flat_map(|lift| (0..=pieces).map(move |k| self.at(lift, k as f64 / pieces as f64, 0.0))).collect()
    }

    /// The kinds of lift there are, in the order they first come, with how many chairs each has.
    pub fn kinds(&self) -> Vec<KindChairs> {
        let mut kinds: Vec<KindChairs> = Vec::new();
        for lift in &self.lifts {
            if !kinds.iter().any(|k| k.kind == lift.kind) {
                kinds.push(KindChairs { kind: lift.kind, chairs: 0 });
            }
        }
        for chair in &self.chairs {
            let kind = self.lifts[chair.lift].kind;
            if let Some(entry) = kinds.iter_mut().find(|k| k.kind == kind) {
                entry.chairs += 1;
            }
        }
        kinds
    }
}

/// The cable's line at f, 0 to 1 up the lift: a point under it, and its height, cable_height above
/// the stations and never less above the ground.
fn cable_line(ground: &HeightGrid, sizes: &LiftSizes, lift: &Lift, f: f64) -> (Point, f64) {
    let p = add(lift.bottom, scale(sub(lift.top, lift.bottom), f));
    (p, (lift.hb + (lift.ht - lift.hb) * f).max(ground.at(p[0], p[1]) + sizes.cable_height))
}

/// A point on a cable: `way` 1 the one going up, -1 the one coming down, 0 between them.
fn at(ground: &HeightGrid, sizes: &LiftSizes, centre: Point, ground_scale: f64, lift: &Lift, f: f64, way: f64) -> Vec3 {
    let (p, h) = cable_line(ground, sizes, lift, f);
    let q = add(p, scale(lift.normal, way * sizes.cable_gap / ground_scale));
    [(q[0] - centre[0]) * ground_scale, h, (q[1] - centre[1]) * ground_scale]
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
        .filter(|lift| {
            let [bottom, top] = lift.line;
            hypot(sub(top, bottom)) > 0.0 && land.clip(world(bottom), world(top)).is_some() && !alongside(bottom, top)
        })
        .map(|lift| {
            let [bottom, top] = lift.line;
            Line {
                group: Vec::new(),
                kind: lift.kind,
                axis: unit(sub(top, bottom)),
                bottom,
                top,
                middle_bottom: false,
                middle_top: false,
                usual_bottom: bottom,
                usual_top: top,
                map: Some(lift.line),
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
    Line {
        kind: m.kind,
        axis,
        bottom: on_line(bottoms[0]),
        top: on_line(tops[tops.len() - 1]),
        middle_bottom: false,
        middle_top: false,
        usual_bottom: on_line(bottoms[bottoms.len() >> 1]),
        usual_top: on_line(tops[tops.len() >> 1]),
        map: Some(m.line),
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
        axis,
        usual_bottom: usual(group.iter().map(|&r| rides[r].bottom).collect()),
        usual_top: usual(group.iter().map(|&r| rides[r].top).collect()),
        bottom: add(base, scale(axis, lowest)),
        top: add(base, scale(axis, highest)),
        middle_bottom: false,
        middle_top: false,
        map: None,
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
            ridden: !lines[lower].group.is_empty() || !lines[upper].group.is_empty(),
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
}

/// Each line's lift, its cables, pylons, end stations (after the middle ones) and chairs; each ride
/// learns its lift.
fn rig_lifts(lines: &[Line], rides: &mut [Ride], place: &Place, stations: &mut Vec<Station>) -> Rigging {
    let mut out = Rigging { lifts: Vec::new(), pylons: Vec::new(), chairs: Vec::new(), segments: Vec::new() };
    for line in lines {
        let index = out.lifts.len();
        for &r in &line.group {
            rides[r].lift = index;
        }
        let (lift, chairs_round) = lift_on(line, rides, place);
        cable_segments(&lift, place, &mut out.segments);
        pylons_of(&lift, place, &mut out.pylons);
        if !line.middle_bottom {
            stations.push(Station {
                at: place.world(lift.bottom, place.ground_at(lift.bottom)),
                yaw: lift.yaw,
                pitch: None,
                middle: false,
                kind: line.kind,
                ridden: !line.group.is_empty(),
            });
        }
        if !line.middle_top {
            stations.push(Station {
                at: place.world(lift.top, place.ground_at(lift.top)),
                yaw: lift.yaw + PI,
                pitch: None,
                middle: false,
                kind: line.kind,
                ridden: !line.group.is_empty(),
            });
        }
        // Chairs evenly spaced round the loop.
        for k in 0..chairs_round as usize {
            out.chairs.push(ChairSlot { lift: index, round: k as f64 / chairs_round });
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
    let length = hypot(sub(top, bottom)) * ground_scale;
    let yaw = axis[0].atan2(axis[1]);
    let hb = place.ground_at(bottom) + sizes.cable_height;
    let ht = place.ground_at(top) + sizes.cable_height;
    // The lift's speed: how far you went along it per second, over all your rides of it.
    let ridden = line.group.iter().fold(0.0, |sum, &r| sum + dot(sub(rides[r].top, rides[r].bottom), axis) * ground_scale);
    let seconds = line.group.iter().fold(0.0, |sum, &r| sum + (rides[r].end - rides[r].start));
    let speed = if ridden > 0.0 && seconds > 0.0 { ridden / seconds } else { LIFT_MPS };
    let wheel_length = PI * sizes.cable_gap;
    let loop_length = 2.0 * (length + wheel_length);
    let chairs_round = 4.0_f64.max(js_round(loop_length / sizes.chair_spacing));
    let lift = Lift {
        kind: line.kind,
        length,
        speed,
        yaw,
        bottom,
        top,
        axis: sub(top, bottom),
        normal,
        loop_length,
        chair_gap: loop_length / chairs_round,
        hb,
        ht,
    };
    (lift, chairs_round)
}

/// Two cables, a little apart, LIFT_PIECES straight pieces each.
fn cable_segments(lift: &Lift, place: &Place, segments: &mut Vec<f32>) {
    let on = |f: f64, way: f64| at(place.ground, place.sizes, place.centre, place.ground_scale, lift, f, way);
    for way in [1.0, -1.0] {
        for k in 0..LIFT_PIECES {
            let Some((a, b)) = place.land.clip(on(k as f64 / LIFT_PIECES as f64, way), on((k + 1) as f64 / LIFT_PIECES as f64, way)) else {
                continue;
            };
            for p in [a, b] {
                segments.extend([p[0] as f32, p[1] as f32, p[2] as f32, 0.0]);
            }
        }
    }
}

/// Pylons between the stations, as tall as the cable is above the ground there.
fn pylons_of(lift: &Lift, place: &Place, pylons: &mut Vec<Pylon>) {
    let sizes = place.sizes;
    let spans = 1.0_f64.max(js_round(lift.length / sizes.pylon_spacing)) as usize;
    let side = [lift.normal[0] * sizes.cable_gap, 0.0, lift.normal[1] * sizes.cable_gap];
    for k in 1..spans {
        let (p, h) = cable_line(place.ground, sizes, lift, k as f64 / spans as f64);
        pylons.push(Pylon { foot: place.world(p, place.ground_at(p)), top: place.world(p, h), side, yaw: lift.yaw, kind: lift.kind });
    }
}

/// How far up its lift each sample of a ride is. A chair never rolls back, whatever the GPS says.
fn progress_of(rides: &[Ride], lifts: &[Lift], s: &[f32]) -> Vec<Vec<f64>> {
    rides
        .iter()
        .map(|ride| {
            let Lift { bottom, axis, .. } = lifts[ride.lift];
            let mut highest: f64 = 0.0;
            (ride.from..=ride.to)
                .map(|i| {
                    highest = highest.max((dot(sub(s.xy(i), bottom), axis) / dot(axis, axis)).min(1.0));
                    highest
                })
                .collect()
        })
        .collect()
}
