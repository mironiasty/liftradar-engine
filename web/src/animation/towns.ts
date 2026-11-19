// The towns round a resort, as the apps' 3D view has them (trailrider-ffi resort.rs and scene.rs): a
// village's patch on the snow and its houses, the roads that matter, and the places' names written
// over the land. Which buildings make a village, which roads are kept and which names are shown is the
// core's (core/trailrider-core/src/towns.rs, through core/trailrider-wasm/src/towns.rs); this fetches
// OpenFreeMap's tiles for it (mapLabels.ts picks the names to write each frame).

import * as core from '../core/wasm/core.js';
import type { HeightGrid } from './heights.ts';
import { PROP_SIZE } from './models.ts';
import type { Pine, Vec3 } from './stage.ts';

/** A resort's land, as the core's resort view has it. */
export type TownLand = { origin: [number, number]; unitM: number; centre: [number, number]; halfM: number; groundScale: number };

/** A place's name, where it stands on the land: `rank` 0 a hamlet, 1 a village, 2 a town, 3 a city. */
export type TownLabel = { name: string; rank: number; at: Vec3 };

/** What to draw, in ground metres from the land's middle (x east, z south). */
export type Towns = {
  /** Houses, as the props' stage takes them. */
  houses: Pine[];
  /** Each village's outline, for the pistes' picture. */
  villages: [number, number][][];
  /** The roads that matter, the smaller first, for the pistes' picture. */
  roads: { widthM: number; line: [number, number][] }[];
  labels: TownLabel[];
};

/** Tiles fetched at once, as the apps do. */
const AT_ONCE = 6;

/**
 * OpenFreeMap's tiles over the land, handed to the core as they come (the browser undoes their gzip);
 * null when its TileJSON can't be had. A tile that can't be had is left out. Free it after.
 */
export async function fetchTowns(land: TownLand): Promise<core.Towns | null> {
  const tilejson = await fetch(core.townTilejsonUrl())
    .then((r) => (r.ok ? r.text() : null))
    .catch(() => null);
  if (!tilejson) return null;
  const tiles = JSON.parse(core.townTiles(tilejson, JSON.stringify(land))) as { z: number; x: number; y: number; url: string }[];
  const towns = new core.Towns();
  let next = 0;
  const worker = async () => {
    while (next < tiles.length) {
      const { z, x, y, url } = tiles[next++]!;
      const pbf = await fetch(url)
        .then((r) => (r.ok ? r.arrayBuffer() : null))
        .catch(() => null);
      if (pbf) towns.provide(z, x, y, new Uint8Array(pbf));
    }
  };
  await Promise.all(Array.from({ length: AT_ONCE }, worker));
  return towns;
}

/** What the core makes of the tiles on the land, over its height grid, with the lifts' stations (on the land). */
export function buildTowns(towns: core.Towns, land: TownLand, grid: HeightGrid, stations: Vec3[]): Towns {
  const built = JSON.parse(
    towns.build(
      JSON.stringify(land),
      grid.heights,
      Float64Array.of(grid.n, grid.x0, grid.y0, grid.step),
      Float64Array.from(stations.flatMap((s) => [s[0], s[2]])),
    ),
  ) as { houses: number[][]; villages: [number, number][][]; roads: Towns['roads']; labels: TownLabel[] };
  return {
    // The stage draws a prop at its size over PROP_SIZE (a pine's size is its height); a house's is the instance's own.
    houses: built.houses.map(([x, y, z, yaw, size, shade]) => ({ foot: [x!, y!, z!], size: size! * PROP_SIZE, house: true, shade, yaw })),
    villages: built.villages,
    roads: built.roads,
    labels: built.labels,
  };
}
