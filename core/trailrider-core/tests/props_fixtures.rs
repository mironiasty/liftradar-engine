//! The core spreads what stands around the samples' days as the engine did (shared/fixtures/props,
//! see shared/fixtures/README.md): the piste test, the pines on the snow, a ride's trees and houses.

use serde_json::Value;
use std::fs;
use trailrider_core::heights::HeightGrid;
use trailrider_core::lifts::{LiftSizes, Lifts};
use trailrider_core::motion::Motion;
use trailrider_core::plan::plan_day;
use trailrider_core::props::{PineLook, PisteTest, Prop, PropLook, scatter_pines, scatter_props};
use trailrider_core::{Activity, Day, TimeZone, parse_gpx, prepare};

mod common;
use common::{day_of, f32s, f64s, json, shared};

const CASES: [(&str, &str, Activity); 3] = [
    ("hintertux-ski", "samples/hintertux.gpx", Activity::Ski),
    ("kasprowy-zjazd-ski", "samples/kasprowy-zjazd.gpx", Activity::Ski),
    ("kasprowy-zjazd-bike", "samples/kasprowy-zjazd.gpx", Activity::Bike),
];

fn flat(props: &[Prop]) -> Vec<f64> {
    props.iter().flat_map(|p| [p.foot[0], p.foot[1], p.foot[2], p.size, f64::from(u8::from(p.house)), p.shade.unwrap_or(-1.0)]).collect()
}

#[test]
fn spreads_the_props_as_the_engine_did() {
    let tz = TimeZone::get("Europe/Warsaw").unwrap();
    for (name, file, activity) in CASES {
        let dir = shared().join("fixtures/props").join(name);
        let day: Day = if activity == Activity::Ski {
            day_of(file, activity, &tz)
        } else {
            let text = fs::read_to_string(shared().join(file)).unwrap();
            prepare(&parse_gpx(&text, file, &tz).unwrap().points, activity, &tz).unwrap()
        };
        let plan = plan_day(&day).unwrap();
        let input = json(&dir.join("input.json"));
        let num = |v: &Value| v.as_f64().unwrap();
        let g = &input["grid"];
        let grid = HeightGrid {
            n: num(&g["n"]) as usize,
            heights: f32s(&dir.join("land.f32")),
            x0: num(&g["x0"]),
            y0: num(&g["y0"]),
            step: num(&g["step"]),
        };
        let px_m = num(&input["pxM"]);
        let unit = [27.0, 8.0, 100.0, 52.0, 34.0].map(|v| v * px_m);
        let sizes = LiftSizes {
            cable_height: unit[0],
            cable_gap: unit[1],
            pylon_spacing: unit[2],
            chair_spacing: unit[3],
            middle_gap: unit[4],
            model_cable_height: 27.0,
        };
        let lifts =
            Lifts::build(&day.meta, &plan.samples, &day.altitude, plan.centre, plan.ground_scale, grid.clone(), plan.day_start, sizes, 1);
        let motion = Motion::build(&day.meta, &plan, grid.clone(), &lifts, px_m, vec![[0.0; 3]; 6]);
        let look = &input["look"];

        let props = if activity == Activity::Ski {
            let test = PisteTest::new(
                day.meta.pistes.as_deref().unwrap_or_default(),
                plan.centre,
                plan.ground_scale,
                num(&look["widthM"]),
                num(&look["pixelM"]),
            );
            let mut tested = Vec::new();
            let mut z = -plan.half_m;
            while z <= plan.half_m {
                let mut x = -plan.half_m;
                while x <= plan.half_m {
                    tested.push(u8::from(test.on(x, z)));
                    x += 25.0;
                }
                z += 25.0;
            }
            assert_eq!(serde_json::to_value(&tested).unwrap(), json(&dir.join("on-piste.json")), "{name}: on the pistes");
            let p = &look["pines"];
            let pines = PineLook {
                count: num(&p["count"]) as usize,
                treeline_m: num(&p["treelineM"]),
                size_px: num(&p["sizePx"]),
                clearance_px: num(&p["clearancePx"]),
            };
            scatter_pines(&grid, &motion.points, &lifts.paths(), plan.ground_scale, px_m, motion.view_yaw, pines, Some(&test))
        } else {
            let land = fs::read(dir.join("street-map.u8")).unwrap();
            let p = &look["props"];
            let props = PropLook {
                across: num(&p["across"]) as usize,
                most: num(&p["most"]),
                forest_chance: num(&p["forestChance"]),
                town_chance: num(&p["townChance"]),
                tree_px: num(&p["treePx"]),
                house_px: num(&p["housePx"]),
                clearance_px: num(&p["clearancePx"]),
            };
            scatter_props(&grid, &motion.points, &land, 512, plan.ground_scale, px_m, motion.view_yaw, props)
        };
        let got = flat(&props);
        let want = f64s(&dir.join("pines.f64"));
        assert_eq!(got.len(), want.len(), "{name}: how many");
        for (i, (g, w)) in got.iter().zip(&want).enumerate() {
            assert!((g - w).abs() <= 1e-6 * w.abs().max(1.0), "{name} [{i}]: {g} but the fixture has {w}");
        }
    }
}
