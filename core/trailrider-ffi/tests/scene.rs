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
    let gpx = std::fs::read_to_string(format!("../../shared/samples/{file}")).expect("a sample");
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
fn a_fantasy_ride_has_its_own_figure() {
    let scene = scene("hintertux.gpx", "bike", World::Fantasy);
    assert_eq!(scene.ground(), Ground::Street);
    assert!(scene.figure().name.ends_with("Rider"));
    assert!(scene.cables().is_empty());
    let frame = scene.frame(0.1, 300.0, 400.0);
    assert!(frame.trail_count > 0 && frame.groove_half_m == 0.0);
}
