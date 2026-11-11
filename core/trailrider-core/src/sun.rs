//! Where the sun stands (web/src/animation/sun.ts).

use crate::look::look;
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

/// How the sun lights the land: `dir` a unit vector toward it in world axes (x east, y up, z
/// south), `color` white at midday and warmer when it is low (look.json `shading.sun`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct SunLight {
    pub dir: [f64; 3],
    pub color: [f64; 3],
}

/// The light of a sun at `elevation_deg` and `azimuth_deg` (clockwise from north). A sun below
/// the horizon still lights from a little above it, so a dawn or dusk frame isn't black.
pub fn sun_light(elevation_deg: f64, azimuth_deg: f64) -> SunLight {
    let s = &look().shading.sun;
    let rad = PI / 180.0;
    let el = elevation_deg.max(s.min_elevation_deg) * rad;
    let az = azimuth_deg * rad;
    let warm = ((s.warm_below_deg - elevation_deg) / s.warm_over_deg).clamp(0.0, 1.0);
    SunLight {
        dir: [az.sin() * el.cos(), el.sin(), -az.cos() * el.cos()],
        color: [1.0, 1.0 - s.warm_green * warm, 1.0 - s.warm_blue * warm],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn high_sun_is_white_and_low_sun_warm() {
        let noon = sun_light(40.0, 180.0);
        assert_eq!(noon.color, [1.0, 1.0, 1.0]);
        assert!((noon.dir[2] - 40f64.to_radians().cos()).abs() < 1e-12, "due south is +z");
        let dusk = sun_light(-5.0, 270.0);
        assert!(dusk.color.iter().zip([1.0, 0.84, 0.66]).all(|(a, b)| (a - b).abs() < 1e-12), "fully warm under 3 degrees");
        assert!((dusk.dir[1] - 3f64.to_radians().sin()).abs() < 1e-12, "never below 3 degrees");
        let half = sun_light(14.0, 90.0);
        assert!((half.color[2] - 0.83).abs() < 1e-12, "half warm 11 degrees under 25");
    }
}
