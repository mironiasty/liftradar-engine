// What streetMap.ts makes of a made-up street map that holds every case it handles: water with a
// ferry line across it, an island and labels on it (thin and thick), water off the edge, forest, fields, a town with
// roofs, roads, text and the soft edges a picture's scaling leaves. And which tiles make the street
// map of each planned ride. Kept in shared/fixtures/street-map, the contract for the Rust port;
// `npm run fixtures` writes them again, and shared/fixtures/README.md describes the files.

import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { json, keep, SHARED } from '../core/fixtureFiles';
import { LOOK } from './look.ts';
import { mapTiles, paintStreetMap } from './streetMap.ts';

const OUT = join(SHARED, 'fixtures/street-map');
const N = 256;

type Rgb = [number, number, number];
// OpenStreetMap's colors, as its tiles have them.
const GROUND: Rgb = [242, 239, 233];
const FOREST: Rgb = [173, 209, 158];
const FIELD: Rgb = [238, 240, 213];
const MEADOW: Rgb = [205, 235, 176];
const TOWN: Rgb = [224, 223, 223];
const ROOF: Rgb = [217, 208, 201];
const ROAD: Rgb = [247, 250, 191];
const BIG_ROAD: Rgb = [232, 146, 162];
const WATER: Rgb = [170, 211, 223];
const TEXT: Rgb = [70, 70, 70];
const WATER_TEXT: Rgb = [70, 110, 150];
const FERRY: Rgb = [110, 110, 170];

/** A made-up street map, N by N: a few areas, roads, water and text, with a little noise. */
function madeUpMap(): Uint8Array {
  const rgba = new Uint8Array(N * N * 4);
  const at = (x: number, y: number): Rgb => {
    const lake = Math.hypot(x - 170, y - 80) < 48;
    const island = Math.hypot(x - 185, y - 70) < 9;
    // Thin text goes with the ferry line; a thick label stays land until it is told from an island.
    const label = (x >= 140 && x < 162 && y >= 95 && y < 100 && x % 3 !== 0) || (x >= 150 && x < 174 && y >= 104 && y < 113);
    const ferry = Math.abs(y - 0.4 * x - 10) < 1.7 && x > 125 && x < 215;
    const sea = x + y > 400;
    const seaLabel = x >= 215 && x < 235 && y >= 225 && y < 229;
    if ((lake && !island) || sea) {
      if (ferry && lake) return FERRY;
      if (label || seaLabel) return WATER_TEXT;
      return WATER;
    }
    if (island) return MEADOW;
    if (Math.abs(y - 160) < 1.5 || Math.abs(x - 100) < 1) return ROAD;
    if (Math.abs(x + 0.5 * y - 200) < 2) return BIG_ROAD;
    const letters = y >= 200 && y < 207 && x >= 20 && x < 70 && (x * 7 + y * 3) % 5 < 2;
    if (letters) return TEXT;
    if (x < 90 && y < 150) return FOREST;
    if (x < 90) return FIELD;
    if (y > 170 && x < 200) return (x >> 3) % 3 === 0 && (y >> 3) % 2 === 0 ? ROOF : TOWN;
    return GROUND;
  };
  for (let y = 0; y < N; y++) {
    for (let x = 0; x < N; x++) {
      // A pixel and its neighbours blended, as a scaled tile's edges are, and a little noise.
      const [a, b] = [at(x, y), at(x + 1, y)];
      const blend = (x * 13 + y * 7) % 4 === 0 ? 0.5 : 0;
      const noise = ((x * 31 + y * 17) % 5) - 2;
      const k = (y * N + x) * 4;
      for (let c = 0; c < 3; c++) rgba[k + c] = Math.max(0, Math.min(255, Math.round(a[c]! * (1 - blend) + b[c]! * blend) + noise));
      rgba[k + 3] = 255;
    }
  }
  return rgba;
}

describe('street map fixtures', () => {
  it('repaints the map and marks its water', () => {
    const rgba = madeUpMap();
    keep(OUT, 'map.rgba', rgba.slice());
    const props = paintStreetMap(rgba, N);
    keep(OUT, 'painted.rgba', rgba);
    keep(OUT, 'props.u8', props);
    // The lake and the sea are water, the island and the label's place not water and water.
    const alpha = (x: number, y: number) => rgba[(y * N + x) * 4 + 3]!;
    expect(alpha(170, 110)).toBeGreaterThan(0);
    expect(alpha(185, 70)).toBe(0);
    expect(alpha(150, 97)).toBeGreaterThan(0);
    expect(alpha(162, 108)).toBeGreaterThan(0);
    expect(alpha(225, 227)).toBeGreaterThan(0);
    expect(props[40 * N + 40]).toBe(1); // forest
    expect(props[200 * N + 150]).toBe(2); // town
  });

  it('picks the tiles of each planned ride', () => {
    const rides = ['kasprowy-zjazd-bike', 'kasprowy-zjazd-run', 'bez-czasu-run'];
    const tiles = Object.fromEntries(
      rides.map((ride) => {
        const plan = JSON.parse(readFileSync(join(SHARED, 'fixtures/plan', ride, 'plan.json'), 'utf8'));
        const [file, sport] = [ride.slice(0, ride.lastIndexOf('-')), ride.slice(ride.lastIndexOf('-') + 1)];
        const meta = JSON.parse(readFileSync(join(SHARED, 'fixtures/core', file, `prepare-${sport}.json`), 'utf8'));
        const [cx, cy] = plan.centre;
        const half = plan.halfM / plan.groundScale;
        return [ride, { cx, cy, half, size: LOOK.rides.mapPx, ...mapTiles(meta, cx, cy, half, LOOK.rides.mapPx) }];
      }),
    );
    keep(OUT, 'tiles.json', json(tiles));
  });
});
