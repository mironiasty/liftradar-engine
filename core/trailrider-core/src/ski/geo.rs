//! Where things are: the day's local metres and the tiles' longitude and latitude, and the
//! distances between points and lines (web/src/core/ski/geo.ts).

use super::types::Point2;
use crate::Day;
use crate::earth::{M_PER_DEG, mercator_lat, to_mercator as mercator};
use crate::samples::Samples;
use std::f64::consts::PI;

/// How the day's samples map to ground metres and back to the map.
pub(super) struct Frame {
    /// Mercator metres → ground metres.
    pub ground: f64,
    origin: Point2,
    unit_m: f64,
}

impl Frame {
    pub(super) fn of(day: &Day) -> Frame {
        let oy = day.meta.origin[1];
        let unit_m = day.meta.unit_m;
        let n = day.meta.samples;
        let mut lat = 0.0;
        for i in 0..n {
            lat += mercator_lat(oy + day.samples.xy(i)[1] / unit_m) / n as f64;
        }
        Frame { ground: (lat * PI / 180.0).cos(), origin: day.meta.origin, unit_m }
    }

    /// A frame of its own, not a day's: `origin` and `unit_m` as a day's meta has them, at latitude `lat`.
    pub(super) fn at(origin: Point2, unit_m: f64, lat: f64) -> Frame {
        Frame { ground: (lat * PI / 180.0).cos(), origin, unit_m }
    }

    /// A [lon, lat] in the samples' units.
    pub(super) fn local(&self, lon: f64, lat: f64) -> Point2 {
        let [mx, my] = mercator(lon, lat);
        [(mx - self.origin[0]) * self.unit_m, (my - self.origin[1]) * self.unit_m]
    }

    /// A [lon, lat] in ground metres.
    pub(super) fn ground_at(&self, lon: f64, lat: f64) -> Point2 {
        let [x, y] = self.local(lon, lat);
        [x * self.ground, y * self.ground]
    }

    /// A point in the samples' units as [lon, lat].
    pub(super) fn to_lon_lat(&self, [x, y]: Point2) -> Point2 {
        crate::earth::from_mercator(self.origin[0] + x / self.unit_m, self.origin[1] + y / self.unit_m)
    }
}

/// A point's distance from a line, and how far along the line its nearest point is.
#[derive(Clone, Copy, Debug)]
pub(super) struct Nearest {
    pub d: f64,
    pub s: f64,
}

/// A line in ground metres, with how far along it each vertex is.
pub(super) struct Polyline {
    points: Vec<Point2>,
    at: Vec<f64>,
}

impl Polyline {
    pub(super) fn new(points: Vec<Point2>) -> Polyline {
        let mut at = vec![0.0];
        for k in 1..points.len() {
            at.push(at[k - 1] + (points[k][0] - points[k - 1][0]).hypot(points[k][1] - points[k - 1][1]));
        }
        Polyline { points, at }
    }

    pub(super) fn length(&self) -> f64 {
        self.at[self.at.len() - 1]
    }

    pub(super) fn nearest(&self, p: Point2) -> Nearest {
        let mut best = Nearest { d: f64::INFINITY, s: 0.0 };
        for k in 1..self.points.len() {
            let (d, along) = segment_nearest(p, self.points[k - 1], self.points[k]);
            if d < best.d {
                best = Nearest { d, s: self.at[k - 1] + along };
            }
        }
        best
    }
}

/// The distance from p to the segment a–b, and how far from a along it its nearest point is.
fn segment_nearest(p: Point2, a: Point2, b: Point2) -> (f64, f64) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    let f = if len2 == 0.0 { 0.0 } else { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0) };
    ((p[0] - a[0] - dx * f).hypot(p[1] - a[1] - dy * f), f * len2.sqrt())
}

/// The distance from p to the segment a–b.
pub(super) fn to_segment(p: Point2, a: Point2, b: Point2) -> f64 {
    segment_nearest(p, a, b).0
}

// Ground metres between two [lon, lat] points close together, two ways round: the TypeScript works
// it out in either order in different places, and the rounding differs, so each keeps its own.

/// Each axis in metres first, then the distance (pistes.ts).
pub(super) fn metres_apart(a: Point2, b: Point2) -> f64 {
    let kx = (a[1] * PI / 180.0).cos() * M_PER_DEG;
    ((a[0] - b[0]) * kx).hypot((a[1] - b[1]) * M_PER_DEG)
}

/// The distance in degrees (longitude shrunk to latitude's) first, then in metres (resort.ts).
pub(super) fn metres_apart_via_degrees(a: Point2, b: Point2) -> f64 {
    ((a[0] - b[0]) * (a[1] * PI / 180.0).cos()).hypot(a[1] - b[1]) * M_PER_DEG
}

/// The middle value (the upper one of an even count); infinity for none.
pub(super) fn median(values: &[f64]) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted.get(sorted.len() >> 1).copied().unwrap_or(f64::INFINITY)
}

pub(super) fn inside([x, y]: Point2, ring: &[Point2]) -> bool {
    let mut hit = false;
    let mut j = ring.len().wrapping_sub(1);
    for i in 0..ring.len() {
        let ([ax, ay], [bx, by]) = (ring[i], ring[j]);
        if (ay > y) != (by > y) && x < (bx - ax) * (y - ay) / (by - ay) + ax {
            hit = !hit;
        }
        j = i;
    }
    hit
}

/// The smallest box around points: [x0, y0, x1, y1].
pub(super) fn bounds(points: impl IntoIterator<Item = Point2>) -> [f64; 4] {
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for [x, y] in points {
        b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
    }
    b
}

/// The day's samples' box, in the samples' units.
pub(super) fn sample_bounds(day: &Day) -> [f64; 4] {
    bounds((0..day.meta.samples).map(|i| day.samples.xy(i)))
}
