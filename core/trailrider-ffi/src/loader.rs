//! Reading a day and gathering its land: the GPX file, a ski day's lifts and pistes from
//! liftradar.eu's ski tiles, and the elevation tiles. The phone fetches what this asks for and
//! hands it back; nothing here touches the network. The same steps as web/src/core/ski/index.ts
//! and the start of web/src/animation/player.ts.

use crate::CoreError;
use crate::look;
use crate::scene::{Scene, StreetMap, World};
use std::sync::{Arc, Mutex, MutexGuard};
use trailrider_core::heights::{HeightGrid, HeightGridBuilder, height_tile_url, size_for};
use trailrider_core::plan::{DayPlan, plan_day};
use trailrider_core::ski::{self, Recognition, SkiData};
use trailrider_core::street_map::{self, map_tiles, paint_street_map};
use trailrider_core::{Activity, Day, TimeZone, parse_gpx, prepare};

/// A ride's street map to put together: a picture `size` pixels a side, north up, filled with
/// `background` (0xAARRGGBB), each tile drawn on it where it says.
#[derive(Debug, Clone, uniffi::Record)]
pub struct StreetMapRequest {
    pub size: u32,
    pub background: u32,
    pub tiles: Vec<MapTileRequest>,
}

/// An OpenStreetMap tile, a PNG, and where it goes on the picture: from `left`, `top`, `size`
/// pixels a side (scaled, a pixel more than it covers so neighbours meet without a seam).
#[derive(Debug, Clone, uniffi::Record)]
pub struct MapTileRequest {
    pub url: String,
    pub left: f64,
    pub top: f64,
    pub size: f64,
}

/// An elevation tile to fetch: a Terrarium PNG, to be decoded to RGBA.
#[derive(Debug, Clone, uniffi::Record)]
pub struct TileRequest {
    pub zoom: u32,
    pub x: u32,
    pub y: u32,
    pub url: String,
}

struct Loading {
    day: Day,
    activity: Activity,
    /// A ski day recognised on its tiles, waiting for its resort's name.
    found: Option<Recognition>,
    /// Once the elevation tiles are asked for: the plan they are for, and the grid they fill.
    land: Option<(DayPlan, HeightGridBuilder, usize)>,
    /// A ride's street map, repainted, once provided.
    street: Option<StreetMap>,
}

/// A day on its way to being a scene. Call its steps in order: the ski tiles (a ski day only),
/// then the elevation tiles until none are wanted, then `scene`.
#[derive(uniffi::Object)]
pub struct DayLoader {
    state: Mutex<Loading>,
}

fn zone(name: &str) -> TimeZone {
    TimeZone::get(name).unwrap_or(TimeZone::UTC)
}

impl DayLoader {
    fn state(&self) -> MutexGuard<'_, Loading> {
        self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

#[uniffi::export]
impl DayLoader {
    /// The day in a GPX file, for a sport (`ski`, `board`, `bike` or `run`), in the phone's time
    /// zone (an IANA name such as `Europe/Warsaw`).
    #[uniffi::constructor]
    pub fn new(gpx: String, file_name: String, activity: String, time_zone: String) -> Result<Arc<DayLoader>, CoreError> {
        let zone = zone(&time_zone);
        let activity = Activity::from_name(&activity).ok_or_else(|| CoreError::Usage { detail: format!("unknown activity {activity}") })?;
        let track = parse_gpx(&gpx, &file_name, &zone).map_err(|e| CoreError::Gpx { detail: e.0.to_owned() })?;
        let day = prepare(&track.points, activity, &zone).map_err(|e| CoreError::Prepare { detail: e.0.to_owned() })?;
        Ok(Arc::new(DayLoader { state: Mutex::new(Loading { day, activity, found: None, land: None, street: None }) }))
    }

    /// Where liftradar's ski tiles say which build to fetch; none unless this is a ski day.
    pub fn ski_meta_url(&self) -> Option<String> {
        let state = self.state();
        let skiing = matches!(state.activity, Activity::Ski | Activity::Board);
        (skiing && !ski::ski_tiles(&state.day).is_empty()).then(|| ski::META_URL.to_owned())
    }

    /// The ski tiles under the day, for the meta's `build`.
    pub fn ski_tile_urls(&self, build: String) -> Vec<String> {
        ski::ski_tiles(&self.state().day).into_iter().map(|tile| ski::tile_url(tile, &build)).collect()
    }

    /// The ski tiles as fetched, in `ski_tile_urls`'s order (their JSON, "" for a 404), and the
    /// meta's attribution. Gives where to look up the resort's name, if it needs looking up; a
    /// broken tile leaves the day as it was.
    pub fn recognise_ski(&self, attribution: String, tiles: Vec<String>) -> Option<String> {
        let mut state = self.state();
        let tiles: Vec<Option<&str>> = tiles.iter().map(|t| (!t.is_empty()).then_some(t.as_str())).collect();
        let data = SkiData::merge(&attribution, &tiles).ok()?;
        let found = ski::recognise(&state.day, &data);
        let lookup = found.resort.lookup().map(ski::resort_json_url);
        state.found = Some(found);
        lookup
    }

    /// The day with its lifts and pistes, once the resort's name is looked up (none when it
    /// couldn't be): gives the resort's name, if the day was at one.
    pub fn finish_ski(&self, resort_name: Option<String>) -> Option<String> {
        let mut state = self.state();
        let found = state.found.take()?;
        let resort = found.resort.with_name(resort_name.as_deref());
        if !found.lifts.is_empty() || !found.pistes.is_empty() {
            let day = &mut state.day;
            day.samples = found.samples;
            day.meta.lifts = (!found.lifts.is_empty()).then_some(found.lifts);
            day.meta.pistes = (!found.pistes.is_empty()).then_some(found.pistes);
        }
        resort.map(|r| r.name)
    }

    /// The elevation tiles still wanted. Fetch each, decode it, `provide_height` it, and ask
    /// again: an empty tile asks for the one above it.
    pub fn height_tiles(&self) -> Result<Vec<TileRequest>, CoreError> {
        let mut state = self.state();
        if state.land.is_none() {
            let plan = plan_day(&state.day).ok_or(CoreError::NoRuns)?;
            let size = size_for(plan.half_m, plan.ground_scale);
            let meta = &state.day.meta;
            let [cx, cy] = plan.centre;
            let builder = HeightGridBuilder::new(meta.origin, meta.unit_m, cx, cy, size.half, size.n, size.zoom);
            state.land = Some((plan, builder, size.n));
        }
        let (_, builder, _) = state.land.as_ref().expect("just made");
        Ok(builder.wanted().into_iter().map(|[zoom, x, y]| TileRequest { zoom, x, y, url: height_tile_url([zoom, x, y]) }).collect())
    }

    /// A tile's pixels, RGBA, 256 by 256.
    pub fn provide_height(&self, zoom: u32, x: u32, y: u32, rgba: Vec<u8>) {
        if let Some((_, builder, _)) = self.state().land.as_mut() {
            builder.provide([zoom, x, y], rgba);
        }
    }

    /// A ride's street map, once the elevation tiles are asked for: the OpenStreetMap tiles to fetch
    /// and where each goes. None on a ski day, which has pistes instead. Their credit
    /// ("© OpenStreetMap contributors") is to be shown wherever the map is.
    pub fn street_map(&self) -> Option<StreetMapRequest> {
        let state = self.state();
        state.day.meta.kind?;
        let (plan, _, _) = state.land.as_ref()?;
        let size = look::number(&["rides", "mapPx"]);
        let meta = &state.day.meta;
        let [cx, cy] = plan.centre;
        let (zoom, tiles) = map_tiles(meta.origin, meta.unit_m, cx, cy, plan.half_m / plan.ground_scale, size);
        let tiles = tiles
            .into_iter()
            .map(|t| MapTileRequest { url: street_map::tile_url(zoom, t.x, t.y), left: t.left, top: t.top, size: t.size })
            .collect();
        let [r, g, b] = street_map::BACKGROUND;
        let background = 0xff00_0000 | (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b);
        Some(StreetMapRequest { size: size as u32, background, tiles })
    }

    /// The street map as put together, `size` by `size` RGBA pixels, row by row from the north-west
    /// (not premultiplied: the picture is opaque). Without it a ride's land is plain ground.
    pub fn provide_street_map(&self, rgba: Vec<u8>) -> Result<(), CoreError> {
        let n = look::number(&["rides", "mapPx"]) as usize;
        if rgba.len() != n * n * 4 {
            return Err(CoreError::Usage { detail: format!("a street map is {n} by {n} RGBA pixels, not {} bytes", rgba.len()) });
        }
        let mut rgba = rgba;
        let props = paint_street_map(&mut rgba, n);
        self.state().street = Some(StreetMap { size: n as u32, rgba, props });
        Ok(())
    }

    /// The scene, once no more tiles are wanted, in a world, with the trails' and grooves' look.
    pub fn scene(&self, world: World) -> Result<Arc<Scene>, CoreError> {
        let state = self.state();
        let Some((plan, builder, n)) = state.land.as_ref() else {
            return Err(CoreError::Usage { detail: "the land's tiles come before the scene".to_owned() });
        };
        let grid: HeightGrid = builder.build();
        debug_assert_eq!(grid.n, *n);
        Ok(Arc::new(Scene::build(&state.day, plan, grid, state.activity, world, state.street.clone())))
    }
}
