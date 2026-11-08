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
    pub fn snowy(self) -> bool {
        matches!(self, Activity::Ski | Activity::Board)
    }
}
