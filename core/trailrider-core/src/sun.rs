//! Where the sun stands (web/src/animation/sun.ts).

use jiff::civil::Date;
use serde::Serialize;
use std::f64::consts::PI;

/// Where the sun stands, in degrees: elevation, and azimuth clockwise from north.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Sun {
    pub elevation: f64,
    pub azimuth: f64,
}

/// The sun for a place, date (YYYY-MM-DD) and local clock time (seconds of the day), with the
/// clock `utc_offset_h` hours ahead of UTC: NOAA's low-precision formulas, good to about a degree.
pub fn sun_position(date: &str, lat: f64, lng: f64, local_seconds: f64, utc_offset_h: f64) -> Option<Sun> {
    let rad = PI / 180.0;
    let day_of_year = f64::from(date.parse::<Date>().ok()?.day_of_year());
    let declination = 23.44 * (2.0 * PI * (284.0 + day_of_year) / 365.0).sin();
    let b = 2.0 * PI * (day_of_year - 81.0) / 364.0;
    let equation_of_time = 9.87 * (2.0 * b).sin() - 7.53 * b.cos() - 1.5 * b.sin(); // minutes
    let solar_hours = local_seconds / 3600.0 - utc_offset_h + lng / 15.0 + equation_of_time / 60.0;
    let hour_angle = 15.0 * (solar_hours - 12.0) * rad;
    let (phi, delta) = (lat * rad, declination * rad);
    let elevation = (phi.sin() * delta.sin() + phi.cos() * delta.cos() * hour_angle.cos()).asin();
    let azimuth = hour_angle.sin().atan2(hour_angle.cos() * phi.sin() - delta.tan() * phi.cos()) + PI;
    Some(Sun { elevation: elevation / rad, azimuth: azimuth / rad })
}
