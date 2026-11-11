// Where the sun stands for a place, date and local clock time (NOAA's low-precision formulas,
// good to about a degree), as a light direction in world axes (x east, y up, z south).

import * as d from 'typegpu/data';
import * as core from '../core/wasm/core.js';

/**
 * Sun elevation and azimuth (degrees, azimuth clockwise from north) at local seconds of day: the
 * Rust core's (core/trailrider-core/src/plan.rs), as every engine's sun stands in the same place.
 */
export function sunPosition(date: string, lat: number, lng: number, localSeconds: number, utcOffset: number) {
  const [elevation, azimuth] = core.sunPosition(date, lat, lng, localSeconds, utcOffset);
  return { elevation: elevation!, azimuth: azimuth! };
}

/**
 * Light direction and color for the terrain: low sun is warmer and casts long shadows. The core's
 * (trailrider-core/src/sun.rs, from LOOK.shading.sun), as every engine's sun lights the same.
 */
export function sunLight(elevationDeg: number, azimuthDeg: number) {
  const [x, y, z, r, g, b] = core.sunLight(elevationDeg, azimuthDeg);
  return { sunDir: d.vec3f(x!, y!, z!), sunColor: d.vec3f(r!, g!, b!) };
}
