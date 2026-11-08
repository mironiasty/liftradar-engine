// What recognise() makes of the samples' ski days, on liftradar.eu's real tiles under them (kept
// in shared/fixtures/inputs/ski): the contract for the Rust port, kept in shared/fixtures/ski.
// `npm run fixtures` writes them again after a deliberate change; shared/fixtures/README.md
// describes the files.

// prepare() reads the date on the browser's clock: pin it, before any Date is made.
process.env.TZ = 'Europe/Warsaw';

import { readFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import { describe, it } from 'vitest';
import { bytes, fixtureLiftradar, json, keep, SHARED } from '../fixtureFiles';
import { parseGpx } from '../gpx';
import { prepare } from '../prepare';
import { loadSkiData, recognise, tilesFor } from '.';
import type { SkiData } from './types';

const OUT = join(SHARED, 'fixtures/ski');

/** Ski days to recognise: lifts ridden, pistes and descents, and a day with no lift (the resort by where it is). */
const CASES = ['samples/hintertux.gpx', 'fixtures/inputs/hintertux-przerwy.gpx', 'samples/kasprowy-zjazd.gpx'];

/** Where `item` is in `list`: the same content, as the core makes a copy of what it reads. */
const indexIn = <T>(list: T[], item: T) => {
  const wanted = JSON.stringify(item);
  return list.findIndex((other) => JSON.stringify(other) === wanted);
};

describe('ski fixtures', () => {
  for (const file of CASES) {
    const name = basename(file).replace(/\.gpx$/, '');
    const dir = join(OUT, name);

    it(`recognises ${name}`, async () => {
      const day = prepare(parseGpx(readFileSync(join(SHARED, file), 'utf8'), basename(file)).points, 'ski');
      keep(dir, 'tiles.json', json(tilesFor(day)));

      // The tiles merged: every lift, area and run once, in this order (rides and stretches point into it).
      const data = (await loadSkiData(day, fixtureLiftradar([]))) as SkiData;
      const keyOf = (item: { osm?: string; name?: string }) => item.osm ?? item.name ?? null;
      keep(dir, 'merged.json', json({ lifts: data.lifts.map(keyOf), areas: data.areas.map(keyOf), runs: data.runs.map(keyOf) }));

      const requests: string[] = [];
      const found = await recognise(day, fixtureLiftradar(requests));
      keep(dir, 'requests.json', json(requests));
      keep(
        dir,
        'recognised.json',
        json({
          rides: found.rides.map(({ from, to, lift }) => ({ from, to, lift: indexIn(data.lifts, lift) })),
          resort: found.resort,
          attribution: found.attribution,
          lifts: found.day.meta.lifts ?? null,
          descents: found.descents && {
            stretches: found.descents.stretches.map(({ run, ...s }) => ({ ...s, run: run && indexIn(data.runs, run) })),
            metres: found.descents.metres,
          },
        }),
      );
      keep(dir, 'pistes.json', json(found.day.meta.pistes ?? null));
      keep(dir, 'samples.f32', bytes(found.day.samples));
      keep(dir, 'stretch-at.i32', bytes(found.descents?.stretchAt ?? new Int32Array()));
    });
  }
});
