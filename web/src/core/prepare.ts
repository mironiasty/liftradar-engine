import type { Activity, Day, DayMeta } from '@animation';
import type { TrackPoint } from './gpx';
import { rethrow, timeZone } from './rust';
import * as core from './wasm/core.js';

// Turning a GPX track into what the animation plays is the Rust core's
// (core/trailrider-core/src/prepare.rs), run as WebAssembly: samples every 3 seconds, each marked
// as moving, on a lift, or a recording gap.

export const RUN = 0;
export const LIFT = 1;
export const HIDDEN = -1;

export class PrepareError extends Error {}

/**
 * The samples the animation plays, for a sport. Skiing and snowboarding find lifts, including the
 * rides a watch on Auto Run left unrecorded; cycling is mountain biking when it climbs enough.
 */
export function prepare(points: TrackPoint[], activity: Activity): Day {
  const packed = new Float64Array(points.length * 4);
  points.forEach((p, i) => {
    packed.set([p.lat, p.lon, p.ele ?? Number.NaN, p.time ?? Number.NaN], i * 4);
  });
  let day: core.PreparedDay;
  try {
    day = core.prepare(packed, activity, timeZone());
  } catch (error) {
    rethrow(error, PrepareError);
  }
  try {
    const meta: DayMeta = JSON.parse(day.meta);
    return { meta, samples: day.samples, altitude: day.altitude };
  } finally {
    day.free();
  }
}
