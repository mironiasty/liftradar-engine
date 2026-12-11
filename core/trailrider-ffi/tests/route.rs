//! The way to a lift, through the phones' scene, on real resorts' tiles (shared/fixtures/inputs/ski:
//! Hintertux and Kasprowy), their land flat.

use trailrider_ffi::{LegKind, ResortLoader, RouteFrom, RouteHardest, RouteKind, RouteLift, RouteOptions, RouteProblem, Scene, World};

/// A file of the kept ski tiles, by its URL.
fn served_ski(url: &str) -> String {
    let path = url.split("/ski/v1/").nth(1).expect("a ski tile URL").split('?').next().unwrap();
    std::fs::read_to_string(format!("../../shared/fixtures/inputs/ski/{path}")).unwrap_or_default()
}

/// A Terrarium tile of land at sea level.
fn flat_tile() -> Vec<u8> {
    [128u8, 0, 0, 255].repeat(256 * 256)
}

/// The floats in bytes the core hands over.
fn floats(bytes: &[u8]) -> Vec<f32> {
    bytes.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect()
}

/// A resort's scene, the resorts `closed` closed (all their lifts).
fn resort(lr: &str, closed: &[&str]) -> std::sync::Arc<Scene> {
    let resorts = served_ski("https://tiles.liftradar.eu/ski/v1/resorts.geojson");
    let loader = ResortLoader::new(resorts, lr.to_owned()).expect("in the kept resorts.geojson");
    let meta: serde_json::Value = serde_json::from_str(&served_ski("https://tiles.liftradar.eu/ski/v1/meta.json")).unwrap();
    let tiles: Vec<String> = loader.ski_tile_urls("b".to_owned()).iter().map(|url| served_ski(url)).collect();
    loader.prepare(meta["attribution"].as_str().unwrap().to_owned(), tiles).expect("its tiles");
    loader.provide_status(Vec::new(), closed.iter().map(|&c| c.to_owned()).collect()).expect("prepared");
    while let Ok(wanted) = loader.height_tiles()
        && !wanted.is_empty()
    {
        for tile in wanted {
            loader.provide_height(tile.zoom, tile.x, tile.y, flat_tile());
        }
    }
    loader.scene(World::Realistic, "2026-01-15".to_owned(), 3600).expect("builds")
}

const ANY: RouteOptions = RouteOptions { hardest: RouteHardest::Black, avoid_closed: false };

fn named<'a>(lifts: &'a [RouteLift], name: &str) -> &'a RouteLift {
    lifts.iter().find(|l| l.name.as_deref() == Some(name)).unwrap_or_else(|| panic!("{name} in {lifts:?}"))
}

#[test]
fn every_hintertux_lift_has_a_way_to_every_other() {
    let scene = resort("at/hintertux", &[]);
    let lifts = scene.route_lifts();
    assert!(lifts.len() > 15, "{}", lifts.len());
    for a in &lifts {
        for b in lifts.iter().filter(|b| b.index != a.index) {
            let answer = scene.route(RouteFrom::Lift { index: a.index }, b.index, ANY);
            assert!(answer.problem.is_none() && !answer.routes.is_empty(), "{:?} to {:?}: {:?}", a.name, b.name, answer.problem);
            let quickest = &answer.routes[0];
            assert_eq!(quickest.kind, RouteKind::Quickest);
            let mut kinds: Vec<RouteKind> = answer.routes.iter().map(|r| r.kind).collect();
            kinds.dedup();
            assert_eq!(kinds.len(), answer.routes.len(), "each kind once");
            assert!(quickest.time_s > 0.0 && quickest.legs.iter().all(|l| l.time_s >= 0.0 && l.length_m >= 0.0));
            let total: f64 = quickest.legs.iter().map(|l| l.time_s).sum();
            assert!((total - quickest.time_s).abs() < 1e-6);
            assert!(answer.routes.iter().all(|r| r.time_s >= quickest.time_s - 1e-6), "the quickest is quickest");
        }
    }
}

#[test]
fn down_from_the_glacier_the_way_the_pistes_go() {
    let scene = resort("at/hintertux", &[]);
    let lifts = scene.route_lifts();
    let (olperer, bus3) = (named(&lifts, "Olperer 2"), named(&lifts, "Gletscherbus 3"));
    let answer = scene.route(RouteFrom::Lift { index: olperer.index }, bus3.index, ANY);
    let quickest = &answer.routes[0];
    assert!(quickest.legs.iter().all(|l| l.kind != LegKind::Lift), "skied down, no lift: {:?}", quickest.legs);
    assert!(quickest.piste_m > 1000.0 && quickest.lifts == 0);
    assert_eq!(quickest.hardest.as_deref(), Some("red"));
    // The easiest way down keeps to the blue pistes.
    let easiest = answer.routes.iter().find(|r| r.kind == RouteKind::Easiest).expect("an easier way");
    assert_eq!(easiest.hardest.as_deref(), Some("blue"));
    assert!(easiest.time_s > quickest.time_s);
    // Asked for blue at most, every way keeps to it.
    let blue = scene.route(RouteFrom::Lift { index: olperer.index }, bus3.index, RouteOptions { hardest: RouteHardest::Blue, ..ANY });
    assert!(!blue.routes.is_empty());
    for route in &blue.routes {
        assert!(route.legs.iter().filter_map(|l| l.colour.as_deref()).all(|c| c == "blue" || c == "green"), "{route:?}");
    }
}

#[test]
fn up_from_the_valley_on_the_lifts() {
    let scene = resort("at/hintertux", &[]);
    let lifts = scene.route_lifts();
    let (baby, olperer) = (named(&lifts, "Babylift Hintertux"), named(&lifts, "Olperer 2"));
    let answer = scene.route(RouteFrom::Lift { index: baby.index }, olperer.index, ANY);
    let quickest = &answer.routes[0];
    assert!(quickest.lifts >= 3, "the Gletscherbus up: {:?}", quickest.legs);
    let ridden: Vec<&str> = quickest.legs.iter().filter(|l| l.kind == LegKind::Lift).filter_map(|l| l.name.as_deref()).collect();
    assert!(ridden.iter().any(|n| n.starts_with("Gletscherbus")), "{ridden:?}");
    assert!(quickest.legs.iter().filter(|l| l.kind == LegKind::Lift).all(|l| !l.down), "all ridden up");
}

#[test]
fn a_closed_resorts_lifts_are_left_out_when_asked() {
    let scene = resort("at/hintertux", &["at/hintertux"]);
    let lifts = scene.route_lifts();
    assert!(lifts.iter().all(|l| l.open == Some(false)), "every lift closed");
    let (olperer, bus3, baby) = (named(&lifts, "Olperer 2"), named(&lifts, "Gletscherbus 3"), named(&lifts, "Babylift Hintertux"));
    let avoid = RouteOptions { avoid_closed: true, ..ANY };
    // Down from the glacier on skis: there's a way without lifts.
    let down = scene.route(RouteFrom::Lift { index: olperer.index }, bus3.index, avoid);
    assert!(!down.routes.is_empty() && down.routes.iter().all(|r| r.lifts == 0), "{down:?}");
    // Up to it from the valley: none, unless closed lifts may be taken.
    let up = scene.route(RouteFrom::Lift { index: baby.index }, olperer.index, avoid);
    assert_eq!(up.problem, Some(RouteProblem::NoWay));
    assert!(up.routes.is_empty());
    let anyway = scene.route(RouteFrom::Lift { index: baby.index }, olperer.index, ANY);
    let lift = anyway.routes[0].legs.iter().find(|l| l.kind == LegKind::Lift).expect("a lift");
    assert_eq!(lift.open, Some(false), "its step says it's closed");
}

/// A point of a Hintertux piste, in degrees: the middle of the first easy one in the kept tiles.
fn on_a_hintertux_piste() -> (f64, f64) {
    let tile: serde_json::Value = serde_json::from_str(&served_ski("https://tiles.liftradar.eu/ski/v1/10/545/359.json")).unwrap();
    let run = tile["runs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["lr"] == "at/hintertux" && r["difficulty"] == "easy" && r["c"].as_array().is_some_and(|c| c.len() > 4))
        .expect("an easy piste");
    let c = run["c"].as_array().unwrap();
    let mid = &c[c.len() / 2];
    (mid[1].as_f64().unwrap(), mid[0].as_f64().unwrap())
}

#[test]
fn from_where_the_phone_is() {
    let scene = resort("at/hintertux", &[]);
    let lifts = scene.route_lifts();
    let target = named(&lifts, "8er Sommerberg");
    let (lat, lon) = on_a_hintertux_piste();
    let answer = scene.route(RouteFrom::Position { lat, lon }, target.index, ANY);
    assert!(answer.problem.is_none() && !answer.routes.is_empty(), "{answer:?}");
    assert_eq!(
        scene.route(RouteFrom::Position { lat: 48.21, lon: 16.37 }, target.index, ANY).problem,
        Some(RouteProblem::OffTheLand),
        "Vienna"
    );
    assert_eq!(scene.route(RouteFrom::Lift { index: 999 }, target.index, ANY).problem, Some(RouteProblem::NoSuchLift));
    assert_eq!(scene.route(RouteFrom::Lift { index: 0 }, 999, ANY).problem, Some(RouteProblem::NoSuchLift));
}

#[test]
fn the_way_shown_is_marked_and_framed() {
    let scene = resort("at/hintertux", &[]);
    let lifts = scene.route_lifts();
    let (baby, olperer, bus3) = (named(&lifts, "Babylift Hintertux"), named(&lifts, "Olperer 2"), named(&lifts, "Gletscherbus 3"));
    let before = scene.frame(0.016, 400.0, 800.0);
    assert!(before.route_end.is_none(), "no way, no flag");
    let before = before.marked;
    assert!(!scene.orbit_frame_route(None, 0.0), "nothing shown yet");
    let answer = scene.route(RouteFrom::Lift { index: baby.index }, olperer.index, ANY);
    assert!(answer.routes[0].lifts > 0);
    assert!(scene.picked_cables().is_empty(), "found, not shown");
    scene.show_route(Some(0));
    let shown = scene.frame(0.016, 400.0, 800.0).marked;
    assert_ne!(shown, before, "showing it changes what's marked");
    let cables = floats(&scene.picked_cables());
    assert!(!cables.is_empty() && cables.len().is_multiple_of(8), "its lifts' cables");
    assert!(cables.iter().all(|v| v.is_finite()));

    // The camera glides to see it whole, above the phone's card (its bottom 300 pixels), or one of its
    // legs; the way's end on the picture for its flag.
    let eye = scene.frame(0.016, 400.0, 800.0).eye;
    assert!(scene.orbit_frame_route(None, 300.0));
    for _ in 0..240 {
        scene.frame(0.016, 400.0, 800.0);
    }
    let framed = scene.frame(0.016, 400.0, 800.0);
    assert_ne!(framed.eye, eye);
    let end = framed.route_end.expect("the way's end");
    assert!(end.in_view && end.y < 500.0, "above the card: {end:?}");
    assert!(scene.orbit_frame_route(Some(0), 300.0));
    assert!(!scene.orbit_frame_route(Some(999), 0.0));

    // Down from the glacier: its pistes marked on the land.
    scene.route(RouteFrom::Lift { index: olperer.index }, bus3.index, ANY);
    assert!(scene.picked_piste().is_none() && scene.picked_cables().is_empty(), "a new search unshows the last way");
    scene.show_route(Some(0));
    let mask = scene.picked_piste().expect("its pistes");
    assert_eq!(mask.size, 2048);
    assert!(!mask.shapes.is_empty() && mask.shapes.iter().all(|s| !s.area && s.points.len() >= 4));
    assert!(mask.shapes.iter().flat_map(|s| &s.points).all(|v| (-1.0..=2049.0).contains(v)), "on the land's square");

    // A tap's pick is marked instead while it's there; unpicked, the way is back.
    let taps: Vec<(f64, f64)> = (0..40).flat_map(|i| (0..80).map(move |j| (f64::from(i) * 10.0, f64::from(j) * 10.0))).collect();
    let tap = taps.iter().find(|&&(x, y)| scene.pick(x, y, 400.0, 800.0).is_some()).expect("something to tap");
    scene.pick(tap.0, tap.1, 400.0, 800.0);
    scene.unpick();
    assert!(scene.picked_piste().is_some(), "the way again");
    scene.show_route(None);
    assert!(scene.picked_piste().is_none() && scene.picked_cables().is_empty(), "unshown");
    scene.show_route(Some(9));
    assert!(scene.picked_piste().is_none() && scene.picked_cables().is_empty(), "no such way: nothing shown");
}

#[test]
fn kasprowy_from_goryczkowa_over_to_gasienicowa() {
    let scene = resort("pl/kasprowy-wierch", &[]);
    let lifts = scene.route_lifts();
    let gory = lifts.iter().find(|l| l.name.as_deref().is_some_and(|n| n.contains("Goryczkowa"))).expect("Goryczkowa");
    let gasie = lifts.iter().find(|l| l.name.as_deref().is_some_and(|n| n.contains("Gąsienicowa"))).expect("Gąsienicowa");
    let answer = scene.route(RouteFrom::Lift { index: gory.index }, gasie.index, ANY);
    let quickest = answer.routes.first().expect("a way");
    assert!(quickest.piste_m > 500.0, "{quickest:?}");
}

/// A resort's land on the phones from no finer elevation tiles than its grid keeps: zoom 13 in the Alps (~13 m
/// pixels for a ~20 m grid), a quarter of zoom 14's.
#[test]
fn a_resorts_land_from_the_tiles_its_grid_needs() {
    let resorts = served_ski("https://tiles.liftradar.eu/ski/v1/resorts.geojson");
    let loader = ResortLoader::new(resorts, "at/hintertux".to_owned()).expect("in the kept resorts.geojson");
    let meta: serde_json::Value = serde_json::from_str(&served_ski("https://tiles.liftradar.eu/ski/v1/meta.json")).unwrap();
    let tiles: Vec<String> = loader.ski_tile_urls("b".to_owned()).iter().map(|url| served_ski(url)).collect();
    loader.prepare(meta["attribution"].as_str().unwrap().to_owned(), tiles).expect("its tiles");
    let wanted = loader.height_tiles().expect("prepared");
    assert!(wanted.iter().all(|t| t.zoom == 13), "{:?}", wanted.iter().map(|t| t.zoom).collect::<Vec<_>>());
    assert!((4..=16).contains(&wanted.len()), "{} tiles", wanted.len());
}
