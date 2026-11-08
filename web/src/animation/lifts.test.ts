// What buildLifts() makes of the samples' ski days, over made-up land, and where its chairs and the
// rider are through a fixed run of frames: the contract for the Rust port, kept in
// shared/fixtures/lifts. `npm run fixtures` writes them again; shared/fixtures/README.md describes
// the files.

// prepare() reads the date on the browser's clock: pin it, before any Date is made.
process.env.TZ = 'Europe/Warsaw';

import { readFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import { describe, it } from 'vitest';
import { bytes, fixtureLiftradar, json, keep, SHARED } from '../core/fixtureFiles';
import { parseGpx } from '../core/gpx';
import { prepare } from '../core/prepare';
import { recognise } from '../core/ski';
import type { Day } from './common.ts';
import type { HeightGrid } from './heights.ts';
import { buildLifts } from './lifts.ts';
import { planDay } from './plan.ts';
import type { Stage } from './stage.ts';

const OUT = join(SHARED, 'fixtures/lifts');
const KINDS = ['chair', 'gondola', 'tbar'];

/** Ski days: lifts found on the map, the same rides on no map (joined by their lines, middle stations), a lift ridden unrecorded. */
const CASES: [string, string, boolean][] = [
  ['hintertux', 'samples/hintertux.gpx', true],
  ['hintertux-unmatched', 'samples/hintertux.gpx', false],
  ['hintertux-przerwy', 'fixtures/inputs/hintertux-przerwy.gpx', true],
];

/** Made-up land over the plan's square: a slope with waves, n by n. */
function land(cx: number, cy: number, half: number, n = 161): HeightGrid {
  const step = (2 * half) / (n - 1);
  const heights = new Float32Array(n * n);
  for (let r = 0; r < n; r++)
    for (let c = 0; c < n; c++) heights[r * n + c] = 2000 - r * 3 + c * 1.5 + 40 * Math.sin(c / 9) * Math.cos(r / 13);
  return { n, heights, x0: cx - half, y0: cy - half, step };
}

/** The frames played: replay time, real seconds since the last frame, the chairs' sway clock, whether you ski. */
const frames = (duration: number) =>
  Array.from({ length: 80 }, (_, k) => {
    const t = (duration * k) / 80 + (k % 3) * 0.7;
    return [t, k % 10 === 0 ? 0 : 1 / 30 + (k % 4) * 0.01, k * 0.37, k % 17 !== 5] as [number, number, number, boolean];
  });

describe('lift fixtures', () => {
  for (const [name, file, matched] of CASES) {
    const dir = join(OUT, name);

    it(`builds the lifts of ${name}`, async () => {
      const prepared = prepare(parseGpx(readFileSync(join(SHARED, file), 'utf8'), basename(file)).points, 'ski');
      let day: Day = prepared;
      if (matched) day = (await recognise(prepared, fixtureLiftradar())).day;
      const plan = planDay(day)!;
      const [cx, cy] = plan.centre;
      const grid = land(cx, cy, plan.halfM / plan.groundScale);
      const sizes = { cableHeight: 27 * 1.9, cableGap: 8 * 1.9, pylonSpacing: 100 * 1.9, chairSpacing: 52 * 1.9, middleGap: 34 * 1.9 };
      keep(dir, 'input.json', json({ sizes, grid: { n: grid.n, x0: grid.x0, y0: grid.y0, step: grid.step } }));
      keep(dir, 'land.f32', bytes(grid.heights));
      const lifts = buildLifts(day.meta, plan.samples, day.altitude, cx, cy, plan.groundScale, grid, plan.dayStart, sizes, 1);

      const kind = (k: string) => KINDS.indexOf(k);
      keep(
        dir,
        'lifts.json',
        json({
          stations: lifts.stations.map((s) => ({ ...s, kind: kind(s.kind) })),
          parts: Object.fromEntries(
            Object.entries(lifts.parts).map(([k, p]) => [
              k,
              { pylons: p.pylons, stations: p.stations.map((s) => ({ ...s, kind: undefined })), chairs: p.chairs },
            ]),
          ),
        }),
      );
      keep(dir, 'cables.f32', bytes(lifts.cables));
      keep(dir, 'paths.f64', bytes(Float64Array.from(lifts.paths.flat())));

      // The chairs, frame by frame: x, y, z, yaw, pitch, occupied, kind, stretch (NaN for none), after a count.
      const duration = Math.max(...plan.runs.map((r) => r.start_tod + r.count * day.meta.sample_s)) - plan.dayStart + 60;
      const placed: number[] = [];
      const riders: unknown[] = [];
      for (const [t, dt, sway, skied] of frames(duration)) {
        const chairs: number[] = [];
        const stage = {
          chair: ({ at, yaw, pitch, occupied, kind: k, stretch }) => {
            chairs.push(...at, yaw, pitch, occupied ? 1 : 0, kind(k ?? 'chair'), stretch ?? Number.NaN);
          },
        } as Pick<Stage, 'chair'> as Stage;
        lifts.placeChairs(stage, t, 0, sway, skied, dt);
        placed.push(chairs.length / 8, ...chairs);
        riders.push({ t, ...lifts.riderAt(t, 0), place: lifts.riderPlace(t, 0) });
      }
      keep(dir, 'chairs.f64', bytes(Float64Array.from(placed)));
      keep(dir, 'riders.json', json(riders));
    });
  }
});
