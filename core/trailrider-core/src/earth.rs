//! The earth's size, web mercator both ways, and distances between longitudes and latitudes.

use std::f64::consts::PI;

pub(crate) const EARTH_CIRCUMFERENCE_M: f64 = 40_075_016.686;
pub(crate) const EARTH_RADIUS_M: f64 = 6_371_000.0;
/// Ground metres in a degree of latitude (or of longitude, at the equator).
pub(crate) const M_PER_DEG: f64 = 111_320.0;

/// Web mercator, 0 to 1 across, y growing southwards.
pub fn to_mercator(lon: f64, lat: f64) -> [f64; 2] {
    let phi = lat * PI / 180.0;
    [(lon + 180.0) / 360.0, (1.0 - (phi.tan() + 1.0 / phi.cos()).ln() / PI) / 2.0]
}

/// Web mercator back to [lon, lat].
pub(crate) fn from_mercator(mx: f64, my: f64) -> [f64; 2] {
    [mercator_lon(mx), mercator_lat(my)]
}

pub(crate) fn mercator_lon(mx: f64) -> f64 {
    mx * 360.0 - 180.0
}

pub(crate) fn mercator_lat(my: f64) -> f64 {
    (PI * (1.0 - 2.0 * my)).sinh().atan() * 180.0 / PI
}

/// Great-circle distance in metres.
pub(crate) fn haversine_deg(a_lat: f64, a_lon: f64, b_lat: f64, b_lon: f64) -> f64 {
    let rad = PI / 180.0;
    let d_lat = (b_lat - a_lat) * rad;
    let d_lon = (b_lon - a_lon) * rad;
    let h = (d_lat / 2.0).sin().powi(2) + (a_lat * rad).cos() * (b_lat * rad).cos() * (d_lon / 2.0).sin().powi(2);
    2.0 * EARTH_RADIUS_M * h.sqrt().asin()
}
