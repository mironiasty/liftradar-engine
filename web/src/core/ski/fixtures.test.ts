// What recognise() makes of the samples' ski days, on liftradar.eu's real tiles under them (kept
// in shared/fixtures/inputs/ski): the contract for the Rust port, kept in shared/fixtures/ski. And
// what the core makes of a resort seen on its own (resortView), kept in shared/fixtures/resorts.
// `npm run fixtures` writes them again after a deliberate change; shared/fixtures/README.md
// describes the files.

// prepare() reads the date on the browser's clock: pin it, before any Date is made.
process.env.TZ = 'Europe/Warsaw';

import { existsSync, readFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import { describe, it } from 'vitest';
import { LOOK } from '../../animation/look';
import { bytes, fixtureLiftradar, json, keep, SHARED } from '../fixtureFiles';
import { parseGpx } from '../gpx';
import { prepare } from '../prepare';
import * as core from '../wasm/core.js';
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

/** Resorts seen on their own (the core's ski::resort_view), on the kept resorts.geojson and tiles. */
const RESORTS = ['at/hintertux', 'pl/kasprowy-wierch'];
const INPUTS = join(SHARED, 'fixtures/inputs/ski');

describe('resort view fixtures', () => {
  for (const id of RESORTS) {
    const dir = join(SHARED, 'fixtures/resorts', id.replace('/', '-'));

    it(`sees ${id} on its own`, () => {
      const place = core.findResort(readFileSync(join(INPUTS, 'resorts.geojson'), 'utf8'), id)!;
      keep(dir, 'place.json', json(JSON.parse(place)));
      const xy = core.resortTiles(place);
      const tiles = Array.from({ length: xy.length / 2 }, (_, k) => [xy[2 * k]!, xy[2 * k + 1]!]);
      keep(dir, 'tiles.json', json(tiles));
      const meta = JSON.parse(readFileSync(join(INPUTS, 'meta.json'), 'utf8')) as { attribution: string };
      const texts = tiles.map(([x, y]) => {
        const path = join(INPUTS, `10/${x}/${y}.json`);
        return existsSync(path) ? readFileSync(path, 'utf8') : '';
      });
      const merged = core.mergeSkiTiles(meta.attribution, texts);
      try {
        keep(dir, 'view.json', json(JSON.parse(merged.resortView(place, LOOK.resort.marginM)!)));
      } finally {
        merged.free();
      }
    });
  }
});
