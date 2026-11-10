// A ride's street map, from OpenStreetMap's tiles: which tiles make the picture and where each goes,
// and the picture repainted in flat cartoon colors (LOOK.rides.land), its water marked and what may
// stand on each pixel. That is the Rust core's (core/trailrider-core/src/street_map.rs), run as
// WebAssembly: the platform fetches the tiles, decodes them and draws them where it says
// (terrain.ts), and hands it the picture.

import * as core from '../core/wasm/core.js';
import type { DayMeta } from './common.ts';

/** The picture's color under the tiles, where none was drawn. */
export const MAP_BACKGROUND = core.mapBackground();

/** Where a street map's tile is. */
export const mapTileUrl = (zoom: number, x: number, y: number) => core.mapTileUrl(zoom, x, y);

/** A tile of the street map, and where it is drawn on the picture: from `left`, `top`, `size` pixels a side. */
export type MapTile = { x: number; y: number; left: number; top: number; size: number };

/** The tiles that make the street map of a square area, `size` pixels wide, at one zoom. */
export function mapTiles(meta: Pick<DayMeta, 'origin' | 'unit_m'>, cx: number, cy: number, half: number, size: number) {
  const flat = core.mapTiles(Float64Array.from(meta.origin), meta.unit_m, cx, cy, half, size);
  const tiles: MapTile[] = [];
  for (let k = 1; k < flat.length; k += 5) {
    tiles.push({ x: flat[k]!, y: flat[k + 1]!, left: flat[k + 2]!, top: flat[k + 3]!, size: flat[k + 4]! });
  }
  return { zoom: flat[0]!, tiles };
}

/**
 * Repaints the street map, `n` by `n` RGBA pixels north up, in place: flat cartoon colors, and in
 * the alpha each pixel's distance from land, up to 255 (0 is land). Gives what may stand on each
 * pixel: NONE, FOREST or HOUSE (props.ts).
 */
export function paintStreetMap(rgba: Uint8ClampedArray | Uint8Array, n: number): Uint8Array {
  return core.paintStreetMap(new Uint8Array(rgba.buffer, rgba.byteOffset, rgba.byteLength), n);
}
