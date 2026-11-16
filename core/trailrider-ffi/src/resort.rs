//! A liftradar resort on its own, with no day (core ski::resort_view): the phones fetch, this reads,
//! as DayLoader does for a day. The scene for it is liftradar's docs/3d-engine-plan.md's step 6.

use crate::CoreError;
use std::sync::Arc;
use trailrider_core::look::look;
use trailrider_core::ski::{self, ResortPlace, SkiData};

/// One resort, from resorts.geojson to its lifts and pistes.
#[derive(uniffi::Object)]
pub struct ResortLoader {
    place: ResortPlace,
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
        Ok(Arc::new(ResortLoader { place }))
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
}
