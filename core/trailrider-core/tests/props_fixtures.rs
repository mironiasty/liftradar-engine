//! The core spreads what stands around the samples' days as the engine did (shared/fixtures/props,
//! see shared/fixtures/README.md): the piste test, the pines on the snow, a ride's trees and houses.

use std::fs;
use trailrider_core::Activity;
use trailrider_core::props::{PisteTest, Prop, scatter_pines, scatter_props};

#[macro_use]
mod common;
use common::{Scene, day_of, f64s, json, near, shared};

cases!(spreads_the_props_as_the_engine_did: spreads {
    hintertux_ski: ("hintertux-ski", "samples/hintertux.gpx", Activity::Ski),
    kasprowy_zjazd_ski: ("kasprowy-zjazd-ski", "samples/kasprowy-zjazd.gpx", Activity::Ski),
    kasprowy_zjazd_bike: ("kasprowy-zjazd-bike", "samples/kasprowy-zjazd.gpx", Activity::Bike),
});

fn spreads(name: &str, file: &str, activity: Activity) {
    let dir = shared().join("fixtures/props").join(name);
    let Scene { day, plan, grid, px_m, lifts, motion } = Scene::on_fixture_land(day_of(file, activity), &dir);

    let props = if activity == Activity::Ski {
        let pixel_m = json(&dir.join("input.json"))["pixelM"].as_f64().unwrap();
        let test = PisteTest::new(day.meta.pistes.as_deref().unwrap_or_default(), plan.centre, plan.ground_scale, pixel_m);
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
        scatter_pines(&grid, motion.points(), &lifts.paths(), plan.ground_scale, px_m, motion.view_yaw, Some(&test))
    } else {
        let land = fs::read(dir.join("street-map.u8")).unwrap();
        scatter_props(&grid, motion.points(), &land, 512, plan.ground_scale, px_m, motion.view_yaw)
    };
    let got: Vec<f64> = props.iter().flat_map(Prop::packed).collect();
    near(name, &got, &f64s(&dir.join("pines.f64")), 1e-6);
}
