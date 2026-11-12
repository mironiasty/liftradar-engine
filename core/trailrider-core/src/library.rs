//! What the apps keep of a GPX file in their library (web/src/storage/library.ts, the phones'
//! GpxLibrary): the id it is kept under, the route's shape for its card, and when the ride started.
//! The same on all three, as `core/<file>/file.json` in shared/fixtures.

use crate::TrackPoint;
use sha2::{Digest, Sha256};
use std::f64::consts::PI;
use std::fmt::Write;

/// At most this many points of the route on its card, and its last one.
pub const OUTLINE_POINTS: usize = 120;

/// A file's id: the first 16 bytes of its text's SHA-256, as hex. The same file uploaded again
/// keeps the same id, so the library keeps one copy.
pub fn file_id(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    digest[..16].iter().fold(String::with_capacity(32), |mut hex, b| {
        let _ = write!(hex, "{b:02x}");
        hex
    })
}

/// The route seen from above, squeezed into a unit square along its longer side, centred across
/// the shorter, y down: up to OUTLINE_POINTS evenly picked points and the last one, rounded to
/// thousandths.
pub fn outline(points: &[TrackPoint]) -> Vec<[f64; 2]> {
    let Some(first) = points.first() else { return Vec::new() };
    let lat0 = first.lat * PI / 180.0;
    let xy: Vec<[f64; 2]> = points.iter().map(|p| [p.lon * lat0.cos(), -p.lat]).collect();
    let (mut x0, mut x1, mut y0, mut y1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
    for &[x, y] in &xy {
        (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y));
    }
    let size = (x1 - x0).max(y1 - y0);
    // As `|| 1` in the TypeScript: a single point (or none that is a number) has no size.
    let size = if size == 0.0 || size.is_nan() { 1.0 } else { size };
    let (dx, dy) = ((1.0 - (x1 - x0) / size) / 2.0, (1.0 - (y1 - y0) / size) / 2.0);
    let step = xy.len().div_ceil(OUTLINE_POINTS).max(1);
    let round = |v: f64| (v * 1000.0).round() / 1000.0;
    xy.iter()
        .enumerate()
        .filter(|&(i, _)| i % step == 0 || i == xy.len() - 1)
        .map(|(_, &[x, y])| [round((x - x0) / size + dx), round((y - y0) / size + dy)])
        .collect()
}

/// When the ride started, ms since 1970: its first timed point; none for a file without times.
pub fn started_at(points: &[TrackPoint]) -> Option<f64> {
    points.iter().find_map(|p| p.time).map(|t| t * 1000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_the_texts_hash() {
        // The first 16 bytes of SHA-256("abc").
        assert_eq!(file_id("abc"), "ba7816bf8f01cfea414140de5dae2223");
    }

    #[test]
    fn one_point_sits_in_the_middle() {
        let point = TrackPoint { lat: 49.2, lon: 19.98, ele: None, time: None };
        assert_eq!(outline(&[point]), vec![[0.5, 0.5]]);
        assert!(outline(&[]).is_empty());
    }
}
