//! The core for the web app, as WebAssembly (web/src/core/gpx.ts and prepare.ts wrap it). Only flat
//! arrays and JSON cross: points as float64 `lat, lon, ele, time` (NaN where missing), samples as
//! float32, summaries and the day's meta as JSON in the shapes the TypeScript types describe.
//!
//! One module per part of the core it wraps (each says which, and which web module calls it);
//! `boundary` holds what they share.

mod boundary;
pub mod camera;
pub mod gpx;
pub mod ground_text;
pub mod heights;
pub mod library;
pub mod lifts;
pub mod look;
pub mod models;
pub mod motion;
pub mod plan;
pub mod props;
pub mod ski;
pub mod street_map;
pub mod terrain_look;
pub mod towns;
