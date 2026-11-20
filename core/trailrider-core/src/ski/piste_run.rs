//! A piste as a tap on the resort's 3D map picks it (the phones' trailrider-ffi scene.rs, the web's
//! resort.ts): the map has a run in pieces, each with the run's name and number, and a named run can
//! mix colours (Hintertux's Tuxer Fernerhaus, 3: red and blue stretches) and fork (a second start, an
//! easier way round). A tap marks the pieces with its piece's name, number and colour, and its card says
//! how long the longest way down through them is: their total would count each fork's branches together,
//! which no one skis in one go.

use super::{Piste, PisteInfo};

/// What a tap on a piste picks: the pieces to mark (indices into the resort's pistes, the tapped one
/// among them) and the longest way down through those of them drawn as lines, in metres along the
/// ground; none when none is (a piste drawn only as an area).
#[derive(Clone, Debug, PartialEq)]
pub struct PisteRun {
    pub pieces: Vec<usize>,
    pub down_m: Option<f64>,
}

/// A piece's end this near another piece of the run (metres along the ground) joins it there.
const JOIN_M: f64 = 30.0;
/// Two points of a run this near in height (metres) count as level: either way along is down.
const LEVEL_M: f64 = 1.0;
/// The ways down tried, at most: a run's few pieces have far fewer.
const MOST_STEPS: usize = 200_000;

/// The run of piste `k`: the pieces with its name, number and colour (only itself when it has neither
/// name nor number), and the longest way down through their `lines`: each piece's line on the land,
/// `x, height, z` in metres (the pistes' lines as the 3D view has them; none for an area).
pub fn piste_run(pistes: &[Piste], info: &[PisteInfo], lines: &[Option<Vec<[f64; 3]>>], k: usize) -> PisteRun {
    let Some(tapped) = pistes.get(k) else { return PisteRun { pieces: Vec::new(), down_m: None } };
    let me = info.get(k);
    let (name, reference) = (me.and_then(|i| i.name.as_ref()), me.and_then(|i| i.reference.as_ref()));
    let pieces: Vec<usize> = if name.is_none() && reference.is_none() {
        vec![k]
    } else {
        (0..pistes.len())
            .filter(|&j| {
                let other = info.get(j);
                pistes[j].colour == tapped.colour
                    && other.and_then(|i| i.name.as_ref()) == name
                    && other.and_then(|i| i.reference.as_ref()) == reference
            })
            .collect()
    };
    let drawn: Vec<&[[f64; 3]]> = pieces.iter().filter_map(|&j| lines.get(j).and_then(Option::as_deref)).filter(|l| l.len() >= 2).collect();
    PisteRun { pieces, down_m: longest_way_down(&drawn) }
}

/// Where along a line (metres from its start, on the ground) the point of it nearest `p` is, and how far `p` is from it.
fn nearest_along(line: &[[f64; 3]], p: [f64; 3]) -> (f64, f64) {
    let mut best = (0.0, f64::INFINITY);
    let mut at = 0.0;
    for w in line.windows(2) {
        let (a, b) = (w[0], w[1]);
        let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
        let len2 = dx * dx + dz * dz;
        let t = if len2 > 0.0 { (((p[0] - a[0]) * dx + (p[2] - a[2]) * dz) / len2).clamp(0.0, 1.0) } else { 0.0 };
        let d = (p[0] - a[0] - dx * t).hypot(p[2] - a[2] - dz * t);
        if d < best.1 {
            best = (at + len2.sqrt() * t, d);
        }
        at += len2.sqrt();
    }
    best
}

/// A line's height `s` metres along it.
fn height_at(line: &[[f64; 3]], s: f64) -> f64 {
    let mut at = 0.0;
    for w in line.windows(2) {
        let leg = (w[1][0] - w[0][0]).hypot(w[1][2] - w[0][2]);
        if s <= at + leg {
            let t = if leg > 0.0 { (s - at) / leg } else { 0.0 };
            return w[0][1] + (w[1][1] - w[0][1]) * t;
        }
        at += leg;
    }
    line.last().map_or(0.0, |p| p[1])
}

fn length(line: &[[f64; 3]]) -> f64 {
    line.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][2] - w[0][2])).sum()
}

/// The longest way down through lines that join where one's end is near another (anywhere along it):
/// along each line from stop to stop (its ends, and where others' ends join it), only downhill (or
/// level), the stretches' lengths added up. None for no lines.
fn longest_way_down(lines: &[&[[f64; 3]]]) -> Option<f64> {
    if lines.is_empty() {
        return None;
    }
    // Each line's stops, as metres along it; an end joining another line is also a stop on that one,
    // the two the same place (`joined`).
    let lengths: Vec<f64> = lines.iter().map(|l| length(l)).collect();
    let mut stops: Vec<Vec<f64>> = lengths.iter().map(|&len| vec![0.0, len]).collect();
    let mut joins: Vec<((usize, f64), (usize, f64))> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        for (end, s) in [(line[0], 0.0), (line[line.len() - 1], lengths[i])] {
            for (j, other) in lines.iter().enumerate() {
                if j == i {
                    continue;
                }
                let (along, off) = nearest_along(other, end);
                if off < JOIN_M {
                    stops[j].push(along);
                    joins.push(((i, s), (j, along)));
                }
            }
        }
    }
    // The places: every stop, those joined (and a line's stops within a metre) one place.
    let mut ids: Vec<Vec<(f64, usize)>> = Vec::new();
    let mut count = 0;
    for list in &mut stops {
        list.sort_by(f64::total_cmp);
        list.dedup_by(|a, b| (*a - *b).abs() < 1.0);
        let first = count;
        count += list.len();
        ids.push(list.iter().enumerate().map(|(n, &s)| (s, first + n)).collect());
    }
    let id_of = |line: usize, s: f64| ids[line].iter().min_by(|a, b| (a.0 - s).abs().total_cmp(&(b.0 - s).abs())).map_or(0, |&(_, id)| id);
    let mut parent: Vec<usize> = (0..count).collect();
    fn root(parent: &mut [usize], mut x: usize) -> usize {
        while parent[x] != x {
            parent[x] = parent[parent[x]];
            x = parent[x];
        }
        x
    }
    for ((i, s), (j, t)) in joins {
        let (a, b) = (root(&mut parent, id_of(i, s)), root(&mut parent, id_of(j, t)));
        parent[a] = b;
    }
    // The stretches between a line's stops, each a way from its higher end to its lower (both ways when level).
    let mut down: Vec<Vec<(usize, f64)>> = vec![Vec::new(); count];
    for (line, list) in ids.iter().enumerate() {
        for w in list.windows(2) {
            let ((s, a), (t, b)) = (w[0], w[1]);
            let (a, b) = (root(&mut parent, a), root(&mut parent, b));
            let (ha, hb, leg) = (height_at(lines[line], s), height_at(lines[line], t), t - s);
            if a == b || leg <= 0.0 {
                continue;
            }
            if ha >= hb - LEVEL_M {
                down[a].push((b, leg));
            }
            if hb >= ha - LEVEL_M {
                down[b].push((a, leg));
            }
        }
    }
    // The longest way along them, never through a place twice: the run's few places are few enough to try them all.
    let mut best = lengths.iter().copied().fold(0.0, f64::max);
    let mut steps = 0;
    let mut seen = vec![false; count];
    fn walk(at: usize, so_far: f64, down: &[Vec<(usize, f64)>], seen: &mut [bool], best: &mut f64, steps: &mut usize) {
        *best = best.max(so_far);
        *steps += 1;
        if *steps > MOST_STEPS {
            return;
        }
        seen[at] = true;
        for &(next, leg) in &down[at] {
            if !seen[next] {
                walk(next, so_far + leg, down, seen, best, steps);
            }
        }
        seen[at] = false;
    }
    for start in 0..count {
        if root(&mut parent, start) == start {
            walk(start, 0.0, &down, &mut seen, &mut best, &mut steps);
        }
    }
    Some(best)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ski::PisteColour;

    fn piste(colour: PisteColour) -> Piste {
        Piste { colour, line: Some(Vec::new()), areas: None, also: None, tunnel: None }
    }
    fn named(name: &str, number: &str) -> PisteInfo {
        PisteInfo { name: Some(name.into()), reference: Some(number.into()), difficulty: None, conv: None, length_m: None }
    }
    /// A straight line from `a` to `b` (x, height, z), a point every 10 m.
    fn line(a: [f64; 3], b: [f64; 3]) -> Vec<[f64; 3]> {
        let n = ((b[0] - a[0]).hypot(b[2] - a[2]) / 10.0).ceil().max(1.0) as usize;
        (0..=n)
            .map(|k| {
                let t = k as f64 / n as f64;
                [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
            })
            .collect()
    }

    #[test]
    fn a_run_is_its_name_number_and_colour() {
        use PisteColour::{Blue, Red};
        let pistes = [piste(Red), piste(Blue), piste(Red), piste(Red)];
        let info = [named("Fernerhaus", "3"), named("Fernerhaus", "3"), named("Fernerhaus", "3"), named("Fernerhaus", "3a")];
        let run = piste_run(&pistes, &info, &[None, None, None, None], 0);
        assert_eq!(run.pieces, [0, 2], "not the blue stretch, nor 3a");
        assert_eq!(run.down_m, None, "no lines");
        let alone = piste_run(&pistes, &[PisteInfo::default(), named("x", "1"), PisteInfo::default(), PisteInfo::default()], &[], 0);
        assert_eq!(alone.pieces, [0], "no name nor number: itself only");
    }

    #[test]
    fn the_longest_way_down_not_both_branches() {
        // A trunk down 1000 m, a branch from its middle down 600 m more, and a second start above that
        // joins the trunk's top: the longest way down is the start, the trunk's top half, then the
        // longer of the trunk's bottom half and the branch.
        let trunk = line([0.0, 2000.0, 0.0], [0.0, 1800.0, 1000.0]);
        let branch = line([0.0, 1900.0, 500.0], [600.0, 1750.0, 500.0]);
        let start = line([0.0, 2100.0, -300.0], [0.0, 2000.0, 0.0]);
        let down = longest_way_down(&[&trunk, &branch, &start]).unwrap();
        assert!((down - (300.0 + 500.0 + 600.0)).abs() < 2.0, "{down}");
        // Not up one branch and down another: two ways down from the top, side by side.
        let left = line([0.0, 2000.0, 0.0], [-400.0, 1800.0, 800.0]);
        let right = line([0.0, 2000.0, 0.0], [400.0, 1800.0, 800.0]);
        let down = longest_way_down(&[&left, &right]).unwrap();
        assert!((down - length(&left)).abs() < 1.0, "{down}");
        // A plain chain: its pieces end to end.
        let a = line([0.0, 2000.0, 0.0], [0.0, 1900.0, 400.0]);
        let b = line([0.0, 1900.0, 400.0], [0.0, 1800.0, 700.0]);
        assert!((longest_way_down(&[&b, &a]).unwrap() - 700.0).abs() < 1.0);
    }
}
