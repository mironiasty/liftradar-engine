//! Where a resort's pistes go through tunnels (ski::PisteTunnel): all of a way the map says is
//! underground, or, where only a piste's name says so, the stretch the land rises over it, as no
//! piste climbs: there the land goes over a ridge it goes through. The engine leaves the stretch off
//! the snow, dashes it over the land and puts a portal at each end.
//!
//! A short way the map says is underground, with no land rising over it that the terrain's grid can
//! show, is left on the snow: an underpass under a road or another piste, or a wrong tunnel=yes
//! (Kitzbühel's Familienabfahrt under the Waldehang), whose portals would stand in a meadow. Real
//! ones go too (Stubai's Skiweg Mutterberg): docs/realistic-plan.md, stage 7.

use crate::heights::HeightGrid;
use crate::ski::{Piste, PisteTunnel};

type Point = [f64; 2];

const SAMPLE_M: f64 = 5.0; // the land under a piste is looked at this many metres apart
const HUMP_M: f64 = 25.0; // a named piste's tunnel: where the land rises this far over where it has come down to
const PORTAL_M: f64 = 2.0; // ...its portals where the land is back within this of it
const SHORTEST_M: f64 = 40.0; // a shorter tunnel (a fun slope's tube) is left on the snow: its portals would meet
const COVERED_M: f64 = 10.0; // a way underground is a tunnel where the land rises this far over it...
const LONG_M: f64 = 150.0; // ...or where it is this long; a shorter one under no rise is left on the snow

/// A piste's stretch through a tunnel: which piste, and its line from the way in to the way out
/// (down the piste), in local units.
#[derive(Clone, Debug, PartialEq)]
pub struct TunnelStretch {
    pub piste: usize,
    pub line: Vec<Point>,
    /// Where along the piste's own line it starts and ends, in local units, the lower first.
    span: [f64; 2],
}

/// The pistes' tunnels, on `ground` (`ground_scale` metres a local unit).
pub fn tunnels(pistes: &[Piste], ground: &HeightGrid, ground_scale: f64) -> Vec<TunnelStretch> {
    pistes.iter().enumerate().filter_map(|(k, piste)| tunnel_of(k, piste, ground, ground_scale)).collect()
}

fn tunnel_of(piste: usize, p: &Piste, ground: &HeightGrid, ground_scale: f64) -> Option<TunnelStretch> {
    let hint = p.tunnel?;
    let line = p.line.as_ref().filter(|l| l.len() >= 2)?;
    let length = length_of(line);
    if length <= 0.0 {
        return None;
    }
    let height = |s: f64| {
        let [x, y] = point_at(line, s);
        ground.at(x, y)
    };
    // Down the piste: its line can be drawn either way.
    let down = height(0.0) >= height(length);
    // How far the land rises over where it has come down to, at each step down the piste from `top`.
    let (top, bottom) = if down { (0.0, length) } else { (length, 0.0) };
    let count = ((length * ground_scale) / SAMPLE_M).ceil().max(2.0) as usize;
    let at: Vec<f64> = (0..=count).map(|k| top + (bottom - top) * k as f64 / count as f64).collect();
    let mut low = f64::INFINITY;
    let over: Vec<f64> = at
        .iter()
        .map(|&s| {
            let h = height(s);
            low = low.min(h);
            h - low
        })
        .collect();
    let (peak, rise) = over.iter().copied().enumerate().max_by(|a, b| a.1.total_cmp(&b.1))?;
    let span = match hint {
        PisteTunnel::Whole => {
            if rise < COVERED_M && length * ground_scale < LONG_M {
                return None;
            }
            [0.0, length]
        }
        PisteTunnel::Named => {
            if rise < HUMP_M {
                return None;
            }
            let into = (0..peak).rev().find(|&k| over[k] <= PORTAL_M).unwrap_or(0);
            let out = (peak..at.len()).find(|&k| over[k] <= PORTAL_M).unwrap_or(at.len() - 1);
            let (a, b) = (at[into], at[out]);
            [a.min(b), a.max(b)]
        }
    };
    let mut stretch = cut(line, span[0], span[1]);
    if !down {
        stretch.reverse();
    }
    (stretch.len() >= 2 && (span[1] - span[0]) * ground_scale >= SHORTEST_M).then_some(TunnelStretch { piste, line: stretch, span })
}

/// The pistes as the snow shows them: each tunnel's stretch left off (a piste then in two, or none
/// when all of it is underground), the rest as they are.
pub fn open_pistes(pistes: &[Piste], tunnels: &[TunnelStretch]) -> Vec<Piste> {
    let mut out = Vec::with_capacity(pistes.len());
    for (k, piste) in pistes.iter().enumerate() {
        let (Some(t), Some(line)) = (tunnels.iter().find(|t| t.piste == k), piste.line.as_ref()) else {
            out.push(piste.clone());
            continue;
        };
        let length = length_of(line);
        for [from, to] in [[0.0, t.span[0]], [t.span[1], length]] {
            let part = cut(line, from, to);
            if to - from > 0.0 && part.len() >= 2 {
                out.push(Piste { line: Some(part), tunnel: None, ..piste.clone() });
            }
        }
    }
    out
}

fn length_of(line: &[Point]) -> f64 {
    line.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum()
}

/// The point `s` along a line (clamped to it).
fn point_at(line: &[Point], s: f64) -> Point {
    let mut left = s.max(0.0);
    for w in line.windows(2) {
        let d = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        if left <= d && d > 0.0 {
            let t = left / d;
            return [w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t];
        }
        left -= d;
    }
    line[line.len() - 1]
}

/// A line's part from `from` to `to` along it: its points between, and the ends.
fn cut(line: &[Point], from: f64, to: f64) -> Vec<Point> {
    let mut out = vec![point_at(line, from)];
    let mut s = 0.0;
    for w in line.windows(2) {
        s += (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        if s > from && s < to {
            out.push(w[1]);
        }
    }
    out.push(point_at(line, to));
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ski::PisteColour;

    /// Land falling south, metres a unit, with a ridge across it at y 500.
    fn ridged() -> HeightGrid {
        let n = 101;
        let at = |y: f64| 1000.0 - 0.3 * y + 80.0 * (-((y - 500.0) / 60.0).powi(2)).exp();
        HeightGrid { n, heights: (0..n * n).map(|i| at((i / n) as f64 * 10.0) as f32).collect(), x0: 0.0, y0: 0.0, step: 10.0 }
    }

    fn piste(tunnel: Option<PisteTunnel>) -> Piste {
        Piste { colour: PisteColour::Red, line: Some(vec![[500.0, 100.0], [500.0, 900.0]]), areas: None, also: None, tunnel }
    }

    #[test]
    fn a_named_tunnel_is_where_the_land_rises_over_the_piste() {
        let pistes = [piste(Some(PisteTunnel::Named))];
        let found = tunnels(&pistes, &ridged(), 1.0);
        assert_eq!(found.len(), 1);
        let [a, b] = [found[0].line[0], found[0].line[found[0].line.len() - 1]];
        assert!(a[1] < 500.0 && b[1] > 500.0 && a[1] > 300.0 && b[1] < 700.0, "through the ridge, downhill: {a:?} to {b:?}");
        let open = open_pistes(&pistes, &found);
        assert_eq!(open.len(), 2, "the piste either side of it");
        assert!(open.iter().all(|p| p.tunnel.is_none()));
    }

    #[test]
    fn a_name_alone_over_open_land_is_no_tunnel() {
        let flat =
            HeightGrid { n: 101, heights: (0..101 * 101).map(|i| 1000.0 - 3.0 * (i / 101) as f32).collect(), x0: 0.0, y0: 0.0, step: 10.0 };
        assert!(tunnels(&[piste(Some(PisteTunnel::Named))], &flat, 1.0).is_empty());
        assert!(tunnels(&[piste(None)], &ridged(), 1.0).is_empty(), "nor a piste the map says nothing of");
    }

    #[test]
    fn a_way_underground_is_all_tunnel() {
        let pistes = [piste(Some(PisteTunnel::Whole))];
        let found = tunnels(&pistes, &ridged(), 1.0);
        assert_eq!(found[0].line, vec![[500.0, 100.0], [500.0, 900.0]]);
        assert!(open_pistes(&pistes, &found).is_empty());
    }

    /// Land falling south, smooth, metres a unit.
    fn slope() -> HeightGrid {
        HeightGrid { n: 101, heights: (0..101 * 101).map(|i| 1000.0 - 3.0 * (i / 101) as f32).collect(), x0: 0.0, y0: 0.0, step: 10.0 }
    }

    #[test]
    fn a_short_way_underground_with_no_land_over_it_stays_on_the_snow() {
        // Kitzbühel's Familienabfahrt: 54 m "under" the Waldehang, on an even slope.
        let short = Piste { line: Some(vec![[500.0, 470.0], [500.0, 530.0]]), ..piste(Some(PisteTunnel::Whole)) };
        assert!(tunnels(&[short], &slope(), 1.0).is_empty());
        let under_ridge = Piste { line: Some(vec![[500.0, 440.0], [500.0, 560.0]]), ..piste(Some(PisteTunnel::Whole)) };
        assert_eq!(tunnels(&[under_ridge], &ridged(), 1.0).len(), 1, "but as short under a ridge it is a tunnel");
    }

    #[test]
    fn a_long_way_underground_is_a_tunnel_on_any_land() {
        let long = Piste { line: Some(vec![[500.0, 100.0], [500.0, 400.0]]), ..piste(Some(PisteTunnel::Whole)) };
        assert_eq!(tunnels(&[long], &slope(), 1.0).len(), 1);
    }
}
