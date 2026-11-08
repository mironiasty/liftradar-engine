// What a day is to the animation, before any terrain or GPU: the runs it shows, its samples with
// the gaps inside runs bridged, the square of land around it, when it starts, and where you are
// at every moment (the track, with its stops and the recording gaps too long to glide over).
// Planning it is the Rust core's (core/trailrider-core/src/plan.rs), run as WebAssembly: the same
// for every engine that draws the day. Reading the track at a moment is each engine's own.

import * as core from '../core/wasm/core.js';
import type { Day, DayMeta } from './common.ts';

export type Ghost = DayMeta['activities'][number];

type Point = [number, number];

/** Where you are off the runs and lifts, every sample_s from the day's start: smoothed, standing still at stops. */
export interface Track {
  x: Float64Array;
  y: Float64Array;
  /** Recording gaps too long to glide over, in replay seconds. */
  leaps: [number, number][];
  /** Where you stood (or wandered about one spot), in replay seconds. */
  stops: [number, number][];
}

export interface DayPlan {
  /** The day's samples, a copy with the recording gaps inside runs bridged. */
  samples: Float32Array;
  /** The runs shown: a ski day's descents, or a ride's or run's whole recordings. */
  runs: Ghost[];
  /** The middle of the route, in the samples' units, and as [lng, lat]. */
  centre: Point;
  lngLat: Point;
  /** Mercator metres to ground metres. */
  groundScale: number;
  /** Half the side of the square of land around the route, in ground metres. */
  halfM: number;
  /** Replay time 0, as a local time of day in seconds: a little before the first run. */
  dayStart: number;
  track: Track;
}

/** The day as the animation plays it; null for a day with no run to show. */
export function planDay(day: Day): DayPlan | null {
  const plan = core.planDay(JSON.stringify(day.meta), day.samples, day.altitude);
  if (!plan) return null;
  try {
    const { leaps, stops, ...rest } = JSON.parse(plan.json()) as Omit<DayPlan, 'samples' | 'track'> & Pick<Track, 'leaps' | 'stops'>;
    return { samples: plan.samples, ...rest, track: { x: plan.trackX, y: plan.trackY, leaps, stops } };
  } finally {
    plan.free();
  }
}

/** Where the track has you at replay time t, between its ticks too. */
export function trackAt({ x, y }: Track, sampleS: number, t: number): Point {
  const count = x.length;
  const now = Math.min(count - 1, Math.max(0, t / sampleS));
  const i = Math.floor(now),
    j = Math.min(i + 1, count - 1),
    k = now - i;
  return [x[i]! + (x[j]! - x[i]!) * k, y[i]! + (y[j]! - y[i]!) * k];
}
