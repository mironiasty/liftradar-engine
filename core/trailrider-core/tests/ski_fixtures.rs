//! The core recognises the samples' ski days as the TypeScript did, on the same tiles
//! (shared/fixtures/ski, see shared/fixtures/README.md): the same tiles asked for, merged in the
//! same order, the same rides, resort, lifts, pistes and descents. And sees a resort on its own as
//! the WebAssembly does (shared/fixtures/resorts).

use serde_json::{Value, json as to_json};
use std::fs;
use std::path::Path;
use trailrider_core::Activity;
use trailrider_core::look::look;
use trailrider_core::ski::{META_URL, SkiData, find_resort, outline_tiles, recognise, resort_json_url, resort_view, tile_url, tiles_for};

#[macro_use]
mod common;
use common::{f32s, i32s, json, matches, prepared, same_samples, shared};

cases!(recognises_the_ski_days_as_the_typescript_does: recognises {
    hintertux: ("samples/hintertux.gpx"),
    hintertux_przerwy: ("fixtures/inputs/hintertux-przerwy.gpx"),
    kasprowy_zjazd: ("samples/kasprowy-zjazd.gpx"),
});

/// What liftradar.eu serves, as kept: None for what isn't there (a 404).
fn served(path: &str) -> Option<String> {
    fs::read_to_string(shared().join("fixtures/inputs/ski").join(path)).ok()
}

fn recognises(file: &str) {
    let name = Path::new(file).file_stem().unwrap().to_str().unwrap();
    let dir = shared().join("fixtures/ski").join(name);
    let day = prepared(file, Activity::Ski);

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
        // As the web gets them: stretches and metres.
        "descents": found.descents,
    });
    matches(name, &recognised, &json(&dir.join("recognised.json")));
    matches(&format!("{name} pistes"), &to_json!((!found.pistes.is_empty()).then_some(&found.pistes)), &json(&dir.join("pistes.json")));

    same_samples(name, &found.samples, &f32s(&dir.join("samples.f32")), 1e-3, None);
    let stretch_at = found.descents.as_ref().map(|d| d.stretch_at.clone()).unwrap_or_default();
    assert_eq!(stretch_at, i32s(&dir.join("stretch-at.i32")), "{name}: stretch at each sample");
}

cases!(sees_the_resorts_on_their_own_as_the_webassembly_does: sees {
    hintertux: ("at/hintertux"),
    kasprowy: ("pl/kasprowy-wierch"),
});

/// A resort on its own: found in the kept resorts.geojson, its tiles, and its land, lifts and pistes on them.
fn sees(lr: &str) {
    let dir = shared().join("fixtures/resorts").join(lr.replace('/', "-"));
    let place = find_resort(&served("resorts.geojson").unwrap(), lr).unwrap().unwrap();
    matches(lr, &to_json!(place), &json(&dir.join("place.json")));
    let tiles = outline_tiles(&place.outline);
    assert_eq!(to_json!(tiles), json(&dir.join("tiles.json")), "{lr}: tiles");
    let meta: Value = serde_json::from_str(&served("meta.json").unwrap()).unwrap();
    let texts: Vec<Option<String>> = tiles.iter().map(|&[x, y]| served(&format!("10/{x}/{y}.json"))).collect();
    let tiles: Vec<Option<&str>> = texts.iter().map(Option::as_deref).collect();
    let data = SkiData::merge(meta["attribution"].as_str().unwrap(), &tiles).unwrap();
    let view = resort_view(&data, &place, look().resort.margin_m).unwrap();
    matches(&format!("{lr} view"), &to_json!(view), &json(&dir.join("view.json")));
}
