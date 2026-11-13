//! What a day is: its sport, its samples and what is known of them (DayMeta in animation-api.d.ts).

use serde::{Deserialize, Serialize};

/// The sport of a recording.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Activity {
    Ski,
    Board,
    Bike,
    Run,
}

impl Activity {
    pub const ALL: [Activity; 4] = [Activity::Ski, Activity::Board, Activity::Bike, Activity::Run];

    pub fn snowy(self) -> bool {
        matches!(self, Activity::Ski | Activity::Board)
    }

    /// Its name, as serde writes it (the web's Sport).
    pub fn as_str(self) -> &'static str {
        match self {
            Activity::Ski => "ski",
            Activity::Board => "board",
            Activity::Bike => "bike",
            Activity::Run => "run",
        }
    }

    /// The activity by its name, exactly as `as_str` writes it.
    pub fn from_name(name: &str) -> Option<Activity> {
        Activity::ALL.into_iter().find(|a| a.as_str() == name)
    }
}

/// A bike ride or a run: one long run on the street map, with no lifts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DayKind {
    Road,
    Mountain,
    Run,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DayActivity {
    pub offset: usize,
    pub count: usize,
    /// Local time of day of its start, in seconds.
    pub start_tod: f64,
}

/// What the animation needs to know of a day, besides its samples (DayMeta in animation-api.d.ts).
/// Read back from the web app's DayMeta too, which may carry more (the lifts and pistes) than this.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DayMeta {
    /// Local date of the start, YYYY-MM-DD.
    pub date: String,
    /// The local clock's offset from UTC, in seconds.
    pub utc_offset_s: i32,
    /// Mercator 0..1 of local (0, 0).
    pub origin: [f64; 2],
    /// Local units per mercator unit.
    pub unit_m: f64,
    pub sample_s: u32,
    pub samples: usize,
    pub activities: Vec<DayActivity>,
    // Last, as the TypeScript added them, so the JSON reads the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<DayKind>,
    /// True when the file has no elevation: a ski route is then one long run. Left out of the
    /// JSON when false, as the TypeScript leaves it out.
    #[serde(default, skip_serializing_if = "is_false")]
    pub one_run: bool,
    /// The lifts recognised on the map (ski::recognise), when the day has been through it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lifts: Option<Vec<crate::ski::RecognisedLift>>,
    /// The resort's lifts nobody rode (ski::recognise), standing where the map has them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resort_lifts: Option<Vec<crate::ski::ResortLift>>,
    /// The pistes painted on the snow (ski::recognise), when the day has been through it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pistes: Option<Vec<crate::ski::Piste>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Day {
    pub meta: DayMeta,
    /// x, y, km/h, state per sample: read them through `samples::Samples`.
    pub samples: Vec<f32>,
    /// Metres, per sample.
    pub altitude: Vec<f32>,
}

fn is_false(b: &bool) -> bool {
    !b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_activities_as_serde_does() {
        for a in Activity::ALL {
            assert_eq!(serde_json::to_value(a).unwrap(), a.as_str());
            assert_eq!(serde_json::from_value::<Activity>(a.as_str().into()).unwrap(), a);
            assert_eq!(Activity::from_name(a.as_str()), Some(a));
        }
        assert_eq!(Activity::from_name("Ski"), None);
    }
}
