//! What the phones show of a day besides the file's numbers: the top speed, the profile, and on a
//! ski day the metres on each piste colour (DayLoader::stats), from the fixtures' ski tiles.

use std::path::PathBuf;
use trailrider_ffi::DayLoader;

fn shared() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../shared")
}

fn loader(file: &str, activity: &str) -> std::sync::Arc<DayLoader> {
    let gpx = std::fs::read_to_string(shared().join("samples").join(file)).expect("a sample");
    DayLoader::new(gpx, file.to_owned(), activity.to_owned(), "Europe/Warsaw".to_owned()).expect("reads")
}

/// The ski tiles as fetched, from shared/fixtures/inputs/ski ("" for one that isn't kept: a 404).
fn recognise(loader: &DayLoader) {
    let dir = shared().join("fixtures/inputs/ski");
    let meta: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("meta.json")).unwrap()).unwrap();
    let urls = loader.ski_tile_urls(meta["build"].as_str().unwrap().to_owned());
    let tiles = urls
        .iter()
        .map(|url| {
            let path = url.trim_start_matches("https://liftradar.eu/ski/v1/").split('?').next().unwrap();
            std::fs::read_to_string(dir.join(path)).unwrap_or_default()
        })
        .collect();
    loader.recognise_ski(meta["attribution"].as_str().unwrap().to_owned(), tiles);
    loader.finish_ski(None);
}

#[test]
fn a_ski_day_has_its_top_speed_profile_and_piste_metres() {
    let day = loader("hintertux.gpx", "ski");
    assert!(day.ski_meta_url().is_some(), "a ski day asks for the ski tiles");
    assert_eq!(day.stats().piste_metres, None, "no metres before the tiles");
    recognise(&day);
    let stats = day.stats();

    let top = stats.max_kmh.expect("a timed file has a top speed");
    assert!((20.0..130.0).contains(&top), "a skier's top speed, not a GPS jump: {top}");
    assert_eq!(stats.profile.len(), trailrider_core::PROFILE_POINTS);
    assert!(stats.profile.iter().all(|h| (1000.0..4000.0).contains(h)), "Hintertux heights in metres");

    let m = stats.piste_metres.expect("the descents matched to pistes");
    let on = m.green + m.blue + m.red + m.black + m.orange;
    assert!(on > 1000.0, "kilometres on the pistes: {on}");
}

#[test]
fn a_file_without_times_has_no_top_speed() {
    let stats = loader("bez-czasu.gpx", "bike").stats();
    assert_eq!(stats.max_kmh, None);
    assert!(!stats.profile.is_empty());
}
