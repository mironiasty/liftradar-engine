//! The pistes around a ski day, painted on the snow, and which one each stretch of a descent was on
//! (web/src/core/ski/pistes.ts). Runs are their index in the merged data.

use super::geo::{Frame, inside, metres_apart, sample_bounds, to_segment};
use super::types::{ColourMetres, DescentStretch, Descents, Piste, PisteColour, PisteInfo, PisteTunnel, Point2, SkiRun};
use crate::Day;
use crate::samples::{Samples, State};
use std::collections::HashMap;

const PISTE_NEAR_M: f64 = 3000.0; // pistes this far around the route are painted (the scene is smaller)
const SHARED_M: f64 = 30.0; // a piste and a stretch it shares with another touch within this
const ON_PISTE_M: f64 = 50.0; // skiing this close to a piste's line (its middle: pistes are wide), or inside its area, is on it
const MIN_STRETCH_M: f64 = 80.0; // a shorter stretch on another piste (crossing one) stays with its neighbours
const GRID_M: f64 = 250.0; // the cells pistes are looked up by

/// A downhill piste's colour on the signs: Europe's blue, red and black (green for nursery slopes),
/// North America's green, blue and black, Japan's green, red and black; freeride is orange. None for
/// a piste of no known difficulty.
pub fn piste_colour(difficulty: Option<&str>, conv: Option<&str>) -> Option<PisteColour> {
    match difficulty? {
        "freeride" | "extreme" => Some(PisteColour::Orange),
        "advanced" | "expert" => Some(PisteColour::Black),
        "novice" => Some(PisteColour::Green),
        "easy" if matches!(conv, Some("north_america" | "japan")) => Some(PisteColour::Green),
        "easy" => Some(PisteColour::Blue),
        "intermediate" if conv == Some("north_america") => Some(PisteColour::Blue),
        "intermediate" => Some(PisteColour::Red),
        _ => None,
    }
}

/// Whether a run goes through a tunnel: the map's tunnel=yes, or a name with a tunnel in it.
fn tunnel_of(run: &SkiRun) -> Option<PisteTunnel> {
    if run.tunnel == Some(true) {
        return Some(PisteTunnel::Whole);
    }
    let name = run.name.as_deref()?.to_lowercase();
    ["tunnel", "tunel", "túnel", "galleria"].iter().any(|w| name.contains(w)).then_some(PisteTunnel::Named)
}

/// A piste's colour, if it's one: downhill, or a connection between pistes, of a known difficulty.
fn colour_of(run: &SkiRun) -> Option<PisteColour> {
    let piste = run.uses.as_ref().is_some_and(|uses| uses.iter().any(|u| u == "downhill" || u == "connection"));
    if piste { piste_colour(run.difficulty.as_deref(), run.conv.as_deref()) } else { None }
}

/// The downhill pistes within PISTE_NEAR_M of the route, in the samples' units, for the engine to paint.
pub(super) fn pistes_of(day: &Day, runs: &[SkiRun]) -> Vec<Piste> {
    let frame = Frame::of(day);
    let [x0, y0, x1, y1] = sample_bounds(day);
    let pad = PISTE_NEAR_M / frame.ground;
    let near = |points: &[Point2]| points.iter().any(|&[x, y]| x >= x0 - pad && x <= x1 + pad && y >= y0 - pad && y <= y1 + pad);
    let to_local = |points: &[Point2]| points.iter().map(|&[lon, lat]| frame.local(lon, lat)).collect::<Vec<Point2>>();
    let mut out = Vec::new();
    for run in runs {
        let Some(colour) = colour_of(run) else { continue };
        let also = shared_with(run, colour, runs);
        if let Some(poly) = run.poly.as_ref().filter(|p| !p.is_empty()) {
            let areas: Vec<Vec<Point2>> = poly.iter().map(|ring| to_local(ring)).collect();
            if areas.iter().any(|ring| near(ring)) {
                out.push(Piste { colour, line: None, areas: Some(areas), also, tunnel: None });
            }
        } else if let Some(c) = run.c.as_ref().filter(|c| c.len() >= 2) {
            let line = to_local(c);
            if near(&line) {
                out.push(Piste { colour, line: Some(line), areas: None, also, tunnel: tunnel_of(run) });
            }
        }
    }
    out
}

/// A liftradar resort's pistes (`lr`, <country>/<id>), with no day, in `frame`'s units, each with
/// what the map says of it for a page to show.
pub(super) fn pistes_of_resort(frame: &Frame, runs: &[SkiRun], lr: &str) -> Vec<(Piste, PisteInfo)> {
    let to_local = |points: &[Point2]| points.iter().map(|&[lon, lat]| frame.local(lon, lat)).collect::<Vec<Point2>>();
    let mut out = Vec::new();
    for run in runs.iter().filter(|r| r.lr.as_deref() == Some(lr)) {
        let Some(colour) = colour_of(run) else { continue };
        let also = shared_with(run, colour, runs);
        let info = |length_m: Option<f64>| PisteInfo {
            name: run.name.clone(),
            reference: run.reference.clone(),
            difficulty: run.difficulty.clone(),
            conv: run.conv.clone(),
            length_m,
        };
        if let Some(poly) = run.poly.as_ref().filter(|p| !p.is_empty()) {
            out.push((
                Piste { colour, line: None, areas: Some(poly.iter().map(|ring| to_local(ring)).collect()), also, tunnel: None },
                info(None),
            ));
        } else if let Some(c) = run.c.as_ref().filter(|c| c.len() >= 2) {
            let length: f64 = c.windows(2).map(|w| metres_apart(w[0], w[1])).sum();
            out.push((
                Piste { colour, line: Some(to_local(c)), areas: None, also, tunnel: tunnel_of(run) },
                info(Some(crate::math::js_round(length))),
            ));
        }
    }
    out
}

/// A run's numbers on the signs: "22, 19" is two.
fn refs_of(run: &SkiRun) -> Vec<&str> {
    let text = run.reference.as_deref().unwrap_or("");
    let pieces: Vec<&str> = text.split([',', ';']).collect();
    let last = pieces.len() - 1;
    pieces
        .iter()
        .enumerate()
        .map(|(i, piece)| {
            // Only the white space around a separator goes, as in the TypeScript's split.
            let piece = if i > 0 { piece.trim_start() } else { piece };
            if i < last { piece.trim_end() } else { piece }
        })
        .filter(|piece| !piece.is_empty())
        .collect()
}

/// The hardest piste sharing `run`'s stretch, if harder than it. OpenSkiData makes a stretch two
/// pistes share a run of its own, numbered for both ("22, 19") and as hard as the easier: the other
/// is a piste with one of those numbers that starts or ends within SHARED_M of it.
fn shared_with(run: &SkiRun, colour: PisteColour, runs: &[SkiRun]) -> Option<PisteColour> {
    let refs = refs_of(run);
    let ends = match run.c.as_deref() {
        Some([first, .., last]) => vec![*first, *last],
        Some([only]) => vec![*only, *only],
        _ => Vec::new(),
    };
    if refs.len() < 2 || ends.is_empty() {
        return None;
    }
    let mut hardest: Option<PisteColour> = None;
    for other in runs {
        let theirs = refs_of(other);
        let Some(c) = other.c.as_deref().filter(|c| !c.is_empty()) else { continue };
        if theirs.len() != 1 || !refs.contains(&theirs[0]) {
            continue;
        }
        let Some(colour_other) = colour_of(other) else { continue };
        if colour_other.hardness() <= hardest.unwrap_or(colour).hardness() {
            continue;
        }
        let touches = [c[0], c[c.len() - 1]].iter().any(|&a| ends.iter().any(|&b| metres_apart(a, b) <= SHARED_M));
        if touches {
            hardest = Some(colour_other);
        }
    }
    hardest
}

/// What is near a cell: a piste's area whole, or one segment of its line.
#[derive(Clone, Copy)]
enum Near {
    Ring(usize, usize),             // piste, ring
    Segment(usize, Point2, Point2), // piste, a, b
}

/// A piste in ground metres.
struct Ground {
    run: usize,
    colour: PisteColour,
    rings: Option<Vec<Vec<Point2>>>,
    line: Option<Vec<Point2>>,
}

/// What a sample was on: no descent (a lift or a gap), off the pistes, or a piste (its index in
/// the pistes in ground metres).
#[derive(Clone, Copy, PartialEq)]
enum On {
    NoDescent,
    Off,
    Piste(usize),
}

/// A stretch of samples of one value of `on`.
#[derive(Clone, Copy)]
struct Stretch {
    from: usize,
    to: usize,
    k: On,
    metres: f64,
}

/// The piste each stretch of the day's descents was on: inside its area, or within ON_PISTE_M of its
/// line, the nearest. A stretch on another piste shorter than MIN_STRETCH_M (crossing it) goes to the
/// piste before it; pieces of one piste (OpenStreetMap splits them) are joined. Lifts and recording
/// gaps are no descent.
pub(super) fn match_descents(day: &Day, samples: &[f32], runs: &[SkiRun]) -> Descents {
    let frame = Frame::of(day);
    let n = day.meta.samples;
    let to_ground = |points: &[Point2]| points.iter().map(|&[lon, lat]| frame.ground_at(lon, lat)).collect::<Vec<Point2>>();
    let pistes: Vec<Ground> = runs
        .iter()
        .enumerate()
        .filter_map(|(run_index, run)| {
            let colour = colour_of(run)?;
            let rings = run.poly.as_ref().filter(|p| !p.is_empty()).map(|poly| poly.iter().map(|r| to_ground(r)).collect::<Vec<_>>());
            let line = if rings.is_none() { run.c.as_ref().filter(|c| c.len() >= 2).map(|c| to_ground(c)) } else { None };
            (rings.is_some() || line.is_some()).then_some(Ground { run: run_index, colour, rings, line })
        })
        .collect();

    // What is near each cell: a piste's areas whole, its line segment by segment, ON_PISTE_M around.
    let mut cells: HashMap<(i64, i64), Vec<Near>> = HashMap::new();
    let cell_of = |v: f64| (v / GRID_M).floor() as i64;
    let index = |points: &[Point2], near: Near, cells: &mut HashMap<(i64, i64), Vec<Near>>| {
        let xs = points.iter().map(|p| p[0]);
        let ys = points.iter().map(|p| p[1]);
        let (x0, x1) = (xs.clone().fold(f64::INFINITY, f64::min), xs.fold(f64::NEG_INFINITY, f64::max));
        let (y0, y1) = (ys.clone().fold(f64::INFINITY, f64::min), ys.fold(f64::NEG_INFINITY, f64::max));
        for x in cell_of(x0 - ON_PISTE_M)..=cell_of(x1 + ON_PISTE_M) {
            for y in cell_of(y0 - ON_PISTE_M)..=cell_of(y1 + ON_PISTE_M) {
                cells.entry((x, y)).or_default().push(near);
            }
        }
    };
    for (k, piste) in pistes.iter().enumerate() {
        for (r, ring) in piste.rings.iter().flatten().enumerate() {
            index(ring, Near::Ring(k, r), &mut cells);
        }
        if let Some(line) = &piste.line {
            for j in 1..line.len() {
                index(&[line[j - 1], line[j]], Near::Segment(k, line[j - 1], line[j]), &mut cells);
            }
        }
    }
    let at = |i: usize| samples.xy(i).map(|v| v * frame.ground);
    // The piste a point is on: inside an area first, else the nearest line within ON_PISTE_M.
    let piste_at = |p: Point2| {
        let (mut best, mut best_d, mut area) = (On::Off, ON_PISTE_M, false);
        for near in cells.get(&(cell_of(p[0]), cell_of(p[1]))).map(Vec::as_slice).unwrap_or_default() {
            match *near {
                Near::Ring(k, r) => {
                    if !area && inside(p, &pistes[k].rings.as_ref().expect("a ring's piste has rings")[r]) {
                        (best, best_d, area) = (On::Piste(k), 0.0, true);
                    }
                }
                Near::Segment(k, a, b) => {
                    if !area {
                        let d = to_segment(p, a, b);
                        if d < best_d {
                            (best, best_d) = (On::Piste(k), d);
                        }
                    }
                }
            }
        }
        best
    };

    // Each sample's piste.
    let mut on = vec![On::NoDescent; n];
    for a in &day.meta.activities {
        for (i, on) in on.iter_mut().enumerate().skip(a.offset).take(a.count) {
            if samples.state(i) == State::Run {
                *on = piste_at(at(i));
            }
        }
    }
    let step = |on: &[On], i: usize| {
        if i > 0 && on[i - 1] != On::NoDescent {
            let (p, q) = (at(i), at(i - 1));
            (p[0] - q[0]).hypot(p[1] - q[1])
        } else {
            0.0
        }
    };
    // Stretches of one value, then the short ones given to the one before (or after, for a descent's first).
    let stretches_of = |on: &[On]| {
        let mut out: Vec<Stretch> = Vec::new();
        for i in 0..n {
            match out.last_mut() {
                Some(last) if last.k == on[i] && last.to + 1 == i => {
                    last.to = i;
                    last.metres += step(on, i);
                }
                _ => out.push(Stretch { from: i, to: i, k: on[i], metres: 0.0 }),
            }
        }
        out
    };
    let key = |on: On| -> String {
        let k = match on {
            On::NoDescent => return "-2".to_owned(),
            On::Off => return "-1".to_owned(),
            On::Piste(k) => k,
        };
        let piste = &pistes[k];
        let run = &runs[piste.run];
        if run.name.as_deref().is_some_and(|s| !s.is_empty()) || run.reference.as_deref().is_some_and(|s| !s.is_empty()) {
            format!("{}|{}|{:?}", run.name.as_deref().unwrap_or(""), run.reference.as_deref().unwrap_or(""), piste.colour)
        } else {
            format!("#{k}")
        }
    };
    for _ in 0..3 {
        let list = stretches_of(&on);
        for (j, s) in list.iter().enumerate() {
            if s.k == On::NoDescent || s.metres >= MIN_STRETCH_M {
                continue;
            }
            let before = j.checked_sub(1).map(|b| list[b]);
            let after = list.get(j + 1);
            let into = match (before, after) {
                (Some(b), _) if b.k != On::NoDescent && b.to + 1 == s.from => b.k,
                (_, Some(a)) if a.k != On::NoDescent => a.k,
                _ => s.k,
            };
            on[s.from..=s.to].fill(into);
        }
    }
    // Pieces of one piste, one after another, are one stretch.
    let mut stretches: Vec<DescentStretch> = Vec::new();
    let mut stretch_at = vec![-1i32; n];
    for s in stretches_of(&on) {
        if s.k == On::NoDescent {
            continue;
        }
        let joins = stretches.last().is_some_and(|last| last.to + 1 == s.from && key(on[last.to]) == key(s.k));
        if joins {
            let extra = s.metres + step(&on, s.from);
            let last = stretches.last_mut().expect("joins only onto a stretch");
            last.to = s.to;
            last.metres += extra;
        } else {
            let piste = match s.k {
                On::Piste(k) => Some(&pistes[k]),
                On::NoDescent | On::Off => None,
            };
            stretches.push(DescentStretch {
                from: s.from,
                to: s.to,
                run: piste.map(|p| p.run),
                colour: piste.map(|p| p.colour),
                metres: s.metres,
            });
        }
        stretch_at[s.from..=s.to].fill(stretches.len() as i32 - 1);
    }
    let mut metres = ColourMetres::default();
    for s in &stretches {
        metres.add(s.colour, s.metres);
    }
    Descents { stretches, metres, stretch_at }
}
