// Where the sun stands for a place, date and local clock time (NOAA's low-precision formulas,
// good to about a degree), as a light direction in world axes (x east, y up, z south).

import * as d from 'typegpu/data';

const RAD = Math.PI / 180;
const MIN_ELEVATION = 3; // degrees: keep a little light even at dawn or dusk

/** Sun elevation and azimuth (degrees, azimuth clockwise from north) at local seconds of day. */
export function sunPosition(date: string, lat: number, lng: number, localSeconds: number, utcOffset: number) {
  const start = Date.UTC(Number(date.slice(0, 4)), 0, 1);
  const dayOfYear = Math.round((Date.parse(`${date}T00:00:00Z`) - start) / 86_400_000) + 1;
  const declination = 23.44 * Math.sin((2 * Math.PI * (284 + dayOfYear)) / 365);
  const b = (2 * Math.PI * (dayOfYear - 81)) / 364;
  const equationOfTime = 9.87 * Math.sin(2 * b) - 7.53 * Math.cos(b) - 1.5 * Math.sin(b); // minutes
  const solarHours = localSeconds / 3600 - utcOffset + lng / 15 + equationOfTime / 60;
  const hourAngle = 15 * (solarHours - 12) * RAD;
  const [phi, delta] = [lat * RAD, declination * RAD];
  const elevation = Math.asin(Math.sin(phi) * Math.sin(delta) + Math.cos(phi) * Math.cos(delta) * Math.cos(hourAngle));
  const azimuth = Math.atan2(Math.sin(hourAngle), Math.cos(hourAngle) * Math.sin(phi) - Math.tan(delta) * Math.cos(phi)) + Math.PI;
  return { elevation: elevation / RAD, azimuth: azimuth / RAD };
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
