//! TrailRider's core: what a GPX file is, and what the animation plays of it. No I/O and no
//! platform: the web app runs it as WebAssembly, the phones as a native library. It is a port of
//! web/src/core, held to the same results by shared/fixtures (see its README).

#![forbid(unsafe_code)]

pub mod camera;
mod day;
mod earth;
mod gpx;
pub mod ground_text;
pub mod heights;
pub mod library;
pub mod lift_scene;
pub mod look;
pub mod math;
pub mod models;
pub mod motion;
pub mod plan;
mod prepare;
pub mod props;
pub mod samples;
pub mod ski;
mod stats;
pub mod street_map;
pub mod sun;
pub mod terrain_look;
pub mod towns;
pub mod tunnels;

/// The clock a day's dates and times of day are read on: `TimeZone::get("Europe/Warsaw")`.
pub use jiff::tz::TimeZone;

pub use day::{Activity, Day, DayActivity, DayKind, DayMeta};
pub use earth::to_mercator;
pub use gpx::{GpxError, GpxTrack, TrackPoint, detect_activity, parse_gpx};
pub use prepare::{PrepareError, prepare};
pub use stats::{PROFILE_POINTS, RideStats, TOP_SPEED_SAMPLES, ride_stats};
