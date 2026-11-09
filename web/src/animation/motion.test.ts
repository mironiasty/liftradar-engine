// What createMotion() makes of the samples' days over made-up land: where the rider is, the parts of
// the day, a 45 second replay's pace and planned camera, and the figures through a fixed run of
// frames. The contract for the Rust port, kept in shared/fixtures/motion; `npm run fixtures` writes
// it again, and shared/fixtures/README.md describes the files.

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
import type { Stage } from './stage.ts';

const OUT = join(SHARED, 'fixtures/motion');
const PARTS = ['highlight', 'run', 'lift', 'rest'];

/** A ski day with lifts and highlights, one with a leap, a mountain bike ride (it climbs), a run. */
const CASES: [string, string, Activity][] = [
  ['hintertux-ski', 'samples/hintertux.gpx', 'ski'],
  ['hintertux-skok-ski', 'fixtures/inputs/hintertux-skok.gpx', 'ski'],
  ['hintertux-bike', 'samples/hintertux.gpx', 'bike'],
  ['kasprowy-zjazd-run', 'samples/kasprowy-zjazd.gpx', 'run'],
];

/** Made-up land over the plan's square: a slope with waves, n by n. */
function land(cx: number, cy: number, half: number, n = 161): HeightGrid {
  const step = (2 * half) / (n - 1);
  const heights = new Float32Array(n * n);
  for (let r = 0; r < n; r++)
    for (let c = 0; c < n; c++) heights[r * n + c] = 2000 - r * 3 + c * 1.5 + 40 * Math.sin(c / 9) * Math.cos(r / 13);
  return { n, heights, x0: cx - half, y0: cy - half, step };
}

describe('motion fixtures', () => {
  for (const [name, file, activity] of CASES) {
    const dir = join(OUT, name);

    it(`moves through ${name}`, async () => {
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
      const sampleS = day.meta.sample_s;
      keep(dir, 'input.json', json({ pxM, sizes, grid: { n: grid.n, x0: grid.x0, y0: grid.y0, step: grid.step } }));
      keep(dir, 'land.f32', bytes(grid.heights));
      keep(
        dir,
        'motion.json',
        json({
          viewYaw: motion.viewYaw,
          meanY: motion.meanY,
          duration: motion.duration,
          longestRun: motion.longestRun,
          packed: motion.packed,
        }),
      );
      keep(dir, 'points.f32', bytes(motion.points));
      keep(dir, 'framed.f64', bytes(Float64Array.from(motion.framed.flat())));

      // Every tick of the day: its part, how far you get, the hop a stop leaves, where you are, how far along, the sample.
      const ticks = Math.ceil(motion.duration / sampleS) + 1;
      const parts: number[] = [];
      const values: number[] = [];
      for (let k = 0; k < ticks; k++) {
        const t = k * sampleS;
        parts.push(PARTS.indexOf(motion.partOfDay(t)));
        values.push(motion.metresAt(t), motion.hopAt(t), ...motion.placeOf(t), motion.doneAt(t), motion.sampleAt(t));
      }
      keep(dir, 'parts.json', json(parts));
      keep(dir, 'ticks.f64', bytes(Float64Array.from(values)));

      // A 45 second replay: replay time to real time and back, and the replay's speed.
      const pace = motion.fitted(45);
      const paced: number[] = [pace.total];
      for (let k = 0; k < ticks; k++) paced.push(pace.clipAt(k * sampleS + 1), pace.rateAt(k * sampleS + 1));
      for (let clip = -0.5; clip < pace.total + 1; clip += 0.1) paced.push(pace.timeAt(clip));
      keep(dir, 'pace.f64', bytes(Float64Array.from(paced)));

      // Its planned camera, for a wide picture and a tall one.
      for (const [shape, aspect] of [
        ['wide', 16 / 9],
        ['tall', 9 / 16],
      ] as const) {
        const shot = motion.shotOf(45, aspect, {});
        const planned: number[] = [];
        for (let clip = -0.2; clip < pace.total + 0.5; clip += 1 / 15) {
          const { target, yaw, zoom, reach } = shot.at(clip);
          planned.push(...target, yaw, zoom, reach);
        }
        keep(dir, `shot-${shape}.f64`, bytes(Float64Array.from(planned)));
      }

      // The figures, frame by frame: who the camera follows, then each figure placed. A figure is
      // x, y, z, yaw, body, pitch, lean, crouch, r, g, b, day (-1 for none), phase, after a count.
      const figures: number[] = [];
      for (let k = 0; k < 120; k++) {
        const t = (motion.duration * k) / 120 + (k % 4) * 0.9;
        const dt = k % 15 === 0 ? 0 : 1 / 30 + (k % 3) * 0.02;
        const rate = k % 7 === 0 ? 400 : 30;
        const followed = motion.followed(t);
        figures.push(...followed.at, ...followed.heading);
        const placed: number[] = [];
        const stage = {
          skier: (f) => {
            placed.push(...f.at, f.yaw, f.body, f.pitch, f.lean, f.crouch, ...f.tint, f.day ?? -1, f.phase ?? Number.NaN);
          },
        } as Pick<Stage, 'skier'> as Stage;
        motion.placeFigures(stage, t, dt, rate, k * 0.3);
        figures.push(placed.length / 13, ...placed);
      }
      keep(dir, 'figures.f64', bytes(Float64Array.from(figures)));
      motion.free();
      lifts.free();
    });
  }
});
