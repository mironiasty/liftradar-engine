//! Where things are: the day's local metres and the tiles' longitude and latitude, and the
//! distances between points and lines (web/src/core/ski/geo.ts).

use super::types::P;
use crate::Day;
use std::f64::consts::PI;

/// Web mercator, 0 to 1 across, y growing southwards.
pub fn mercator(lon: f64, lat: f64) -> P {
    crate::to_mercator(lon, lat)
}

fn lon_lat(mx: f64, my: f64) -> P {
    [mx * 360.0 - 180.0, (PI * (1.0 - 2.0 * my)).sinh().atan() * 180.0 / PI]
}

/// How the day's samples map to ground metres and back to the map.
pub struct Frame {
    /// Mercator metres → ground metres.
    pub ground: f64,
    origin: P,
    unit_m: f64,
}

impl Frame {
    pub fn of(day: &Day) -> Frame {
        let [ox, oy] = day.meta.origin;
        let unit_m = day.meta.unit_m;
        let n = day.meta.samples;
        let mut lat = 0.0;
        for i in 0..n {
            lat += lon_lat(ox, oy + f64::from(day.samples[i * 4 + 1]) / unit_m)[1] / n as f64;
        }
        Frame { ground: (lat * PI / 180.0).cos(), origin: day.meta.origin, unit_m }
    }

    /// A [lon, lat] in the samples' units.
    pub fn local(&self, lon: f64, lat: f64) -> P {
        let [mx, my] = mercator(lon, lat);
        [(mx - self.origin[0]) * self.unit_m, (my - self.origin[1]) * self.unit_m]
    }

    /// A [lon, lat] in ground metres.
    pub fn ground_at(&self, lon: f64, lat: f64) -> P {
        let [x, y] = self.local(lon, lat);
        [x * self.ground, y * self.ground]
    }

    pub fn to_lon_lat(&self, x: f64, y: f64) -> P {
        lon_lat(self.origin[0] + x / self.unit_m, self.origin[1] + y / self.unit_m)
    }
}

/// A point's distance from a line, and how far along the line its nearest point is.
#[derive(Clone, Copy, Debug)]
pub struct Nearest {
    pub d: f64,
    pub s: f64,
}

/// A line in ground metres, with how far along it each vertex is.
pub struct Polyline {
    points: Vec<P>,
    at: Vec<f64>,
}

impl Polyline {
    pub fn new(points: Vec<P>) -> Polyline {
        let mut at = vec![0.0];
        for k in 1..points.len() {
            at.push(at[k - 1] + (points[k][0] - points[k - 1][0]).hypot(points[k][1] - points[k - 1][1]));
        }
        Polyline { points, at }
    }

    pub fn length(&self) -> f64 {
        self.at[self.at.len() - 1]
    }

    pub fn nearest(&self, p: P) -> Nearest {
        let mut best = Nearest { d: f64::INFINITY, s: 0.0 };
        for k in 1..self.points.len() {
            let (a, b) = (self.points[k - 1], self.points[k]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let len2 = dx * dx + dy * dy;
            let f = if len2 == 0.0 { 0.0 } else { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0) };
            let d = (p[0] - a[0] - dx * f).hypot(p[1] - a[1] - dy * f);
            if d < best.d {
                best = Nearest { d, s: self.at[k - 1] + f * len2.sqrt() };
            }
        }
        best
    }
}

/// The distance from p to the segment a–b.
pub fn to_segment(p: P, a: P, b: P) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    let f = if len2 == 0.0 { 0.0 } else { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0) };
    (p[0] - a[0] - dx * f).hypot(p[1] - a[1] - dy * f)
}

/// The middle value (the upper one of an even count); infinity for none.
pub fn median(values: &[f64]) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted.get(sorted.len() >> 1).copied().unwrap_or(f64::INFINITY)
}

pub fn inside([x, y]: P, ring: &[P]) -> bool {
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
pub fn bounds(points: impl IntoIterator<Item = P>) -> [f64; 4] {
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for [x, y] in points {
        b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
    }
    b
}

/// The day's samples' box, in the samples' units.
pub fn sample_bounds(day: &Day) -> [f64; 4] {
    bounds((0..day.meta.samples).map(|i| [f64::from(day.samples[i * 4]), f64::from(day.samples[i * 4 + 1])]))
}
