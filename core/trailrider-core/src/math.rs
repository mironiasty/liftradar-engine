//! Small sums shared across the core, written to give exactly what the TypeScript gives.

/// A place in the scene: x east, y up, z south, in metres.
pub type Vec3 = [f64; 3];

/// JavaScript's Math.round: halves go up, -2.5 to -2.
/// Exact for every f64, where `(x + 0.5).floor()` would round 0.49999999999999994 up.
pub(crate) fn js_round(x: f64) -> f64 {
    let floor = x.floor();
    if x - floor >= 0.5 { floor + 1.0 } else { floor }
}

/// The signed angle from `from` to `to`, the short way round, in radians.
pub(crate) fn shortest_turn(from: f64, to: f64) -> f64 {
    (to - from).sin().atan2((to - from).cos())
}

/// `k` of the way from `a` to `b`.
pub(crate) fn lerp(a: f64, b: f64, k: f64) -> f64 {
    a + (b - a) * k
}

/// A fractional index `f` into `count` values: the value at or before it (`i`), the next one (`j`,
/// the last again at the end), and how far between them (`k`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Between {
    pub i: usize,
    pub j: usize,
    pub k: f64,
}

impl Between {
    pub fn new(f: f64, count: usize) -> Between {
        let i = f.floor() as usize;
        Between { i, j: (i + 1).min(count - 1), k: f - i as f64 }
    }

    /// The same, with `f` held within the values first.
    pub fn clamped(f: f64, count: usize) -> Between {
        Between::new(f.max(0.0).min((count - 1) as f64), count)
    }

    /// The value there, between its neighbours in `values`.
    pub fn of(&self, values: &[f64]) -> f64 {
        lerp(values[self.i], values[self.j], self.k)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_halves_up_as_javascript_does() {
        assert_eq!(js_round(2.5), 3.0);
        assert_eq!(js_round(-2.5), -2.0);
        assert_eq!(js_round(-0.4) as i64, 0);
    }
}
