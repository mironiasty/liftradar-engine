// What parseGpx and prepare (the Rust core, as WebAssembly) make of each sample, kept in
// shared/fixtures/core: the TypeScript they replaced wrote them first, and the native core is held
// to them too. This test checks the WebAssembly still makes exactly that; `npm run fixtures`
// writes them again after a deliberate change. shared/fixtures/README.md describes the files.

// The core reads the date and UTC offset on the browser's clock: pin it, before any Date is made.
process.env.TZ = 'Europe/Warsaw';

import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { GpxError, parseGpx } from './gpx';
import type { Activity } from './model';
import { prepare } from './prepare';

const SHARED = join(__dirname, '../../../shared');
const OUT = join(SHARED, 'fixtures/core');
const UPDATE = process.env.UPDATE_FIXTURES === '1';

/**
 * Each file (in shared/), prepared as each sport worth checking: its own, and the others where they
 * take another path. hintertux-przerwy is a stretch of hintertux with a lift ridden on a paused
 * watch after 5 minutes' queueing, and a run not recorded: the gaps prepare() has to fill or hide.
 */
const CASES: { file: string; activities: Activity[] }[] = [
  { file: 'samples/kasprowy-zjazd.gpx', activities: ['ski', 'board', 'bike', 'run'] },
  { file: 'samples/hintertux.gpx', activities: ['ski'] },
  { file: 'fixtures/inputs/hintertux-przerwy.gpx', activities: ['ski'] },
  { file: 'samples/bez-czasu.gpx', activities: ['ski', 'board', 'bike', 'run'] },
  { file: 'samples/niepoprawny.gpx', activities: [] },
];

const bytes = (a: Float32Array | Float64Array) => new Uint8Array(a.buffer, a.byteOffset, a.byteLength);

/** Writes the file when updating, otherwise checks it is still exactly this. */
function keep(dir: string, name: string, content: string | Uint8Array) {
  const path = join(dir, name);
  const data = typeof content === 'string' ? new TextEncoder().encode(content) : content;
  if (UPDATE) {
    mkdirSync(dir, { recursive: true });
    writeFileSync(path, data);
    return;
  }
  expect(existsSync(path), `${path} is missing: run npm run fixtures`).toBe(true);
  const kept = new Uint8Array(readFileSync(path));
  if (typeof content === 'string') expect(new TextDecoder().decode(kept)).toBe(content);
  else expect(Buffer.compare(kept, data), `${path} differs: run npm run fixtures if that is meant`).toBe(0);
}

const json = (value: unknown) => `${JSON.stringify(value, null, 2)}\n`;

describe('core fixtures', () => {
  it('runs on the pinned clock', () => {
    expect(new Date('2026-01-15T12:00:00Z').getTimezoneOffset()).toBe(-60);
    expect(new Date('2026-07-15T12:00:00Z').getTimezoneOffset()).toBe(-120);
  });

  it('lists every case', () => {
    keep(OUT, 'manifest.json', json({ timeZone: process.env.TZ, cases: CASES }));
  });

  for (const { file, activities } of CASES) {
    const sample = basename(file);
    const dir = join(OUT, sample.replace(/\.gpx$/, ''));
    const text = readFileSync(join(SHARED, file), 'utf8');

    it(`parses ${sample}`, () => {
      let track: ReturnType<typeof parseGpx>;
      try {
        track = parseGpx(text, sample);
      } catch (e) {
        if (!(e instanceof GpxError)) throw e;
        keep(dir, 'gpx.json', json({ error: 'GpxError', message: e.message }));
        return;
      }
      const { points, ...summary } = track;
      keep(dir, 'gpx.json', json(summary));
      // lat, lon, ele, time per point; NaN where the file has none.
      const packed = new Float64Array(points.length * 4);
      points.forEach((p, i) => {
        packed.set([p.lat, p.lon, p.ele ?? Number.NaN, p.time ?? Number.NaN], i * 4);
      });
      keep(dir, 'points.f64', bytes(packed));
    });

    for (const activity of activities) {
      it(`prepares ${sample} as ${activity}`, () => {
        const day = prepare(parseGpx(text, sample).points, activity);
        keep(dir, `prepare-${activity}.json`, json(day.meta));
        keep(dir, `prepare-${activity}.samples.f32`, bytes(day.samples));
        keep(dir, `prepare-${activity}.altitude.f32`, bytes(day.altitude));
      });
    }
  }
});
