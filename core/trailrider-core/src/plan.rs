//! What a day is to the animation, before any terrain or GPU: the runs it shows, its samples with
//! the gaps inside runs bridged, the square of land around it, when it starts, and where you are
//! at every moment (web/src/animation/plan.ts and runs.ts). Every engine that draws the day starts
//! from this.

use crate::earth::from_mercator;
use crate::lift_scene::MIN_LIFT_S;
use crate::math::{Between, js_round, lerp};
use crate::samples::{STRIDE, Samples, State, lift_stretches};
use crate::{Day, DayActivity, DayMeta};
use serde::Serialize;
use std::f64::consts::PI;

// What counts as one downhill run (runs.ts).
const MOVING_KMH: f32 = 5.0; // slower is standing around
const MAX_STOP_S: f64 = 60.0; // a longer stop (a hut, a long wait) ends a piece of run...
const MIN_RUN_S: f64 = 30.0;
const MIN_DROP_M: f64 = 80.0;
// ...but the next piece continues the same run when it goes on downhill from where you stopped.
const JOIN_TOLERANCE_M: f64 = 10.0; // barometer noise: it may start this much higher
const JOIN_MIN_DROP_M: f64 = 20.0; // it must itself go downhill (shuffling in a lift queue does not)
const JOIN_MAX_PAUSE_S: f64 = 600.0; // a longer break (lunch at a hut) starts a new run

// The land around the day, and the track.
const MARGIN_M: f64 = 700.0; // terrain around the runs
const RIDE_MARGIN_M: f64 = 1500.0; // land around a ride
const RIDE_MARGIN: f64 = 0.3; // ...and this part of its width on top
pub(crate) const LEAD_S: f64 = 60.0; // "as skied" starts this long before the first run (and ends this long after the last)
// Staying inside an area this wide for this long is a stop, however much the position wanders:
// indoors the GPS drifts for minutes, hundreds of metres in all, while you sit having lunch.
const STOP_AREA_M: f64 = 60.0;
const STOP_MIN_S: f64 = 90.0;
// Indoors the drift can wander further than that: stops this close together, in this wide an area
// and at the same height, are one long stop in one building.
const STOP_JOIN_S: f64 = 180.0;
const STOP_JOIN_AREA_M: f64 = 250.0;
const STOP_JOIN_CLIMB_M: f64 = 15.0;
const TRACK_SMOOTH_SAMPLES: usize = 3; // off the runs and lifts, your position is averaged this many samples each way
const MAX_GLIDE_M: f64 = 1000.0; // a recording gap up to this long is glided over; a longer one is a cut, a straight line would be a guess

/// Where you are off the runs and lifts, every sample_s from the day's start: smoothed, standing still at stops.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Track {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    /// Recording gaps too long to glide over, in replay seconds.
    pub leaps: Vec<[f64; 2]>,
    /// Where you stood (or wandered about one spot), in replay seconds.
    pub stops: Vec<[f64; 2]>,
}

impl Track {
    /// Where the track has you at replay time t, between its ticks too.
    pub fn at(&self, sample_s: f64, t: f64) -> [f64; 2] {
        let now = Between::clamped(t / sample_s, self.x.len());
        [now.of(&self.x), now.of(&self.y)]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DayPlan {
    /// The day's samples, a copy with the recording gaps inside runs bridged.
    pub samples: Vec<f32>,
    /// The runs shown: a ski day's descents, or a ride's or run's whole recordings.
    pub runs: Vec<DayActivity>,
    /// The middle of the route, in the samples' units, and as [lng, lat].
    pub centre: [f64; 2],
    pub lng_lat: [f64; 2],
    /// Mercator metres to ground metres.
    pub ground_scale: f64,
    /// Half the side of the square of land around the route, in ground metres.
    pub half_m: f64,
    /// Replay time 0, as a local time of day in seconds: a little before the first run.
    pub day_start: f64,
    pub track: Track,
}

/// A plan as the web app and the plan fixtures have it as JSON; its samples and track go as flat arrays.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanSummary<'a> {
    pub runs: &'a [DayActivity],
    pub centre: [f64; 2],
    pub lng_lat: [f64; 2],
    pub ground_scale: f64,
    pub half_m: f64,
    pub day_start: f64,
    pub leaps: &'a [[f64; 2]],
    pub stops: &'a [[f64; 2]],
}

impl DayPlan {
    pub fn summary(&self) -> PlanSummary<'_> {
        PlanSummary {
            runs: &self.runs,
            centre: self.centre,
            lng_lat: self.lng_lat,
            ground_scale: self.ground_scale,
            half_m: self.half_m,
            day_start: self.day_start,
            leaps: &self.track.leaps,
            stops: &self.track.stops,
        }
    }
}

/// The day as the animation plays it; None for a day with no run to show.
pub fn plan_day(day: &Day) -> Option<DayPlan> {
    let meta = &day.meta;
    let mut s = day.samples.clone(); // a copy: gaps inside runs get bridged
    let ride = meta.kind.is_some(); // a bike ride or a run: all of it is one long run, with no lifts
    let runs = if ride || meta.one_run { meta.activities.clone() } else { split_runs(day) };
    if runs.is_empty() {
        return None;
    }
    bridge_gaps(&mut s, &runs); // the scene draws every sample, so glide over recording gaps inside a run

    // The scene: a square of terrain around the whole route, and under every lift ridden while the
    // replay plays, so you never ride off it. Lifts ridden only before or after are cut at its edge.
    let sample_s = f64::from(meta.sample_s);
    let day_start = runs.iter().map(|r| r.start_tod).fold(f64::INFINITY, f64::min) - LEAD_S;
    let day_end = runs.iter().map(|r| r.start_tod + (r.count - 1) as f64 * sample_s).fold(f64::NEG_INFINITY, f64::max) + LEAD_S;
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    let lifts = lift_stretches(&meta.activities, &s, sample_s, MIN_LIFT_S)
        .into_iter()
        .filter(|&(i, j)| in_replay(meta, sample_s, i, j, day_start, day_end));
    for (first, last) in runs.iter().map(|r| (r.offset, r.offset + r.count - 1)).chain(lifts) {
        for i in first..=last {
            let [x, y] = s.xy(i);
            (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y));
        }
    }
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let lng_lat = to_lng_lat(day, cx, cy);
    let ground_scale = (lng_lat[1] * PI / 180.0).cos(); // mercator metres -> ground metres
    // A long ride keeps away from the edge of the scene too, where the land fades out.
    let widest = (x1 - x0).max(y1 - y0) * ground_scale;
    let half_m = widest / 2.0 + if ride { RIDE_MARGIN_M + widest * RIDE_MARGIN } else { MARGIN_M };
    let track = build_track(day, &s, day_start, ground_scale);
    Some(DayPlan { samples: s, runs, centre: [cx, cy], lng_lat, ground_scale, half_m, day_start, track })
}

/// Whether samples `i` to `j` (within one activity) overlap the replay, from `day_start` to `day_end` (local times of day).
fn in_replay(meta: &DayMeta, sample_s: f64, i: usize, j: usize, day_start: f64, day_end: f64) -> bool {
    let a = meta.activities.iter().find(|a| i >= a.offset && i < a.offset + a.count).expect("a stretch is in an activity");
    let start = a.start_tod + (i - a.offset) as f64 * sample_s;
    let end = start + (j - i) as f64 * sample_s;
    end > day_start && start < day_end
}

/// Local "mercator metres" (the samples' x/y) to [lng, lat].
fn to_lng_lat(day: &Day, x: f64, y: f64) -> [f64; 2] {
    from_mercator(day.meta.origin[0] + x / day.meta.unit_m, day.meta.origin[1] + y / day.meta.unit_m)
}

/// Cut a day into downhill runs: stretches skied without lifts, trimmed to when you were actually
/// moving, that drop at least MIN_DROP_M. A stop or recording gap splits the descent into pieces;
/// consecutive pieces are joined back into one run when no lift was taken between them and the
/// later piece starts no higher than the earlier one ended and goes on downhill.
fn split_runs(day: &Day) -> Vec<DayActivity> {
    let (meta, s) = (&day.meta, &day.samples);
    let sample_s = f64::from(meta.sample_s);
    let height = |i: usize| f64::from(day.altitude[i]);
    let max_stop = js_round(MAX_STOP_S / sample_s) as usize;
    let moving = |i: usize| s.state(i) == State::Run && s.kmh(i) >= MOVING_KMH;
    let mut runs = Vec::new();
    for a in &meta.activities {
        let end = a.offset + a.count;
        // Pieces of descent: from the first moving sample, through short stops, to the last moving one.
        let mut pieces: Vec<(usize, usize)> = Vec::new();
        let mut i = a.offset;
        while i < end {
            if !moving(i) {
                i += 1;
                continue;
            }
            let (mut last, mut j) = (i, i + 1);
            while j < end && s.state(j) == State::Run && j - last <= max_stop {
                if moving(j) {
                    last = j;
                }
                j += 1;
            }
            pieces.push((i, last));
            i = last + 1;
        }
        let continues = |prev_last: usize, (first, last): (usize, usize)| {
            if (first - prev_last) as f64 * sample_s > JOIN_MAX_PAUSE_S {
                return false;
            }
            if (prev_last + 1..first).any(|k| s.state(k) == State::Lift) {
                return false;
            }
            height(first) <= height(prev_last) + JOIN_TOLERANCE_M && height(first) - height(last) >= JOIN_MIN_DROP_M
        };
        let mut joined: Vec<(usize, usize)> = Vec::new();
        for piece in pieces {
            match joined.last_mut() {
                Some(prev) if continues(prev.1, piece) => prev.1 = piece.1,
                _ => joined.push(piece),
            }
        }
        for (first, last) in joined {
            let count = last - first + 1;
            if count as f64 * sample_s >= MIN_RUN_S && height(first) - height(last) >= MIN_DROP_M {
                runs.push(DayActivity { offset: first, count, start_tod: a.start_tod + (first - a.offset) as f64 * sample_s });
            }
        }
    }
    runs
}

/// A joined run can span a recording gap, where the samples keep the last recorded position: move
/// along a straight line across it instead of freezing and jumping.
fn bridge_gaps(s: &mut [f32], runs: &[DayActivity]) {
    for r in runs {
        let end = r.offset + r.count;
        let mut i = r.offset;
        while i < end {
            if s.state(i) != State::Hidden {
                i += 1;
                continue;
            }
            let mut j = i;
            while j + 1 < end && s.state(j + 1) == State::Hidden {
                j += 1;
            }
            let (before, after) = (i - 1, j + 1); // runs start and end on moving samples, so both exist
            for k in i..=j {
                let f = (k - before) as f64 / (after - before) as f64;
                for c in 0..3 {
                    let (a, b) = (f64::from(s[before * STRIDE + c]), f64::from(s[after * STRIDE + c]));
                    s[k * STRIDE + c] = lerp(a, b, f) as f32;
                }
            }
            i = j + 1;
        }
    }
}

/// The stretches of samples, first to last, that stay inside a small area for a long while.
fn find_stops(xs: &[f64], ys: &[f64], heights: &[f64], ground_scale: f64, sample_s: f64) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let wide = STOP_AREA_M / ground_scale;
    let mut i = 0;
    while i < xs.len() {
        let (mut west, mut east, mut north, mut south) = (xs[i], xs[i], ys[i], ys[i]);
        let mut j = i;
        while j + 1 < xs.len() {
            let (x, y) = (xs[j + 1], ys[j + 1]);
            if east.max(x) - west.min(x) > wide || south.max(y) - north.min(y) > wide {
                break;
            }
            (west, east, north, south) = (west.min(x), east.max(x), north.min(y), south.max(y));
            j += 1;
        }
        if (j - i) as f64 * sample_s >= STOP_MIN_S {
            found.push((i, j));
            i = j;
        }
        i += 1;
    }
    let spread = |values: &[f64], from: usize, to: usize| {
        let part = &values[from..=to];
        part.iter().copied().fold(part[0], f64::max) - part.iter().copied().fold(part[0], f64::min)
    };
    let mut stops: Vec<(usize, usize)> = Vec::new();
    for (from, to) in found {
        let same_building = stops.last().is_some_and(|&(first, last)| {
            (from - last) as f64 * sample_s <= STOP_JOIN_S
                && spread(heights, first, to) <= STOP_JOIN_CLIMB_M
                && spread(xs, first, to).max(spread(ys, first, to)) <= STOP_JOIN_AREA_M / ground_scale
        });
        match stops.last_mut() {
            Some(last) if same_building => last.1 = to,
            _ => stops.push((from, to)),
        }
    }
    stops
}

/// Your position at every tick of replay time, even with nothing recorded: gaps are crossed in a
/// straight line from the last position before to the first after, and you wait at the ends of the
/// day. Wandering around one spot is a stop, so there you stand still.
fn build_track(day: &Day, s: &[f32], day_start: f64, ground_scale: f64) -> Track {
    let meta = &day.meta;
    let sample_s = f64::from(meta.sample_s);
    let tick_of = |a: &DayActivity, i: usize| js_round((a.start_tod - day_start) / sample_s) as i64 + i as i64 - a.offset as i64;
    let count = meta.activities.iter().map(|a| tick_of(a, a.offset + a.count - 1) + 1).fold(1, i64::max) as usize;
    let (mut xs, mut ys, mut heights) = (vec![0.0; count], vec![0.0; count], vec![0.0; count]);
    let mut known: Vec<usize> = Vec::new();
    for a in &meta.activities {
        for i in a.offset..a.offset + a.count {
            let tick = tick_of(a, i);
            if tick < 0 || s.state(i) == State::Hidden {
                continue;
            }
            let tick = tick as usize;
            [xs[tick], ys[tick]] = s.xy(i);
            heights[tick] = f64::from(day.altitude[i]);
            known.push(tick);
        }
    }
    known.sort_unstable();
    let mut leaps = Vec::new(); // recording gaps too long to glide over, in replay time
    if !known.is_empty() {
        for k in 0..=known.len() {
            let before = known[k.saturating_sub(1)];
            let after = known[k.min(known.len() - 1)];
            if (xs[after] - xs[before]).hypot(ys[after] - ys[before]) * ground_scale > MAX_GLIDE_M {
                leaps.push([before as f64 * sample_s, after as f64 * sample_s]);
            }
            let first = if k == 0 { 0 } else { before + 1 };
            let last = if k == known.len() { count } else { after };
            for tick in first..last {
                let f = if after > before { (tick - before) as f64 / (after - before) as f64 } else { 0.0 };
                xs[tick] = xs[before] + (xs[after] - xs[before]) * f;
                ys[tick] = ys[before] + (ys[after] - ys[before]) * f;
                heights[tick] = heights[before] + (heights[after] - heights[before]) * f;
            }
        }
    }
    let stops = find_stops(&xs, &ys, &heights, ground_scale, sample_s)
        .into_iter()
        .map(|(from, to)| {
            let middle = |values: &[f64]| values[from..=to].iter().fold(0.0, |sum, v| sum + v) / (to - from + 1) as f64;
            let (x, y) = (middle(&xs), middle(&ys));
            xs[from..=to].fill(x);
            ys[from..=to].fill(y);
            [from as f64 * sample_s, to as f64 * sample_s]
        })
        .collect();
    let smooth = |values: &[f64]| {
        (0..count)
            .map(|tick| {
                let (from, to) = (tick.saturating_sub(TRACK_SMOOTH_SAMPLES), (tick + TRACK_SMOOTH_SAMPLES).min(count - 1));
                values[from..=to].iter().fold(0.0, |sum, v| sum + v) / (to - from + 1) as f64
            })
            .collect::<Vec<_>>()
    };
    Track { x: smooth(&xs), y: smooth(&ys), leaps, stops }
}

/// A liftradar resort's land, seen on its own with no day (liftradar's docs/3d-engine-plan.md):
/// its outline's box with `margin_m` around it, square. Local units are a day's: from the box's
/// north-west corner (`origin`, mercator 0..1), `unit_m` of them a mercator unit, so `ground_scale`
/// ground metres each at the box's middle latitude.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResortLand {
    pub origin: [f64; 2],
    pub unit_m: f64,
    /// The middle of the land, in local units.
    pub centre: [f64; 2],
    /// Half its side, in ground metres.
    pub half_m: f64,
    pub ground_scale: f64,
    /// The box's middle, in degrees.
    pub lat: f64,
    pub lng: f64,
}

/// The land around an outline of [lon, lat] points; None for no points.
pub fn plan_resort(outline: &[[f64; 2]], margin_m: f64) -> Option<ResortLand> {
    if outline.is_empty() {
        return None;
    }
    let (mut west, mut east, mut south, mut north) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
    for &[lon, lat] in outline {
        (west, east, south, north) = (west.min(lon), east.max(lon), south.min(lat), north.max(lat));
    }
    let (lat, lng) = ((south + north) / 2.0, (west + east) / 2.0);
    let ground_scale = (lat * PI / 180.0).cos();
    let origin = crate::earth::to_mercator(west, north);
    let unit_m = crate::earth::EARTH_CIRCUMFERENCE_M;
    let far = crate::earth::to_mercator(east, south);
    let (ex, ey) = ((far[0] - origin[0]) * unit_m, (far[1] - origin[1]) * unit_m);
    Some(ResortLand {
        origin,
        unit_m,
        centre: [ex / 2.0, ey / 2.0],
        half_m: ex.max(ey) / 2.0 * ground_scale + margin_m,
        ground_scale,
        lat,
        lng,
    })
}
