//! Which lift each ride went up: matched to the lifts on the map, and drawn where they really are
//! (web/src/core/ski/lifts.ts). Lifts are their index in the merged data.

use super::data::SkiData;
use super::geo::{Frame, Polyline, bounds, median};
use super::resort::ResortFinding;
use super::types::{LiftKind, LiftRide, Point2, RecognisedLift, ResortLift, SkiLift};
use crate::Day;
use crate::samples::{Samples, State, lift_stretches};
use std::collections::HashMap;

const NEAR_M: f64 = 200.0; // lifts whose line passes this close to a ride are candidates
const MATCH_M: f64 = 60.0; // a ride's points lie this close to its lift's line, as a median
const MIN_COVER: f64 = 0.5; // and go up at least this part of it...
const CLOSE_M: f64 = 20.0; // ...or, this close, at least CLOSE_ALONG_M of it: a ride cut short (got off at a
const CLOSE_ALONG_M: f64 = 150.0; // middle station, or a flatter stretch split it in two) is still on that lift
const EXTEND_M: f64 = 25.0; // samples next to a ride this close to its lift's line, still going up it, are on it too
const TWIN_M: f64 = 30.0; // lifts of a kind whose stations are both this close are one lift in the animation
/// Lifts the animation has no look for, left off the resort: they would go up as chairlifts.
const NOT_DRAWN: [&str; 3] = ["magic_carpet", "funicular", "railway"];
/// Lifts no longer running, left off it too.
const GONE: [&str; 2] = ["disused", "abandoned"];

/// OpenSkiData's lift types as the engine's three kinds of lift; the others go up as chairlifts.
pub fn lift_kind(kind: Option<&str>) -> LiftKind {
    match kind {
        Some("gondola" | "cable_car" | "mixed_lift") => LiftKind::Gondola,
        Some("t-bar" | "j-bar" | "platter" | "drag_lift" | "rope_tow") => LiftKind::Tbar,
        _ => LiftKind::Chair,
    }
}

/// The day's rides: unbroken stretches of lift samples, long enough to be one.
pub(super) fn rides_of(day: &Day) -> Vec<(usize, usize)> {
    lift_stretches(&day.meta.activities, &day.samples, f64::from(day.meta.sample_s), crate::lift_scene::MIN_LIFT_S)
}

fn line_of(frame: &Frame, lift: &SkiLift) -> Vec<Point2> {
    lift.c.iter().map(|c| frame.ground_at(c[0], c[1])).collect()
}

fn ground_sample(frame: &Frame, samples: &[f32], i: usize) -> Point2 {
    samples.xy(i).map(|v| v * frame.ground)
}

/// Which lift each ride went up: the one whose line its points follow most closely (a median within
/// MATCH_M), going up it, over at least MIN_COVER of it, or over CLOSE_ALONG_M within CLOSE_M. A ride
/// on no lift on the map is left out.
pub(super) fn match_rides(day: &Day, lifts: &[SkiLift]) -> Vec<LiftRide> {
    let frame = Frame::of(day);
    let lines: Vec<(Polyline, [f64; 4])> = lifts
        .iter()
        .map(|lift| {
            let points = line_of(&frame, lift);
            let b = bounds(points.iter().copied());
            (Polyline::new(points), b)
        })
        .collect();
    let mut out = Vec::new();
    for (from, to) in rides_of(day) {
        let points: Vec<Point2> = (from..=to).map(|i| ground_sample(&frame, &day.samples, i)).collect();
        let [x0, y0, x1, y1] = bounds(points.iter().copied());
        let mut best: Option<(usize, f64)> = None;
        for (k, (line, b)) in lines.iter().enumerate() {
            if b[0] > x1 + NEAR_M || b[2] < x0 - NEAR_M || b[1] > y1 + NEAR_M || b[3] < y0 - NEAR_M {
                continue;
            }
            let near: Vec<_> = points.iter().map(|&p| line.nearest(p)).collect();
            let distance = median(&near.iter().map(|n| n.d).collect::<Vec<_>>());
            let along = near[near.len() - 1].s - near[0].s;
            let cover = if line.length() > 0.0 { along / line.length() } else { 0.0 };
            let on_it = distance <= MATCH_M && cover >= MIN_COVER;
            let partly = distance <= CLOSE_M && along >= CLOSE_ALONG_M;
            if !on_it && !partly {
                continue;
            }
            let score = distance + MATCH_M * (1.0 - cover.min(1.0));
            if best.is_none_or(|(_, s)| score < s) {
                best = Some((k, score));
            }
        }
        if let Some((lift, _)) = best {
            out.push(LiftRide { from, to, lift });
        }
    }
    out
}

/// Each matched ride stretched over the samples either side that are still on its lift: within
/// EXTEND_M of its line, and going up it. Climbing speed alone misses a lift's flatter ends, so the
/// rider would ski up under the cable and board past the station, or get off before the top.
/// Standing still (the queue) ends it. Returns a copy of the samples, those marked as on a lift.
pub(super) fn extend_rides(day: &Day, lifts: &[SkiLift], rides: &[LiftRide]) -> (Vec<f32>, Vec<LiftRide>) {
    let frame = Frame::of(day);
    let mut samples = day.samples.clone();
    let mut lines: HashMap<usize, Polyline> = HashMap::new();
    let mut out = rides.to_vec();
    for k in 0..out.len() {
        let ride = out[k];
        let activity =
            day.meta.activities.iter().find(|a| ride.from >= a.offset && ride.from < a.offset + a.count).expect("a ride is in an activity");
        let first = activity.offset.max(if k > 0 { out[k - 1].to + 1 } else { 0 });
        let last = (activity.offset + activity.count - 1).min(if k + 1 < out.len() { out[k + 1].from - 1 } else { usize::MAX });
        let line = lines.entry(ride.lift).or_insert_with(|| Polyline::new(line_of(&frame, &lifts[ride.lift])));
        let on_it = |samples: &[f32], i: usize, beyond: f64, way: f64| {
            if samples.state(i) != State::Run {
                return None; // already a lift, or a gap
            }
            let n = line.nearest(ground_sample(&frame, samples, i));
            (n.d <= EXTEND_M && (n.s - beyond) * way > 0.5).then_some(n.s)
        };
        let (mut from, mut to) = (ride.from, ride.to);
        let mut s = line.nearest(ground_sample(&frame, &samples, from)).s;
        let mut i = from;
        while i > first {
            i -= 1;
            let Some(next) = on_it(&samples, i, s, -1.0) else { break };
            (from, s) = (i, next);
        }
        let mut s = line.nearest(ground_sample(&frame, &samples, to)).s;
        let mut i = to + 1;
        while i <= last {
            let Some(next) = on_it(&samples, i, s, 1.0) else { break };
            (to, s) = (i, next);
            i += 1;
        }
        for i in from..=to {
            samples.set_state(i, State::Lift);
        }
        out[k] = LiftRide { from, to, lift: ride.lift };
    }
    (samples, out)
}

/// The engine's view of the matched rides: each lift's kind and its line in the samples' units.
/// Twins, the two tracks of a double T-bar for one, are one lift: of a kind, both their stations
/// within TWIN_M of each other's, which is less than the animation's lift is wide. Their line runs
/// between theirs.
pub(super) fn recognised_lifts(day: &Day, lifts: &[SkiLift], rides: &[LiftRide]) -> Vec<RecognisedLift> {
    let frame = Frame::of(day);
    let ends = |k: usize| {
        let (b, t) = (lifts[k].bottom(), lifts[k].top());
        [frame.local(b[0], b[1]), frame.local(t[0], t[1])]
    };
    let apart = |a: Point2, b: Point2| (a[0] - b[0]).hypot(a[1] - b[1]) * frame.ground;
    let twins = |a: usize, b: usize| {
        let ([a0, a1], [b0, b1]) = (ends(a), ends(b));
        lift_kind(lifts[a].kind.as_deref()) == lift_kind(lifts[b].kind.as_deref()) && apart(a0, b0) <= TWIN_M && apart(a1, b1) <= TWIN_M
    };
    // Each lift ridden, with the twins ridden before it.
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for ride in rides {
        if groups.iter().any(|g| g.contains(&ride.lift)) {
            continue;
        }
        match groups.iter_mut().find(|g| g.iter().any(|&other| twins(ride.lift, other))) {
            Some(group) => group.push(ride.lift),
            None => groups.push(vec![ride.lift]),
        }
    }
    let mut ids: HashMap<usize, String> = HashMap::new();
    rides
        .iter()
        .map(|ride| {
            let g = groups.iter().position(|g| g.contains(&ride.lift)).expect("every ride's lift is in a group");
            let next = ids.len();
            let id = ids.entry(g).or_insert_with(|| lifts[groups[g][0]].osm.clone().unwrap_or_else(|| format!("lift-{next}"))).clone();
            let mean = |end: usize| {
                let points: Vec<Point2> = groups[g].iter().map(|&l| ends(l)[end]).collect();
                let count = points.len() as f64;
                [points.iter().map(|p| p[0]).sum::<f64>() / count, points.iter().map(|p| p[1]).sum::<f64>() / count]
            };
            RecognisedLift { from: ride.from, to: ride.to, kind: lift_kind(lifts[ride.lift].kind.as_deref()), id, line: [mean(0), mean(1)] }
        })
        .collect()
}

/// The rest of the day's resort's lifts, each once: liftradar's resort's, or else those of the
/// OpenSkiData areas of its name. Not the ones ridden, nor their twins; none the animation has no
/// look for, nor any no longer running. The scene cuts them at the land's edge, as the ridden ones.
pub(super) fn resort_lifts(day: &Day, data: &SkiData, rides: &[LiftRide], resort: &ResortFinding) -> Vec<ResortLift> {
    let lifts = &data.lifts;
    let of_resort: Box<dyn Fn(&SkiLift) -> bool> = match resort {
        ResortFinding::LookUp { lr, .. } | ResortFinding::Found(Some(super::Resort { lr: Some(lr), .. })) => {
            let lr = lr.clone();
            Box::new(move |lift| lift.lr.as_deref() == Some(lr.as_str()))
        }
        ResortFinding::Found(Some(super::Resort { name, .. })) => {
            let areas: Vec<usize> =
                (0..data.areas.len()).filter(|&a| data.areas[a].lr.is_none() && data.areas[a].name.as_deref() == Some(name)).collect();
            Box::new(move |lift| lift.areas.iter().any(|a| areas.contains(a)))
        }
        ResortFinding::Found(None) => return Vec::new(),
    };
    let frame = Frame::of(day);
    let ends = |k: usize| {
        let (b, t) = (lifts[k].bottom(), lifts[k].top());
        [frame.local(b[0], b[1]), frame.local(t[0], t[1])]
    };
    let apart = |a: Point2, b: Point2| (a[0] - b[0]).hypot(a[1] - b[1]) * frame.ground;
    let twins = |a: usize, b: usize| {
        let ([a0, a1], [b0, b1]) = (ends(a), ends(b));
        lift_kind(lifts[a].kind.as_deref()) == lift_kind(lifts[b].kind.as_deref()) && apart(a0, b0) <= TWIN_M && apart(a1, b1) <= TWIN_M
    };
    let mut taken: Vec<usize> = rides.iter().map(|r| r.lift).collect();
    let mut out = Vec::new();
    for (k, lift) in lifts.iter().enumerate() {
        let drawn = !lift.kind.as_deref().is_some_and(|kind| NOT_DRAWN.contains(&kind));
        let running = !lift.status.as_deref().is_some_and(|status| GONE.contains(&status));
        if !drawn || !running || lift.c.len() < 2 || !of_resort(lift) || taken.iter().any(|&t| t == k || twins(k, t)) {
            continue;
        }
        taken.push(k);
        let id = lift.osm.clone().unwrap_or_else(|| format!("resort-lift-{k}"));
        out.push(ResortLift { kind: lift_kind(lift.kind.as_deref()), id, line: ends(k) });
    }
    out
}
