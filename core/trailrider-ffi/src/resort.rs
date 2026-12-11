//! A liftradar resort on its own, with no day (core ski::resort_view): the phones fetch, this reads,
//! as DayLoader does for a day, up to the scene they draw (liftradar's docs/3d-engine-plan.md, step 6).

use crate::CoreError;
use crate::loader::TileRequest;
use crate::scene::{Scene, World};
use std::sync::{Arc, Mutex, MutexGuard};
use trailrider_core::heights::{HeightGridBuilder, height_tile_url, size_for};
use trailrider_core::look::look;
use trailrider_core::ski::{self, ResortPlace, ResortView, SkiData};
use trailrider_core::towns::{self, Square, Town};

/// What was found of a resort on its tiles, for the screen to show while its land loads.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ResortFound {
    pub name: String,
    pub lifts: u32,
    pub pistes: u32,
    /// Half the side of its land, in metres.
    pub half_m: f64,
}

/// Once `prepare`d: the resort's view on its tiles, the grid its elevation tiles fill, and the
/// towns round it (buildings, residential areas, roads and places' names) as their tiles come.
struct Prepared {
    view: ResortView,
    builder: HeightGridBuilder,
    town: Town,
}

/// One resort, from resorts.geojson to its scene. Its steps in order: `ski_tile_urls` and `prepare`
/// with the tiles, then `height_tiles` and `provide_height` until none are wanted, then `scene`.
/// Between `prepare` and `scene`, and only if they can be had: `town_tiles` and `provide_town`, for
/// the towns round it.
#[derive(uniffi::Object)]
pub struct ResortLoader {
    place: ResortPlace,
    prepared: Mutex<Option<Prepared>>,
}

impl ResortLoader {
    fn prepared(&self) -> MutexGuard<'_, Option<Prepared>> {
        self.prepared.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

#[uniffi::export]
impl ResortLoader {
    /// The resort `lr` (<country>/<id>) in the ski tiles' resorts.geojson (as fetched from the meta's
    /// `resorts`); an error when it isn't there.
    #[uniffi::constructor]
    pub fn new(resorts: String, lr: String) -> Result<Arc<ResortLoader>, CoreError> {
        let place = ski::find_resort(&resorts, &lr)
            .map_err(|e| CoreError::Usage { detail: format!("resorts.geojson: {e}") })?
            .ok_or_else(|| CoreError::Usage { detail: format!("no outline for {lr}") })?;
        Ok(Arc::new(ResortLoader { place, prepared: Mutex::new(None) }))
    }

    /// Its name, as the tiles have it.
    pub fn name(&self) -> String {
        self.place.name.clone()
    }

    /// The ski tiles under it, for the meta's `build`.
    pub fn ski_tile_urls(&self, build: String) -> Vec<String> {
        ski::outline_tiles(&self.place.outline).into_iter().map(|tile| ski::tile_url(tile, &build)).collect()
    }

    /// The tiles as fetched, in `ski_tile_urls`'s order (their JSON, "" for a 404), and the meta's
    /// attribution: its land, lifts and pistes, look.json's `resort.marginM` round it, as JSON
    /// (as the web's resortView). An error when a tile is broken.
    pub fn load(&self, attribution: String, tiles: Vec<String>) -> Result<String, CoreError> {
        let tiles: Vec<Option<&str>> = tiles.iter().map(|t| (!t.is_empty()).then_some(t.as_str())).collect();
        let data = SkiData::merge(&attribution, &tiles).map_err(|_| CoreError::Usage { detail: "a ski tile is broken".into() })?;
        let view = ski::resort_view(&data, &self.place, look().resort.margin_m)
            .ok_or_else(|| CoreError::Usage { detail: format!("no outline for {}", self.place.id) })?;
        Ok(serde_json::to_string(&view).expect("a resort view is JSON"))
    }

    /// As `load`, kept for the scene: the tiles as fetched, in `ski_tile_urls`'s order ("" for a 404),
    /// and the meta's attribution. What was found, for the screen.
    pub fn prepare(&self, attribution: String, tiles: Vec<String>) -> Result<ResortFound, CoreError> {
        let tiles: Vec<Option<&str>> = tiles.iter().map(|t| (!t.is_empty()).then_some(t.as_str())).collect();
        let data = SkiData::merge(&attribution, &tiles).map_err(|_| CoreError::Usage { detail: "a ski tile is broken".into() })?;
        let view = ski::resort_view(&data, &self.place, look().resort.margin_m)
            .ok_or_else(|| CoreError::Usage { detail: format!("no outline for {}", self.place.id) })?;
        let land = &view.land;
        // On a phone, often on a mountain's signal: no finer tiles than the grid keeps.
        let size = size_for(land.half_m, land.ground_scale).coarsest(land.unit_m);
        let [cx, cy] = land.centre;
        let builder = HeightGridBuilder::new(land.origin, land.unit_m, cx, cy, size.half, size.n, size.zoom);
        let found =
            ResortFound { name: view.name.clone(), lifts: view.lifts.len() as u32, pistes: view.pistes.len() as u32, half_m: land.half_m };
        *self.prepared() = Some(Prepared { view, builder, town: Town::default() });
        Ok(found)
    }
    /// The lifts' statuses from liftradar's details files (`json/<country>/<id>.details.json`: the resort's
    /// and its linked area's members'), as fetched, for the scene to build: a running lift's stations
    /// with a green canopy, a closed one's red (ResortView::set_details). Before `scene`; without it, or
    /// for a lift the files don't list, the stations are as they've always been.
    pub fn provide_details(&self, files: Vec<String>) -> Result<(), CoreError> {
        self.provide_status(files, Vec::new())
    }

    /// As `provide_details`, and the resorts liftradar says are closed (`<country>/<id>`, the index's
    /// `status`), the resort's and its linked area's members': every lift of those is closed, whatever its
    /// file says (ResortView::set_status). A closed lift's chairs stand still and its stations are red.
    pub fn provide_status(&self, files: Vec<String>, closed_resorts: Vec<String>) -> Result<(), CoreError> {
        let mut prepared = self.prepared();
        let p = prepared.as_mut().ok_or_else(|| CoreError::Usage { detail: "provide_status before prepare".into() })?;
        p.view.set_status(&files, &closed_resorts);
        Ok(())
    }

    /// The elevation tiles still wanted, once prepared. Fetch each, decode it, `provide_height` it,
    /// and ask again: an empty tile asks for the one above it.
    pub fn height_tiles(&self) -> Result<Vec<TileRequest>, CoreError> {
        let prepared = self.prepared();
        let Some(p) = prepared.as_ref() else { return Err(CoreError::Usage { detail: "prepare comes before the land".into() }) };
        Ok(p.builder.wanted().into_iter().map(|[zoom, x, y]| TileRequest { zoom, x, y, url: height_tile_url([zoom, x, y]) }).collect())
    }

    /// A tile's pixels, RGBA, 256 by 256.
    pub fn provide_height(&self, zoom: u32, x: u32, y: u32, rgba: Vec<u8>) {
        if let Some(p) = self.prepared().as_mut() {
            p.builder.provide([zoom, x, y], rgba);
        }
    }

    /// Where the tiles with the towns' buildings and roads are said: OpenFreeMap's TileJSON, to fetch
    /// and hand to `town_tiles`. Their credit (OpenFreeMap, © OpenMapTiles, © OpenStreetMap
    /// contributors) goes with the 3D view.
    pub fn town_tilejson_url(&self) -> String {
        towns::TILEJSON_URL.to_owned()
    }

    /// The vector tiles with the towns on the resort's land, once prepared, from OpenFreeMap's
    /// TileJSON as fetched; none when it names no tiles. Fetch each (decompressed) and
    /// `provide_town` it; any that can't be had are left out.
    pub fn town_tiles(&self, tilejson: String) -> Result<Vec<TileRequest>, CoreError> {
        let prepared = self.prepared();
        let Some(p) = prepared.as_ref() else { return Err(CoreError::Usage { detail: "prepare comes before the towns".into() }) };
        let Some(template) = towns::tile_template(&tilejson) else { return Ok(Vec::new()) };
        let land = &p.view.land;
        Ok(towns::tiles_over(land.origin, land.unit_m, land.centre, land.half_m / land.ground_scale)
            .into_iter()
            .map(|tile @ [zoom, x, y]| TileRequest { zoom, x, y, url: towns::tile_url(&template, tile) })
            .collect())
    }

    /// A town tile's protobuf, decompressed; false when it can't be read (and is left out).
    pub fn provide_town(&self, zoom: u32, x: u32, y: u32, pbf: Vec<u8>) -> bool {
        let Some(town) = towns::decode(&pbf, [zoom, x, y]) else { return false };
        if let Some(p) = self.prepared().as_mut() {
            p.town.extend(town);
        }
        true
    }

    /// The scene, once no more elevation tiles are wanted, in a world (the realistic one is meant),
    /// lit as on `date` (YYYY-MM-DD) with the clock `utc_offset_s` from UTC.
    pub fn scene(&self, world: World, date: String, utc_offset_s: i32) -> Result<Arc<Scene>, CoreError> {
        let prepared = self.prepared();
        let Some(p) = prepared.as_ref() else { return Err(CoreError::Usage { detail: "prepare comes before the scene".into() }) };
        let land = &p.view.land;
        let square = Square {
            origin: land.origin,
            unit_m: land.unit_m,
            centre: land.centre,
            half: land.half_m / land.ground_scale,
            ground_scale: land.ground_scale,
        };
        let villages = towns::villages(&p.town.buildings, &p.town.areas, &square);
        let labels = towns::labels(&p.town.places, &square, &villages);
        let grid = p.builder.build();
        Ok(Arc::new(Scene::build_resort(&p.view, grid, &villages, &p.town.roads, &labels, world, &date, utc_offset_s)))
    }
}
