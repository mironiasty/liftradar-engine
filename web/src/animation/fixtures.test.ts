// What planDay() and sunPosition() make of the samples' days, prepared and (ski days) recognised as
// the app does: the contract for the Rust port, kept in shared/fixtures/plan. `npm run fixtures`
// writes them again after a deliberate change; shared/fixtures/README.md describes the files.

// prepare() reads the date on the browser's clock: pin it, before any Date is made.
process.env.TZ = 'Europe/Warsaw';

import { readFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import { describe, it } from 'vitest';
import type { Activity } from '../animation-api';
import { bytes, fixtureLiftradar, json, keep, ridden, SHARED } from '../core/fixtureFiles';
import { parseGpx } from '../core/gpx';
import { prepare } from '../core/prepare';
import { recognise } from '../core/ski';
import { planDay } from './plan.ts';
import { sunPosition } from './sun.ts';

const OUT = join(SHARED, 'fixtures/plan');

/**
 * Ski days with lifts, gaps and stops (hintertux-skok: hintertux without points 2300-2599, 1.6 km
 * of a run, a gap too long to glide over); a ride and a run (one long run, more land); a file with no heights (one run).
 */
const CASES: [string, Activity][] = [
  ['samples/hintertux.gpx', 'ski'],
  ['fixtures/inputs/hintertux-przerwy.gpx', 'ski'],
  ['fixtures/inputs/hintertux-skok.gpx', 'ski'],
  ['samples/kasprowy-zjazd.gpx', 'ski'],
  ['samples/kasprowy-zjazd.gpx', 'bike'],
  ['samples/kasprowy-zjazd.gpx', 'run'],
  ['samples/bez-czasu.gpx', 'ski'],
  ['samples/bez-czasu.gpx', 'run'],
];

/** The sun every quarter of an hour of the day's date, at the middle of its route. */
const SUN_STEP_S = 900;

describe('plan fixtures', () => {
  for (const [file, activity] of CASES) {
    const name = `${basename(file).replace(/\.gpx$/, '')}-${activity}`;
    const dir = join(OUT, name);

    it(`plans ${name}`, async () => {
      const prepared = prepare(parseGpx(readFileSync(join(SHARED, file), 'utf8'), basename(file)).points, activity);
      const day = activity === 'ski' ? ridden((await recognise(prepared, fixtureLiftradar())).day) : prepared;
      const plan = planDay(day);
      if (!plan) {
        keep(dir, 'plan.json', json(null));
        return;
      }
      const { samples, track, ...rest } = plan;
      keep(dir, 'plan.json', json({ ...rest, ticks: track.x.length, leaps: track.leaps, stops: track.stops }));
      keep(dir, 'samples.f32', bytes(samples));
      keep(dir, 'track-x.f64', bytes(track.x));
      keep(dir, 'track-y.f64', bytes(track.y));
      const [lng, lat] = plan.lngLat;
      const sun = Array.from({ length: 86_400 / SUN_STEP_S }, (_, k) => {
        const { elevation, azimuth } = sunPosition(day.meta.date, lat, lng, k * SUN_STEP_S, day.meta.utc_offset_s / 3600);
        return [elevation, azimuth];
      });
      keep(dir, 'sun.json', json(sun));
    });
  }
});
