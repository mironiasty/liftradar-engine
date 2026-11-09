// What stands on the land around the samples' days, over the made-up land of the lifts: pines on ski
// days, clear of runs, lifts and pistes; trees and houses on a ride's made-up street map. The
// contract for the Rust port, kept in shared/fixtures/props; `npm run fixtures` writes it again, and
// shared/fixtures/README.md describes the files.

// prepare() reads the date on the browser's clock: pin it, before any Date is made.
process.env.TZ = 'Europe/Warsaw';

import { readFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import { describe, it } from 'vitest';
import { bytes, fixtureLiftradar, json, keep, SHARED } from '../core/fixtureFiles';
import { parseGpx } from '../core/gpx';
import type { Activity } from '../core/model';
import { prepare } from '../core/prepare';
import { recognise } from '../core/ski';
import type { Day } from './common.ts';
import type { HeightGrid } from './heights.ts';
import { buildLifts } from './lifts.ts';
import { LOOK } from './look.ts';
import { createMotion } from './motion.ts';
import { planDay } from './plan.ts';
import { type PropLand, pisteTest, scatterPines, scatterProps } from './props.ts';
import type { Pine } from './stage.ts';

const OUT = join(SHARED, 'fixtures/props');
const PISTE_PX = 2048;

/** Ski days with pistes (Hintertux, with lifts; Kasprowy, with none), and a ride on a street map. */
const CASES: [string, string, Activity][] = [
  ['hintertux-ski', 'samples/hintertux.gpx', 'ski'],
  ['kasprowy-zjazd-ski', 'samples/kasprowy-zjazd.gpx', 'ski'],
  ['kasprowy-zjazd-bike', 'samples/kasprowy-zjazd.gpx', 'bike'],
];

/** Made-up land over the plan's square: a slope with waves, n by n, across the treeline. */
function land(cx: number, cy: number, half: number, n = 161): HeightGrid {
  const step = (2 * half) / (n - 1);
  const heights = new Float32Array(n * n);
  for (let r = 0; r < n; r++)
    for (let c = 0; c < n; c++) heights[r * n + c] = 2000 - r * 3 + c * 1.5 + 40 * Math.sin(c / 9) * Math.cos(r / 13);
  return { n, heights, x0: cx - half, y0: cy - half, step };
}

/** A made-up street map's props: bands of forest, blocks of town, nothing elsewhere. */
function streetMap(n = 512): PropLand {
  const props = new Uint8Array(n * n);
  for (let r = 0; r < n; r++)
    for (let c = 0; c < n; c++) props[r * n + c] = Math.sin(c / 23 + r / 41) > 0.4 ? 1 : (r >> 5) % 3 === 1 && (c >> 5) % 4 === 2 ? 2 : 0;
  return { n, props };
}

const flat = (pines: Pine[]) => Float64Array.from(pines.flatMap((p) => [...p.foot, p.size, p.house ? 1 : 0, p.shade ?? -1]));

describe('prop fixtures', () => {
  for (const [name, file, activity] of CASES) {
    const dir = join(OUT, name);

    it(`places what stands around ${name}`, async () => {
      const prepared = prepare(parseGpx(readFileSync(join(SHARED, file), 'utf8'), basename(file)).points, activity);
      const day: Day = activity === 'ski' ? (await recognise(prepared, fixtureLiftradar())).day : prepared;
      const plan = planDay(day)!;
      const [cx, cy] = plan.centre;
      const grid = land(cx, cy, plan.halfM / plan.groundScale);
      const pxM = ((2 * plan.halfM) / 1000) * LOOK.figureScale;
      const { cableHeight, cableGap, chairSpacing, middleGap, pylonSpacing } = LOOK.lift3d;
      const sizes = {
        cableHeight: cableHeight * pxM,
        cableGap: cableGap * pxM,
        pylonSpacing: pylonSpacing * pxM,
        chairSpacing: chairSpacing * pxM,
        middleGap: middleGap * pxM,
      };
      const lifts = buildLifts(day.meta, plan.samples, day.altitude, cx, cy, plan.groundScale, grid, plan.dayStart, sizes, 1);
      const motion = createMotion(day, grid, lifts, pxM);
      const look = { pines: LOOK.pines, props: LOOK.rides.props, widthM: LOOK.pistes.widthM, pixelM: (2 * plan.halfM) / PISTE_PX };
      keep(dir, 'input.json', json({ pxM, look, grid: { n: grid.n, x0: grid.x0, y0: grid.y0, step: grid.step } }));
      keep(dir, 'land.f32', bytes(grid.heights));

      if (activity === 'ski') {
        const spec = {
          pistes: day.meta.pistes ?? [],
          centre: plan.centre,
          groundScale: plan.groundScale,
          widthM: look.widthM,
          pixelM: look.pixelM,
        };
        const onPiste = pisteTest(spec);
        // The piste test over the square, every 25 m.
        const tested: number[] = [];
        for (let z = -plan.halfM; z <= plan.halfM; z += 25)
          for (let x = -plan.halfM; x <= plan.halfM; x += 25) tested.push(onPiste(x, z) ? 1 : 0);
        keep(dir, 'on-piste.json', json(tested));
        const pines = scatterPines(grid, motion.points, lifts.paths, plan.groundScale, pxM, motion.viewYaw, look.pines, spec);
        onPiste.free();
        keep(dir, 'pines.f64', bytes(flat(pines)));
      } else {
        const map = streetMap();
        keep(dir, 'street-map.u8', map.props);
        const props = scatterProps(grid, motion.points, map, plan.groundScale, pxM, motion.viewYaw, look.props);
        keep(dir, 'pines.f64', bytes(flat(props)));
      }
      motion.free();
      lifts.free();
    });
  }
});
