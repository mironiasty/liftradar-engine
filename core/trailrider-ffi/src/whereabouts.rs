//! The lift being ridden or the piste being skied, for the chip over the video, held so a moment's
//! crossing of another piste doesn't flicker it: the same as web/src/preview/where.ts. The phones
//! name it in their own language (a lift without a name by its kind, a piste by its colour).

use trailrider_core::ski::{Recognition, SkiData};

/// A lift or a piste the day was on, as its signs have it.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Whereabout {
    /// A lift; else a piste.
    pub lift: bool,
    /// Its number on the signs.
    pub reference: Option<String>,
    pub name: Option<String>,
    /// A lift's kind, as OpenSkiData has it (`chair_lift`, `gondola`, `t-bar`…).
    pub kind: Option<String>,
    /// A piste's colour: `green`, `blue`, `red`, `black` or `orange`.
    pub colour: Option<String>,
}

/// Each lift and piste the day was on, once, and which one each sample is on (-1: neither).
#[derive(Debug, Clone, Default)]
pub struct Whereabouts {
    pub list: Vec<Whereabout>,
    pub at: Vec<i32>,
}

impl Whereabouts {
    /// From a ski day's recognition and the data it was recognised on (whereAt in where.ts): a ride
    /// on a lift first, else a descent's stretch on a piste of a colour.
    pub fn of(found: &Recognition, data: &SkiData) -> Whereabouts {
        let mut out = Whereabouts::default();
        if let Some(descents) = &found.descents {
            out.at = vec![-1; descents.stretch_at.len()];
            for (sample, &k) in descents.stretch_at.iter().enumerate() {
                let Some(stretch) = usize::try_from(k).ok().and_then(|k| descents.stretches.get(k)) else { continue };
                let Some(colour) = stretch.colour else { continue };
                let run = stretch.run.and_then(|r| data.runs.get(r));
                let piste = Whereabout {
                    lift: false,
                    reference: run.and_then(|r| r.reference.clone()),
                    name: run.and_then(|r| r.name.clone()),
                    kind: None,
                    colour: Some(colour.as_str().to_owned()),
                };
                out.at[sample] = out.index(piste);
            }
        }
        for ride in &found.rides {
            let Some(lift) = data.lifts.get(ride.lift) else { continue };
            let k = out.index(Whereabout {
                lift: true,
                reference: lift.reference.clone(),
                name: lift.name.clone(),
                kind: lift.kind.clone(),
                colour: None,
            });
            if out.at.len() <= ride.to {
                out.at.resize(ride.to + 1, -1);
            }
            out.at[ride.from..=ride.to].fill(k);
        }
        out
    }

    /// Its place in the list, the same lift or piste always the same one.
    fn index(&mut self, w: Whereabout) -> i32 {
        let k = self.list.iter().position(|x| *x == w).unwrap_or_else(|| {
            self.list.push(w);
            self.list.len() - 1
        });
        k as i32
    }

    fn is_lift(&self, k: i32) -> bool {
        usize::try_from(k).ok().and_then(|k| self.list.get(k)).is_some_and(|w| w.lift)
    }
}

/// While playing, another piste shows once you've been on it this long.
const HOLD_MS: f64 = 800.0;
/// Samples: a bigger step between frames is a seek, which shows at once.
const JUMP: i64 = 150;

/// What the chip shows, and a change waiting to last HOLD_MS.
#[derive(Debug, Clone)]
pub struct Hold {
    shown: i32,
    waiting: i32,
    since: f64,
    sample: i64,
}

impl Default for Hold {
    fn default() -> Self {
        Hold { shown: -1, waiting: -1, since: 0.0, sample: -1 }
    }
}

impl Hold {
    /// What the chip shows at a frame (heldWhere in where.ts): getting on or off a lift shows at
    /// once, however short the ride; another piste once it has lasted HOLD_MS of the animation
    /// (`ms`); paused, or after a seek, at once. -1: nothing.
    pub fn at(&mut self, places: &Whereabouts, sample: usize, playing: bool, ms: f64) -> i32 {
        let now = places.at.get(sample).copied().unwrap_or(-1);
        let sample = sample as i64;
        let jumped = self.sample < 0 || (sample - self.sample).abs() > JUMP;
        if now == self.shown {
            self.waiting = now;
        } else if !playing || jumped || places.is_lift(now) || places.is_lift(self.shown) {
            self.shown = now;
            self.waiting = now;
        } else if now != self.waiting {
            self.waiting = now;
            self.since = ms;
        } else if ms - self.since >= HOLD_MS {
            self.shown = now;
        }
        self.sample = sample;
        self.shown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piste(colour: &str) -> Whereabout {
        Whereabout { lift: false, reference: None, name: None, kind: None, colour: Some(colour.to_owned()) }
    }

    fn places() -> Whereabouts {
        let lift = Whereabout { lift: true, reference: Some("4".into()), name: None, kind: Some("gondola".into()), colour: None };
        // 0–9 blue, 10–11 red (a crossing), 12–19 blue, 20–21 the lift, 22–299 red.
        let mut at = vec![0; 10];
        at.extend([1, 1]);
        at.extend(vec![0; 8]);
        at.extend([2, 2]);
        at.extend(vec![1; 278]);
        Whereabouts { list: vec![piste("blue"), piste("red"), lift], at }
    }

    #[test]
    fn a_moment_on_another_piste_leaves_the_chip_as_it_was() {
        let places = places();
        let mut hold = Hold::default();
        assert_eq!(hold.at(&places, 0, true, 0.0), 0);
        assert_eq!(hold.at(&places, 10, true, 100.0), 0);
        assert_eq!(hold.at(&places, 11, true, 500.0), 0);
        assert_eq!(hold.at(&places, 12, true, 600.0), 0);
    }

    #[test]
    fn another_piste_shows_once_it_lasts_and_a_lift_at_once() {
        let places = places();
        let mut hold = Hold::default();
        hold.at(&places, 19, true, 0.0);
        assert_eq!(hold.at(&places, 20, true, 10.0), 2, "on the lift at once");
        assert_eq!(hold.at(&places, 22, true, 20.0), 1, "off the lift at once");
        let mut hold = Hold::default();
        hold.at(&places, 9, true, 0.0);
        assert_eq!(hold.at(&places, 10, true, 100.0), 0);
        assert_eq!(hold.at(&places, 11, true, 950.0), 1, "red once it has lasted 800 ms");
    }

    #[test]
    fn paused_or_after_a_seek_it_shows_at_once() {
        let places = places();
        let mut hold = Hold::default();
        hold.at(&places, 9, true, 0.0);
        assert_eq!(hold.at(&places, 10, false, 1.0), 1, "paused");
        let mut hold = Hold::default();
        hold.at(&places, 0, true, 0.0);
        assert_eq!(hold.at(&places, 250, true, 1.0), 1, "a jump past JUMP samples is a seek");
        assert_eq!(hold.at(&places, 1000, true, 2.0), -1, "past the end, nothing");
    }
}
