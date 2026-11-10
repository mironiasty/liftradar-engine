//! TrailRider's core: what a GPX file is, and what the animation plays of it. No I/O and no
//! platform: the web app runs it as WebAssembly, the phones as a native library. It is a port of
//! web/src/core, held to the same results by shared/fixtures (see its README).

#![forbid(unsafe_code)]

pub mod camera;
mod gpx;
pub mod heights;
pub mod lifts;
pub mod look;
mod model;
pub mod models;
pub mod motion;
pub mod plan;
mod prepare;
pub mod props;
pub mod ski;

/// The clock a day's dates and times of day are read on: `TimeZone::get("Europe/Warsaw")`.
pub use jiff::tz::TimeZone;

pub use gpx::{GpxError, GpxTrack, TrackPoint, detect_activity, parse_gpx};
pub use model::Activity;
pub use prepare::{Day, DayActivity, DayKind, DayMeta, HIDDEN, LIFT, PrepareError, RUN, prepare, to_mercator};
