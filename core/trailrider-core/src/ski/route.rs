//! The way to a lift over a resort's map (the phones' "Route to a lift", liftradar-mobile's
//! docs/liftradar-route-plan.md): its lifts and pistes as a network, and the quickest ways through it
//! from where the phone is, or from a lift's top, to a lift's bottom station.
//!
//! - **The pistes** go the way the map draws them: OpenSkiData's downhill runs are one way, drawn the
//!   way they're skied. Each is cut where another piste starts, ends or crosses it, and where a lift's
//!   station is beside it, so the network can turn there.
//! - **The lifts** go from their line's first point to its last, as the map has them, and a gondola,
//!   an aerial tramway or a funicular also back down (they carry people down too). A closed one can be
//!   left out.
//! - **Walks** join what the map leaves apart: a lift's station and the pistes round it, a piste's end
//!   and the piste it runs into a few metres off. They cost dearly, more so uphill, so a way only takes
//!   one where the map has a gap, never to climb a slope.
//!
//! Everything is in the scene's metres: `x`, height, `z`. The ways are Dijkstra's over time in seconds,
//! weighted for each kind of way asked for: the quickest, the one with fewer lifts, the easiest.

use super::{LiftKind, PisteColour};
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, HashSet};

/// A point in the scene: `x`, height, `z`, in metres.
pub type P3 = [f64; 3];

/// A lift as the network has it: its stations on the ground (`bottom`, where its line starts, and
/// `top`), its line as drawn, and what says how long it takes and whether it runs.
#[derive(Clone, Debug, PartialEq)]
pub struct NetLift {
    pub bottom: P3,
    pub top: P3,
    pub kind: LiftKind,
    /// Along its line, metres.
    pub length_m: f64,
    /// The map's ride time, seconds.
    pub duration_s: Option<f64>,
    /// Runs (true), doesn't (false), or nothing says.
    pub open: Option<bool>,
}

/// A piste drawn as a line, the way it's skied, on the land (a point every few tens of metres, so it
/// follows the land's heights), with what the signs say of it.
#[derive(Clone, Debug, PartialEq)]
pub struct NetWay {
    pub line: Vec<P3>,
    pub colour: PisteColour,
    pub name: Option<String>,
    pub reference: Option<String>,
}

/// What a way may take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RouteOptions {
    /// The hardest pistes it may ski (freeride's orange never: no off-piste).
    pub hardest: PisteColour,
    /// Whether it leaves out the lifts said to be closed.
    pub avoid_closed: bool,
}

impl Default for RouteOptions {
    fn default() -> Self {
        RouteOptions { hardest: PisteColour::Black, avoid_closed: true }
    }
}

/// The kinds of way offered, in the order shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RouteKind {
    Quickest,
    FewerLifts,
    Easiest,
}

/// Where a way starts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RouteStart {
    /// A point on the land (the phone's position), snapped to the pistes and stations within SNAP_M.
    At(P3),
    /// The top station of a lift (its index in the network's lifts).
    LiftTop(usize),
}

/// Why there's no way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteError {
    /// The start is further than SNAP_M from every piste and station.
    NotOnSlopes,
    /// None with the options asked for.
    NoWay,
    /// A lift the network doesn't have.
    NoSuchLift,
}

/// What a leg of a way is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LegWhat {
    /// A lift ridden, up its line or (`down`) back down it.
    Lift { lift: usize, down: bool },
    /// Skiing down pistes of one name, number and colour (`ways`, in the order skied).
    Piste { ways: Vec<usize> },
    /// On foot, or pushing along, between what the map leaves apart.
    Walk,
}

/// A leg of a way: what it is, how long, how much up (or down, negative), how many seconds, and its line.
#[derive(Clone, Debug, PartialEq)]
pub struct Leg {
    pub what: LegWhat,
    pub length_m: f64,
    pub climb_m: f64,
    pub time_s: f64,
    pub line: Vec<P3>,
}

impl Leg {
    /// A walk that's downhill enough to ski: across the snow to the piste below, not on foot.
    pub fn skied_across(&self) -> bool {
        self.what == LegWhat::Walk && skied_across(self.length_m, self.climb_m)
    }
}

/// A way to a lift: its legs, the first from the start, the last to the lift's bottom station.
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub kind: RouteKind,
    pub legs: Vec<Leg>,
    pub time_s: f64,
}

/// A piste's end or a station this near a piste (metres, on the flat) joins it there.
const JOIN_M: f64 = 20.0;
/// A station's pistes: those this near it, on foot (a valley station is often a walk through the village
/// from where the pistes end).
const STATION_M: f64 = 150.0;
/// A piste's end and the network this near it, on foot: the map's gaps.
const GAP_M: f64 = 50.0;
/// The phone's position and the pistes and stations this near it.
pub const SNAP_M: f64 = 150.0;
/// On foot, metres a second on the flat, and seconds more for each metre up.
const WALK_MS: f64 = 1.0;
const CLIMB_S_PER_M: f64 = 12.0;
/// Between what the map leaves apart, down at least this grade: skied across the snow, at this pace.
const SKI_ACROSS_GRADE: f64 = 0.04;
const SKI_ACROSS_MS: f64 = 4.0;
/// A walk longer than a join costs this much more, so a way takes one only for a gap.
const GAP_S: f64 = 20.0;
/// A walk this short is no leg of its own: it goes into the leg next to it.
const SHORT_WALK_M: f64 = 25.0;
/// Cuts of a piste this near each other are one.
const SAME_CUT_M: f64 = 3.0;
/// "Fewer lifts": each lift costs this many seconds more.
const LIFT_PENALTY_S: f64 = 900.0;

/// Metres a second down a piste of each colour, stops included.
fn ski_speed(colour: PisteColour) -> f64 {
    match colour {
        PisteColour::Green => 4.0,
        PisteColour::Blue => 5.5,
        PisteColour::Red => 6.5,
        PisteColour::Black => 6.0,
        PisteColour::Orange => 5.0,
    }
}

/// "Easiest": how many times its time a piste of each colour costs.
fn easy_weight(colour: PisteColour) -> f64 {
    match colour {
        PisteColour::Green => 1.0,
        PisteColour::Blue => 1.2,
        PisteColour::Red => 3.0,
        PisteColour::Black => 8.0,
        PisteColour::Orange => 20.0,
    }
}

/// A lift's speed along its line when the map has no ride time, metres a second, and the wait at its
/// bottom, seconds.
fn lift_pace(kind: LiftKind) -> (f64, f64) {
    match kind {
        LiftKind::Chair => (4.5, 120.0),
        LiftKind::Gondola => (5.5, 120.0),
        LiftKind::Tram => (9.0, 300.0),
        LiftKind::Funicular => (8.0, 300.0),
        LiftKind::Tbar | LiftKind::Platter | LiftKind::Jbar => (3.0, 90.0),
        LiftKind::Ropetow => (2.5, 30.0),
        LiftKind::Carpet => (1.0, 30.0),
    }
}

/// Whether a lift carries people down too.
fn rides_down(kind: LiftKind) -> bool {
    matches!(kind, LiftKind::Gondola | LiftKind::Tram | LiftKind::Funicular)
}

#[derive(Clone, Debug, PartialEq)]
enum EdgeWhat {
    Lift { lift: usize, down: bool },
    Piste { way: usize },
    Walk,
}

#[derive(Clone, Debug)]
struct Edge {
    from: usize,
    to: usize,
    what: EdgeWhat,
    line: Vec<P3>,
    length_m: f64,
    climb_m: f64,
    /// Seconds, as the quickest counts them.
    time_s: f64,
}

/// A resort's lifts and pistes as a network of places and the ways between them.
#[derive(Clone, Debug)]
pub struct Network {
    lifts: Vec<NetLift>,
    ways: Vec<NetWay>,
    nodes: Vec<P3>,
    edges: Vec<Edge>,
    out: Vec<Vec<usize>>,
    /// Each lift's bottom and top station.
    stations: Vec<(usize, usize)>,
}

fn flat(a: P3, b: P3) -> f64 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}

fn along(line: &[P3]) -> f64 {
    line.windows(2).map(|w| flat(w[0], w[1]).hypot(w[1][1] - w[0][1])).sum()
}

fn lerp(a: P3, b: P3, t: f64) -> P3 {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// The point of segment `a`–`b` nearest `p` on the flat: how far along it (0 to 1) and how far off.
fn nearest_on(a: P3, b: P3, p: P3) -> (f64, f64) {
    let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
    let len = dx * dx + dz * dz;
    let t = if len > 0.0 { (((p[0] - a[0]) * dx + (p[2] - a[2]) * dz) / len).clamp(0.0, 1.0) } else { 0.0 };
    (t, flat(lerp(a, b, t), p))
}

/// Where segments `a`–`b` and `c`–`d` cross on the flat: how far along each (0 to 1).
fn crossing(a: P3, b: P3, c: P3, d: P3) -> Option<(f64, f64)> {
    let (rx, rz, sx, sz) = (b[0] - a[0], b[2] - a[2], d[0] - c[0], d[2] - c[2]);
    let den = rx * sz - rz * sx;
    if den.abs() < 1e-9 {
        return None;
    }
    let (qx, qz) = (c[0] - a[0], c[2] - a[2]);
    let t = (qx * sz - qz * sx) / den;
    let u = (qx * rz - qz * rx) / den;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some((t, u))
}

/// Things in square cells of the flat, to find those near a point without looking at all.
struct Cells {
    size: f64,
    cells: HashMap<(i64, i64), Vec<usize>>,
}

impl Cells {
    fn new(size: f64) -> Cells {
        Cells { size, cells: HashMap::new() }
    }

    fn cell(&self, v: f64) -> i64 {
        (v / self.size).floor() as i64
    }

    /// `item` in every cell the box from `a` to `b` touches.
    fn add_box(&mut self, item: usize, a: P3, b: P3) {
        let (x0, x1) = (self.cell(a[0].min(b[0])), self.cell(a[0].max(b[0])));
        let (z0, z1) = (self.cell(a[2].min(b[2])), self.cell(a[2].max(b[2])));
        for x in x0..=x1 {
            for z in z0..=z1 {
                self.cells.entry((x, z)).or_default().push(item);
            }
        }
    }

    /// Everything in the cells within `r` of `p` (some further, and some twice).
    fn near(&self, p: P3, r: f64) -> impl Iterator<Item = usize> + '_ {
        let (x0, x1) = (self.cell(p[0] - r), self.cell(p[0] + r));
        let (z0, z1) = (self.cell(p[2] - r), self.cell(p[2] + r));
        (x0..=x1).flat_map(move |x| (z0..=z1).flat_map(move |z| self.cells.get(&(x, z)).into_iter().flatten().copied()))
    }
}

/// On foot from `a` to `b`: seconds.
fn walk_s(a: P3, b: P3) -> f64 {
    let d = flat(a, b);
    let gap = if d > JOIN_M { GAP_S } else { 0.0 };
    if skied_across(d, b[1] - a[1]) {
        return d / SKI_ACROSS_MS + gap;
    }
    d / WALK_MS + (b[1] - a[1]).max(0.0) * CLIMB_S_PER_M + gap
}

/// `length_m` on the flat, `climb_m` up (negative: down): down enough to ski.
fn skied_across(length_m: f64, climb_m: f64) -> bool {
    length_m > 0.0 && -climb_m >= SKI_ACROSS_GRADE * length_m
}

fn walk(from: usize, to: usize, a: P3, b: P3) -> Edge {
    Edge { from, to, what: EdgeWhat::Walk, line: vec![a, b], length_m: flat(a, b), climb_m: b[1] - a[1], time_s: walk_s(a, b) }
}

impl Network {
    /// The network of `lifts` and `ways` (a resort's, in the scene's metres).
    pub fn build(lifts: Vec<NetLift>, ways: Vec<NetWay>) -> Network {
        let mut nodes: Vec<P3> = Vec::new();
        let mut edges: Vec<Edge> = Vec::new();

        // Where pistes meet: each one's ends and the stations, and its segments for the crossings.
        // Each with how near a piste it cuts it: a piste's end only where it runs into the piste, a station
        // at the piste's point nearest it, as far as one walks from it.
        let mut ends: Vec<(P3, f64)> = Vec::new();
        for way in ways.iter().filter(|w| w.line.len() >= 2) {
            ends.push((way.line[0], JOIN_M));
            ends.push((way.line[way.line.len() - 1], JOIN_M));
        }
        for lift in &lifts {
            ends.push((lift.bottom, STATION_M));
            ends.push((lift.top, STATION_M));
        }
        let mut end_cells = Cells::new(100.0);
        for (k, &(p, _)) in ends.iter().enumerate() {
            end_cells.add_box(k, p, p);
        }
        let segments: Vec<(usize, usize)> =
            ways.iter().enumerate().flat_map(|(w, way)| (0..way.line.len().saturating_sub(1)).map(move |i| (w, i))).collect();
        let mut segment_cells = Cells::new(100.0);
        for (k, &(w, i)) in segments.iter().enumerate() {
            segment_cells.add_box(k, ways[w].line[i], ways[w].line[i + 1]);
        }

        // Each piste cut where something meets it, a node at each cut, an edge down each piece.
        let mut way_ends: Vec<usize> = Vec::new();
        for (w, way) in ways.iter().enumerate() {
            let line = &way.line;
            if line.len() < 2 {
                continue;
            }
            // How far along the flat each point is, for ordering the cuts.
            let mut at = vec![0.0];
            for s in line.windows(2) {
                at.push(at[at.len() - 1] + flat(s[0], s[1]));
            }
            let total = at[at.len() - 1];
            let mut cuts: Vec<(f64, usize, f64)> = vec![(0.0, 0, 0.0), (total, line.len() - 2, 1.0)];
            for i in 0..line.len() - 1 {
                let (a, b) = (line[i], line[i + 1]);
                let seg = at[i + 1] - at[i];
                let mid = lerp(a, b, 0.5);
                let reach = seg / 2.0 + STATION_M;
                for k in end_cells.near(mid, reach) {
                    let (end, within) = ends[k];
                    let (t, d) = nearest_on(a, b, end);
                    if d <= within {
                        cuts.push((at[i] + t * seg, i, t));
                    }
                }
                for k in segment_cells.near(mid, seg / 2.0) {
                    let (ow, oi) = segments[k];
                    if ow == w {
                        continue;
                    }
                    let other = &ways[ow].line;
                    if let Some((t, _)) = crossing(a, b, other[oi], other[oi + 1]) {
                        cuts.push((at[i] + t * seg, i, t));
                    }
                }
            }
            cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut kept: Vec<(f64, usize, f64)> = Vec::new();
            for cut in cuts {
                match kept.last() {
                    Some(last) if cut.0 - last.0 < SAME_CUT_M && cut.0 < total - SAME_CUT_M => {}
                    _ => kept.push(cut),
                }
            }
            // The end is always the last cut, whatever came just before it.
            if let Some(last) = kept.last_mut()
                && total - last.0 < SAME_CUT_M
            {
                *last = (total, line.len() - 2, 1.0);
            }
            if kept.len() >= 2 && kept[kept.len() - 2].0 >= total - SAME_CUT_M {
                kept.remove(kept.len() - 2);
            }
            let first = nodes.len();
            for &(_, i, t) in &kept {
                nodes.push(lerp(line[i], line[i + 1], t));
            }
            way_ends.push(first);
            way_ends.push(nodes.len() - 1);
            for c in 0..kept.len() - 1 {
                let ((_, i0, t0), (_, i1, t1)) = (kept[c], kept[c + 1]);
                let mut piece = vec![nodes[first + c]];
                piece.extend(line.iter().take(i1 + 1).skip(i0 + 1).copied());
                let end = nodes[first + c + 1];
                if (i1, t1) != (i0, t0) {
                    piece.push(end);
                }
                piece.dedup();
                if piece.len() < 2 {
                    piece.push(end);
                }
                let length_m = along(&piece);
                edges.push(Edge {
                    from: first + c,
                    to: first + c + 1,
                    what: EdgeWhat::Piste { way: w },
                    climb_m: end[1] - nodes[first + c][1],
                    time_s: length_m / ski_speed(way.colour),
                    line: piece,
                    length_m,
                });
            }
        }

        // The lifts: a node at each station, up the line, and back down where it carries people down.
        let mut stations = Vec::new();
        for (k, lift) in lifts.iter().enumerate() {
            let (bottom, top) = (nodes.len(), nodes.len() + 1);
            nodes.push(lift.bottom);
            nodes.push(lift.top);
            stations.push((bottom, top));
            let (speed, wait) = lift_pace(lift.kind);
            let ride = lift.duration_s.filter(|&s| s > 0.0).unwrap_or(lift.length_m / speed) + wait;
            let climb = lift.top[1] - lift.bottom[1];
            let up = |from, to, down| Edge {
                from,
                to,
                what: EdgeWhat::Lift { lift: k, down },
                line: if down { vec![lift.top, lift.bottom] } else { vec![lift.bottom, lift.top] },
                length_m: lift.length_m,
                climb_m: if down { -climb } else { climb },
                time_s: ride,
            };
            edges.push(up(bottom, top, false));
            if rides_down(lift.kind) {
                edges.push(up(top, bottom, true));
            }
        }

        // On foot: every two nodes within a join, a station and what's round it, a piste's end and what's
        // near it. Each pair once, both ways.
        let mut node_cells = Cells::new(100.0);
        for (k, &p) in nodes.iter().enumerate() {
            node_cells.add_box(k, p, p);
        }
        let mut paired: HashSet<(usize, usize)> = HashSet::new();
        let mut pair = |a: usize, b: usize, edges: &mut Vec<Edge>| {
            if a != b && paired.insert((a.min(b), a.max(b))) {
                edges.push(walk(a, b, nodes[a], nodes[b]));
                edges.push(walk(b, a, nodes[b], nodes[a]));
            }
        };
        let station_nodes: Vec<usize> = stations.iter().flat_map(|&(b, t)| [b, t]).collect();
        for a in 0..nodes.len() {
            let reach = if station_nodes.contains(&a) {
                STATION_M
            } else if way_ends.contains(&a) {
                GAP_M
            } else {
                JOIN_M
            };
            let near: Vec<usize> = node_cells.near(nodes[a], reach).filter(|&b| flat(nodes[a], nodes[b]) <= reach).collect();
            for b in near {
                pair(a, b, &mut edges);
            }
        }

        let mut out = vec![Vec::new(); nodes.len()];
        for (k, e) in edges.iter().enumerate() {
            out[e.from].push(k);
        }
        Network { lifts, ways, nodes, edges, out, stations }
    }

    pub fn lifts(&self) -> &[NetLift] {
        &self.lifts
    }

    pub fn ways(&self) -> &[NetWay] {
        &self.ways
    }

    /// The ways from `start` to the bottom station of lift `to`, each kind once (the same way found
    /// again for another kind is left out), the quickest first.
    pub fn routes(&self, start: RouteStart, to: usize, options: RouteOptions) -> Result<Vec<Route>, RouteError> {
        let &(goal, _) = self.stations.get(to).ok_or(RouteError::NoSuchLift)?;
        // The start: a lift's top, or a node of its own joined to what's near the point.
        let (from, extra) = match start {
            RouteStart::LiftTop(k) => (self.stations.get(k).ok_or(RouteError::NoSuchLift)?.1, Vec::new()),
            RouteStart::At(p) => {
                let extra = self.snap(p);
                if extra.is_empty() {
                    return Err(RouteError::NotOnSlopes);
                }
                (self.nodes.len(), extra)
            }
        };
        let mut found: Vec<Route> = Vec::new();
        let mut seen: HashSet<Vec<(u8, usize)>> = HashSet::new();
        for kind in [RouteKind::Quickest, RouteKind::FewerLifts, RouteKind::Easiest] {
            let Some(path) = self.search(from, goal, &extra, |e| self.cost(e, kind, options)) else { continue };
            let legs = self.legs(&path, &extra);
            let signature: Vec<(u8, usize)> = legs
                .iter()
                .flat_map(|leg| match &leg.what {
                    LegWhat::Lift { lift, down } => vec![(u8::from(*down), *lift)],
                    LegWhat::Piste { ways } => ways.iter().map(|&w| (2, w)).collect(),
                    LegWhat::Walk => Vec::new(),
                })
                .collect();
            if seen.insert(signature) {
                let time_s = legs.iter().map(|l| l.time_s).sum();
                found.push(Route { kind, legs, time_s });
            }
        }
        if found.is_empty() { Err(RouteError::NoWay) } else { Ok(found) }
    }

    /// The edges from a point on the land into the network: on foot to every node within SNAP_M, and
    /// to the nearest point of every piste piece within it, then down the rest of that piece. The
    /// start is node `nodes.len()`, the pieces' points the ones after it.
    fn snap(&self, p: P3) -> Vec<Edge> {
        let start = self.nodes.len();
        let mut extra = Vec::new();
        for (k, &node) in self.nodes.iter().enumerate() {
            if flat(node, p) <= SNAP_M {
                extra.push(walk(start, k, p, node));
            }
        }
        for e in &self.edges {
            let EdgeWhat::Piste { way } = e.what else { continue };
            let Some((i, t, d)) = (0..e.line.len() - 1)
                .map(|i| {
                    let (t, d) = nearest_on(e.line[i], e.line[i + 1], p);
                    (i, t, d)
                })
                .min_by(|a, b| a.2.total_cmp(&b.2))
            else {
                continue;
            };
            if d > SNAP_M {
                continue;
            }
            let on = lerp(e.line[i], e.line[i + 1], t);
            let mid = start + 1 + extra.iter().filter(|x: &&Edge| x.from != start).count();
            let mut rest = vec![on];
            rest.extend(e.line.iter().skip(i + 1).copied());
            rest.dedup();
            if rest.len() < 2 {
                continue;
            }
            let length_m = along(&rest);
            extra.push(walk(start, mid, p, on));
            extra.push(Edge {
                from: mid,
                to: e.to,
                what: EdgeWhat::Piste { way },
                climb_m: rest[rest.len() - 1][1] - on[1],
                time_s: length_m / ski_speed(self.ways[way].colour),
                line: rest,
                length_m,
            });
        }
        extra
    }

    /// What an edge costs for a kind of way, or None when the options leave it out.
    fn cost(&self, e: &Edge, kind: RouteKind, options: RouteOptions) -> Option<f64> {
        match e.what {
            EdgeWhat::Lift { lift, .. } => {
                if options.avoid_closed && self.lifts[lift].open == Some(false) {
                    return None;
                }
                Some(e.time_s + if kind == RouteKind::FewerLifts { LIFT_PENALTY_S } else { 0.0 })
            }
            EdgeWhat::Piste { way } => {
                let colour = self.ways[way].colour;
                if colour == PisteColour::Orange || colour.hardness() > options.hardest.hardness() {
                    return None;
                }
                Some(e.time_s * if kind == RouteKind::Easiest { easy_weight(colour) } else { 1.0 })
            }
            EdgeWhat::Walk => Some(e.time_s),
        }
    }

    /// The cheapest edges from `from` to `goal` (Dijkstra's): edges `self.edges`, then `extra` (whose
    /// ids follow them), from nodes after `self.nodes` that only `extra` leaves.
    fn search(&self, from: usize, goal: usize, extra: &[Edge], cost: impl Fn(&Edge) -> Option<f64>) -> Option<Vec<usize>> {
        let base = self.edges.len();
        let count = self.nodes.len() + extra.iter().map(|e| e.from.max(e.to) + 1).max().unwrap_or(0).saturating_sub(self.nodes.len());
        let mut extra_out: HashMap<usize, Vec<usize>> = HashMap::new();
        for (k, e) in extra.iter().enumerate() {
            extra_out.entry(e.from).or_default().push(base + k);
        }
        let edge = |id: usize| if id < base { &self.edges[id] } else { &extra[id - base] };
        let mut best = vec![f64::INFINITY; count.max(from + 1)];
        let mut came: Vec<Option<usize>> = vec![None; best.len()];
        let mut queue = BinaryHeap::new();
        best[from] = 0.0;
        queue.push(Visit(0.0, from));
        while let Some(Visit(spent, node)) = queue.pop() {
            if node == goal {
                break;
            }
            if spent > best[node] {
                continue;
            }
            let leaving = self.out.get(node).into_iter().flatten().copied().chain(extra_out.get(&node).into_iter().flatten().copied());
            for id in leaving {
                let e = edge(id);
                let Some(c) = cost(e) else { continue };
                let next = spent + c;
                if next < best[e.to] {
                    best[e.to] = next;
                    came[e.to] = Some(id);
                    queue.push(Visit(next, e.to));
                }
            }
        }
        if !best[goal].is_finite() {
            return None;
        }
        let mut path = Vec::new();
        let mut at = goal;
        while at != from {
            let id = came[at]?;
            path.push(id);
            at = edge(id).from;
        }
        path.reverse();
        Some(path)
    }

    /// A path's edges as legs: a lift each, the pistes of one name, number and colour together (one of
    /// neither, each piece of it), the walks together, a short walk into the leg next to it.
    fn legs(&self, path: &[usize], extra: &[Edge]) -> Vec<Leg> {
        let base = self.edges.len();
        let mut legs: Vec<Leg> = Vec::new();
        let same_piste = |a: usize, b: usize| {
            let (x, y) = (&self.ways[a], &self.ways[b]);
            a == b
                || (x.colour == y.colour && x.name == y.name && x.reference == y.reference && (x.name.is_some() || x.reference.is_some()))
        };
        for &id in path {
            let e = if id < base { &self.edges[id] } else { &extra[id - base] };
            let what = match e.what {
                EdgeWhat::Lift { lift, down } => LegWhat::Lift { lift, down },
                EdgeWhat::Piste { way } => LegWhat::Piste { ways: vec![way] },
                EdgeWhat::Walk => LegWhat::Walk,
            };
            let joins = match (legs.last().map(|l| &l.what), &what) {
                (Some(LegWhat::Walk), LegWhat::Walk) => true,
                (Some(LegWhat::Piste { ways }), LegWhat::Piste { ways: new }) => ways.last().is_some_and(|&w| same_piste(w, new[0])),
                _ => false,
            };
            if joins {
                let last = legs.last_mut().expect("joins one");
                if let (LegWhat::Piste { ways }, LegWhat::Piste { ways: new }) = (&mut last.what, &what)
                    && !ways.contains(&new[0])
                {
                    ways.push(new[0]);
                }
                last.length_m += e.length_m;
                last.climb_m += e.climb_m;
                last.time_s += e.time_s;
                last.line.extend(e.line.iter().skip(1).copied());
            } else {
                legs.push(Leg { what, length_m: e.length_m, climb_m: e.climb_m, time_s: e.time_s, line: e.line.clone() });
            }
        }
        // A short walk is part of the leg before it (the first, of the one after it).
        let mut k = 0;
        while k < legs.len() {
            let short = legs[k].what == LegWhat::Walk && legs[k].length_m < SHORT_WALK_M && legs.len() > 1;
            if !short {
                k += 1;
                continue;
            }
            let walk = legs.remove(k);
            let into = if k > 0 { k - 1 } else { 0 };
            let leg = &mut legs[into];
            leg.time_s += walk.time_s;
            if into < k {
                leg.line.extend(walk.line.iter().skip(1).copied());
            } else {
                let mut line = walk.line;
                line.extend(leg.line.iter().skip(1).copied());
                leg.line = line;
            }
            // Two legs the walk kept apart may now be one.
            if into + 1 < legs.len() {
                let merge = match (&legs[into].what, &legs[into + 1].what) {
                    (LegWhat::Piste { ways: a }, LegWhat::Piste { ways: b }) => same_piste(a[a.len() - 1], b[0]),
                    (LegWhat::Walk, LegWhat::Walk) => true,
                    _ => false,
                };
                if merge {
                    let next = legs.remove(into + 1);
                    let leg = &mut legs[into];
                    if let (LegWhat::Piste { ways }, LegWhat::Piste { ways: more }) = (&mut leg.what, &next.what) {
                        for &w in more {
                            if !ways.contains(&w) {
                                ways.push(w);
                            }
                        }
                    }
                    leg.length_m += next.length_m;
                    leg.climb_m += next.climb_m;
                    leg.time_s += next.time_s;
                    leg.line.extend(next.line.iter().skip(1).copied());
                }
            }
            k = into;
        }
        legs
    }
}

/// A node reached for so many seconds, the cheapest first out of the heap.
#[derive(PartialEq)]
struct Visit(f64, usize);

impl Eq for Visit {}

impl Ord for Visit {
    fn cmp(&self, other: &Self) -> Ordering {
        other.0.total_cmp(&self.0).then_with(|| other.1.cmp(&self.1))
    }
}

impl PartialOrd for Visit {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A slope going down to the south (z), 10 m down every 100 m.
    fn ground(x: f64, z: f64) -> P3 {
        [x, 1000.0 - z * 0.1, z]
    }

    fn line(points: &[(f64, f64)]) -> Vec<P3> {
        let mut out = Vec::new();
        for (k, &(x, z)) in points.iter().enumerate() {
            if k > 0 {
                let (px, pz) = points[k - 1];
                for i in 1..=4 {
                    let f = f64::from(i) / 4.0;
                    out.push(ground(px + (x - px) * f, pz + (z - pz) * f));
                }
            } else {
                out.push(ground(x, z));
            }
        }
        out
    }

    fn piste(points: &[(f64, f64)], colour: PisteColour, name: &str) -> NetWay {
        NetWay { line: line(points), colour, name: Some(name.to_owned()), reference: None }
    }

    fn lift(bottom: (f64, f64), top: (f64, f64), kind: LiftKind, open: Option<bool>) -> NetLift {
        let (b, t) = (ground(bottom.0, bottom.1), ground(top.0, top.1));
        NetLift { bottom: b, top: t, kind, length_m: flat(b, t).hypot(t[1] - b[1]), duration_s: None, open }
    }

    /// Two chairs side by side up the slope, A at x 0 and B at x 1000, each with a piste down it; a red
    /// piste from A's top across to B's bottom, and a long blue way round below it.
    fn resort() -> Network {
        Network::build(
            vec![
                lift((0.0, 2000.0), (0.0, 0.0), LiftKind::Chair, Some(true)),
                lift((1000.0, 2000.0), (1000.0, 0.0), LiftKind::Chair, Some(true)),
                lift((2000.0, 2000.0), (2000.0, 0.0), LiftKind::Gondola, Some(false)),
            ],
            vec![
                piste(&[(15.0, 0.0), (15.0, 2000.0)], PisteColour::Blue, "A"),
                piste(&[(1015.0, 0.0), (1015.0, 2000.0)], PisteColour::Blue, "B"),
                piste(&[(15.0, 300.0), (1000.0, 1990.0)], PisteColour::Red, "Cross"),
                piste(&[(15.0, 1500.0), (500.0, 1900.0), (990.0, 1995.0)], PisteColour::Blue, "Round"),
            ],
        )
    }

    fn ridden(route: &Route) -> Vec<String> {
        route
            .legs
            .iter()
            .map(|l| match &l.what {
                LegWhat::Lift { lift, down } => format!("{}lift {lift}", if *down { "down " } else { "" }),
                LegWhat::Piste { ways } => format!("piste {ways:?}"),
                LegWhat::Walk => "walk".to_owned(),
            })
            .collect()
    }

    #[test]
    fn from_a_lifts_top_down_the_quickest_piste_to_the_next_lift() {
        let net = resort();
        let routes = net.routes(RouteStart::LiftTop(0), 1, RouteOptions::default()).expect("a way");
        assert_eq!(routes[0].kind, RouteKind::Quickest);
        assert_eq!(ridden(&routes[0]), ["piste [0]", "piste [2]"], "down A, then the red across");
        for leg in &routes[0].legs {
            assert!(leg.climb_m < 5.0, "never up a piste: {leg:?}");
        }
        // The legs follow on from each other, from A's top to B's bottom.
        let first = routes[0].legs[0].line[0];
        let last = *routes[0].legs.last().unwrap().line.last().unwrap();
        assert!(flat(first, ground(0.0, 0.0)) <= STATION_M && flat(last, ground(1000.0, 2000.0)) <= STATION_M, "{first:?} {last:?}");
    }

    #[test]
    fn no_harder_pistes_than_allowed() {
        let net = resort();
        let blue = RouteOptions { hardest: PisteColour::Blue, avoid_closed: true };
        let routes = net.routes(RouteStart::LiftTop(0), 1, blue).expect("the blue way round");
        for route in &routes {
            assert_eq!(ridden(route), ["piste [0]", "piste [3]"], "down A, round on the blue");
            for leg in &route.legs {
                if let LegWhat::Piste { ways } = &leg.what {
                    assert!(ways.iter().all(|&w| net.ways()[w].colour.hardness() <= PisteColour::Blue.hardness()));
                }
            }
        }
        let green = RouteOptions { hardest: PisteColour::Green, avoid_closed: true };
        assert_eq!(net.routes(RouteStart::LiftTop(0), 1, green), Err(RouteError::NoWay));
    }

    #[test]
    fn the_easiest_way_is_offered_besides_the_quickest() {
        let net = resort();
        let routes = net.routes(RouteStart::LiftTop(0), 1, RouteOptions::default()).expect("ways");
        let easiest = routes.iter().find(|r| r.kind == RouteKind::Easiest).expect("an easier way than the red");
        assert_eq!(ridden(easiest), ["piste [0]", "piste [3]"]);
        assert!(easiest.time_s > routes[0].time_s);
    }

    #[test]
    fn a_closed_lift_is_left_out_when_asked() {
        let net = resort();
        // To the gondola's bottom from B's top: B's piste down, then across to it on foot? No: too far.
        // From the gondola's top, down it (closed) or not at all.
        assert_eq!(net.routes(RouteStart::LiftTop(2), 1, RouteOptions::default()), Err(RouteError::NoWay));
        let open_or_not = RouteOptions { hardest: PisteColour::Black, avoid_closed: false };
        let routes = net.routes(RouteStart::LiftTop(2), 2, open_or_not).expect("down the gondola");
        assert_eq!(ridden(&routes[0]), ["down lift 2"]);
    }

    #[test]
    fn from_the_phone_on_the_slope_or_off_it() {
        let net = resort();
        // On A's piste, halfway down: on down it, then the lift up and the red across... to B: down A,
        // then up A and across, or round.
        let on = ground(25.0, 1000.0);
        let routes = net.routes(RouteStart::At(on), 0, RouteOptions::default()).expect("down to A's bottom");
        assert_eq!(ridden(&routes[0]), ["piste [0]"]);
        assert!(routes[0].legs[0].line[0][2] >= 990.0, "from where the phone is, not the piste's top");
        let far = ground(5000.0, 1000.0);
        assert_eq!(net.routes(RouteStart::At(far), 0, RouteOptions::default()), Err(RouteError::NotOnSlopes));
        assert_eq!(net.routes(RouteStart::LiftTop(9), 0, RouteOptions::default()), Err(RouteError::NoSuchLift));
    }

    #[test]
    fn fewer_lifts_when_a_lift_saves_little() {
        // From A's top to B's bottom: down A and across on the red (no lift), or up the gondola... The
        // network here has no way with fewer lifts than the quickest, so that kind isn't offered again.
        let net = resort();
        let routes = net.routes(RouteStart::LiftTop(0), 1, RouteOptions::default()).expect("ways");
        let kinds: Vec<RouteKind> = routes.iter().map(|r| r.kind).collect();
        assert!(!kinds.contains(&RouteKind::FewerLifts), "the same way as the quickest: {kinds:?}");
    }

    /// Down to a piste across the snow is skied, quicker than on foot; on the flat or up, walked.
    #[test]
    fn skied_across_the_snow() {
        assert!(skied_across(100.0, -10.0));
        assert!(!skied_across(100.0, -1.0));
        assert!(!skied_across(100.0, 5.0));
        let (top, below, level) = ([0.0, 100.0, 0.0], [0.0, 90.0, 100.0], [0.0, 100.0, 100.0]);
        assert!(walk_s(top, below) < walk_s(top, level) / 2.0);
        let leg = Leg { what: LegWhat::Walk, length_m: 100.0, climb_m: -10.0, time_s: 0.0, line: vec![top, below] };
        assert!(leg.skied_across());
        assert!(!Leg { what: LegWhat::Piste { ways: vec![0] }, ..leg }.skied_across());
    }
}
