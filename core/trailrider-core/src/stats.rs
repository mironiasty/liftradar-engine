//! What the screens say of a prepared day besides the file's own numbers (gpx.rs): the top speed on
//! the route sheet, and the elevation profile the playhead runs along (docs/redesign-plan.md, step
//! 4). The metres on each piste colour come from ski::recognise (`Descents::metres`).

use crate::samples::{STRIDE, Samples, State};
use serde::Serialize;

/// Samples a speed must hold, in a row, to count as the top speed: a single sample's GPS jump
/// doesn't.
pub const TOP_SPEED_SAMPLES: usize = 3;

/// The most points a profile has: enough for a phone-wide or page-wide scrubber, few enough to
/// draw every frame.
pub const PROFILE_POINTS: usize = 200;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RideStats {
    /// The fastest the rider went on a run, km/h, held for `TOP_SPEED_SAMPLES` samples. None when
    /// the file has no timestamps (its speeds are made up) or the day has no run that long.
    pub max_kmh: Option<f64>,
    /// The day's height in metres, averaged into at most `PROFILE_POINTS` equal stretches of the
    /// day's time, from the first sample to the last: the playhead's x is the day's time.
    pub profile: Vec<f32>,
}

/// The stats of a prepared day (`Day::samples` and `Day::altitude`). `timed`: whether the file had
/// timestamps (`GpxTrack::duration_s`).
pub fn ride_stats(samples: &[f32], altitude: &[f32], timed: bool) -> RideStats {
    RideStats { max_kmh: if timed { top_speed(samples) } else { None }, profile: profile(altitude, PROFILE_POINTS) }
}

/// The highest speed held for `TOP_SPEED_SAMPLES` run samples in a row: the best of each window's
/// slowest sample.
fn top_speed(samples: &[f32]) -> Option<f64> {
    let n = samples.len() / STRIDE;
    let mut best: Option<f32> = None;
    let mut run = 0usize;
    for i in 0..n {
        if samples.state(i) == State::Run {
            run += 1;
        } else {
            run = 0;
        }
        if run >= TOP_SPEED_SAMPLES {
            let held = (i + 1 - TOP_SPEED_SAMPLES..=i).map(|j| samples.kmh(j)).fold(f32::INFINITY, f32::min);
            best = Some(best.map_or(held, |b| b.max(held)));
        }
    }
    best.map(f64::from)
}

/// `altitude` averaged into `points` equal stretches (all of it when it has fewer).
fn profile(altitude: &[f32], points: usize) -> Vec<f32> {
    let n = altitude.len();
    if n <= points {
        return altitude.to_vec();
    }
    (0..points)
        .map(|k| {
            let (from, to) = (k * n / points, (k + 1) * n / points);
            let sum: f64 = altitude[from..to].iter().map(|&a| f64::from(a)).sum();
            (sum / (to - from) as f64) as f32
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn samples(kmh_state: &[(f32, State)]) -> Vec<f32> {
        kmh_state.iter().flat_map(|&(kmh, s)| [0.0, 0.0, kmh, s.code()]).collect()
    }

    #[test]
    fn top_speed_ignores_a_one_sample_spike_and_the_lifts() {
        use State::{Lift, Run};
        let s = samples(&[(20.0, Run), (95.0, Run), (22.0, Run), (21.0, Run), (40.0, Lift), (41.0, Lift), (42.0, Lift)]);
        // Windows of three runs: (20, 95, 22) holds 20, (95, 22, 21) holds 21.
        assert_eq!(top_speed(&s), Some(21.0));
    }

    #[test]
    fn top_speed_needs_three_runs_in_a_row() {
        use State::{Hidden, Run};
        assert_eq!(top_speed(&samples(&[(30.0, Run), (30.0, Run), (0.0, Hidden), (30.0, Run)])), None);
    }

    #[test]
    fn profile_averages_equal_stretches() {
        let alt: Vec<f32> = (0..10).map(|i| i as f32).collect();
        assert_eq!(profile(&alt, 5), vec![0.5, 2.5, 4.5, 6.5, 8.5]);
        assert_eq!(profile(&alt[..3], 5), vec![0.0, 1.0, 2.0]);
        // Uneven: 10 into 3 is stretches of 3, 3 and 4.
        assert_eq!(profile(&alt, 3), vec![1.0, 4.0, 7.5]);
    }
}
