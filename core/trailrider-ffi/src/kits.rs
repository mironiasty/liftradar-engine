//! Which models each world builds its lifts, trees, houses and figures from: the same mapping as
//! web/src/animation/meshes.ts (LIFT_KITS, CARTOON_PROPS, FANTASY_PROPS, REALISTIC_PROPS) and
//! models.ts (FANTASY_FIGURE, REAL_FIGURE). The realistic world has its own trees, lifts, skier and
//! snowboarder; its houses are the cartoon ones (docs/realistic-plan.md).

use crate::scene::World;
use trailrider_core::ski::LiftKind;
use trailrider_core::{Activity, DayKind};

/// The models a lift is built from.
#[derive(Clone, Copy)]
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
const REAL_CHAIR: LiftKit = LiftKit {
    pylon: "realPylon",
    station: "realStation",
    middle_station: "realMiddleStation",
    chair: "realChair",
    ridden_chair: "riddenRealChair",
};
const REAL_GONDOLA: LiftKit = LiftKit { pylon: "realGondolaPylon", chair: "realGondola", ridden_chair: "riddenRealGondola", ..REAL_CHAIR };
const REAL_T_BAR: LiftKit = LiftKit { pylon: "realTBarPylon", chair: "realTBar", ridden_chair: "riddenRealTBar", ..REAL_CHAIR };
const REAL_PLATTER: LiftKit = LiftKit { chair: "realPlatter", ridden_chair: "riddenRealPlatter", ..REAL_T_BAR };
const REAL_J_BAR: LiftKit = LiftKit { chair: "realJBar", ridden_chair: "riddenRealJBar", ..REAL_T_BAR };
// A rope tow carries no chairs, only you: its `chair` is never drawn. A magic carpet's are the ribs on its belt.
const REAL_ROPE_TOW: LiftKit = LiftKit {
    pylon: "realRopePost",
    station: "realRopeStation",
    middle_station: "realRopeMiddleStation",
    chair: "realTBar",
    ridden_chair: "riddenRealRopeTow",
};
const REAL_CARPET: LiftKit = LiftKit {
    pylon: "realCarpet",
    station: "realCarpetStation",
    middle_station: "realCarpetMiddleStation",
    chair: "realCarpetRib",
    ridden_chair: "riddenRealCarpet",
};

// A tramway's and a funicular's cars carry you unseen: their ridden car is the empty one.
const REAL_TRAM: LiftKit = LiftKit {
    pylon: "realTramTower",
    station: "realTramStation",
    middle_station: "realTramStation",
    chair: "realTramCabin",
    ridden_chair: "realTramCabin",
};
const REAL_FUNICULAR: LiftKit = LiftKit {
    pylon: "realTrack",
    station: "realRailStation",
    middle_station: "realRailStation",
    chair: "realFunicularCar",
    ridden_chair: "realFunicularCar",
};

/// Each kind of lift in a world, the one a counterpart of the other. The cartoon and fantasy worlds
/// draw only the first three kinds (Lifts::build turns the others into them): the rest are T-bars there too.
/// A tramway's and a funicular's cars carry you unseen, so their ridden car is the empty one.
pub fn lift_kit(kind: LiftKind, world: World) -> &'static LiftKit {
    match (kind, world) {
        (LiftKind::Chair, World::Cartoon) => &STEEL,
        (LiftKind::Gondola, World::Cartoon) => &GONDOLA,
        (LiftKind::Tbar, World::Cartoon) => &T_BAR,
        (LiftKind::Chair, World::Fantasy) => &ROPE_CHAIR,
        (LiftKind::Gondola, World::Fantasy) => &ROPE_GONDOLA,
        (LiftKind::Tbar, World::Fantasy) => &ROPE_T_BAR,
        (LiftKind::Chair, World::Realistic) => &REAL_CHAIR,
        (LiftKind::Gondola, World::Realistic) => &REAL_GONDOLA,
        (LiftKind::Tbar, World::Realistic) => &REAL_T_BAR,
        (LiftKind::Platter, World::Realistic) => &REAL_PLATTER,
        (LiftKind::Jbar, World::Realistic) => &REAL_J_BAR,
        (LiftKind::Ropetow, World::Realistic) => &REAL_ROPE_TOW,
        (LiftKind::Carpet, World::Realistic) => &REAL_CARPET,
        (LiftKind::Tram, World::Realistic) => &REAL_TRAM,
        (LiftKind::Funicular, World::Realistic) => &REAL_FUNICULAR,
        (_, World::Cartoon) => &T_BAR,
        (_, World::Fantasy) => &ROPE_T_BAR,
    }
}

/// A lift's models as its variant has them (lift_scene::variant_of): on the realistic map, chairs by
/// their seats and bubble, gondolas by their cabin, and wider pylons and stations for six- and
/// eight-seat chairs and a mixed lift. Elsewhere, and for variant 0, its kind's (lift_kit).
pub fn lift_look(kind: LiftKind, variant: u8, world: World) -> LiftKit {
    let kit = *lift_kit(kind, world);
    if world != World::Realistic {
        return kit;
    }
    let wide = LiftKit { pylon: "realPylonWide", station: "realStationWide", middle_station: "realMiddleStationWide", ..kit };
    let carriers = |chair: &'static str, ridden_chair: &'static str| LiftKit { chair, ridden_chair, ..kit };
    let wide_carriers = |chair: &'static str, ridden_chair: &'static str| LiftKit { chair, ridden_chair, ..wide };
    match (kind, variant) {
        (LiftKind::Chair, 1) => carriers("realChair2", "riddenRealChair2"),
        (LiftKind::Chair, 2) => carriers("realChair3", "riddenRealChair3"),
        (LiftKind::Chair, 3) => carriers("realChair4", "riddenRealChair4"),
        (LiftKind::Chair, 4) => wide_carriers("realChair6", "riddenRealChair6"),
        (LiftKind::Chair, 5) => wide_carriers("realChair6Bubble", "riddenRealChair6Bubble"),
        (LiftKind::Chair, 6) => wide_carriers("realChair8", "riddenRealChair8"),
        (LiftKind::Chair, 7) => wide_carriers("realChair8Bubble", "riddenRealChair8Bubble"),
        (LiftKind::Gondola, 1) => carriers("realGondolaSmall", "riddenRealGondolaSmall"),
        (LiftKind::Gondola, 2) => carriers("realGondolaBig", "riddenRealGondolaBig"),
        (LiftKind::Gondola, 3) => carriers("realGondolaLarge", "riddenRealGondolaLarge"),
        (LiftKind::Gondola, 4) => wide,
        (LiftKind::Funicular, 1) => carriers("realTrain", "realTrain"),
        (LiftKind::Carpet, 1) => LiftKit { pylon: "realCarpetGallery", ..kit },
        _ => kit,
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
const REALISTIC_PROPS: PropKit = PropKit { snowy_tree: "snowySpruce", tree: "spruce", ..CARTOON_PROPS };

pub fn prop_kit(world: World) -> &'static PropKit {
    match world {
        World::Cartoon => &CARTOON_PROPS,
        World::Fantasy => &FANTASY_PROPS,
        World::Realistic => &REALISTIC_PROPS,
    }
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
pub fn figure_for(activity: Activity, kind: Option<DayKind>, world: World) -> &'static str {
    let cartoon = match activity {
        Activity::Board => "snowboarder",
        Activity::Bike if kind == Some(DayKind::Mountain) => "mountainBiker",
        Activity::Bike => "cyclist",
        Activity::Run => "runner",
        Activity::Ski => "skier",
    };
    match (world, cartoon) {
        (World::Cartoon, _) => return cartoon,
        (World::Realistic, "skier") => return "realSkier",
        (World::Realistic, "snowboarder") => return "realSnowboarder",
        (World::Realistic, _) => return cartoon,
        (World::Fantasy, _) => {}
    }
    match cartoon {
        "snowboarder" => "fantasySnowboarder",
        "runner" => "fantasyRunner",
        "cyclist" => "horseRider",
        "mountainBiker" => "ponyRider",
        _ => "fantasySkier",
    }
}
