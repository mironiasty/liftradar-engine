//! The phones' path through the core, end to end, without the network: a sample day on flat land.

use trailrider_ffi::{DayLoader, Ground, PaceSetting, World};

/// The floats in bytes the core hands over.
fn floats(bytes: &[u8]) -> Vec<f32> {
    bytes.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect()
}

/// A Terrarium tile of land at sea level: 128, 0, 0 is 0 m.
fn flat_tile() -> Vec<u8> {
    [128u8, 0, 0, 255].repeat(256 * 256)
}

fn scene(file: &str, activity: &str, world: World) -> std::sync::Arc<trailrider_ffi::Scene> {
    scene_with(file, activity, world, false)
}

/// A made-up street map in OpenStreetMap's colors: forest west of the middle, town east of it.
fn street_map(size: u32) -> Vec<u8> {
    let n = size as usize;
    (0..n * n).flat_map(|k| if k % n < n / 2 { [173, 209, 158, 255] } else { [224, 223, 223, 255] }).collect()
}

fn scene_with(file: &str, activity: &str, world: World, with_map: bool) -> std::sync::Arc<trailrider_ffi::Scene> {
    let gpx = std::fs::read(format!("../../shared/samples/{file}")).expect("a sample");
    let loader = DayLoader::new(gpx, file.to_owned(), activity.to_owned(), "Europe/Vienna".to_owned()).expect("reads");
    for _ in 0..4 {
        let wanted = loader.height_tiles().expect("has runs");
        if wanted.is_empty() {
            break;
        }
        for tile in wanted {
            assert!(tile.url.starts_with("https://"), "{}", tile.url);
            loader.provide_height(tile.zoom, tile.x, tile.y, flat_tile());
        }
    }
    assert!(loader.height_tiles().expect("has runs").is_empty(), "wants no more tiles");
    let wanted = loader.street_map();
    assert_eq!(wanted.is_some(), activity == "bike" || activity == "run", "only a ride has a street map");
    if let (Some(wanted), true) = (wanted, with_map) {
        assert!(!wanted.tiles.is_empty());
        assert!(wanted.tiles.iter().all(|t| t.url.starts_with("https://tile.openstreetmap.org/")), "OpenStreetMap's tiles");
        assert!(loader.provide_street_map(vec![0; 4]).is_err(), "a map of the wrong size");
        loader.provide_street_map(street_map(wanted.size)).expect("the map's size");
    }
    loader.scene(world).expect("builds")
}

#[test]
fn a_ski_day_plays_through() {
    let scene = scene("hintertux.gpx", "ski", World::Cartoon);
    assert_eq!(scene.ground(), Ground::Snow);
    let terrain = scene.terrain();
    assert_eq!(floats(&terrain.heights).len(), (terrain.n * terrain.n) as usize);
    assert!(!scene.points().is_empty() && !scene.runs().is_empty());
    assert!(scene.layers().iter().any(|l| l.mesh == "snowyPine"), "pines on the snow");
    for layer in scene.layers() {
        assert!(!scene.mesh(layer.mesh.clone()).is_empty(), "{} is built", layer.mesh);
        assert_eq!(floats(&layer.instances).len() % 8, 0);
    }
    for name in scene.chair_meshes() {
        assert!(!scene.mesh(name.clone()).is_empty(), "{name} is built");
    }
    let figure = scene.figure();
    assert_eq!(figure.name, "skier");
    assert_eq!(floats(&figure.mesh).len() % 16, 0);

    scene.set_pace(PaceSetting::Fixed { seconds: 30.0 });
    let mut last = scene.frame(0.0, 400.0, 300.0);
    assert!((last.total_s - 30.0).abs() < 3.0, "a 30 s replay is about 30 s: {}", last.total_s);
    for _ in 0..300 {
        let frame = scene.frame(1.0 / 30.0, 400.0, 300.0);
        assert!(frame.view_proj.iter().all(|v| v.is_finite()));
        assert_eq!(frame.view_proj.len(), 16);
        assert_eq!(floats(&frame.bones).len(), floats(&frame.figures).len() / 8 * figure.bones as usize * 16);
        assert!(frame.clip_s >= last.clip_s, "time goes on");
        last = frame;
    }
    assert!(last.clip_s > 9.0, "ten seconds in: {}", last.clip_s);
    assert!(!last.figures.is_empty(), "someone is out");
    assert!(last.done_fraction > 0.0);
    scene.seek(0.5);
    let half = scene.frame(0.0, 400.0, 300.0);
    assert!((half.clip_s / half.total_s - 0.5).abs() < 0.01, "seeks halfway");
}

#[test]
fn a_realistic_ski_day_has_spruces_and_its_land_worked_out() {
    let scene = scene("hintertux.gpx", "ski", World::Realistic);
    assert_eq!(scene.world(), World::Realistic);
    let layers = scene.layers();
    assert!(layers.iter().any(|l| l.mesh == "snowySpruce"), "spruces on the snow");
    assert!(!layers.iter().any(|l| l.mesh == "snowyPine"), "no cartoon pines");
    assert!(layers.iter().any(|l| l.mesh.starts_with("real") && l.mesh.ends_with("Pylon")), "the realistic lifts' pylons");
    assert!(scene.chair_meshes().iter().all(|m| m.contains("Real") || m.starts_with("real")), "the realistic lifts' carriers");
    for layer in &layers {
        assert!(!scene.mesh(layer.mesh.clone()).is_empty(), "{} is built", layer.mesh);
    }
    assert_eq!(scene.figure().name, "realSkier", "the realistic skier");
    let n = scene.terrain().n as usize;
    let look = scene.terrain_look().expect("the realistic map's texture");
    assert_eq!(look.len(), n * n * 4);
    assert!(look.as_chunks::<4>().0.iter().any(|t| t[3] > 0), "forest where the spruces stand");
    let frame = scene.frame(0.1, 300.0, 400.0);
    assert_eq!(frame.trail_count, 0, "a ski day has no speed line");
    let tile = trailrider_ffi::detail_tile();
    assert_eq!(tile.rgba.len(), (tile.side * tile.side * 4) as usize);
}

#[test]
fn only_the_realistic_world_works_out_its_land() {
    assert!(scene("hintertux.gpx", "ski", World::Cartoon).terrain_look().is_none());
}

#[test]
fn a_realistic_ride_is_drawn_as_cartoon() {
    let scene = scene("hintertux.gpx", "bike", World::Realistic);
    assert_eq!(scene.world(), World::Cartoon);
    assert!(scene.terrain_look().is_none());
}

#[test]
fn a_fantasy_ride_has_its_own_figure() {
    let scene = scene("hintertux.gpx", "bike", World::Fantasy);
    assert_eq!(scene.ground(), Ground::Street);
    assert!(scene.figure().name.ends_with("Rider"));
    assert!(scene.cables().is_empty());
    let frame = scene.frame(0.1, 300.0, 400.0);
    assert!(frame.trail_count > 0 && frame.groove_half_m == 0.0);
}

#[test]
fn a_ride_stands_on_its_street_map() {
    let bare = scene("kasprowy-zjazd.gpx", "bike", World::Cartoon);
    assert!(bare.street_map().is_none());
    assert!(bare.layers().is_empty(), "nothing stands without the map");

    let scene = scene_with("kasprowy-zjazd.gpx", "bike", World::Cartoon, true);
    let map = scene.street_map().expect("the map");
    assert_eq!(map.rgba.len(), (map.size * map.size * 4) as usize);
    assert!(map.rgba.chunks(4).all(|p| p[3] == 0), "no water on it");
    let meshes: Vec<String> = scene.layers().iter().map(|l| l.mesh.clone()).collect();
    assert!(meshes.iter().any(|m| m == "pine"), "trees in the forest: {meshes:?}");
    assert!(meshes.iter().any(|m| m.starts_with("house")), "houses in town: {meshes:?}");
}

/// A video is the scene stepped a 30th of a second at a time from its start, at the video's size
/// (half its pixels, as the web's recorder lays it out): two scenes of the same day make the same
/// frames, and the last of `round(total_s × 30)` is the end of the day.
#[test]
fn a_video_is_the_same_frames_every_time() {
    const FPS: f64 = 30.0;
    let (w, h) = (1080.0 / 2.0, 1920.0 / 2.0);
    let record = || {
        let scene = scene("hintertux.gpx", "ski", World::Cartoon);
        scene.set_pace(PaceSetting::Fixed { seconds: 30.0 });
        let first = scene.frame(0.0, w, h);
        let count = (first.total_s * FPS).round() as usize;
        let mut frames = vec![first];
        for _ in 1..count {
            frames.push(scene.frame(1.0 / FPS, w, h));
        }
        frames
    };
    let (a, b) = (record(), record());
    assert_eq!(a.len(), b.len());
    assert_eq!(a.len(), 30 * 30, "a 30 s video");
    for (k, (x, y)) in a.iter().zip(&b).enumerate() {
        assert_eq!(x.view_proj, y.view_proj, "frame {k}'s camera");
        assert_eq!(x.figures, y.figures, "frame {k}'s figures");
        assert_eq!(x.bones, y.bones, "frame {k}'s poses");
        assert_eq!(x.whereabout, y.whereabout, "frame {k}'s chip");
        assert!((x.clip_s - k as f64 / FPS).abs() < 1e-6, "frame {k} is at {} s", x.clip_s);
    }
    let last = a.last().expect("frames");
    assert!(last.clip_s < last.total_s, "no frame past the end, none wrapped round");
    assert!((last.done_fraction - 1.0).abs() < 1e-9, "the day is done by the end: {}", last.done_fraction);
}

/// A file of the ski tiles kept in shared/fixtures/inputs/ski (Hintertux and Kasprowy), by its URL.
fn served_ski(url: &str) -> String {
    let path = url.split("/ski/v1/").nth(1).expect("a ski tile URL").split('?').next().unwrap();
    std::fs::read_to_string(format!("../../shared/fixtures/inputs/ski/{path}")).unwrap_or_default()
}

#[test]
fn a_resort_stands_on_its_own() {
    use trailrider_ffi::ResortLoader;
    let resorts = served_ski("https://tiles.liftradar.eu/ski/v1/resorts.geojson");
    assert!(ResortLoader::new(resorts.clone(), "xx/nowhere".to_owned()).is_err(), "no outline, no resort");
    let loader = ResortLoader::new(resorts, "at/hintertux".to_owned()).expect("in the kept resorts.geojson");
    assert!(loader.height_tiles().is_err(), "the tiles come first");
    let meta: serde_json::Value = serde_json::from_str(&served_ski("https://tiles.liftradar.eu/ski/v1/meta.json")).unwrap();
    let tiles: Vec<String> = loader.ski_tile_urls("b".to_owned()).iter().map(|url| served_ski(url)).collect();
    let found = loader.prepare(meta["attribution"].as_str().unwrap().to_owned(), tiles).expect("its tiles");
    assert!(found.lifts > 5 && found.pistes > 5, "{found:?}");
    for _ in 0..4 {
        let wanted = loader.height_tiles().expect("prepared");
        if wanted.is_empty() {
            break;
        }
        for tile in wanted {
            loader.provide_height(tile.zoom, tile.x, tile.y, flat_tile());
        }
    }
    assert!(loader.height_tiles().expect("prepared").is_empty(), "wants no more tiles");
    let scene = loader.scene(World::Realistic, "2026-01-15".to_owned(), 3600).expect("builds");
    assert_eq!(scene.ground(), Ground::Snow);
    assert!(scene.terrain_look().is_some(), "the realistic map's texture");
    assert!(scene.pistes().is_some_and(|p| !p.shapes.is_empty()), "the pistes on the snow");
    assert!(!floats(&scene.cables()).is_empty(), "cables");
    assert!(scene.layers().iter().any(|l| l.sizing == trailrider_ffi::Sizing::Prop), "trees");
    assert!(
        scene.layers().iter().any(|l| l.mesh.contains("ylon")),
        "pylons: {:?}",
        scene.layers().iter().map(|l| &l.mesh).collect::<Vec<_>>()
    );
    for layer in scene.layers() {
        assert!(!scene.mesh(layer.mesh.clone()).is_empty(), "{} is built", layer.mesh);
    }
    for name in scene.chair_meshes() {
        assert!(!scene.mesh(name.clone()).is_empty(), "{name} is built");
    }

    let first = scene.frame(0.016, 400.0, 800.0);
    assert_eq!(first.view_proj.len(), 16);
    assert!(first.figures.is_empty() && first.trail_count == 0 && first.groove_half_m == 0.0, "no route");
    assert!(!first.chairs.is_empty(), "the chairs go round");
    assert!(first.view_proj.iter().all(|v| v.is_finite()));
    // Zoomed in, the eye comes closer to where it looks; turned, it goes round.
    let eye = |f: &trailrider_ffi::Frame| f.eye.clone();
    let before = eye(&scene.frame(0.016, 400.0, 800.0));
    scene.orbit_zoom(2.0);
    let closer = eye(&scene.frame(0.016, 400.0, 800.0));
    assert_ne!(before, closer);
    scene.orbit_turn(100.0, 0.0);
    scene.orbit_pan(50.0, 0.0, 800.0);
    let turned = scene.frame(0.016, 400.0, 800.0);
    assert!(turned.eye.iter().all(|v| v.is_finite()) && turned.eye != closer);

    // As a map's: two fingers zoom and turn round where they are, tip the view; a double tap glides closer.
    let distance = |f: &trailrider_ffi::Frame| {
        let target = f.eye.clone();
        target.iter().map(|v| f64::from(*v)).collect::<Vec<_>>()
    };
    let before = distance(&scene.frame(0.016, 400.0, 800.0));
    scene.orbit_zoom_at(1.5, 300.0, 600.0, 400.0, 800.0);
    scene.orbit_rotate_at(0.3, 300.0, 600.0, 400.0, 800.0);
    scene.orbit_tilt(-50.0);
    let after = distance(&scene.frame(0.016, 400.0, 800.0));
    assert!(after.iter().all(|v| v.is_finite()) && after != before);
    for _ in 0..200 {
        scene.orbit_tilt(-50.0);
    }
    assert!(scene.frame(0.016, 400.0, 800.0).eye.iter().all(|v| v.is_finite()), "tipped no lower than the ground allows");
    scene.orbit_zoom_glide(2.0, 200.0, 400.0, 400.0, 800.0);
    let start = scene.frame(0.016, 400.0, 800.0).eye;
    for _ in 0..120 {
        scene.frame(0.016, 400.0, 800.0);
    }
    let glided = scene.frame(0.016, 400.0, 800.0).eye;
    assert_ne!(start, glided, "the double tap's zoom glided");

    // Taps all over the picture find lifts, with their length, and pistes, with their colour.
    use trailrider_ffi::PickedKind;
    let picks: Vec<_> = (0..40)
        .flat_map(|i| (0..80).map(move |j| (f64::from(i) * 10.0, f64::from(j) * 10.0)))
        .filter_map(|(x, y)| scene.pick(x, y, 400.0, 800.0))
        .collect();
    let lift = picks.iter().find(|p| p.kind == PickedKind::Lift).expect("a lift under some tap");
    assert!(lift.length_m.is_some_and(|m| m > 50.0), "{lift:?}");
    let piste = picks.iter().find(|p| p.kind == PickedKind::Piste).expect("a piste under some tap");
    assert!(piste.colour.is_some(), "{piste:?}");
}

/// Hintertux's scene, its land flat, for what a tap marks and the names over it.
fn hintertux() -> std::sync::Arc<trailrider_ffi::Scene> {
    use trailrider_ffi::ResortLoader;
    let resorts = served_ski("https://tiles.liftradar.eu/ski/v1/resorts.geojson");
    let loader = ResortLoader::new(resorts, "at/hintertux".to_owned()).expect("in the kept resorts.geojson");
    let meta: serde_json::Value = serde_json::from_str(&served_ski("https://tiles.liftradar.eu/ski/v1/meta.json")).unwrap();
    let tiles: Vec<String> = loader.ski_tile_urls("b".to_owned()).iter().map(|url| served_ski(url)).collect();
    loader.prepare(meta["attribution"].as_str().unwrap().to_owned(), tiles).expect("its tiles");
    while let Ok(wanted) = loader.height_tiles()
        && !wanted.is_empty()
    {
        for tile in wanted {
            loader.provide_height(tile.zoom, tile.x, tile.y, flat_tile());
        }
    }
    loader.scene(World::Realistic, "2026-01-15".to_owned(), 3600).expect("builds")
}

#[test]
fn a_picked_lift_or_piste_is_marked_till_unpicked() {
    use trailrider_ffi::PickedKind;
    let scene = hintertux();
    let first = scene.frame(0.016, 400.0, 800.0);
    assert_eq!(first.marked, 0);
    assert!(scene.picked_cables().is_empty() && scene.picked_piste().is_none(), "nothing marked yet");
    let taps: Vec<(f64, f64)> = (0..40).flat_map(|i| (0..80).map(move |j| (f64::from(i) * 10.0, f64::from(j) * 10.0))).collect();
    let all = floats(&scene.cables()).len();

    let lift = taps.iter().find(|&&(x, y)| scene.pick(x, y, 400.0, 800.0).is_some_and(|p| p.kind == PickedKind::Lift)).unwrap();
    scene.pick(lift.0, lift.1, 400.0, 800.0);
    let marked = scene.frame(0.016, 400.0, 800.0).marked;
    assert!(marked > 0, "a pick changes what's marked");
    let cables = floats(&scene.picked_cables());
    assert!(!cables.is_empty() && cables.len().is_multiple_of(8) && cables.len() < all, "its own cables: {} of {all}", cables.len());
    assert!(scene.picked_piste().is_none());
    // The same tap again: nothing changes.
    scene.pick(lift.0, lift.1, 400.0, 800.0);
    assert_eq!(scene.frame(0.016, 400.0, 800.0).marked, marked);

    let piste = taps.iter().find(|&&(x, y)| scene.pick(x, y, 400.0, 800.0).is_some_and(|p| p.kind == PickedKind::Piste)).unwrap();
    scene.pick(piste.0, piste.1, 400.0, 800.0);
    assert!(scene.picked_cables().is_empty(), "a piste picked, no lift");
    let mask = scene.picked_piste().expect("the piste's mask");
    assert_eq!(mask.size, 2048);
    assert!(!mask.shapes.is_empty() && mask.shapes.iter().all(|s| s.fill == 0xFFFF_FFFF && s.points.len() >= 4));
    assert!(mask.shapes.iter().flat_map(|s| &s.points).all(|v| (-1.0..=2049.0).contains(v)), "on the land's square");

    let before = scene.frame(0.016, 400.0, 800.0).marked;
    scene.unpick();
    assert_ne!(scene.frame(0.016, 400.0, 800.0).marked, before);
    assert!(scene.picked_cables().is_empty() && scene.picked_piste().is_none(), "unmarked");
    // A tap on nothing (the sky over the land) unmarks too.
    scene.pick(piste.0, piste.1, 400.0, 800.0);
    assert!(scene.picked_piste().is_some());
    let sky = taps.iter().find(|&&(x, y)| scene.pick(x, y, 400.0, 800.0).is_none()).expect("somewhere nothing is");
    scene.pick(sky.0, sky.1, 400.0, 800.0);
    assert!(scene.picked_piste().is_none());
}

#[test]
fn the_names_over_a_resort_by_their_layers_and_the_zoom() {
    use trailrider_ffi::{LabelKind, LabelLayers};
    let scene = hintertux();
    let kinds = |f: &trailrider_ffi::Frame, kind: LabelKind| f.labels.iter().filter(|l| l.kind == kind).count();
    // The places' only, at first; from afar, no lift's or piste's even when they're on.
    let first = scene.frame(0.016, 400.0, 800.0);
    assert_eq!(kinds(&first, LabelKind::Lift) + kinds(&first, LabelKind::Piste), 0);
    scene.set_labels(LabelLayers { places: true, lifts: true, pistes: true });
    // Closer, every lift's name, then every piste's.
    let mut lifts = 0;
    let mut pistes = 0;
    for _ in 0..12 {
        scene.orbit_zoom(1.6);
        let f = scene.frame(0.016, 400.0, 800.0);
        lifts = lifts.max(kinds(&f, LabelKind::Lift));
        pistes = pistes.max(kinds(&f, LabelKind::Piste));
        for l in &f.labels {
            assert!(!l.name.is_empty() && (0.0..=400.0).contains(&l.x), "{l:?}");
            match l.kind {
                LabelKind::Lift => assert!(l.major && l.colour.is_none(), "{l:?}"),
                LabelKind::Piste => assert!(l.colour.is_some() && l.lift_type.is_none(), "{l:?}"),
                LabelKind::Place => assert!(l.lift_type.is_none() && l.colour.is_none()),
                LabelKind::Station => panic!("a station's mark with no details given: {l:?}"),
            }
        }
        // None covers another.
        for (i, a) in f.labels.iter().enumerate() {
            for b in &f.labels[i + 1..] {
                assert!((a.y - b.y).abs() >= 22.0 || (a.x - b.x).abs() > 20.0, "{a:?} on {b:?}");
            }
        }
    }
    assert!(lifts > 0 && pistes > 0, "lifts {lifts}, pistes {pistes}");
    scene.set_labels(LabelLayers { places: false, lifts: false, pistes: false });
    assert!(scene.frame(0.016, 400.0, 800.0).labels.is_empty(), "every layer off");
}

#[test]
fn each_station_of_a_lift_the_details_files_know_has_its_ball() {
    use trailrider_ffi::{LabelKind, ResortLoader};
    let resorts = served_ski("https://tiles.liftradar.eu/ski/v1/resorts.geojson");
    let loader = ResortLoader::new(resorts, "at/hintertux".to_owned()).unwrap();
    let meta: serde_json::Value = serde_json::from_str(&served_ski("https://tiles.liftradar.eu/ski/v1/meta.json")).unwrap();
    // The kept tiles are older than their lifts' items: each of Hintertux's lifts gets one, L_<n>.
    let mut n = 0;
    let tiles: Vec<String> = loader
        .ski_tile_urls("b".to_owned())
        .iter()
        .map(|url| {
            let Ok(mut tile) = serde_json::from_str::<serde_json::Value>(&served_ski(url)) else { return String::new() };
            for lift in tile["lifts"].as_array_mut().into_iter().flatten() {
                if lift["lr"] == "at/hintertux" {
                    lift["item"] = format!("at/hintertux/L_{n}").into();
                    n += 1;
                }
            }
            tile.to_string()
        })
        .collect();
    loader.prepare(meta["attribution"].as_str().unwrap().to_owned(), tiles).unwrap();
    // The first closed, the others open.
    let lifts: Vec<String> =
        (0..n).map(|k| format!(r#"{{"id": "L_{k}", "name": "{k}", "status": "{}"}}"#, if k == 0 { "closed" } else { "open" })).collect();
    let details = format!(r#"{{"country": "at", "id": "hintertux", "lifts": [{}]}}"#, lifts.join(","));
    loader.provide_details(vec![details]).unwrap();
    while let Ok(wanted) = loader.height_tiles()
        && !wanted.is_empty()
    {
        for tile in wanted {
            loader.provide_height(tile.zoom, tile.x, tile.y, flat_tile());
        }
    }
    let scene = loader.scene(World::Realistic, "2026-01-15".to_owned(), 3600).unwrap();
    // A ball over each such station, in its status (10 more: models.wgsl's status ball), at least so many pixels
    // across (its stretch), over the station's own instance.
    let floats = |layer: &trailrider_ffi::MeshLayer| -> Vec<f32> {
        layer.instances.chunks(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()
    };
    let layers = scene.layers();
    let balls: Vec<f32> = layers.iter().filter(|l| l.mesh == "statusBall").flat_map(floats).collect();
    let balls: Vec<&[f32]> = balls.chunks(8).collect();
    assert!(n > 2 && balls.len() >= 2, "{n} lifts, {} balls", balls.len());
    assert!(balls.iter().all(|b| b[5] > 0.0 && b[6] > 0.0 && (b[7] == 11.0 || b[7] == 12.0)), "{balls:?}");
    assert!(balls.iter().any(|b| b[7] == 11.0), "open ones");
    let stations: Vec<f32> = layers.iter().filter(|l| l.mesh.contains("Station")).flat_map(floats).collect();
    assert!(balls.iter().all(|b| stations.chunks(8).any(|s| s[0] == b[0] && s[2] == b[2] && s[1] < b[1])));
    // And no flat marks among the names any more.
    let f = scene.frame(0.016, 400.0, 800.0);
    assert!(f.labels.iter().all(|l| l.kind != LabelKind::Station && l.open.is_none()));
}

#[test]
fn the_suns_hour_from_sunrise_to_sunset() {
    let scene = hintertux();
    assert_eq!(scene.hour(), 11.5, "the look's");
    let day = scene.daylight();
    // Mid January in Tyrol: up a little after eight, down a little before five.
    assert!((7.5..=9.0).contains(&day.from) && (15.5..=17.0).contains(&day.to), "{day:?}");
    let noon = scene.frame(0.016, 400.0, 800.0).sun_dir;
    scene.set_hour(day.from);
    let morning = scene.frame(0.016, 400.0, 800.0).sun_dir;
    assert!(morning[1] < noon[1], "lower in the morning: {morning:?} {noon:?}");
    assert!(morning[0] != noon[0] || morning[2] != noon[2], "and from elsewhere");
}

#[test]
fn a_day_picks_nothing() {
    let scene = scene("hintertux.gpx", "ski", World::Cartoon);
    scene.frame(0.016, 400.0, 800.0);
    assert!((0..20).all(|k| scene.pick(f64::from(k) * 20.0, 400.0, 400.0, 800.0).is_none()));
}

#[test]
fn where_the_phone_is_on_a_resorts_picture() {
    use trailrider_ffi::You;
    let scene = hintertux();
    assert!(scene.frame(0.016, 400.0, 800.0).you.is_none(), "none till the phone says where it is");

    // Hintertux's glacier lifts' valley station, on the land.
    scene.set_you(Some(You { lat: 47.0985, lon: 11.6845, accuracy_m: 20.0 }));
    let you = scene.frame(0.016, 400.0, 800.0).you.expect("said where it is");
    assert!(you.on_land);
    assert!(you.radius > 0.0, "a ring for how far off it may be: {you:?}");

    // The camera looks at it: it's then in the middle of the picture.
    assert!(scene.orbit_look_at(47.0985, 11.6845));
    assert!(!scene.frame(0.016, 400.0, 800.0).still, "on its way there");
    let mut frame = scene.frame(0.016, 400.0, 800.0);
    for _ in 0..200 {
        frame = scene.frame(0.016, 400.0, 800.0);
    }
    let you = frame.you.unwrap();
    assert!(you.in_view && !you.hidden, "{you:?}");
    assert!((you.x - 200.0).abs() < 2.0 && (you.y - 400.0).abs() < 2.0, "in the middle: {you:?}");
    assert!(scene.frame(0.016, 400.0, 800.0).still, "there, and still");

    // Vienna is far off the land: nothing to look at, and no dot.
    assert!(!scene.orbit_look_at(48.2082, 16.3738));
    scene.set_you(Some(You { lat: 48.2082, lon: 16.3738, accuracy_m: 20.0 }));
    let you = scene.frame(0.016, 400.0, 800.0).you.unwrap();
    assert!(!you.on_land && !you.in_view);

    scene.set_you(None);
    assert!(scene.frame(0.016, 400.0, 800.0).you.is_none());
}

#[test]
fn a_finger_on_the_land_stops_the_camera_on_its_way() {
    let scene = hintertux();
    scene.frame(0.016, 400.0, 800.0);
    assert!(scene.orbit_look_at(47.0985, 11.6845));
    scene.orbit_pan(10.0, 0.0, 800.0);
    scene.frame(0.016, 400.0, 800.0);
    assert!(scene.frame(0.016, 400.0, 800.0).still, "no longer gliding");
}

#[test]
fn the_locate_button_comes_in_below_the_phone_looking_up_the_slope() {
    use trailrider_ffi::You;
    let scene = hintertux();
    scene.frame(0.016, 400.0, 800.0);
    let (lat, lon) = (47.0985, 11.6845);
    scene.set_you(Some(You { lat, lon, accuracy_m: 20.0 }));
    let wide = scene.frame(0.016, 400.0, 800.0);
    let ring = wide.you.unwrap().radius;

    assert!(scene.orbit_locate(lat, lon));
    let mut frame = scene.frame(0.016, 400.0, 800.0);
    for _ in 0..400 {
        frame = scene.frame(0.016, 400.0, 800.0);
    }
    assert!(scene.frame(0.016, 400.0, 800.0).still, "there, and still");
    let you = frame.you.unwrap();
    assert!(you.in_view && !you.hidden, "{you:?}");
    assert!((you.x - 200.0).abs() < 2.0 && (you.y - 400.0).abs() < 2.0, "in the middle: {you:?}");
    // Which way it then faces is uphill_yaw's (the core's unit tests).
    assert!(you.radius > ring * 3.0, "came in: the ring {} from {ring}", you.radius);

    // Off the land: nothing moves.
    assert!(!scene.orbit_locate(48.2082, 16.3738));
}

#[test]
fn a_day_has_no_phone_on_it() {
    use trailrider_ffi::You;
    let day = scene("hintertux.gpx", "ski", World::Cartoon);
    day.set_you(Some(You { lat: 47.0985, lon: 11.6845, accuracy_m: 20.0 }));
    assert!(day.frame(0.016, 400.0, 800.0).you.is_none());
    assert!(!day.orbit_look_at(47.0985, 11.6845));
}
