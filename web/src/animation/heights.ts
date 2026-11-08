// The land's heights over the square around a day, from the free Terrarium elevation tiles. Building
// them is the Rust core's (core/trailrider-core/src/heights.rs), run as WebAssembly: the platform
// fetches and decodes the tiles a HeightGridBuilder asks for, hands it their pixels, and builds the
// grid once it wants no more. Reading the grid at a place is each engine's own.

import * as core from '../core/wasm/core.js';
import type { DayMeta } from './common.ts';
import type { DayPlan } from './plan.ts';

export type HeightGrid = {
  n: number; // grid is n x n
  heights: Float32Array; // row-major, row = local y (south), column = local x (east)
  x0: number;
  y0: number; // local mercator metres of grid[0][0]
  step: number; // local units between grid points
};

/** A tile: zoom, x, y. */
export type TileId = [number, number, number];

/** Where a Terrarium tile is. */
export const heightTileUrl = ([z, x, y]: TileId) => core.heightTileUrl(z, x, y);

/** The grid for a day's land: `n` points a side over half-width `half` (the samples' units), from tiles at `zoom`. */
export function terrainSize({ halfM, groundScale }: Pick<DayPlan, 'halfM' | 'groundScale'>) {
  const [n, zoom, half] = core.terrainSize(halfM, groundScale);
  return { n: n!, zoom: zoom!, half: half! };
}

/**
 * Builds a height grid from the tiles it asks for: an empty tile asks for the one above it. Its
 * WebAssembly is let go once built.
 */
export class HeightGridBuilder {
  private readonly builder: core.HeightGridBuilder;

  constructor(meta: Pick<DayMeta, 'origin' | 'unit_m'>, cx: number, cy: number, half: number, n: number, zoom: number) {
    this.builder = new core.HeightGridBuilder(Float64Array.from(meta.origin), meta.unit_m, cx, cy, half, n, zoom);
  }

  /** The tiles it still wants, in the order it asked for them. */
  wanted(): TileId[] {
    const flat = this.builder.wanted();
    return Array.from({ length: flat.length / 3 }, (_, k) => [flat[k * 3]!, flat[k * 3 + 1]!, flat[k * 3 + 2]!]);
  }

  /** A tile's pixels, RGBA, 256 by 256. */
  provide([z, x, y]: TileId, rgba: Uint8ClampedArray) {
    this.builder.provide(z, x, y, new Uint8Array(rgba.buffer, rgba.byteOffset, rgba.byteLength));
  }

  /** The grid, once it wants no more tiles. */
  build(): HeightGrid {
    const grid = this.builder.build();
    try {
      const [n, x0, y0, step] = grid.frame;
      return { n: n!, heights: grid.heights, x0: x0!, y0: y0!, step: step! };
    } finally {
      grid.free();
      this.builder.free();
    }
  }
}

/**
 * Flat land gets taller hills, from the lowest ground up so water stays where it is, up to `most`
 * times: a ride on a street map. Only flat land: real mountains made taller would hide the rider.
 */
export const raiseFlatLand = (heights: Float32Array, most: number) => core.raiseFlatLand(heights, most);

/** Bilinear height at a local position (clamped to the grid). */
export function heightAt(grid: HeightGrid, x: number, y: number) {
  const fx = Math.min(grid.n - 1.001, Math.max(0, (x - grid.x0) / grid.step));
  const fy = Math.min(grid.n - 1.001, Math.max(0, (y - grid.y0) / grid.step));
  const c = Math.floor(fx),
    r = Math.floor(fy),
    tx = fx - c,
    ty = fy - r;
  const h = (rr: number, cc: number) => grid.heights[rr * grid.n + cc]!;
  return (h(r, c) * (1 - tx) + h(r, c + 1) * tx) * (1 - ty) + (h(r + 1, c) * (1 - tx) + h(r + 1, c + 1) * tx) * ty;
}
