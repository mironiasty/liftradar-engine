// The lifts ridden on a ski day, built from its rides: their lines (the map's, when the lift was
// recognised), stations, pylons, cables and chairs, and where the chairs and you are at any moment.
// Building and running them is the Rust core's (core/trailrider-core/src/lifts.rs), run as
// WebAssembly: this hands it the day and the land, and the scene the chairs it places.

import * as core from '../core/wasm/core.js';
import type { DayMeta } from './common.ts';
import type { HeightGrid } from './heights.ts';
import { LOOK } from './look.ts';
import type { LiftParts } from './meshes.ts';
import type { LiftType, Pylon, Stage, Station, Vec3 } from './stage.ts';

const KINDS: LiftType[] = ['chair', 'gondola', 'tbar'];

type Sizes = Record<'cableHeight' | 'cableGap' | 'pylonSpacing' | 'chairSpacing' | 'middleGap', number>;

/**
 * The lifts ridden that day, over `grid`'s land. Ride times are in replay seconds (since
 * `dayStart`); places are the scene's, around (cx, cy). Free it when the scene goes.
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
  { cableHeight, cableGap, pylonSpacing, chairSpacing, middleGap }: Sizes,
  people: number,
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
      sizes: [cableHeight, cableGap, pylonSpacing, chairSpacing, middleGap, LOOK.lift3d.cableHeight],
      grid: [grid.n, grid.x0, grid.y0, grid.step],
    }),
  );
  const { stations, pylons, kinds } = JSON.parse(lifts.json()) as {
    stations: (Station & { kind: LiftType })[];
    pylons: (Pylon & { kind: LiftType })[];
    kinds: [LiftType, number][];
  };
  // Each kind of lift's models, for createLiftsStage.
  const parts: Partial<Record<LiftType, LiftParts>> = {};
  for (const [kind, chairs] of kinds) {
    parts[kind] = { pylons: pylons.filter((p) => p.kind === kind), stations: stations.filter((st) => st.kind === kind), chairs };
  }
  const flat = lifts.paths();
  const paths = Array.from({ length: flat.length / 3 }, (_, k): Vec3 => [flat[k * 3]!, flat[k * 3 + 1]!, flat[k * 3 + 2]!]);

  /** The chairs at replay time t. They are all empty, except yours while you are going up. */
  const placeChairs = (stage: Stage, t: number, watched: number, swayTime: number, skied: boolean, dt: number) => {
    const chairs = lifts.placeChairs(t, watched, swayTime, skied, dt);
    for (let k = 0; k < chairs.length; k += 8) {
      const [x, y, z, yaw, pitch, occupied, kind, stretch] = chairs.subarray(k, k + 8);
      stage.chair({
        at: [x!, y!, z!],
        yaw: yaw!,
        pitch: pitch!,
        occupied: occupied === 1,
        kind: KINDS[kind!],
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

  return { parts, stations, paths, cables: lifts.cables(), placeChairs, riderAt, riderPlace, handle: lifts, free: () => lifts.free() };
}

export type Lifts = ReturnType<typeof buildLifts>;
