//! The core recognises the samples' ski days as the TypeScript did, on the same tiles
//! (shared/fixtures/ski, see shared/fixtures/README.md): the same tiles asked for, merged in the
//! same order, the same rides, resort, lifts, pistes and descents.

use serde_json::{Value, json as to_json};
use std::fs;
use std::path::Path;
use trailrider_core::ski::{META_URL, SkiData, recognise, resort_json_url, tile_url, tiles_for};
use trailrider_core::{Activity, TimeZone, parse_gpx, prepare};

mod common;
use common::{f32s, i32s, json, matches, shared};

const CASES: [&str; 3] = ["samples/hintertux.gpx", "fixtures/inputs/hintertux-przerwy.gpx", "samples/kasprowy-zjazd.gpx"];

/// What liftradar.eu serves, as kept: None for what isn't there (a 404).
fn served(path: &str) -> Option<String> {
    fs::read_to_string(shared().join("fixtures/inputs/ski").join(path)).ok()
}

#[test]
fn recognises_the_ski_days_as_the_typescript_does() {
    let tz = TimeZone::get("Europe/Warsaw").unwrap();
    for file in CASES {
        let name = Path::new(file).file_stem().unwrap().to_str().unwrap();
        let dir = shared().join("fixtures/ski").join(name);
        let text = fs::read_to_string(shared().join(file)).unwrap();
        let day = prepare(&parse_gpx(&text, name, &tz).unwrap().points, Activity::Ski, &tz).unwrap();

        let tiles = tiles_for(&day);
        assert_eq!(to_json!(tiles), json(&dir.join("tiles.json")), "{name}: tiles");

        // What the platform fetches: the meta, then each tile of this build.
        let meta: Value = serde_json::from_str(&served("meta.json").unwrap()).unwrap();
        let build = meta["build"].as_str().unwrap();
        let mut requests = vec![META_URL.to_owned()];
        let texts: Vec<Option<String>> = tiles
            .iter()
            .map(|&[x, y]| {
                requests.push(tile_url([x, y], build));
                served(&format!("10/{x}/{y}.json"))
            })
            .collect();
        let tiles: Vec<Option<&str>> = texts.iter().map(Option::as_deref).collect();
        let data = SkiData::merge(meta["attribution"].as_str().unwrap(), &tiles).unwrap();

        let key = |osm: &Option<String>, name: &Option<String>| to_json!(osm.as_ref().or(name.as_ref()));
        let merged = to_json!({
            "lifts": data.lifts.iter().map(|l| key(&l.osm, &l.name)).collect::<Vec<_>>(),
            "areas": data.areas.iter().map(|a| key(&a.osm, &a.name)).collect::<Vec<_>>(),
            "runs": data.runs.iter().map(|r| key(&r.osm, &r.name)).collect::<Vec<_>>(),
        });
        assert_eq!(merged, json(&dir.join("merged.json")), "{name}: merged");

        let found = recognise(&day, &data);
        if let Some(lr) = found.resort.lookup() {
            requests.push(resort_json_url(lr)); // not kept: a 404, so no name
        }
        assert_eq!(to_json!(requests), json(&dir.join("requests.json")), "{name}: requests");
        let resort = found.resort.with_name(None);
        let recognised = to_json!({
            "rides": found.rides,
            "resort": resort,
            "attribution": found.credits(resort.as_ref()).then_some(&data.attribution),
            "lifts": (!found.lifts.is_empty()).then_some(&found.lifts),
            "descents": found.descents.as_ref().map(|d| to_json!({ "stretches": d.stretches, "metres": d.metres })),
        });
        matches(name, &recognised, &json(&dir.join("recognised.json")));
        matches(&format!("{name} pistes"), &to_json!((!found.pistes.is_empty()).then_some(&found.pistes)), &json(&dir.join("pistes.json")));

        let samples = f32s(&dir.join("samples.f32"));
        assert_eq!(found.samples.len(), samples.len(), "{name}: samples");
        for (i, (g, w)) in found.samples.as_chunks::<4>().0.iter().zip(samples.as_chunks::<4>().0).enumerate() {
            assert_eq!(g[3], w[3], "{name}: sample {i}'s state");
            assert!((g[0] - w[0]).abs() <= 1e-3 && (g[1] - w[1]).abs() <= 1e-3, "{name}: sample {i}'s place");
        }
        let stretch_at = found.descents.as_ref().map(|d| d.stretch_at.clone()).unwrap_or_default();
        assert_eq!(stretch_at, i32s(&dir.join("stretch-at.i32")), "{name}: stretch at each sample");
    }
}
