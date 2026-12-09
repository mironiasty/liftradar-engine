//! The solid models: lifts, trees, houses, the fantasy countryside, and the figures with their
//! skeletons and poses. Each is built in code from solid shapes (shapes.rs) into triangles,
//! MESH_FLOATS floats a vertex, its color an index into look::model_palette. Model units are pixels
//! of the wide view, like every cartoon size; the engines scale them to the day.
//!
//! Every model has a name (MESHES, FIGURES), the same in the web app and the fixtures
//! (shared/fixtures/models).

mod cyclist;
mod fantasy;
mod horse;
mod lift;
mod parts;
mod real_figures;
mod realistic;
mod realistic_lift;
mod rig;
mod runner;
mod scenery;
mod shapes;
mod skier;
mod snowboarder;

pub use lift::{SEAT_X, SEAT_Y};
pub use realistic_lift::carrier_reach;
pub use rig::{Figure, FigurePose, M4};
pub use scenery::PROP_SIZE;
pub use shapes::{MESH_FLOATS, Mesh, slot};

use crate::math::Vec3;
use parts::{FANTASY, MODERN};

/// Every model that stands still or moves whole, by name.
pub const MESHES: [&str; 102] = [
    "chair",
    "riddenChair",
    "gondola",
    "riddenGondola",
    "tBar",
    "riddenTBar",
    "pylon",
    "gondolaPylon",
    "tBarPylon",
    "station",
    "middleStation",
    "pine",
    "snowyPine",
    "house",
    "houseOrange",
    "houseBrown",
    "ropeChair",
    "riddenRopeChair",
    "ropeCabin",
    "riddenRopeCabin",
    "ropeTBar",
    "riddenRopeTBar",
    "ropeTower",
    "stonePier",
    "ropePost",
    "ropeStation",
    "ropeMiddleStation",
    "fir",
    "snowyFir",
    "cottage",
    "cottageMoss",
    "cottageDark",
    "watchtower",
    "keep",
    "windmill",
    "windmillSails",
    "well",
    "shrine",
    "oak",
    "birch",
    "deadTree",
    "standingStones",
    "spruce",
    "snowySpruce",
    "realChair",
    "riddenRealChair",
    "realGondola",
    "riddenRealGondola",
    "realTBar",
    "riddenRealTBar",
    "realPylon",
    "realGondolaPylon",
    "realTBarPylon",
    "realStation",
    "realMiddleStation",
    "realPlatter",
    "riddenRealPlatter",
    "realJBar",
    "riddenRealJBar",
    "realRopePost",
    "realRopeStation",
    "realRopeMiddleStation",
    "riddenRealRopeTow",
    "realCarpet",
    "realCarpetStation",
    "realCarpetMiddleStation",
    "riddenRealCarpet",
    "realChair2",
    "riddenRealChair2",
    "realChair3",
    "riddenRealChair3",
    "realChair4",
    "riddenRealChair4",
    "realChair6",
    "riddenRealChair6",
    "realChair6Bubble",
    "riddenRealChair6Bubble",
    "realChair8",
    "riddenRealChair8",
    "realChair8Bubble",
    "riddenRealChair8Bubble",
    "realGondolaSmall",
    "riddenRealGondolaSmall",
    "realGondolaBig",
    "riddenRealGondolaBig",
    "realGondolaLarge",
    "riddenRealGondolaLarge",
    "realPylonWide",
    "realStationWide",
    "realMiddleStationWide",
    "realTramCabin",
    "realTramTower",
    "realTramStation",
    "realFunicularCar",
    "realTrain",
    "realTrack",
    "realRailStation",
    "realCarpetRib",
    "realCarpetGallery",
    "realLiftExit",
    "realTunnelPortal",
    "statusBall",
];

/// A model by its name in MESHES.
pub fn mesh(name: &str) -> Option<Mesh> {
    Some(match name {
        "chair" => lift::chair(),
        "riddenChair" => lift::ridden_chair(),
        "gondola" => lift::gondola(),
        "riddenGondola" => lift::ridden_gondola(),
        "tBar" => lift::t_bar(),
        "riddenTBar" => lift::ridden_t_bar(),
        "pylon" => lift::pylon(),
        "gondolaPylon" => lift::gondola_pylon(),
        "tBarPylon" => lift::t_bar_pylon(),
        "station" => lift::station(),
        "middleStation" => lift::middle_station(),
        "pine" => scenery::pine(),
        "snowyPine" => scenery::snowy_pine(),
        "house" => scenery::house(scenery::HOUSE_ROOFS[0]),
        "houseOrange" => scenery::house(scenery::HOUSE_ROOFS[1]),
        "houseBrown" => scenery::house(scenery::HOUSE_ROOFS[2]),
        "ropeChair" => fantasy::rope_chair(),
        "riddenRopeChair" => fantasy::ridden_rope_chair(),
        "ropeCabin" => fantasy::rope_cabin(),
        "riddenRopeCabin" => fantasy::ridden_rope_cabin(),
        "ropeTBar" => fantasy::rope_t_bar(),
        "riddenRopeTBar" => fantasy::ridden_rope_t_bar(),
        "ropeTower" => fantasy::rope_tower(),
        "stonePier" => fantasy::stone_pier(),
        "ropePost" => fantasy::rope_post(),
        "ropeStation" => fantasy::rope_station(),
        "ropeMiddleStation" => fantasy::rope_middle_station(),
        "fir" => fantasy::fir(),
        "snowyFir" => fantasy::snowy_fir(),
        "cottage" => fantasy::cottage(fantasy::COTTAGE_ROOFS[0]),
        "cottageMoss" => fantasy::cottage(fantasy::COTTAGE_ROOFS[1]),
        "cottageDark" => fantasy::cottage(fantasy::COTTAGE_ROOFS[2]),
        "watchtower" => fantasy::watchtower(),
        "keep" => fantasy::keep(),
        "windmill" => fantasy::windmill(),
        "windmillSails" => fantasy::windmill_sails(),
        "well" => fantasy::well(),
        "shrine" => fantasy::shrine(),
        "oak" => fantasy::oak(),
        "birch" => fantasy::birch(),
        "deadTree" => fantasy::dead_tree(),
        "standingStones" => fantasy::standing_stones(),
        "spruce" => realistic::spruce(),
        "snowySpruce" => realistic::snowy_spruce(),
        "realChair" => realistic_lift::chair(),
        "riddenRealChair" => realistic_lift::ridden_chair(),
        "realGondola" => realistic_lift::gondola(),
        "riddenRealGondola" => realistic_lift::ridden_gondola(),
        "realTBar" => realistic_lift::t_bar(),
        "riddenRealTBar" => realistic_lift::ridden_t_bar(),
        "realPylon" => realistic_lift::pylon(),
        "realGondolaPylon" => realistic_lift::gondola_pylon(),
        "realTBarPylon" => realistic_lift::t_bar_pylon(),
        "realStation" => realistic_lift::station(),
        "realMiddleStation" => realistic_lift::middle_station(),
        "realPlatter" => realistic_lift::platter(),
        "riddenRealPlatter" => realistic_lift::ridden_platter(),
        "realJBar" => realistic_lift::j_bar(),
        "riddenRealJBar" => realistic_lift::ridden_j_bar(),
        "realRopePost" => realistic_lift::rope_post(),
        "realRopeStation" => realistic_lift::rope_station(),
        "realRopeMiddleStation" => realistic_lift::rope_middle_station(),
        "riddenRealRopeTow" => realistic_lift::ridden_rope_tow(),
        "realCarpet" => realistic_lift::carpet_piece(),
        "realCarpetStation" => realistic_lift::carpet_station(),
        "realCarpetMiddleStation" => realistic_lift::carpet_middle_station(),
        "riddenRealCarpet" => realistic_lift::ridden_carpet(),
        "realChair2" => realistic_lift::chair2(),
        "riddenRealChair2" => realistic_lift::ridden_chair2(),
        "realChair3" => realistic_lift::chair3(),
        "riddenRealChair3" => realistic_lift::ridden_chair3(),
        "realChair4" => realistic_lift::chair4(),
        "riddenRealChair4" => realistic_lift::ridden_chair4(),
        "realChair6" => realistic_lift::chair6(),
        "riddenRealChair6" => realistic_lift::ridden_chair6(),
        "realChair6Bubble" => realistic_lift::chair6_bubble(),
        "riddenRealChair6Bubble" => realistic_lift::ridden_chair6_bubble(),
        "realChair8" => realistic_lift::chair8(),
        "riddenRealChair8" => realistic_lift::ridden_chair8(),
        "realChair8Bubble" => realistic_lift::chair8_bubble(),
        "riddenRealChair8Bubble" => realistic_lift::ridden_chair8_bubble(),
        "realGondolaSmall" => realistic_lift::gondola_small(),
        "riddenRealGondolaSmall" => realistic_lift::ridden_gondola_small(),
        "realGondolaBig" => realistic_lift::gondola_big(),
        "riddenRealGondolaBig" => realistic_lift::ridden_gondola_big(),
        "realGondolaLarge" => realistic_lift::gondola_large(),
        "riddenRealGondolaLarge" => realistic_lift::ridden_gondola_large(),
        "realPylonWide" => realistic_lift::pylon_wide(),
        "realStationWide" => realistic_lift::station_wide(),
        "realMiddleStationWide" => realistic_lift::middle_station_wide(),
        "realTramCabin" => realistic_lift::tram_cabin(),
        "realTramTower" => realistic_lift::tram_tower(),
        "realTramStation" => realistic_lift::tram_station(),
        "realFunicularCar" => realistic_lift::funicular_car(),
        "realTrain" => realistic_lift::train(),
        "realTrack" => realistic_lift::track_piece(),
        "realRailStation" => realistic_lift::rail_station(),
        "realCarpetRib" => realistic_lift::carpet_rib(),
        "realCarpetGallery" => realistic_lift::carpet_gallery(),
        "realLiftExit" => realistic_lift::lift_exit(),
        "realTunnelPortal" => realistic_lift::tunnel_portal(),
        "statusBall" => realistic_lift::status_ball(),
        _ => return None,
    })
}

/// A model by its name in MESHES with less detail, for where it's only a few pixels on screen:
/// the same size, colors and outline, with fewer vertices (shapes.rs, `far`).
pub fn far_mesh(name: &str) -> Option<Mesh> {
    shapes::far(|| mesh(name))
}

/// Where the windmill's sails (`windmillSails`) sit on its tower, which faces +z.
pub const WINDMILL_HUB: Vec3 = fantasy::WINDMILL_HUB;

/// A lift's cable through the points, round in a closed loop: steel, or the fantasy world's rope.
pub fn cable_loop(points: &[Vec3], rope: bool) -> Mesh {
    if rope { fantasy::rope_loop(points) } else { lift::cable_loop(points, "wheel", 0.42) }
}

/// Every posable figure, by name: each sport's, then its fantasy counterpart; then the realistic
/// map's skier and snowboarder.
pub const FIGURES: [&str; 12] = [
    "skier",
    "fantasySkier",
    "snowboarder",
    "fantasySnowboarder",
    "cyclist",
    "mountainBiker",
    "runner",
    "fantasyRunner",
    "horseRider",
    "ponyRider",
    "realSkier",
    "realSnowboarder",
];

/// A figure by its name in FIGURES.
pub fn figure(name: &str) -> Option<Figure> {
    Some(match name {
        "skier" => skier::skier(&MODERN),
        "fantasySkier" => skier::skier(&FANTASY),
        "snowboarder" => snowboarder::snowboarder(&MODERN),
        "fantasySnowboarder" => snowboarder::snowboarder(&FANTASY),
        "cyclist" => cyclist::cyclist(cyclist::ROAD),
        "mountainBiker" => cyclist::cyclist(cyclist::MOUNTAIN),
        "runner" => runner::runner(&MODERN),
        "fantasyRunner" => runner::runner(&FANTASY),
        "horseRider" => horse::rider(horse::HORSE),
        "ponyRider" => horse::rider(horse::PONY),
        "realSkier" => real_figures::skier(),
        "realSnowboarder" => real_figures::snowboarder(),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_every_model() {
        for name in MESHES {
            let built = mesh(name).unwrap_or_else(|| panic!("{name}"));
            assert!(built.count() > 0 && built.count().is_multiple_of(3), "{name}");
        }
        for name in FIGURES {
            let built = figure(name).unwrap_or_else(|| panic!("{name}"));
            assert!(built.height > 10.0, "{name}: {}", built.height);
        }
        assert!(mesh("nothing").is_none() && figure("nothing").is_none());
    }

    #[test]
    fn far_models_have_fewer_vertices() {
        for name in MESHES {
            let (near, far) = (mesh(name).unwrap().count(), far_mesh(name).unwrap().count());
            assert!(far > 0 && far.is_multiple_of(3) && far < near, "{name}: {near} → {far}");
        }
    }
}
