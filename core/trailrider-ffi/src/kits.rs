//! Which models each world builds its lifts, trees, houses and figures from: the same mapping as
//! web/src/animation/meshes.ts (LIFT_KITS, CARTOON_PROPS, FANTASY_PROPS) and models.ts
//! (FANTASY_FIGURE).

use trailrider_core::ski::LiftKind;
use trailrider_core::{Activity, DayKind};

/// The models a lift is built from.
pub struct LiftKit {
    pub pylon: &'static str,
    pub station: &'static str,
    pub middle_station: &'static str,
    pub chair: &'static str,
    pub ridden_chair: &'static str,
}

const STEEL: LiftKit =
    LiftKit { pylon: "pylon", station: "station", middle_station: "middleStation", chair: "chair", ridden_chair: "riddenChair" };
const GONDOLA: LiftKit = LiftKit { pylon: "gondolaPylon", chair: "gondola", ridden_chair: "riddenGondola", ..STEEL };
const T_BAR: LiftKit = LiftKit { pylon: "tBarPylon", chair: "tBar", ridden_chair: "riddenTBar", ..STEEL };
const ROPE_CHAIR: LiftKit = LiftKit {
    pylon: "ropeTower",
    station: "ropeStation",
    middle_station: "ropeMiddleStation",
    chair: "ropeChair",
    ridden_chair: "riddenRopeChair",
};
const ROPE_GONDOLA: LiftKit = LiftKit { pylon: "stonePier", chair: "ropeCabin", ridden_chair: "riddenRopeCabin", ..ROPE_CHAIR };
const ROPE_T_BAR: LiftKit = LiftKit { pylon: "ropePost", chair: "ropeTBar", ridden_chair: "riddenRopeTBar", ..ROPE_CHAIR };

/// Each kind of lift in a world, the one a counterpart of the other.
pub fn lift_kit(kind: LiftKind, fantasy: bool) -> &'static LiftKit {
    match (kind, fantasy) {
        (LiftKind::Chair, false) => &STEEL,
        (LiftKind::Gondola, false) => &GONDOLA,
        (LiftKind::Tbar, false) => &T_BAR,
        (LiftKind::Chair, true) => &ROPE_CHAIR,
        (LiftKind::Gondola, true) => &ROPE_GONDOLA,
        (LiftKind::Tbar, true) => &ROPE_T_BAR,
    }
}

/// A world's trees and houses: a tree with snow and one without, and a house for each roof.
pub struct PropKit {
    pub snowy_tree: &'static str,
    pub tree: &'static str,
    pub houses: [&'static str; 3],
}

const CARTOON_PROPS: PropKit = PropKit { snowy_tree: "snowyPine", tree: "pine", houses: ["house", "houseOrange", "houseBrown"] };
const FANTASY_PROPS: PropKit = PropKit { snowy_tree: "snowyFir", tree: "fir", houses: ["cottage", "cottageMoss", "cottageDark"] };

pub fn prop_kit(fantasy: bool) -> &'static PropKit {
    if fantasy { &FANTASY_PROPS } else { &CARTOON_PROPS }
}

/// Which of a kit's houses a house's shade gives it.
pub fn roof_of(shade: f64) -> usize {
    if shade < 0.4 {
        0
    } else if shade < 0.75 {
        1
    } else {
        2
    }
}

/// The figure for a sport (and for a bike ride the kind of bike), in its world.
pub fn figure_for(activity: Activity, kind: Option<DayKind>, fantasy: bool) -> &'static str {
    let cartoon = match activity {
        Activity::Board => "snowboarder",
        Activity::Bike if kind == Some(DayKind::Mountain) => "mountainBiker",
        Activity::Bike => "cyclist",
        Activity::Run => "runner",
        Activity::Ski => "skier",
    };
    if !fantasy {
        return cartoon;
    }
    match cartoon {
        "snowboarder" => "fantasySnowboarder",
        "runner" => "fantasyRunner",
        "cyclist" => "horseRider",
        "mountainBiker" => "ponyRider",
        _ => "fantasySkier",
    }
}
