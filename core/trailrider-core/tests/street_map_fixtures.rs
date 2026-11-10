//! The core repaints the made-up street map as the engine did, byte for byte, and picks the same
//! tiles for each planned ride (shared/fixtures/street-map, see shared/fixtures/README.md).

use std::fs;
use trailrider_core::street_map::{map_tiles, paint_street_map};

mod common;
use common::{close, json, shared};

const N: usize = 256;

#[test]
fn repaints_the_map_as_the_engine_did() {
    let dir = shared().join("fixtures/street-map");
    let mut rgba = fs::read(dir.join("map.rgba")).unwrap();
    let props = paint_street_map(&mut rgba, N);
    let want = fs::read(dir.join("painted.rgba")).unwrap();
    let wrong = (0..N * N).filter(|&k| rgba[k * 4..k * 4 + 4] != want[k * 4..k * 4 + 4]).count();
    assert_eq!(wrong, 0, "pixels painted otherwise");
    assert!(props == fs::read(dir.join("props.u8")).unwrap(), "what may stand on the pixels");
}

#[test]
fn picks_the_tiles_of_each_ride() {
    let spec = json(&shared().join("fixtures/street-map/tiles.json"));
    for (ride, want) in spec.as_object().unwrap() {
        let meta = {
            let (file, sport) = ride.rsplit_once('-').unwrap();
            json(&shared().join(format!("fixtures/core/{file}/prepare-{sport}.json")))
        };
        let num = |v: &serde_json::Value| v.as_f64().unwrap();
        let origin = [num(&meta["origin"][0]), num(&meta["origin"][1])];
        let (zoom, tiles) =
            map_tiles(origin, num(&meta["unit_m"]), num(&want["cx"]), num(&want["cy"]), num(&want["half"]), num(&want["size"]));
        assert_eq!(u64::from(zoom), want["zoom"].as_u64().unwrap(), "{ride}: zoom");
        let wanted = want["tiles"].as_array().unwrap();
        assert_eq!(tiles.len(), wanted.len(), "{ride}: how many tiles");
        for (got, want) in tiles.iter().zip(wanted) {
            assert_eq!([u64::from(got.x), u64::from(got.y)], [want["x"].as_u64().unwrap(), want["y"].as_u64().unwrap()], "{ride}");
            close(&format!("{ride}: left"), got.left, num(&want["left"]));
            close(&format!("{ride}: top"), got.top, num(&want["top"]));
            close(&format!("{ride}: size"), got.size, num(&want["size"]));
        }
    }
}
