// What stands on the land around a day: trees and houses on a ride's street map, where the map
// has forest and towns, and pines on a ski day's snow below the treeline. All clear of the route,
// the lifts and the pistes; the same ones on every load, far ones first. Spreading them is the Rust
// core's (core/trailrider-core/src/props.rs), run as WebAssembly.

import type { Piste } from '../animation-api';
import * as core from '../core/wasm/core.js';
import type { HeightGrid } from './heights.ts';
import type { Pine, Vec3 } from './stage.ts';

/** How a ride's props are spread: a grid `across` cells wide, at most `most` of them, sizes in pixels. */
export type PropLook = Record<'across' | 'most' | 'forestChance' | 'townChance' | 'treePx' | 'housePx' | 'clearancePx', number>;
/** How a ski day's pines are spread: how many, up to what height, sizes in pixels. */
export type PineLook = Record<'count' | 'treelineM' | 'sizePx' | 'clearancePx', number>;

/** What may stand on each pixel of a ride's street map, `n` by `n`, north up: NONE, FOREST or HOUSE. */
export type PropLand = { n: number; props: Uint8Array };
export const NONE = 0;
export const FOREST = 1;
export const HOUSE = 2;

/**
 * A day's pistes as the pines keep off them: within the painted width of a piste's line
 * (`widthM`), or in or on the edge of its area. `centre` is the day's, in the samples' units;
 * `pixelM` a pixel of the pistes' picture, in metres.
 */
export type PisteSpec = { pistes: Piste[]; centre: [number, number]; groundScale: number; widthM: number; pixelM: number };

/** Whether a place, `x, z` metres from the day's centre, is on one of its pistes. */
export function pisteTest(spec: PisteSpec) {
  const test = new core.PisteTest(JSON.stringify(spec));
  return Object.assign((x: number, z: number) => test.on(x, z), { free: () => test.free() });
}

const props = (flat: Float64Array): Pine[] =>
  Array.from({ length: flat.length / 6 }, (_, k) => {
    const [x, y, z, size, house, shade] = flat.subarray(k * 6, k * 6 + 6);
    // A ride's trees and houses have a shade; a ski day's pines none.
    return shade! >= 0 ? { foot: [x!, y!, z!], size: size!, house: house === 1, shade: shade! } : { foot: [x!, y!, z!], size: size! };
  });

const gridOf = (grid: HeightGrid) => [grid.n, grid.x0, grid.y0, grid.step];

/** Trees where a ride's street map has forest and houses where it has towns, clear of the route, far ones first. */
export function scatterProps(
  grid: HeightGrid,
  points: Float32Array,
  land: PropLand,
  groundScale: number,
  pxM: number,
  viewYaw: number,
  look: PropLook,
) {
  const settings = { grid: gridOf(grid), groundScale, pxM, viewYaw, landN: land.n, ...look };
  return props(core.scatterProps(grid.heights, points, land.props, JSON.stringify(settings)));
}

/** Forests on the snow: clumps of pines below the treeline, clear of your runs and lifts and the pistes, far ones first. */
export function scatterPines(
  grid: HeightGrid,
  points: Float32Array,
  paths: Vec3[],
  groundScale: number,
  pxM: number,
  viewYaw: number,
  look: PineLook,
  pistes?: PisteSpec,
) {
  const settings = { grid: gridOf(grid), groundScale, pxM, viewYaw, ...look, pistes: pistes ?? null };
  return props(core.scatterPines(grid.heights, points, Float64Array.from(paths.flat()), JSON.stringify(settings)));
}
