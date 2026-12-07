import type { Activity } from '../animation-api';
import { rethrow, timeZone } from './rust';
import * as core from './wasm/core.js';

// Reading a GPX file is the Rust core's (core/trailrider-core/src/gpx.rs), run as WebAssembly:
// the code the phones are to run too. This only turns its flat arrays back into objects.

export interface GpxTrack {
  fileName: string;
  pointCount: number;
  distanceM: number;
  /** Null when the file has no usable timestamps. */
  durationS: number | null;
  /** Null when the file has no elevation data. */
  descentM: number | null;
  /** Null when the file doesn't name a recognised activity. */
  activity: Activity | null;
  /** Every point, in the file's order, for the animation. */
  points: TrackPoint[];
}

export class GpxError extends Error {}

export interface TrackPoint {
  lat: number;
  lon: number;
  /** Metres, null when the point has none. */
  ele: number | null;
  /** Unix seconds, null when the point has none. */
  time: number | null;
}

const orNull = (v: number) => (Number.isNaN(v) ? null : v);

export function parseGpx(text: string, fileName: string): GpxTrack {
  let parsed: core.ParsedGpx;
  try {
    parsed = core.parseGpx(text, fileName, timeZone());
  } catch (error) {
    rethrow(error, GpxError);
  }
  try {
    const summary: Omit<GpxTrack, 'points'> = JSON.parse(parsed.summary);
    const packed = parsed.points;
    const points = Array.from({ length: packed.length / 4 }, (_, i): TrackPoint => {
      const k = i * 4;
      return { lat: packed[k]!, lon: packed[k + 1]!, ele: orNull(packed[k + 2]!), time: orNull(packed[k + 3]!) };
    });
    return { ...summary, points };
  } finally {
    parsed.free();
  }
}

/** Points as the core takes them: `lat, lon, ele, time` each, NaN where a point has none. */
export function packPoints(points: TrackPoint[]): Float64Array {
  const packed = new Float64Array(points.length * 4);
  points.forEach((p, i) => {
    packed.set([p.lat, p.lon, p.ele ?? Number.NaN, p.time ?? Number.NaN], i * 4);
  });
  return packed;
}

/** Maps a GPX `<type>` value, as written by Strava, Garmin and others. */
export const detectActivity = (type: string): Activity | null => (core.detectActivity(type) as Activity | undefined) ?? null;
