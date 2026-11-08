// Where the sun stands for a place, date and local clock time (NOAA's low-precision formulas,
// good to about a degree), as a light direction in world axes (x east, y up, z south).

import * as d from 'typegpu/data';
import * as core from '../core/wasm/core.js';

const RAD = Math.PI / 180;
const MIN_ELEVATION = 3; // degrees: keep a little light even at dawn or dusk

/**
 * Sun elevation and azimuth (degrees, azimuth clockwise from north) at local seconds of day: the
 * Rust core's (core/trailrider-core/src/plan.rs), as every engine's sun stands in the same place.
 */
export function sunPosition(date: string, lat: number, lng: number, localSeconds: number, utcOffset: number) {
  const [elevation, azimuth] = core.sunPosition(date, lat, lng, localSeconds, utcOffset);
  return { elevation: elevation!, azimuth: azimuth! };
}

/** Light direction and color for the terrain: low sun is warmer and casts long shadows. */
export function sunLight(elevationDeg: number, azimuthDeg: number) {
  const el = Math.max(elevationDeg, MIN_ELEVATION) * RAD,
    az = azimuthDeg * RAD;
  const warm = Math.min(1, Math.max(0, (25 - elevationDeg) / 22)); // 0 above 25 degrees, 1 near the horizon
  return {
    sunDir: d.vec3f(Math.sin(az) * Math.cos(el), Math.sin(el), -Math.cos(az) * Math.cos(el)),
    sunColor: d.vec3f(1, 1 - 0.16 * warm, 1 - 0.34 * warm),
  };
}
