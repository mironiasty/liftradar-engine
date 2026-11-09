// What the camera makes of the samples' days, in motion over the made-up land of the lifts: the
// wide view's distance for three pictures, and each frame's view through 150 frames that switch
// between a planned shot and following you, with the user's orbit turning and zooming on top. The
// contract for the Rust port, kept in shared/fixtures/camera; `npm run fixtures` writes it again.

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
import { createRig, fitDistance, type View, viewProjection } from './camera.ts';
import type { Day } from './common.ts';
import type { HeightGrid } from './heights.ts';
import { buildLifts } from './lifts.ts';
import { LOOK } from './look.ts';
import { createMotion } from './motion.ts';
import { planDay } from './plan.ts';

const OUT = join(SHARED, 'fixtures/camera');
const PICTURES: [number, number][] = [
  [1400, 900],
  [900, 1600],
  [640, 360],
];

const CASES: [string, string, Activity][] = [
  ['hintertux-ski', 'samples/hintertux.gpx', 'ski'],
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

const flatView = (v: View) => [...v.target, v.distance, v.yaw, v.pitch];

describe('camera fixtures', () => {
  for (const [name, file, activity] of CASES) {
    const dir = join(OUT, name);

    it(`frames ${name}`, async () => {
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

      // The wide view, fitted to each picture.
      const wide: View = { target: [0, motion.meanY, 0], distance: plan.halfM * 2.5, yaw: motion.viewYaw, pitch: 0.55 };
      keep(dir, 'wide.json', json({ wide, fitted: PICTURES.map(([w, h]) => fitDistance(wide, motion.framed, w, h)) }));
      wide.distance = fitDistance(wide, motion.framed, 1400, 900);

      // The frames: planned for the first 60, following for the next 50, planned again; the user's
      // orbit turning and zooming; a jump now and then.
      const rig = createRig();
      const pace = motion.fitted(45);
      const shot = motion.shotOf(45, 1400 / 900, {});
      const views: number[] = [];
      for (let k = 0; k < 150; k++) {
        const dt = k % 25 === 0 ? 0 : 1 / 30 + (k % 3) * 0.01;
        const cam: View = { target: [0, 0, 0], distance: wide.distance * (0.12 + 0.002 * k), yaw: 0.01 * k - 0.4, pitch: 0.75 - 0.001 * k };
        const clip = (pace.total * k) / 150;
        const t = pace.timeAt(clip);
        let view: View;
        if (k < 60 || k >= 110) view = rig.planned(cam, wide, shot.at(clip), clip, pace.total, dt);
        else {
          const { at, heading } = motion.followed(t);
          view = rig.follow(cam, at, heading, dt);
        }
        views.push(...flatView(view));
        if (k % 30 === 0) views.push(...viewProjection(view, 1400 / 900));
      }
      keep(dir, 'views.f64', bytes(Float64Array.from(views)));
      rig.free();
      motion.free();
      lifts.free();
    });
  }
});
