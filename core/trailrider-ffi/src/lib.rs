//! The core for the phones, through UniFFI: Kotlin (and later Swift) bindings are generated from
//! this crate by `uniffi-bindgen`. Unlike trailrider-wasm, which hands the web app each part of the
//! core to put together itself, this puts the scene together here (what web/src/animation/player.ts
//! does), so a phone only fetches tiles, decodes pictures and draws:
//!
//! 0. `read_gpx` sums a GPX file up for the screen where its sport and pace are picked.
//! 1. `DayLoader` reads the GPX file and prepares the day, says which ski tiles and elevation
//!    tiles to fetch, and takes them as fetched.
//!    A ride also asks for its street map's OpenStreetMap tiles (`street_map`), put together by the
//!    phone in one picture and repainted here (`provide_street_map`).
//! 2. `DayLoader::scene` builds the `Scene`: the land, the lifts, the trees and houses, the runs and
//!    the figure, all ready to upload once.
//! 3. `Scene::frame` moves it on each frame: the camera's matrix, the sun, the chairs and figures
//!    where they are now, and how far along the replay is.

mod gpx;
mod kits;
mod loader;
mod look;
mod realistic;
mod resort;
mod scene;
mod whereabouts;

pub use gpx::{GpxSummary, read_gpx};
pub use loader::{DayLoader, DayStats, MapTileRequest, PisteMetres, StreetMapRequest, TileRequest};
pub use realistic::{DetailTile, detail_tile};
pub use resort::{ResortFound, ResortLoader};
pub use scene::{
    Daylight, FigureInfo, Frame, Ground, LabelKind, LabelLayers, LegKind, MeshLayer, MovingLayer, PaceSetting, Picked, PickedKind,
    PisteMap, PisteShape, RouteAnswer, RouteEndOnScreen, RouteFrom, RouteHardest, RouteKind, RouteLeg, RouteLift, RouteOptions,
    RouteProblem, RouteWay, Run, Scene, ScreenLabel, Sizing, StreetPicture, Terrain, World, You, YouOnScreen,
};

uniffi::setup_scaffolding!();

/// Why a day can't be played.
#[derive(Debug, uniffi::Error)]
pub enum CoreError {
    /// Not a GPX file the core can read.
    Gpx { detail: String },
    /// Too little in it to play.
    Prepare { detail: String },
    /// No run to show.
    NoRuns,
    /// Asked out of turn, or with something the core doesn't know.
    Usage { detail: String },
}

impl std::fmt::Display for CoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CoreError::Gpx { detail } => write!(f, "not a GPX file: {detail}"),
            CoreError::Prepare { detail } => write!(f, "nothing to play: {detail}"),
            CoreError::NoRuns => write!(f, "no run to show"),
            CoreError::Usage { detail } => write!(f, "{detail}"),
        }
    }
}

impl std::error::Error for CoreError {}
