// What HeightGridBuilder makes of made-up Terrarium tiles that hold every case it handles: a square
// across the seams at 20°E and 49°N, pixels kilometres deep, and an empty tile whose tile above is
// empty too. The tiles and what it makes of them are kept in shared/fixtures/heights, the contract
// for the Rust port; `npm run fixtures` writes them again. Also the land's size for each planned day.

import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { bytes, json, keep, SHARED } from '../core/fixtureFiles';
import { HeightGridBuilder, heightAt, raiseFlatLand, type TileId, terrainSize } from './heights.ts';

const OUT = join(SHARED, 'fixtures/heights');
const UNIT_M = 40_075_016.686;
const mercator = (lng: number, lat: number): [number, number] => {
  const phi = (lat * Math.PI) / 180;
  return [(lng + 180) / 360, (1 - Math.log(Math.tan(phi) + 1 / Math.cos(phi)) / Math.PI) / 2];
};

// The square: around 20°E 49°N, 2500 local units each way, 48 points a side, from zoom 13 tiles.
const ORIGIN = mercator(19.9, 49.1);
const [CX, CY] = mercator(20, 49).map((m, k) => (m - ORIGIN[k]!) * UNIT_M) as [number, number];
const [HALF, N, ZOOM] = [2500, 48, 13];

/** A made-up height at a place on the world (0 to 1 across), the same at every zoom. */
const heightOf = (u: number, v: number) => Math.round(1500 + 400 * Math.sin(u * 40_000) + 250 * Math.cos(v * 27_000) + 3000 * (u - 0.555));

/** A tile's pixels: Terrarium colors of heightOf, with a deep pixel here and there; or all black. */
function tile([z, x, y]: TileId, empty: boolean): Uint8ClampedArray {
  const data = new Uint8ClampedArray(256 * 256 * 4);
  for (let py = 0; py < 256; py++) {
    for (let px = 0; px < 256; px++) {
      const o = (py * 256 + px) * 4;
      data[o + 3] = 255;
      if (empty) continue;
      const [gx, gy] = [x * 256 + px, y * 256 + py];
      const deep = gx % 11 === 3 && gy % 7 === 2;
      const v = (deep ? -5000 : heightOf((gx + 0.5) / (256 * 2 ** z), (gy + 0.5) / (256 * 2 ** z))) + 32768;
      [data[o], data[o + 1], data[o + 2]] = [Math.floor(v / 256), v % 256, 0];
    }
  }
  return data;
}

const name = ([z, x, y]: TileId) => `${z}-${x}-${y}.rgba`;

describe('height fixtures', () => {
  it('builds the grid from the tiles it asks for', () => {
    const builder = new HeightGridBuilder({ origin: ORIGIN, unit_m: UNIT_M }, CX, CY, HALF, N, ZOOM);
    const rounds: TileId[][] = [];
    let first = true;
    for (let wanted = builder.wanted(); wanted.length > 0; wanted = builder.wanted()) {
      rounds.push(wanted);
      for (const id of wanted) {
        // The first tile asked for is empty, and so is the one above it: heights come from two zooms up.
        const empty = (first && id[0] === ZOOM) || id[0] === ZOOM - 1;
        first = false;
        const pixels = tile(id, empty);
        keep(join(OUT, 'tiles'), name(id), new Uint8Array(pixels.buffer));
        builder.provide(id, pixels);
      }
    }
    expect(rounds.map((r) => r[0]![0])).toEqual([13, 12, 11]);
    const grid = builder.build();
    keep(
      OUT,
      'grid.json',
      json({
        origin: ORIGIN,
        unit_m: UNIT_M,
        cx: CX,
        cy: CY,
        half: HALF,
        n: N,
        zoom: ZOOM,
        rounds,
        x0: grid.x0,
        y0: grid.y0,
        step: grid.step,
      }),
    );
    keep(OUT, 'heights.f32', bytes(grid.heights));
    // Heights between the grid's points, across it and off its edges.
    const at = Array.from({ length: 25 }, (_, k) => {
      const [x, y] = [grid.x0 - 100 + (k % 5) * 1300.3, grid.y0 - 100 + Math.floor(k / 5) * 1250.7];
      return [x, y, heightAt(grid, x, y)];
    });
    keep(OUT, 'height-at.json', json(at));
    const raised = new Float32Array(grid.heights);
    raiseFlatLand(raised, 2.5);
    keep(OUT, 'raised.f32', bytes(raised));
  });

  it("sizes each planned day's land", () => {
    const plans = join(SHARED, 'fixtures/plan');
    const days = ['hintertux-ski', 'kasprowy-zjazd-bike', 'bez-czasu-run', 'hintertux-przerwy-ski'];
    const sizes = Object.fromEntries(
      days.map((day) => {
        const plan = JSON.parse(readFileSync(join(plans, day, 'plan.json'), 'utf8'));
        return [day, terrainSize(plan)];
      }),
    );
    // Longer rides than the samples: coarser tiles, down to the coarsest.
    for (const halfM of [12_000, 40_000, 400_000]) sizes[`halfM ${halfM}`] = terrainSize({ halfM, groundScale: 0.66 });
    keep(OUT, 'sizes.json', json(sizes));
  });
});
