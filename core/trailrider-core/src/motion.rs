//! Where the rider is and how the replay runs, before anything is drawn: the runs' samples on the
//! land, which way the figures face and how they are posed, the parts of the day, a set-length
//! replay's pace and its planned camera, and how far along the day you are
//! (web/src/animation/motion.ts). Places are the scene's, as for the lifts.

use crate::camera::FOLLOW_PITCH;
use crate::heights::HeightGrid;
use crate::lift_scene::Lifts;
use crate::look::{Trail, look};
use crate::math::{Between, Vec3, js_round, lerp, shortest_turn};
use crate::plan::{DayPlan, LEAD_S, Track};
use crate::samples::Samples;
use crate::{DayActivity, DayKind, DayMeta};
use std::collections::HashMap;
use std::f64::consts::{LN_2, PI};

/// Tracks are drawn slightly above the ground so they are not swallowed by it.
pub const CLEAR_M: f64 = 6.0;
/// The hold on the finished picture of a replay at a set speed, in real seconds, before it starts again.
pub const HOLD_S: f64 = 2.0;
/// The figures' beat, in radians a real second: about 90 turns of a crank, or 86 strides, a minute.
pub const CYCLE_RATE: f64 = 9.0;
const FIT_TRACK_S: f64 = 30.0; // how often along the day the wide view checks you are in it
const FIT_POINTS: usize = 7; // ...and every this many points of the runs
const RIDE_PARTS_S: f64 = 21.0; // seconds around a moment that say if a mountain ride is climbing there
const RIDE_CLIMB_MPS: f64 = 0.15;
const FOLLOW_HEADING_SAMPLES: f64 = 6.0; // your direction, over this many samples each way: the turns of a run are too quick to chase
const MAX_LEAN: f64 = 0.6;
const LEAN_PER_TURN: f64 = 2.5; // how far a skier leans for how far their skis turn over the samples either side...
const FULL_LEAN_KMH: f64 = 25.0; // ...all of it from this fast, less when slower
const LEAN_CROUCH: f64 = 0.25; // leaning into a turn crouches you this much more
const MAX_PITCH: f64 = 0.6; // tipped along the slope no further than this
const POSE_SAMPLES: f64 = 2.0; // a skier's slope and turn are taken over this many samples each way
const SKIER_LENGTH: f64 = 20.0; // in cartoon units: a slope is taken over at least this far
const RUN_STRIDE_KMH: f64 = 18.0; // a runner's stride is at its longest from this fast
const CROUCH_FROM_KMH: f64 = 20.0; // skiers and cyclists start to crouch at this speed...
const CROUCH_OVER_KMH: f64 = 40.0; // ...going down over this much faster...
const MOST_CROUCH: f64 = 0.75; // ...to this much
const POSE_JUMP_S: f64 = 10.0; // a jump in replay time of more than this (or a real second's worth) starts a pose afresh
// How long each part of a pose takes to ease to where it should be: real seconds, so the pose stays calm at any replay speed.
const EASE_YAW_S: f64 = 0.12;
const EASE_BODY_S: f64 = 0.4;
const EASE_PITCH_S: f64 = 0.2;
const EASE_LEAN_S: f64 = 0.3;
const EASE_CROUCH_S: f64 = 0.4;
const TRACK_HEADING_S: f64 = 9.0; // off the runs and lifts, your direction and speed are taken over this many seconds each way
const TRACK_STILL_KMH: f64 = 3.0; // slower than this you keep facing the way you were
const TRACK_TURN: f64 = 0.08; // how much of the way round to a new direction you turn each frame
const QUICK_LENGTH_S: f64 = 41.0; // a set-length replay, as for 45 seconds, and then...
const QUICK_HOLD_S: f64 = 4.0; // ...a hold on the finished picture; other lengths keep the same shares
const QUICK_STILL_M: f64 = 4.0; // moving less than this per sample counts as stopped, and is all but cut, even in a run
const QUICK_SPEED_SAMPLES: usize = 5; // the pace evens out speed over this many moving samples each way
const QUICK_HIGHLIGHTS: usize = 3; // your longest runs and your fastest
const QUICK_DOUBLING_S: f64 = 0.25; // the replay speed changes no faster than doubling in this long, so it never jolts
const SHOT_FPS: f64 = 30.0; // steps of the plan
const SHOT_MOVE_S: f64 = 1.0; // the camera's path smooths yours over about this long each way
const SHOT_REACH_S: f64 = 1.5; // it keeps in frame where you are this long either way
const SHOT_FRAME: f64 = 0.27; // you stay within this part of the camera's distance from the middle of the picture, up and down
const SHOT_TURN_S: f64 = 4.0; // it lines up with the way you are travelling over about this long each way...
pub(crate) const SHOT_OPEN_S: f64 = 2.5; // zooming in from the whole mountain
pub(crate) const SHOT_CLOSE_S: f64 = 3.0; // ...and back out to the finished day
const SHOT_MAX_TURN: f64 = 45.0 * PI / 180.0; // ...this far at most from the wide view, so you never lose the mountain...
const SHOT_TURN_RATE: f64 = 10.0 * PI / 180.0; // ...and no faster than this, in radians each second

/// The skis point the way you went over this many samples each way, swinging no faster than this a
/// sample; the upper body stays quiet, facing down the run while the skis turn under it.
const SKI_TURNS: (usize, f64) = (5, 25.0);
const BODY_TURNS: (usize, f64) = (14, 10.0);

/// A part of the day, as a set-length replay shares out its seconds. As a number (`part as u8`),
/// as the web and the motion fixtures have it: 0 highlight, 1 run, 2 lift, 3 rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Part {
    Highlight = 0,
    Run = 1,
    Lift = 2,
    Rest = 3,
}

impl Part {
    /// Real seconds of a 45 second replay for each part; stops are all but cut out: you stand still, so nothing jumps.
    fn seconds(self) -> f64 {
        match self {
            Part::Highlight => 13.0,
            Part::Run => 21.0,
            Part::Lift => 6.5,
            Part::Rest => 0.5,
        }
    }

    /// How far back each part is shot, at least.
    fn zoom(self) -> f64 {
        match self {
            Part::Highlight => 1.0,
            Part::Run | Part::Rest => 1.5,
            Part::Lift => 2.4,
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// A run as the scene draws it: where its samples start among the points, how many, and when it starts (replay seconds).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct PackedRun {
    pub offset: usize,
    pub count: usize,
    pub start: f64,
    pub person: usize,
}

/// How a figure is turned and posed: its skis' (or feet's) way and its upper body's, both yaws; how
/// far it tips along the slope and leans into a turn; how far it crouches, 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub yaw: f64,
    pub body: f64,
    pub pitch: f64,
    pub lean: f64,
    pub crouch: f64,
}

impl Pose {
    /// This pose eased towards `to`, `dt` real seconds on.
    fn eased_towards(&self, to: &Pose, dt: f64) -> Pose {
        let ease = |from: f64, to: f64, ease_s: f64| lerp(from, to, 1.0 - (-dt / ease_s).exp());
        Pose {
            yaw: ease(self.yaw, to.yaw, EASE_YAW_S),
            body: ease(self.body, to.body, EASE_BODY_S),
            pitch: ease(self.pitch, to.pitch, EASE_PITCH_S),
            lean: ease(self.lean, to.lean, EASE_LEAN_S),
            crouch: ease(self.crouch, to.crouch, EASE_CROUCH_S),
        }
    }
}

/// A figure to draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Figure {
    pub at: Vec3,
    pub pose: Pose,
    pub tint: [f64; 3],
    /// Which person's run, None for you between runs and lifts.
    pub day: Option<usize>,
    pub phase: f64,
}

/// Floats a figure packs into.
pub const FIGURE_FLOATS: usize = 13;

impl Figure {
    /// As the web and the motion fixtures have it: `x, y, z, yaw, body, pitch, lean, crouch, r, g,
    /// b, day (-1 for none), phase`.
    pub fn packed(&self) -> [f64; FIGURE_FLOATS] {
        let [x, y, z] = self.at;
        let [r, g, b] = self.tint;
        let p = self.pose;
        [x, y, z, p.yaw, p.body, p.pitch, p.lean, p.crouch, r, g, b, self.day.map_or(-1.0, |d| d as f64), self.phase]
    }
}

/// How the planned camera is tuned: how far back, how long either way it keeps you in frame, and how much of the picture you may fill.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShotTuning {
    pub zoom: f64,
    pub reach_s: f64,
    pub frame: f64,
}

impl Default for ShotTuning {
    fn default() -> ShotTuning {
        ShotTuning { zoom: 1.0, reach_s: SHOT_REACH_S, frame: SHOT_FRAME }
    }
}

/// The land under the day, and where the day's samples (local mercator metres) come in the scene on it.
struct Ground {
    heights: HeightGrid,
    centre: [f64; 2],
    scale: f64,
}

impl Ground {
    fn place(&self, [x, y]: [f64; 2]) -> Vec3 {
        [(x - self.centre[0]) * self.scale, self.heights.at(x, y), (y - self.centre[1]) * self.scale]
    }
}

/// The day in motion as the web app and the motion fixtures have it as JSON; the rest goes as flat arrays.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MotionSummary<'a> {
    pub view_yaw: f64,
    pub mean_y: f64,
    pub duration: f64,
    pub longest_run: usize,
    pub packed: &'a [PackedRun],
}

/// The day in motion, over its land, with its lifts (passed in where they are needed). Some of it
/// keeps state from frame to frame (which way you face off the runs, the figures' eased poses), so
/// call it in the order the frames come.
pub struct Motion {
    points: Vec<f32>,
    packed: Vec<PackedRun>,
    /// The way down the day: the wide view looks back up it.
    pub view_yaw: f64,
    pub mean_y: f64,
    /// Replay seconds, from the plan's day_start.
    pub duration: f64,
    pub longest_run: usize,
    /// Everywhere the route goes, for the wide view to fit.
    pub framed: Vec<Vec3>,
    ride: Option<DayKind>,
    ground: Ground,
    sample_s: f64,
    px_m: f64,
    track: Track,
    activities: Vec<DayActivity>,
    day_start: f64,
    ski_headings: Vec<f32>,
    body_headings: Vec<f32>,
    highlights: Vec<usize>,
    travelled: Vec<f64>,
    facing: f64,
    posed: HashMap<usize, (Pose, f64)>,
}

/// Floats per point of the runs: x, y, z in the scene, and km/h.
const POINT_FLOATS: usize = 4;

/// Point `i` of the runs' flat points: x, y, z, km/h.
trait Points {
    fn point(&self, i: usize) -> [f64; 4];
}

impl Points for [f32] {
    fn point(&self, i: usize) -> [f64; 4] {
        let p = &self[i * POINT_FLOATS..(i + 1) * POINT_FLOATS];
        [p[0], p[1], p[2], p[3]].map(f64::from)
    }
}

/// Interpolated (x, y, z, km/h) at a fractional sample index of a run.
fn sample_run(points: &[f32], r: &PackedRun, f: f64) -> [f64; 4] {
    let Between { i, j, k } = Between::new(f, r.count);
    let (a, b) = (points.point(r.offset + i), points.point(r.offset + j));
    [0, 1, 2, 3].map(|n| lerp(a[n], b[n], k))
}

fn top_speed(points: &[f32], r: &PackedRun) -> f64 {
    (r.offset..r.offset + r.count).fold(0.0, |top, i| top.max(points.point(i)[3]))
}

/// The way a skier faces at every sample of every run, packed like the points. Each is the way they
/// went around it, the nearest moves counting most and standing still not at all, and they turn
/// smoothly: headings run on past a full circle rather than wrapping, so they can be interpolated.
#[allow(clippy::needless_range_loop)] // by index, as the samples either side are
fn smooth_headings(points: &[f32], runs: &[PackedRun], (samples, max_degrees): (usize, f64)) -> Vec<f32> {
    let max_per_sample = max_degrees * PI / 180.0;
    let p = |i: usize, n: usize| points.point(i)[n];
    let mut headings = vec![0f32; points.len() / POINT_FLOATS];
    for &PackedRun { offset, count, .. } in runs {
        let end = offset + count - 1;
        let mut facing: Option<f64> = None;
        let mut i = end as i64;
        while i >= offset as i64 && facing.is_none() {
            // for a start that stands still
            let (x, z) = (p(end, 0) - p(i as usize, 0), p(end, 2) - p(i as usize, 2));
            if x.hypot(z) > 1.0 {
                facing = Some(x.atan2(z));
            }
            i -= 1;
        }
        let mut yaw = facing.unwrap_or(0.0);
        for i in offset..=end {
            let (mut x, mut z) = (0.0, 0.0);
            for k in i.saturating_sub(samples).max(offset)..end.min(i + samples) {
                if p(k, 3) < TRACK_STILL_KMH {
                    continue; // standing still, the GPS only wanders
                }
                let weight = (samples + 1) as f64 - (k as f64 + 0.5 - i as f64).abs();
                x += (p(k + 1, 0) - p(k, 0)) * weight;
                z += (p(k + 1, 2) - p(k, 2)) * weight;
            }
            if p(i, 3) >= TRACK_STILL_KMH && x.hypot(z) > 1.0 {
                yaw += shortest_turn(yaw, x.atan2(z));
            }
            headings[i] = yaw as f32; // stopped, you keep facing the way you were
        }
        // Limit the rate both ways, so a sharp turn spreads around its moment instead of lagging behind it.
        let limit = |headings: &mut [f32], i: usize, from: usize| {
            let (h, f) = (f64::from(headings[i]), f64::from(headings[from]));
            headings[i] = (f + max_per_sample).min((f - max_per_sample).max(h)) as f32;
        };
        for i in offset + 1..=end {
            limit(&mut headings, i, i - 1);
        }
        for i in (offset..end).rev() {
            limit(&mut headings, i, i + 1);
        }
    }
    headings
}

/// Every run's samples on the land, packed run after run; where each run starts among them; and the
/// way down the day, each run's start to its end added up.
fn pack_runs(plan: &DayPlan, ground: &Ground) -> (Vec<f32>, Vec<PackedRun>, f64) {
    let s = &plan.samples;
    let total: usize = plan.runs.iter().map(|r| r.count).sum();
    let mut points = Vec::with_capacity(total * POINT_FLOATS);
    let mut packed = Vec::new();
    let mut downhill = [0.0, 0.0];
    for r in &plan.runs {
        packed.push(PackedRun { offset: points.len() / POINT_FLOATS, count: r.count, start: r.start_tod - plan.day_start, person: 0 });
        for i in r.offset..r.offset + r.count {
            let [x, y, z] = ground.place(s.xy(i));
            points.extend([x, y + CLEAR_M, z, f64::from(s.kmh(i))].map(|v| v as f32));
        }
        let ([x0, y0], [x1, y1]) = (s.xy(r.offset), s.xy(r.offset + r.count - 1));
        downhill[0] += x1 - x0;
        downhill[1] += y1 - y0;
    }
    (points, packed, downhill[0].atan2(downhill[1]))
}

/// The runs a set-length replay dwells on: your longest, and your fastest.
fn pick_highlights(points: &[f32], packed: &[PackedRun]) -> Vec<usize> {
    let mut longest: Vec<usize> = (0..packed.len()).collect();
    longest.sort_by_key(|&r| std::cmp::Reverse(packed[r].count)); // stable, as JavaScript's
    let mut fastest: Vec<usize> = (0..packed.len()).collect();
    fastest.sort_by(|&a, &b| top_speed(points, &packed[b]).total_cmp(&top_speed(points, &packed[a])));
    let mut chosen: Vec<usize> = longest.into_iter().take(QUICK_HIGHLIGHTS - 1).collect();
    chosen.extend(fastest.first());
    chosen
}

/// Everywhere the route goes, for the wide view to fit: the ridden lifts' stations, the runs, and the
/// stretches between them.
fn framed_places(lifts: &Lifts, points: &[f32], ground: &Ground, track: &Track, sample_s: f64, duration: f64) -> Vec<Vec3> {
    let mut framed: Vec<Vec3> = lifts.stations.iter().filter(|st| st.ridden).map(|st| st.at).collect();
    for i in (0..points.len() / POINT_FLOATS).step_by(FIT_POINTS) {
        let [x, y, z, _] = points.point(i);
        framed.push([x, y, z]);
    }
    let mut t = 0.0;
    while t < duration {
        framed.push(ground.place(track.at(sample_s, t)));
        t += FIT_TRACK_S;
    }
    framed
}

/// How far along the route you are at every sample_s, for the distance shown beside the preview.
fn travelled_by(track: &Track, sample_s: f64, duration: f64) -> Vec<f64> {
    let ticks = (duration / sample_s).ceil() as usize + 1;
    let mut travelled = vec![0.0; ticks];
    for k in 1..ticks {
        let (a, b) = (track.at(sample_s, (k - 1) as f64 * sample_s), track.at(sample_s, k as f64 * sample_s));
        travelled[k] = travelled[k - 1] + (b[0] - a[0]).hypot(b[1] - a[1]);
    }
    travelled
}

impl Motion {
    /// The day in motion: `plan` from plan_day, `ground` its land, `lifts` built over it, `px_m` a
    /// cartoon size unit in metres (look::cartoon_unit).
    pub fn build(meta: &DayMeta, plan: &DayPlan, ground: HeightGrid, lifts: &Lifts, px_m: f64) -> Motion {
        let sample_s = f64::from(meta.sample_s);
        let ground = Ground { heights: ground, centre: plan.centre, scale: plan.ground_scale };
        let (points, packed, view_yaw) = pack_runs(plan, &ground);
        let total = points.len() / POINT_FLOATS;
        let mean_y = (0..total).fold(0.0, |sum, i| sum + points.point(i)[1] / total as f64);
        let last_end = packed.iter().map(|r| r.start + (r.count - 1) as f64 * sample_s).fold(f64::NEG_INFINITY, f64::max);
        let duration = last_end + LEAD_S;
        let highlights = if meta.kind.is_some() { Vec::new() } else { pick_highlights(&points, &packed) };
        Motion {
            framed: framed_places(lifts, &points, &ground, &plan.track, sample_s, duration),
            travelled: travelled_by(&plan.track, sample_s, duration),
            ski_headings: smooth_headings(&points, &packed, SKI_TURNS),
            body_headings: smooth_headings(&points, &packed, BODY_TURNS),
            longest_run: plan.runs.iter().map(|r| r.count).max().unwrap_or(0),
            points,
            packed,
            view_yaw,
            mean_y,
            duration,
            ride: meta.kind,
            ground,
            sample_s,
            px_m,
            track: plan.track.clone(),
            activities: meta.activities.clone(),
            day_start: plan.day_start,
            highlights,
            facing: 0.0,
            posed: HashMap::new(),
        }
    }

    /// The runs' samples on the land: `x, y, z, km/h` each, run after run.
    pub fn points(&self) -> &[f32] {
        &self.points
    }

    /// What the web gets of it as JSON (MotionSummary).
    pub fn summary(&self) -> MotionSummary<'_> {
        MotionSummary {
            view_yaw: self.view_yaw,
            mean_y: self.mean_y,
            duration: self.duration,
            longest_run: self.longest_run,
            packed: &self.packed,
        }
    }

    /// Where each run's samples are among the points, and when it starts.
    pub fn packed(&self) -> &[PackedRun] {
        &self.packed
    }

    fn track(&self, t: f64) -> [f64; 2] {
        self.track.at(self.sample_s, t)
    }

    fn on_ground(&self, at: [f64; 2]) -> Vec3 {
        self.ground.place(at)
    }

    /// The run under way at replay time t, if any.
    pub fn run_at(&self, t: f64) -> Option<usize> {
        self.packed.iter().position(|r| t >= r.start && t <= r.start + (r.count - 1) as f64 * self.sample_s)
    }

    /// Where you are at replay time t: on a run, on a lift, or in between.
    pub fn place_of(&self, lifts: &Lifts, t: f64) -> Vec3 {
        if let Some(run) = self.run_at(t) {
            let r = &self.packed[run];
            let [x, y, z, _] = sample_run(&self.points, r, (t - r.start) / self.sample_s);
            return [x, y - CLEAR_M, z];
        }
        lifts.rider_place(t, 0).map_or_else(|| self.on_ground(self.track(t)), |(at, _)| at)
    }

    /// You between runs and lifts, for the moments no run or chair shows you: where, how fast, how
    /// tipped. Turns you a step towards where you go.
    fn off_piste(&mut self, t: f64) -> (Vec3, f64, f64) {
        let at = self.on_ground(self.track(t));
        let before = self.on_ground(self.track(t - TRACK_HEADING_S));
        let after = self.on_ground(self.track(t + TRACK_HEADING_S));
        let (hx, hz) = (after[0] - before[0], after[2] - before[2]);
        let kmh = hx.hypot(hz) / (2.0 * TRACK_HEADING_S) * 3.6;
        if kmh >= TRACK_STILL_KMH {
            self.facing += shortest_turn(self.facing, hx.atan2(hz)) * TRACK_TURN;
        }
        (at, kmh, (after[1] - before[1]).atan2(hx.hypot(hz).max(SKIER_LENGTH * self.px_m)))
    }

    /// Where you are and which way you go ([x, z]), for the camera to follow.
    pub fn followed(&mut self, lifts: &Lifts, t: f64) -> (Vec3, [f64; 2]) {
        if let Some(run) = self.run_at(t) {
            let r = self.packed[run];
            let now = (t - r.start) / self.sample_s;
            let p = sample_run(&self.points, &r, now);
            let before = sample_run(&self.points, &r, (now - FOLLOW_HEADING_SAMPLES).max(0.0));
            let after = sample_run(&self.points, &r, (now + FOLLOW_HEADING_SAMPLES).min((r.count - 1) as f64));
            return ([p[0], p[1], p[2]], [after[0] - before[0], after[2] - before[2]]);
        }
        if let Some(place) = lifts.rider_place(t, 0) {
            return place;
        }
        let (at, _, _) = self.off_piste(t);
        (at, [self.facing.sin(), self.facing.cos()])
    }

    /// The trail's color at a speed: look.json's `trail.speedColors`, one per `speedStops` (km/h).
    fn speed_rgb(&self, kmh: f64) -> [f64; 3] {
        let Trail { speed_stops: stops, speed_colors: ramp } = &look().trail;
        let mut color = ramp[0];
        for i in 1..stops.len() {
            if kmh > stops[i - 1] {
                let k = ((kmh - stops[i - 1]) / (stops[i] - stops[i - 1])).min(1.0);
                let (lo, hi) = (ramp[i - 1], ramp[i]);
                color = [lo[0] + (hi[0] - lo[0]) * k, lo[1] + (hi[1] - lo[1]) * k, lo[2] + (hi[2] - lo[2]) * k];
            }
        }
        color
    }

    /// How a figure crouches: skiers and cyclists at speed, a runner's stride lengthens sooner.
    fn crouch_at(&self, kmh: f64) -> f64 {
        if self.ride == Some(DayKind::Run) {
            (kmh / RUN_STRIDE_KMH).min(1.0)
        } else {
            ((kmh - CROUCH_FROM_KMH) / CROUCH_OVER_KMH).clamp(0.0, 1.0) * MOST_CROUCH
        }
    }

    /// A skier `now` samples into run `r`: where, how fast, and posed turned the way it travels,
    /// tipped along the slope and leaning into turns.
    fn pose_on_run(&self, r: &PackedRun, now: f64) -> ([f64; 4], Pose) {
        let last = (r.count - 1) as f64;
        let p = sample_run(&self.points, r, now);
        let before = sample_run(&self.points, r, (now - POSE_SAMPLES).max(0.0));
        let after = sample_run(&self.points, r, (now + POSE_SAMPLES).min(last));
        let flat = (after[0] - before[0]).hypot(after[2] - before[2]);
        let at = |headings: &[f32], f: f64| {
            let Between { i, j, k } = Between::new(f, r.count);
            lerp(f64::from(headings[r.offset + i]), f64::from(headings[r.offset + j]), k)
        };
        let turn = at(&self.ski_headings, (now + POSE_SAMPLES).min(last)) - at(&self.ski_headings, (now - POSE_SAMPLES).max(0.0));
        let lean = (turn * LEAN_PER_TURN).clamp(-MAX_LEAN, MAX_LEAN) * (p[3] / FULL_LEAN_KMH).clamp(0.0, 1.0);
        let pose = Pose {
            yaw: at(&self.ski_headings, now),
            body: at(&self.body_headings, now),
            // Over at least a skier's length: barely moving, one terrain step would look like a cliff.
            pitch: (after[1] - before[1]).atan2(flat.max(SKIER_LENGTH * self.px_m)).clamp(-MAX_PITCH, MAX_PITCH),
            lean,
            crouch: (self.crouch_at(p[3]) + lean.abs() * LEAN_CROUCH).min(1.0),
        };
        (p, pose)
    }

    /// The figures at replay time t, `dt` real seconds after the last frame, at `rate` replay seconds a
    /// real second: a skier at the front of each run under way (pose_on_run); or you between runs and
    /// lifts. `phase` is the pedals' and strides' beat.
    pub fn place_figures(&mut self, lifts: &Lifts, t: f64, dt: f64, rate: f64, phase: f64) -> Vec<Figure> {
        let mut out = Vec::new();
        for (index, r) in self.packed.iter().enumerate() {
            let now = (t - r.start) / self.sample_s;
            if now < 0.0 || now > (r.count - 1) as f64 {
                continue;
            }
            let (p, pose) = self.pose_on_run(r, now);
            // Eases the pose towards `pose` in real time. A jump in replay time starts afresh.
            let eased = match self.posed.get(&index) {
                Some((was, at_t)) if (t - at_t).abs() <= rate.max(POSE_JUMP_S) => was.eased_towards(&pose, dt),
                _ => pose,
            };
            self.posed.insert(index, (eased, t));
            out.push(Figure { at: [p[0], p[1] - CLEAR_M, p[2]], pose: eased, tint: self.speed_rgb(p[3]), day: Some(r.person), phase });
        }
        if let Some(run) = self.run_at(t) {
            let r = self.packed[run];
            self.facing = f64::from(self.ski_headings[r.offset + ((t - r.start) / self.sample_s).floor() as usize]); // to carry on the same way afterwards
        } else if lifts.rider_place(t, 0).is_none() {
            let (at, kmh, pitch) = self.off_piste(t);
            let facing = self.facing;
            let pose = Pose { yaw: facing, body: facing, pitch, lean: 0.0, crouch: 0.0 };
            out.push(Figure { at, pose, tint: self.speed_rgb(kmh), day: None, phase });
        }
        out
    }

    /// How far you get in the sample from t, on the ground. Stops and long recording gaps don't count.
    pub fn metres_at(&self, lifts: &Lifts, t: f64) -> f64 {
        let within = |spans: &[[f64; 2]]| spans.iter().any(|&[from, to]| t >= from && t <= to);
        if within(&self.track.leaps) {
            return 0.0;
        }
        if lifts.rider_at(t, 0).lift.is_none() && within(&self.track.stops) {
            return 0.0;
        }
        let (a, b) = (self.place_of(lifts, t), self.place_of(lifts, t + self.sample_s));
        (b[0] - a[0]).hypot(b[2] - a[2])
    }

    /// The part of the day at replay time t.
    pub fn part_of_day(&self, lifts: &Lifts, t: f64) -> Part {
        if self.metres_at(lifts, t) < QUICK_STILL_M {
            return Part::Rest;
        }
        if self.ride == Some(DayKind::Mountain) {
            // climbs pass quickly, like lifts, and the time goes to the descents
            let climb = (self.place_of(lifts, t + RIDE_PARTS_S)[1] - self.place_of(lifts, t - RIDE_PARTS_S)[1]) / (2.0 * RIDE_PARTS_S);
            return if climb > RIDE_CLIMB_MPS { Part::Lift } else { Part::Run };
        }
        match self.run_at(t) {
            Some(run) if self.highlights.contains(&run) => Part::Highlight,
            Some(_) => Part::Run,
            None if lifts.rider_at(t, 0).lift.is_some() => Part::Lift,
            None => Part::Run, // the rest is getting about, so it isn't cut
        }
    }

    /// How far a stop's end is from its start, shared out over its samples: wandering leaves you somewhere else.
    pub fn hop_at(&self, lifts: &Lifts, t: f64) -> f64 {
        let Some(&[from, to]) = self.track.stops.iter().find(|&&[from, to]| t >= from && t <= to) else { return 0.0 };
        if lifts.rider_at(t, 0).lift.is_some() {
            return 0.0;
        }
        let (a, b) = (self.place_of(lifts, from), self.place_of(lifts, to + self.sample_s));
        (b[0] - a[0]).hypot(b[2] - a[2]) * self.sample_s / (to - from + self.sample_s)
    }

    /// The hold on the finished picture of a set-length replay of `seconds`.
    pub fn hold_of(seconds: f64) -> f64 {
        seconds * QUICK_HOLD_S / (QUICK_LENGTH_S + QUICK_HOLD_S)
    }

    /// A set-length replay of `seconds`, hold included.
    pub fn pace(&self, lifts: &Lifts, seconds: f64) -> Pace {
        Pace::build(
            self.duration,
            self.sample_s,
            |t| self.part_of_day(lifts, t),
            |t| self.metres_at(lifts, t),
            |t| self.hop_at(lifts, t),
            seconds - Motion::hold_of(seconds),
        )
    }

    /// The planned camera for a replay paced by `pace`, in a picture `aspect` wide to high.
    pub fn shot(&self, lifts: &Lifts, pace: &Pace, aspect: f64, tuning: ShotTuning) -> Shot {
        Shot::build(pace, |t| self.place_of(lifts, t), |t| self.part_of_day(lifts, t), self.view_yaw, aspect, FOLLOW_PITCH, tuning)
    }

    /// How far along the route you are at replay time t, 0 to 1.
    pub fn done_at(&self, t: f64) -> f64 {
        let ticks = self.travelled.len();
        Between::clamped(t / self.sample_s, ticks).of(&self.travelled) / self.travelled[ticks - 1].max(1e-6)
    }

    /// The day's sample the rider is at, at replay time t: the last one of the recording before, between them.
    pub fn sample_at(&self, t: f64) -> usize {
        let mut at = 0;
        for a in &self.activities {
            let since = t - (a.start_tod - self.day_start);
            if since < 0.0 {
                break;
            }
            at = a.offset + (a.count - 1).min((since / self.sample_s).floor() as usize);
        }
        at
    }
}

/// A set-length replay as a map between replay time and real time, so it comes out the right length
/// and the slider still works. Each part of the day gets its share of the seconds, spent by distance
/// and evened out, so the skier keeps a steady pace on screen without leaving their real path: time
/// hurries through the slow stretches and stops. A stop takes only as long as it takes to cover the
/// hop it leaves you with, at that same pace, so it passes without a jump. The speed also eases: it
/// is held down around a slow part, so that slowing down starts before it, not during it.
#[derive(Clone, Debug, PartialEq)]
pub struct Pace {
    /// Real seconds, the hold left out.
    pub total: f64,
    duration: f64,
    step: f64,
    log_rates: Vec<f64>,
    clips: Vec<f64>,
}

impl Pace {
    fn build(
        duration: f64,
        step: f64,
        part_at: impl Fn(f64) -> Part,
        amount_at: impl Fn(f64) -> f64,
        hop_at: impl Fn(f64) -> f64,
        length: f64,
    ) -> Pace {
        let parts: Vec<Part> = (0..(duration / step).ceil() as usize + 1).map(|k| part_at(k as f64 * step)).collect();
        // Stops don't count: they pass in a blink, between whatever comes either side of them.
        let moving: Vec<usize> = (0..parts.len()).filter(|&k| parts[k] != Part::Rest).collect();
        let amounts: Vec<f64> = moving.iter().map(|&k| amount_at(k as f64 * step)).collect();
        let mut shares = vec![1.0; parts.len()];
        for (i, &k) in moving.iter().enumerate() {
            let near = &amounts[i.saturating_sub(QUICK_SPEED_SAMPLES)..(i + QUICK_SPEED_SAMPLES + 1).min(amounts.len())];
            shares[k] = near.iter().fold(0.0, |sum, v| sum + v) / near.len() as f64;
        }
        let mut totals = [0.0; 4];
        for (k, part) in parts.iter().enumerate() {
            totals[part.index()] += shares[k];
        }
        let pace = totals[Part::Run.index()] / Part::Run.seconds(); // amount per second on screen
        let blink = Part::Rest.seconds() / 1f64.max((parts.len() - moving.len()) as f64); // seconds for a sample of a stop
        let wanted: Vec<f64> = parts
            .iter()
            .enumerate()
            .map(|(k, &part)| {
                if part == Part::Rest {
                    step / blink.max(hop_at(k as f64 * step) / pace)
                } else {
                    step * totals[part.index()] / (shares[k] * part.seconds())
                }
            })
            .collect();
        let easing = LN_2 / QUICK_DOUBLING_S;
        let (mut log_rates, mut clips) = (Vec::new(), Vec::new());
        let mut scale = 1.0;
        for _ in 0..12 {
            log_rates = wanted.iter().map(|w| (w * scale).ln()).collect();
            let hold = |log_rates: &mut [f64], k: usize, from: usize| {
                log_rates[k] = log_rates[k].min(log_rates[from] + easing * step / log_rates[from].exp());
            };
            for i in 1..moving.len() {
                hold(&mut log_rates, moving[i], moving[i - 1]);
            }
            for i in (0..moving.len().saturating_sub(1)).rev() {
                hold(&mut log_rates, moving[i], moving[i + 1]);
            }
            clips = vec![0.0];
            for k in 1..parts.len() {
                clips.push(clips[k - 1] + step / log_rates[k - 1].exp());
            }
            scale *= clips[clips.len() - 1] / length;
        }
        Pace { total: clips[clips.len() - 1], duration, step, log_rates, clips }
    }

    /// Replay seconds a real second, at replay time t.
    pub fn rate_at(&self, t: f64) -> f64 {
        let k = (t / self.step).floor().max(0.0).min((self.log_rates.len() - 1) as f64) as usize;
        self.log_rates[k].exp()
    }

    /// How far into the replay, in real seconds, replay time t comes.
    pub fn clip_at(&self, t: f64) -> f64 {
        if t <= 0.0 {
            return 0.0;
        }
        if t >= self.duration {
            return self.total + (t - self.duration);
        }
        let k = (t / self.step).floor() as usize;
        lerp(self.clips[k], self.clips[k + 1], t / self.step - k as f64)
    }

    /// The replay time this far into the replay.
    pub fn time_at(&self, clip: f64) -> f64 {
        if clip <= 0.0 {
            return 0.0;
        }
        if clip >= self.total {
            return self.duration + (clip - self.total);
        }
        let (mut low, mut high) = (0, self.clips.len() - 1);
        while high - low > 1 {
            let middle = (low + high) >> 1;
            if self.clips[middle] <= clip {
                low = middle;
            } else {
                high = middle;
            }
        }
        (low as f64 + (clip - self.clips[low]) / (self.clips[high] - self.clips[low])) * self.step
    }
}

/// `values` blurred over about `seconds` each way at SHOT_FPS.
fn blurred(values: &[f64], seconds: f64) -> Vec<f64> {
    let reach = js_round(seconds * SHOT_FPS * 2.0) as i64;
    let weights: Vec<f64> = (0..=reach * 2).map(|i| (-0.5 * ((i - reach) as f64 / (seconds * SHOT_FPS)).powi(2)).exp()).collect();
    let last = values.len() as i64 - 1;
    (0..values.len() as i64)
        .map(|k| {
            let (mut sum, mut weight) = (0.0, 0.0);
            for (i, w) in weights.iter().enumerate() {
                sum += values[(k + i as i64 - reach).clamp(0, last) as usize] * w;
                weight += w;
            }
            sum / weight
        })
        .collect()
}

/// Where the planned camera is at a moment: what it looks at, its yaw, how far back it is (as a
/// part of the follow camera's distance), and how far back it must be to hold you in frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShotAt {
    pub target: Vec3,
    pub yaw: f64,
    pub zoom: f64,
    pub reach: f64,
}

/// Floats a planned camera's moment packs into.
pub const SHOT_FLOATS: usize = 6;

impl ShotAt {
    /// As the web and the motion fixtures have it: `target x, y, z, yaw, zoom, reach`.
    pub fn packed(&self) -> [f64; SHOT_FLOATS] {
        let [x, y, z] = self.target;
        [x, y, z, self.yaw, self.zoom, self.reach]
    }

    /// Back from `packed`'s floats (the first SHOT_FLOATS of them).
    pub fn from_packed(v: &[f64]) -> ShotAt {
        ShotAt { target: [v[0], v[1], v[2]], yaw: v[3], zoom: v[4], reach: v[5] }
    }
}

/// A planned camera for a set-length replay: a smooth path through where you are going to be, so it
/// arrives with you, drawing back as far as it takes to hold you in frame and closing in where it can.
/// It turns slowly to line the way you travel up with the long side of the picture, so you can be
/// closer. That goes by the line you travel along, not which way along it, or it would swing right
/// round each time you turn from a run to a lift.
#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
    target: [Vec<f64>; 3],
    yaws: Vec<f64>,
    zoom: Vec<f64>,
    reach: Vec<f64>,
}

impl Shot {
    #[allow(clippy::needless_range_loop)] // by index, as the moments either side are
    fn build(
        pace: &Pace,
        place_at: impl Fn(f64) -> Vec3,
        part_at: impl Fn(f64) -> Part,
        wide_yaw: f64,
        aspect: f64,
        pitch: f64,
        tuning: ShotTuning,
    ) -> Shot {
        let count = (pace.total * SHOT_FPS).ceil() as usize + 1;
        let second = |k: usize| k as f64 / SHOT_FPS;
        let places: Vec<Vec3> = (0..count).map(|k| place_at(pace.time_at(second(k)))).collect();
        let target = [0, 1, 2].map(|axis| blurred(&places.iter().map(|p| p[axis]).collect::<Vec<_>>(), SHOT_MOVE_S));
        // Directions along a line add up doubled: then going up one way and down the other agree.
        let fps = SHOT_FPS as usize;
        let moves: Vec<[f64; 2]> = (0..count)
            .map(|k| {
                let (from, to) = (k.saturating_sub(fps), (k + fps).min(count - 1));
                [target[0][to] - target[0][from], target[2][to] - target[2][from]]
            })
            .collect();
        let doubled =
            |f: fn(f64) -> f64| blurred(&moves.iter().map(|&[x, z]| x.hypot(z) * f(2.0 * x.atan2(z))).collect::<Vec<_>>(), SHOT_TURN_S);
        let (cosines, sines) = (doubled(f64::cos), doubled(f64::sin));
        let mut offsets: Vec<f64> = (0..count)
            .map(|k| {
                let line = sines[k].atan2(cosines[k]) / 2.0 + if aspect < 1.0 { 0.0 } else { PI / 2.0 };
                let turn = (line - wide_yaw).sin().asin(); // the same line, nearest the wide view
                // Straight by the time it zooms out, as well as when it zooms in, which move enough on their own.
                let room = (second(k) - SHOT_OPEN_S).min(pace.total - SHOT_CLOSE_S - second(k)).max(0.0) * SHOT_TURN_RATE;
                SHOT_MAX_TURN.min(room).min((-SHOT_MAX_TURN).max(-room).max(turn))
            })
            .collect();
        let most = SHOT_TURN_RATE / SHOT_FPS;
        for k in 1..count {
            offsets[k] = (offsets[k - 1] + most).min((offsets[k - 1] - most).max(offsets[k]));
        }
        for k in (0..count.saturating_sub(1)).rev() {
            offsets[k] = (offsets[k + 1] + most).min((offsets[k + 1] - most).max(offsets[k]));
        }
        let yaws: Vec<f64> = blurred(&offsets, SHOT_MOVE_S).into_iter().map(|offset| wide_yaw + offset).collect();
        let reach_steps = js_round(tuning.reach_s * SHOT_FPS) as usize;
        let reach: Vec<f64> = (0..count)
            .map(|k| {
                let (sin, cos) = (yaws[k].sin(), yaws[k].cos());
                let mut far: f64 = 0.0;
                for j in k.saturating_sub(reach_steps)..=(k + reach_steps).min(count - 1) {
                    let [x, y, z] = [places[j][0] - target[0][k], places[j][1] - target[1][k], places[j][2] - target[2][k]];
                    let across = (x * cos - z * sin).abs() / aspect;
                    let up_down = (x * sin + z * cos).abs() * pitch.sin() + y.abs() * pitch.cos();
                    far = far.max(across).max(up_down);
                }
                far / tuning.frame
            })
            .collect();
        let reach = blurred(&reach, SHOT_MOVE_S);
        let zoom = blurred(&(0..count).map(|k| part_at(pace.time_at(second(k))).zoom() * tuning.zoom).collect::<Vec<_>>(), SHOT_MOVE_S);
        Shot { target, yaws, zoom, reach }
    }

    /// The camera `clip` real seconds into the replay.
    pub fn at(&self, clip: f64) -> ShotAt {
        let at = Between::clamped(clip * SHOT_FPS, self.yaws.len());
        ShotAt {
            target: [at.of(&self.target[0]), at.of(&self.target[1]), at.of(&self.target[2])],
            yaw: at.of(&self.yaws),
            zoom: at.of(&self.zoom),
            reach: at.of(&self.reach),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_the_parts_as_the_web_does() {
        assert_eq!([Part::Highlight, Part::Run, Part::Lift, Part::Rest].map(|p| p as u8), [0, 1, 2, 3]);
    }
}
