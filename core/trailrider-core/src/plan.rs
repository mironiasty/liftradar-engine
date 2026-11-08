//! What a day is to the animation, before any terrain or GPU: the runs it shows, its samples with
//! the gaps inside runs bridged, the square of land around it, when it starts, and where you are
//! at every moment (web/src/animation/plan.ts and runs.ts). Every engine that draws the day starts
//! from this. Also where the sun stands (web/src/animation/sun.ts).

use crate::{Day, DayActivity, HIDDEN, LIFT, RUN};
use jiff::civil::Date;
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

// The land around the day, and the track (tuning.ts).
const MARGIN_M: f64 = 700.0; // terrain around the runs
const RIDE_MARGIN_M: f64 = 1500.0; // land around a ride
const RIDE_MARGIN: f64 = 0.3; // ...and this part of its width on top
const LEAD_S: f64 = 60.0; // "as skied" starts this long before the first run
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

/// JavaScript's Math.round: halves go up, -2.5 to -2.
pub(crate) fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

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
        let count = self.x.len();
        let now = (t / sample_s).max(0.0).min((count - 1) as f64);
        let i = now.floor() as usize;
        let j = (i + 1).min(count - 1);
        let k = now - i as f64;
        [self.x[i] + (self.x[j] - self.x[i]) * k, self.y[i] + (self.y[j] - self.y[i]) * k]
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

/// The day as the animation plays it; None for a day with no run to show.
pub fn plan_day(day: &Day) -> Option<DayPlan> {
    let meta = &day.meta;
    let mut s = day.samples.clone(); // a copy: gaps inside runs get bridged
    let ride = meta.kind.is_some(); // a bike ride or a run: all of it is one long run, with no lifts
    let runs = if ride || meta.one_run == Some(true) { meta.activities.clone() } else { split_runs(day) };
    if runs.is_empty() {
        return None;
    }
    bridge_gaps(&mut s, &runs); // the scene draws every sample, so glide over recording gaps inside a run

    // The scene: a square of terrain around the whole route.
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for r in &runs {
        for i in r.offset..r.offset + r.count {
            let (x, y) = (f64::from(s[i * 4]), f64::from(s[i * 4 + 1]));
            (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y));
        }
    }
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let lng_lat = to_lng_lat(day, cx, cy);
    let ground_scale = (lng_lat[1] * PI / 180.0).cos(); // mercator metres -> ground metres
    // A long ride keeps away from the edge of the scene too, where the land fades out.
    let widest = (x1 - x0).max(y1 - y0) * ground_scale;
    let half_m = widest / 2.0 + if ride { RIDE_MARGIN_M + widest * RIDE_MARGIN } else { MARGIN_M };
    let day_start = runs.iter().map(|r| r.start_tod).fold(f64::INFINITY, f64::min) - LEAD_S;
    let track = build_track(day, &s, day_start, ground_scale);
    Some(DayPlan { samples: s, runs, centre: [cx, cy], lng_lat, ground_scale, half_m, day_start, track })
}

/// Local "mercator metres" (the samples' x/y) to [lng, lat].
fn to_lng_lat(day: &Day, x: f64, y: f64) -> [f64; 2] {
    let mx = day.meta.origin[0] + x / day.meta.unit_m;
    let my = day.meta.origin[1] + y / day.meta.unit_m;
    [mx * 360.0 - 180.0, (PI * (1.0 - 2.0 * my)).sinh().atan() * 180.0 / PI]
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
    let moving = |i: usize| s[i * 4 + 3] == RUN && s[i * 4 + 2] >= MOVING_KMH;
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
            while j < end && s[j * 4 + 3] == RUN && j - last <= max_stop {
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
            if (prev_last + 1..first).any(|k| s[k * 4 + 3] == LIFT) {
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
            if s[i * 4 + 3] != HIDDEN {
                i += 1;
                continue;
            }
            let mut j = i;
            while j + 1 < end && s[(j + 1) * 4 + 3] == HIDDEN {
                j += 1;
            }
            let (before, after) = (i - 1, j + 1); // runs start and end on moving samples, so both exist
            for k in i..=j {
                let f = (k - before) as f64 / (after - before) as f64;
                for c in 0..3 {
                    let (a, b) = (f64::from(s[before * 4 + c]), f64::from(s[after * 4 + c]));
                    s[k * 4 + c] = (a + (b - a) * f) as f32;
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
            if tick < 0 || s[i * 4 + 3] == HIDDEN {
                continue;
            }
            let tick = tick as usize;
            xs[tick] = f64::from(s[i * 4]);
            ys[tick] = f64::from(s[i * 4 + 1]);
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

/// Where the sun stands, in degrees: elevation, and azimuth clockwise from north.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Sun {
    pub elevation: f64,
    pub azimuth: f64,
}

/// The sun for a place, date (YYYY-MM-DD) and local clock time (seconds of the day), with the
/// clock `utc_offset_h` hours ahead of UTC: NOAA's low-precision formulas, good to about a degree.
pub fn sun_position(date: &str, lat: f64, lng: f64, local_seconds: f64, utc_offset_h: f64) -> Option<Sun> {
    let rad = PI / 180.0;
    let day_of_year = f64::from(date.parse::<Date>().ok()?.day_of_year());
    let declination = 23.44 * (2.0 * PI * (284.0 + day_of_year) / 365.0).sin();
    let b = 2.0 * PI * (day_of_year - 81.0) / 364.0;
    let equation_of_time = 9.87 * (2.0 * b).sin() - 7.53 * b.cos() - 1.5 * b.sin(); // minutes
    let solar_hours = local_seconds / 3600.0 - utc_offset_h + lng / 15.0 + equation_of_time / 60.0;
    let hour_angle = 15.0 * (solar_hours - 12.0) * rad;
    let (phi, delta) = (lat * rad, declination * rad);
    let elevation = (phi.sin() * delta.sin() + phi.cos() * delta.cos() * hour_angle.cos()).asin();
    let azimuth = hour_angle.sin().atan2(hour_angle.cos() * phi.sin() - delta.tan() * phi.cos()) + PI;
    Some(Sun { elevation: elevation / rad, azimuth: azimuth / rad })
}
