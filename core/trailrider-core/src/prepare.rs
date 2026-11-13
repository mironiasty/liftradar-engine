//! Turns a GPX track into what the animation plays: samples every SAMPLE_S seconds, each marked as
//! moving, on a lift, or a recording gap (web/src/core/prepare.ts).

use crate::earth::{EARTH_CIRCUMFERENCE_M, haversine_deg, to_mercator};
use crate::gpx::TrackPoint;
use crate::samples::State;
use crate::{Activity, Day, DayActivity, DayKind, DayMeta};
use jiff::{Timestamp, tz::TimeZone};
use std::f64::consts::PI;
use std::fmt;

const SAMPLE_S: f64 = 3.0;
const LIFT_WINDOW_S: f64 = 20.0; // vertical speed over this long each way: robust to barometer noise, still sharp at a lift's ends
const LIFT_VERTICAL_SPEED: f64 = 0.3; // m/s sustained climb; skiing never climbs this fast
const MIN_STATE_S: f64 = 45.0; // shorter run/lift flips are GPS or altitude noise
const MAX_GAP_S: f64 = 60.0; // longer recording gaps (lunch, a paused watch) hide the rider...
const GAP_LIFT_CLIMB_M: f64 = 40.0; // ...unless they climbed this much (the smallest lift), and
const GAP_LIFT_RATE: f64 = 0.1; // at least this fast in m/s: with Auto Run a watch pauses on every lift
const GAP_LIFT_MPS: f64 = 2.5; // such a ride goes no slower than this; any time left was spent queueing first
const SPEED_WINDOW: usize = 3; // samples each side used for speed
const CLIMB_NOISE_M: f64 = 3.0; // elevation wobble smaller than this doesn't count as climbing
const MOUNTAIN_M_PER_KM: f64 = 20.0; // a ride climbing this much is mountain biking...
const MOUNTAIN_MIN_KM: f64 = 5.0; // ...over at least this far

/// For a file without timestamps: a steady speed per sport, in m/s.
fn assumed_mps(activity: Activity) -> f64 {
    match activity {
        Activity::Ski => 7.0,
        Activity::Board => 6.0,
        Activity::Bike => 5.0,
        Activity::Run => 2.8,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrepareError(pub &'static str);

impl fmt::Display for PrepareError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for PrepareError {}

/// A sample while it is worked out, in f64 until it is packed.
#[derive(Clone, Copy)]
struct Sample {
    x: f64,
    y: f64,
    kmh: f64,
    state: State,
    alt: f64,
}

#[derive(Clone, Copy)]
struct Fix {
    t: f64,
    lat: f64,
    lon: f64,
    alt: f64,
}

/// Times and heights for every point. Without timestamps the route is ridden at a steady speed for
/// the sport; a missing height takes its neighbours', and a file with none is flat.
fn fixes(points: &[TrackPoint], activity: Activity) -> (Vec<Fix>, bool, bool) {
    let timed = points.iter().filter(|p| p.time.is_some()).count() >= 2;
    let known: Vec<usize> = points.iter().enumerate().filter(|(_, p)| p.ele.is_some()).map(|(i, _)| i).collect();
    // Missing heights run straight between the known ones either side, in one pass.
    let mut next = 0;
    let heights: Vec<f64> = points
        .iter()
        .enumerate()
        .map(|(i, p)| {
            while next < known.len() && known[next] < i {
                next += 1;
            }
            if let Some(ele) = p.ele {
                return ele;
            }
            let before = next.checked_sub(1).map(|k| known[k]);
            let after = known.get(next).copied();
            let ele = |k: usize| points[k].ele.unwrap();
            match (before, after) {
                (None, None) => 0.0,
                (None, Some(a)) => ele(a),
                (Some(b), None) => ele(b),
                (Some(b), Some(a)) => ele(b) + (ele(a) - ele(b)) * (i - b) as f64 / (a - b) as f64,
            }
        })
        .collect();
    let mut out: Vec<Fix> = Vec::new();
    let mut clock = 0.0;
    for (i, p) in points.iter().enumerate() {
        if i > 0 {
            let q = &points[i - 1];
            clock += haversine_deg(q.lat, q.lon, p.lat, p.lon) / assumed_mps(activity);
        }
        let Some(t) = (if timed { p.time } else { Some(clock) }) else {
            continue; // a timed file's odd point without a time
        };
        if out.last().is_some_and(|last| t <= last.t) {
            continue; // time must go forward
        }
        out.push(Fix { t, lat: p.lat, lon: p.lon, alt: heights[i] });
    }
    (out, known.len() >= 2, timed)
}

/// Climbing faster than a skier can, over LIFT_WINDOW_S each way: on a lift.
fn lift_flags(points: &[Fix]) -> Vec<bool> {
    let (mut lo, mut hi) = (0, 0);
    points
        .iter()
        .map(|p| {
            while points[lo].t < p.t - LIFT_WINDOW_S {
                lo += 1;
            }
            while hi + 1 < points.len() && points[hi + 1].t <= p.t + LIFT_WINDOW_S {
                hi += 1;
            }
            let (a, b) = (&points[lo], &points[hi]);
            b.t > a.t && (b.alt - a.alt) / (b.t - a.t) > LIFT_VERTICAL_SPEED
        })
        .collect()
}

/// Run/lift stretches shorter than MIN_STATE_S take the state before them.
fn smooth_states(points: &[Fix], flags: &[bool]) -> Vec<bool> {
    let mut states = flags.to_vec();
    let mut i = 0;
    while i < points.len() {
        let mut j = i;
        while j + 1 < points.len() && states[j + 1] == states[i] {
            j += 1;
        }
        if i > 0 && points[j].t - points[i].t < MIN_STATE_S {
            let before = states[i - 1];
            states[i..=j].fill(before);
        }
        i = j + 1;
    }
    states
}

/// How far a route climbs, ignoring wobble under CLIMB_NOISE_M.
fn climbed(points: &[Fix]) -> f64 {
    let mut reference = points.first().map_or(0.0, |p| p.alt);
    let mut total = 0.0;
    for p in points {
        if p.alt > reference + CLIMB_NOISE_M {
            total += p.alt - reference;
            reference = p.alt;
        } else if p.alt < reference - CLIMB_NOISE_M {
            reference = p.alt;
        }
    }
    total
}

/// The local date and time of day of a moment, in `tz`.
fn local(t: f64, tz: &TimeZone) -> (String, f64, i32) {
    // As a JavaScript Date: whole milliseconds, cut toward zero.
    let ms = |s: f64| (s * 1000.0).trunc() as i64;
    let offset = Timestamp::from_millisecond(ms(t)).map_or(0, |at| tz.to_offset(at).seconds());
    let shifted = t + offset as f64;
    let date = Timestamp::from_millisecond(ms(shifted)).map_or_else(|_| String::new(), |at| at.to_zoned(TimeZone::UTC).date().to_string());
    let tod = ((shifted % 86_400.0) + 86_400.0) % 86_400.0;
    (date, tod, offset)
}

/// The samples the animation plays, for a sport. Skiing and snowboarding find lifts, including the
/// rides a watch on Auto Run left unrecorded; cycling is mountain biking when it climbs enough.
/// `tz` is the local clock the day's date and times of day are read on.
pub fn prepare(points: &[TrackPoint], activity: Activity, tz: &TimeZone) -> Result<Day, PrepareError> {
    let (track, has_elevation, timed) = fixes(points, activity);
    if track.len() < 2 {
        return Err(PrepareError("too few points"));
    }
    let snow = activity.snowy();
    let lifts = snow && has_elevation;
    let states = if lifts { smooth_states(&track, &lift_flags(&track)) } else { vec![false; track.len()] };

    let min_lon = track.iter().map(|p| p.lon).fold(f64::INFINITY, f64::min);
    let max_lat = track.iter().map(|p| p.lat).fold(f64::NEG_INFINITY, f64::max);
    let origin = to_mercator(min_lon, max_lat);
    let xy: Vec<[f64; 2]> = track
        .iter()
        .map(|p| {
            let [mx, my] = to_mercator(p.lon, p.lat);
            [(mx - origin[0]) * EARTH_CIRCUMFERENCE_M, (my - origin[1]) * EARTH_CIRCUMFERENCE_M]
        })
        .collect();

    // One every SAMPLE_S.
    let mut samples: Vec<Sample> = Vec::new();
    let first = track[0];
    let end = track[track.len() - 1].t;
    let mut j = 0;
    // Added up step by step, as the TypeScript does: the times must come out the same to the bit.
    let mut t = first.t;
    while t <= end {
        while j + 1 < track.len() && track[j + 1].t <= t {
            j += 1;
        }
        let k = (j + 1).min(track.len() - 1);
        let (a, b) = (track[j], track[k]);
        let (p, q) = (xy[j], xy[k]);
        let gap = b.t - a.t;
        let climb = b.alt - a.alt;
        let unrecorded_lift = lifts && climb >= GAP_LIFT_CLIMB_M && climb >= GAP_LIFT_RATE * gap;
        let along = |f: f64, state: State| Sample {
            x: p[0] + (q[0] - p[0]) * f,
            y: p[1] + (q[1] - p[1]) * f,
            kmh: 0.0,
            state,
            alt: a.alt + climb * f,
        };
        // Only a recorded time can show a gap: made-up times are evenly paced.
        if timed && gap > MAX_GAP_S && !unrecorded_lift {
            samples.push(Sample { x: p[0], y: p[1], kmh: 0.0, state: State::Hidden, alt: a.alt });
        } else if unrecorded_lift {
            let ride_s = gap.min((q[0] - p[0]).hypot(q[1] - p[1]) * (a.lat * PI / 180.0).cos() / GAP_LIFT_MPS);
            let queueing = t - a.t < gap - ride_s;
            samples.push(if queueing { along(0.0, State::Run) } else { along(1.0 - (b.t - t) / ride_s.max(1.0), State::Lift) });
        } else {
            samples.push(along(if gap == 0.0 { 0.0 } else { (t - a.t) / gap }, if states[j] { State::Lift } else { State::Run }));
        }
        t += SAMPLE_S;
    }

    // Mercator metres are stretched by 1/cos(lat): back to ground metres for speed.
    let ground_scale = (first.lat * PI / 180.0).cos();
    let n = samples.len();
    for i in 0..n {
        let (lo, hi) = (i.saturating_sub(SPEED_WINDOW), (i + SPEED_WINDOW).min(n - 1));
        let (a, b) = (samples[lo], samples[hi]);
        let hidden = |s: Sample| s.state == State::Hidden;
        if hidden(samples[i]) || hi == lo || hidden(a) || hidden(b) {
            continue;
        }
        samples[i].kmh = (b.x - a.x).hypot(b.y - a.y) * ground_scale / ((hi - lo) as f64 * SAMPLE_S) * 3.6;
    }

    let packed: Vec<f32> = samples.iter().flat_map(|s| [s.x as f32, s.y as f32, s.kmh as f32, s.state.code()]).collect();
    let altitude: Vec<f32> = samples.iter().map(|s| s.alt as f32).collect();

    let km = track.windows(2).map(|w| haversine_deg(w[0].lat, w[0].lon, w[1].lat, w[1].lon)).sum::<f64>() / 1000.0;
    let mountain = has_elevation && km >= MOUNTAIN_MIN_KM && climbed(&track) / km >= MOUNTAIN_M_PER_KM;
    let kind = match activity {
        Activity::Bike if mountain => Some(DayKind::Mountain),
        Activity::Bike => Some(DayKind::Road),
        Activity::Run => Some(DayKind::Run),
        _ => None,
    };
    let (date, tod, offset) = local(first.t, tz);
    let meta = DayMeta {
        date,
        kind,
        one_run: snow && !has_elevation,
        utc_offset_s: offset,
        origin,
        unit_m: EARTH_CIRCUMFERENCE_M,
        sample_s: SAMPLE_S as u32,
        samples: n,
        activities: vec![DayActivity { offset: 0, count: n, start_tod: tod }],
        lifts: None,
        resort_lifts: None,
        pistes: None,
    };
    Ok(Day { meta, samples: packed, altitude })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every_ten_seconds(n: usize) -> Vec<Fix> {
        (0..n).map(|i| Fix { t: i as f64 * 10.0, lat: 0.0, lon: 0.0, alt: 0.0 }).collect()
    }

    #[test]
    fn folds_short_flips_into_the_state_before_them() {
        let flags = [false, false, false, true, true, false, false, false, false, false];
        assert!(smooth_states(&every_ten_seconds(10), &flags).iter().all(|s| !s));
    }

    #[test]
    fn keeps_long_stretches() {
        let flags = [false, false, true, true, true, true, true, true, true, false, false, false];
        assert!(smooth_states(&every_ten_seconds(12), &flags)[2..9].iter().all(|&s| s));
    }
}
