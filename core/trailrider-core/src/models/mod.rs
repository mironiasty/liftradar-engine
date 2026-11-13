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
pub use rig::{Figure, FigurePose, M4};
pub use scenery::PROP_SIZE;
pub use shapes::{MESH_FLOATS, Mesh, slot};

use crate::math::Vec3;
use parts::{FANTASY, MODERN};

/// Every model that stands still or moves whole, by name.
pub const MESHES: [&str; 55] = [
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
