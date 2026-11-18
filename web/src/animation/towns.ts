// The towns round a resort, as the apps' 3D view has them (trailrider-ffi resort.rs and scene.rs): a
// village's patch on the snow and its houses, the roads that matter, and the places' names written
// over the land. Which buildings make a village, which roads are kept and which names are shown is the
// core's (core/trailrider-core/src/towns.rs, through core/trailrider-wasm/src/towns.rs); this fetches
// OpenFreeMap's tiles for it, and picks the names to write each frame.

import * as core from '../core/wasm/core.js';
import type { HeightGrid } from './heights.ts';
import { PROP_SIZE } from './models.ts';
import { projectToScreen } from './orbit.ts';
import type { Pine, Vec3 } from './stage.ts';

/** A resort's land, as the core's resort view has it. */
export type TownLand = { origin: [number, number]; unitM: number; centre: [number, number]; halfM: number; groundScale: number };

/** A place's name, where it stands on the land: `rank` 0 a hamlet, 1 a village, 2 a town, 3 a city. */
export type TownLabel = { name: string; rank: number; at: Vec3 };
/** A name to write this frame, centred at `x, y` on the canvas (CSS pixels); `major` for a village or bigger. */
export type ScreenLabel = { name: string; x: number; y: number; major: boolean };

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

/** A name is written this far over its place, so a fold of the land in front doesn't hide it. */
const LABEL_RISE_M = 30;
/** Steps of the way to the eye tested against the land. */
const LABEL_STEPS = 40;
/** At most this many names at once. */
const MOST_LABELS = 24;
/** How far a name is written, as many times the whole resort's view: a hamlet's nearer, a town's further. */
const REACH = [0.8, 2, 4, 4];

/**
 * The names to write this frame (as the core's screen_labels, trailrider-ffi scene.rs): those in front
 * of the camera and on the canvas, not behind the land, nor too far for their size; the bigger places
 * first, then the nearer, each left out where it would cover one already written.
 */
export function screenLabels(
  labels: TownLabel[],
  viewProj: Parameters<typeof projectToScreen>[0],
  eye: Vec3,
  w: number,
  h: number,
  wide: number,
  heightAt: (x: number, z: number) => number,
): ScreenLabel[] {
  const seen: { far: number; name: string; rank: number; x: number; y: number }[] = [];
  for (const { name, rank, at } of labels) {
    const p: Vec3 = [at[0], at[1] + LABEL_RISE_M, at[2]];
    const far = Math.hypot(p[0] - eye[0], p[1] - eye[1], p[2] - eye[2]);
    if (far > wide * REACH[rank]!) continue;
    const s = projectToScreen(viewProj, [...p], w, h);
    if (!s || s.x < 0 || s.x > w || s.y < 0 || s.y > h) continue;
    let hidden = false;
    for (let k = 1; k < LABEL_STEPS && !hidden; k++) {
      const t = k / LABEL_STEPS;
      const q = [p[0] + (eye[0] - p[0]) * t, p[1] + (eye[1] - p[1]) * t, p[2] + (eye[2] - p[2]) * t];
      hidden = heightAt(q[0]!, q[2]!) > q[1]!;
    }
    if (!hidden) seen.push({ far, name, rank, x: s.x, y: s.y });
  }
  seen.sort((a, b) => b.rank - a.rank || a.far - b.far);
  const boxes: [number, number, number, number][] = [];
  const out: ScreenLabel[] = [];
  for (const { name, rank, x, y } of seen) {
    const major = rank > 0;
    const halfW = [...name].length * (major ? 4.2 : 3.6) + 10;
    const b: [number, number, number, number] = [x - halfW, y - 13, x + halfW, y + 13];
    if (boxes.some((o) => b[0] < o[2] && o[0] < b[2] && b[1] < o[3] && o[1] < b[3])) continue;
    boxes.push(b);
    out.push({ name, x, y, major });
    if (out.length >= MOST_LABELS) break;
  }
  return out;
}
