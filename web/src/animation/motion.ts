// Where the rider is and how the replay runs, before anything is drawn: the runs' samples on the
// land, which way the figures face and how they are posed, the parts of the day, a set-length
// replay's pace and its planned camera, and how far along the day you are. Working it out is the
// Rust core's (core/trailrider-core/src/motion.rs), run as WebAssembly: the engine draws what it says.

import type { ShotTuning } from '../animation-api';
import * as core from '../core/wasm/core.js';
import { type Day, rgb } from './common.ts';
import type { HeightGrid } from './heights.ts';
import type { Lifts } from './lifts.ts';
import { LOOK } from './look.ts';
import type { Stage, Vec3 } from './stage.ts';

/** Tracks are drawn slightly above the ground so they are not swallowed by it. */
export const CLEAR_M = 6;

/** A part of the day, as a set-length replay shares out its seconds. */
export type Part = 'highlight' | 'run' | 'lift' | 'rest';
const PARTS: Part[] = ['highlight', 'run', 'lift', 'rest'];

/** A run as the scene draws it: where its samples start among the points, how many, and when it starts (replay seconds). */
export type PackedRun = { offset: number; count: number; start: number; person: number };

/** A set-length replay as a map between replay time and real time. */
export type Pace = {
  total: number;
  rateAt: (t: number) => number;
  /** How far into the replay, in real seconds, replay time t comes. */
  clipAt: (t: number) => number;
  /** The replay time this far into the replay. */
  timeAt: (clip: number) => number;
};

/** A planned camera for a set-length replay. */
export type Shot = { at: (clip: number) => { target: [number, number, number]; yaw: number; zoom: number; reach: number } };

const triple = (v: ArrayLike<number>, k = 0): Vec3 => [v[k]!, v[k + 1]!, v[k + 2]!];

/**
 * The day in motion (planned as planDay does), over `grid`'s land with its `lifts`: `pxM` is a
 * cartoon size unit in metres.
 * Some of it keeps state from frame to frame (which way you face off the runs, the figures' eased
 * poses), so call it in the order the frames come. Free it when the scene goes.
 */
export function createMotion(day: Day, grid: HeightGrid, lifts: Lifts, pxM: number) {
  const motion = core.createMotion(
    JSON.stringify(day.meta),
    day.samples,
    day.altitude,
    grid.heights,
    JSON.stringify({ pxM, speedColors: LOOK.trail.speedColors.map(rgb), grid: [grid.n, grid.x0, grid.y0, grid.step] }),
    lifts.handle,
  );
  const { viewYaw, meanY, duration, longestRun, packed } = JSON.parse(motion.json()) as {
    viewYaw: number;
    meanY: number;
    duration: number;
    longestRun: number;
    packed: PackedRun[];
  };
  const flat = motion.framed();
  const framed = Array.from({ length: flat.length / 3 }, (_, k) => triple(flat, k * 3));
  const handle = lifts.handle;

  const paces = new Map<number, core.Pace>();
  /** A set-length replay of `seconds`, hold included. */
  const fitted = (seconds: number): Pace => {
    if (!paces.has(seconds)) paces.set(seconds, motion.pace(handle, seconds));
    const pace = paces.get(seconds)!;
    return { total: pace.total, rateAt: (t) => pace.rateAt(t), clipAt: (t) => pace.clipAt(t), timeAt: (clip) => pace.timeAt(clip) };
  };
  const shots = new Map<string, core.Shot>();
  /** The planned camera for a set-length replay of `seconds`, in a picture `aspect` wide to high. */
  const shotOf = (seconds: number, aspect: number, tuning: ShotTuning): Shot => {
    const key = `${seconds}:${aspect.toFixed(2)}:${tuning.zoom}:${tuning.reachS}:${tuning.frame}`;
    if (!shots.has(key)) {
      fitted(seconds);
      shots.set(key, motion.shot(handle, paces.get(seconds)!, aspect, tuning.zoom, tuning.reachS, tuning.frame));
    }
    const shot = shots.get(key)!;
    return {
      at: (clip) => {
        const [x, y, z, yaw, zoom, reach] = shot.at(clip);
        return { target: [x!, y!, z!], yaw: yaw!, zoom: zoom!, reach: reach! };
      },
    };
  };

  return {
    points: motion.points(),
    packed,
    viewYaw,
    meanY,
    duration,
    longestRun,
    framed,
    runAt: (t: number) => packed[motion.runAt(t)],
    /** Where you are at replay time t: on a run, on a lift, or in between. */
    placeOf: (t: number) => triple(motion.placeOf(handle, t)),
    /**
     * The figures at replay time t, `dt` real seconds after the last frame, at `rate` replay seconds a
     * real second: a skier on each run under way, or you between runs and lifts. `phase` is the beat.
     */
    placeFigures: (stage: Stage, t: number, dt: number, rate: number, phase: number) => {
      const figures = motion.placeFigures(handle, t, dt, rate, phase);
      for (let k = 0; k < figures.length; k += 13) {
        const f = figures.subarray(k, k + 13);
        stage.skier({
          at: triple(f),
          yaw: f[3]!,
          body: f[4]!,
          pitch: f[5]!,
          lean: f[6]!,
          crouch: f[7]!,
          tint: triple(f, 8),
          ...(f[11]! >= 0 ? { day: f[11]! } : {}),
          phase: f[12]!,
        });
      }
    },
    /** Where you are and which way you go, for the camera to follow. */
    followed: (t: number) => {
      const f = motion.followed(handle, t);
      return { at: triple(f), heading: [f[3]!, f[4]!] as const };
    },
    partOfDay: (t: number) => PARTS[motion.partOfDay(handle, t)]!,
    metresAt: (t: number) => motion.metresAt(handle, t),
    hopAt: (t: number) => motion.hopAt(handle, t),
    holdOf: (seconds: number) => core.holdOf(seconds),
    fitted,
    shotOf,
    doneAt: (t: number) => motion.doneAt(t),
    sampleAt: (t: number) => motion.sampleAt(t),
    free: () => {
      for (const shot of shots.values()) shot.free();
      for (const pace of paces.values()) pace.free();
      motion.free();
    },
  };
}

export type Motion = ReturnType<typeof createMotion>;
