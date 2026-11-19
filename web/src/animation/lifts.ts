// The lifts ridden on a ski day, built from its rides: their lines (the map's, when the lift was
// recognised), stations, pylons, cables and chairs, and where the chairs and you are at any moment.
// Building and running them is the Rust core's (core/trailrider-core/src/lifts.rs), run as
// WebAssembly: this hands it the day and the land, and the scene the chairs it places.

import * as core from '../core/wasm/core.js';
import type { DayMeta } from './common.ts';
import type { HeightGrid } from './heights.ts';
import { type LiftParts, partKey } from './meshes.ts';
import type { LiftType, Mark, Pylon, Stage, Station, Vec3 } from './stage.ts';

const KINDS: LiftType[] = ['chair', 'gondola', 'tbar', 'platter', 'jbar', 'ropetow', 'carpet', 'tram', 'funicular']; // the core's numbers

/**
 * How the lifts are rigged where it isn't a day's (the core's LiftStyle): a resort on its own, its
 * cables `followGround` from pylon to pylon `pylonM` metres apart, chairs at `idleRate` times their speed;
 * `allKinds`: every kind as itself (the realistic map), else only the first three (the cartoon and fantasy maps).
 */
export type LiftStyle = { followGround?: boolean; pylonM?: number; idleRate?: number; allKinds?: boolean };

/**
 * The lifts ridden that day, over `grid`'s land, sized as look.json's `lift3d` with a cartoon unit
 * of `pxM` metres. Ride times are in replay seconds (since `dayStart`); places are the scene's,
 * around (cx, cy). Free it when the scene goes.
 */
export function buildLifts(
  meta: DayMeta,
  s: Float32Array,
  altitude: Float32Array,
  cx: number,
  cy: number,
  groundScale: number,
  grid: HeightGrid,
  dayStart: number,
  pxM: number,
  people: number,
  style: LiftStyle = {},
) {
  const lifts = core.buildLifts(
    JSON.stringify(meta),
    s,
    altitude,
    grid.heights,
    JSON.stringify({
      centre: [cx, cy],
      groundScale,
      dayStart,
      people,
      pxM,
      grid: [grid.n, grid.x0, grid.y0, grid.step],
      ...style,
    }),
  );
  const {
    stations,
    pylons,
    kinds,
    marks = [],
    openPistes,
  } = JSON.parse(lifts.json()) as {
    stations: (Station & { kind: LiftType })[];
    pylons: (Pylon & { kind: LiftType; variant?: number })[];
    kinds: [LiftType, number, number][];
    marks?: Mark[];
    openPistes?: NonNullable<DayMeta['pistes']>;
  };
  // Each kind of lift's models, each variant on its own (partKey), for createLiftsStage.
  const parts: Record<string, LiftParts> = {};
  for (const [kind, variant, chairs] of kinds) {
    const of = (x: { kind: LiftType; variant?: number }) => x.kind === kind && (x.variant ?? 0) === variant;
    parts[partKey(kind, variant)] = { kind, variant, pylons: pylons.filter(of), stations: stations.filter(of), chairs };
  }
  const flat = lifts.paths();
  const paths = Array.from({ length: flat.length / 3 }, (_, k): Vec3 => [flat[k * 3]!, flat[k * 3 + 1]!, flat[k * 3 + 2]!]);

  /** The chairs at replay time t. They are all empty, except yours while you are going up. */
  const placeChairs = (stage: Stage, t: number, watched: number, swayTime: number, skied: boolean, dt: number) => {
    const chairs = lifts.placeChairs(t, watched, swayTime, skied, dt);
    for (let k = 0; k < chairs.length; k += 9) {
      const [x, y, z, yaw, pitch, occupied, kind, stretch, variant] = chairs.subarray(k, k + 9);
      stage.chair({
        at: [x!, y!, z!],
        yaw: yaw!,
        pitch: pitch!,
        occupied: occupied === 1,
        kind: KINDS[kind!],
        ...(variant ? { variant } : {}),
        ...(Number.isNaN(stretch) ? {} : { stretch: stretch! }),
      });
    }
  };

  /** The lift you are riding at replay time t, and how far up it you are, between samples too, if any. */
  const riderAt = (t: number, person: number) => {
    const [riderLift, riderF] = lifts.riderAt(t, person);
    return { riderLift: riderLift!, riderF: riderF! };
  };

  /** Where you are on a lift at replay time t, for the camera, if you're on one. */
  const riderPlace = (t: number, person: number) => {
    const place = lifts.riderPlace(t, person);
    if (!place) return null;
    const [x, y, z, hx, hz] = place;
    return { at: [x!, y!, z!] as Vec3, heading: [hx!, hz!] as const };
  };

  return {
    parts,
    stations,
    paths,
    cables: lifts.cables(),
    // Whose each piece of the cables is: its lift's index in the meta's resort_lifts, -1 for none.
    cableLifts: lifts.cableLifts(),
    // A resort's: its lifts' ways off the land and its pistes' tunnels' portals, and its pistes as the
    // snow shows them when some go through tunnels.
    marks,
    openPistes,
    placeChairs,
    riderAt,
    riderPlace,
    handle: lifts,
    free: () => lifts.free(),
  };
}

export type Lifts = ReturnType<typeof buildLifts>;
