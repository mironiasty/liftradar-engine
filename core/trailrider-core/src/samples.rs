//! A day's samples, one every `sample_s`: four f32s each, x and y in the day's local mercator
//! metres, speed in km/h, and what the rider was doing (web/src/core/prepare.ts). They stay one flat
//! array, as the web app takes them; `Samples` reads and marks it.

/// Floats per sample.
pub const STRIDE: usize = 4;

/// What the rider was doing at a sample.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Moving under their own steam (or standing about).
    Run,
    /// Going up a lift.
    Lift,
    /// A recording gap: the rider is not shown.
    Hidden,
}

impl State {
    /// How the state is stored in the samples (and read by the web app).
    pub const fn code(self) -> f32 {
        match self {
            State::Run => 0.0,
            State::Lift => 1.0,
            State::Hidden => -1.0,
        }
    }

    fn of_code(code: f32) -> State {
        if code == State::Lift.code() {
            State::Lift
        } else if code == State::Hidden.code() {
            State::Hidden
        } else {
            State::Run
        }
    }
}

/// Sample `i` of a flat sample array.
pub trait Samples {
    /// Its position, in the day's local mercator metres.
    fn xy(&self, i: usize) -> [f64; 2];
    fn kmh(&self, i: usize) -> f32;
    fn state(&self, i: usize) -> State;
    fn set_state(&mut self, i: usize, state: State);
}

impl Samples for [f32] {
    fn xy(&self, i: usize) -> [f64; 2] {
        [f64::from(self[i * STRIDE]), f64::from(self[i * STRIDE + 1])]
    }

    fn kmh(&self, i: usize) -> f32 {
        self[i * STRIDE + 2]
    }

    fn state(&self, i: usize) -> State {
        State::of_code(self[i * STRIDE + 3])
    }

    fn set_state(&mut self, i: usize, state: State) {
        self[i * STRIDE + 3] = state.code();
    }
}

/// The unbroken stretches of lift samples within each activity that last at least `min_s`, as the
/// first and last sample of each.
pub(crate) fn lift_stretches(activities: &[crate::DayActivity], samples: &[f32], sample_s: f64, min_s: f64) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for a in activities {
        let end = a.offset + a.count;
        let mut i = a.offset;
        while i < end {
            if samples.state(i) != State::Lift {
                i += 1;
                continue;
            }
            let mut j = i;
            while j + 1 < end && samples.state(j + 1) == State::Lift {
                j += 1;
            }
            if (j - i) as f64 * sample_s >= min_s {
                out.push((i, j));
            }
            i = j + 1;
        }
    }
    out
}
