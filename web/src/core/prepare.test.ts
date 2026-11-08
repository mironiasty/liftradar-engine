import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { parseGpx, type TrackPoint } from './gpx';
import { HIDDEN, LIFT, PrepareError, prepare, RUN, smoothStates } from './prepare';

const sample = (name: string) => parseGpx(readFileSync(join(__dirname, '../../../shared/samples', name), 'utf8'), name).points;

/** States of every sample. */
const states = (samples: Float32Array) => Array.from({ length: samples.length / 4 }, (_, i) => samples[i * 4 + 3]);

/** A straight line north, from (lat, lon), `metres` long over `seconds`, climbing `climb` metres. */
function line(start: number, metres: number, seconds: number, climb: number, from: TrackPoint): TrackPoint[] {
  const steps = Math.max(1, Math.round(seconds / 5));
  return Array.from({ length: steps }, (_, k) => {
    const f = (k + 1) / steps;
    return {
      lat: from.lat + (metres * f) / 111_320,
      lon: from.lon,
      ele: (from.ele ?? 0) + climb * f,
      time: start + seconds * f,
    };
  });
}

describe('prepare', () => {
  it('samples the ski sample every 3 s as one descent', () => {
    const day = prepare(sample('kasprowy-zjazd.gpx'), 'ski');
    expect(day.meta.sample_s).toBe(3);
    expect(day.meta.samples).toBe(Math.floor(8040 / 3) + 1);
    expect(day.samples.length).toBe(day.meta.samples * 4);
    expect(day.altitude.length).toBe(day.meta.samples);
    expect(day.meta.kind).toBeUndefined();
    expect(new Set(states(day.samples))).toEqual(new Set([RUN]));
    expect(day.altitude[0]).toBeCloseTo(1987, 0);
    const speeds = Array.from({ length: day.meta.samples }, (_, i) => day.samples[i * 4 + 2]!);
    expect(Math.max(...speeds)).toBeGreaterThan(4);
  });

  it('dates the route by the local clock', () => {
    const day = prepare(sample('kasprowy-zjazd.gpx'), 'ski');
    const start = Date.parse('2026-02-14T09:10:00Z');
    expect(day.meta.utc_offset_s).toBe(-new Date(start).getTimezoneOffset() * 60 || 0);
    expect(day.meta.activities[0]!.start_tod).toBe((9 * 3600 + 10 * 60 + day.meta.utc_offset_s + 86_400) % 86_400);
  });

  it('rides a file without times or heights at a steady pace', () => {
    const day = prepare(sample('bez-czasu.gpx'), 'bike');
    expect(day.meta.samples).toBeGreaterThan(10);
    expect(day.meta.kind).toBe('road');
    const speeds = Array.from({ length: day.meta.samples - 8 }, (_, i) => day.samples[(i + 4) * 4 + 2]!);
    for (const kmh of speeds) expect(kmh).toBeCloseTo(18, 0);
  });

  it('makes a ski route without heights one run', () => {
    expect(prepare(sample('bez-czasu.gpx'), 'ski').meta.one_run).toBe(true);
    expect(prepare(sample('kasprowy-zjazd.gpx'), 'ski').meta.one_run).toBeUndefined();
  });

  it('marks a run as a run', () => {
    expect(prepare(sample('bez-czasu.gpx'), 'run').meta.kind).toBe('run');
  });

  it('finds a lift between two descents', () => {
    const top: TrackPoint = { lat: 49.2, lon: 19.9, ele: 1500, time: 0 };
    const down = line(0, 2000, 300, -300, top);
    const up = line(300, 1500, 600, 300, down.at(-1)!); // 0.5 m/s up: a chairlift
    const again = line(900, 2000, 300, -300, up.at(-1)!);
    const day = prepare([top, ...down, ...up, ...again], 'ski');
    const found = states(day.samples);
    expect(found.slice(0, 90).every((s) => s === RUN)).toBe(true);
    expect(found.slice(120, 280).every((s) => s === LIFT)).toBe(true);
    expect(found.slice(320).every((s) => s === RUN)).toBe(true);
  });

  it('fills in a lift the watch paused through', () => {
    const top: TrackPoint = { lat: 49.2, lon: 19.9, ele: 1500, time: 0 };
    const down = line(0, 2000, 300, -300, top);
    const bottom = down.at(-1)!;
    const atTop: TrackPoint = { lat: bottom.lat - 1500 / 111_320, lon: bottom.lon, ele: 1500, time: 1200 };
    const again = line(1200, 2000, 300, -300, atTop);
    const found = states(prepare([top, ...down, atTop, ...again], 'ski').samples);
    expect(found).toContain(LIFT);
    expect(found).not.toContain(HIDDEN);
  });

  it('hides a long pause that did not climb', () => {
    const start: TrackPoint = { lat: 52.2, lon: 21, ele: 100, time: 0 };
    const first = line(0, 1000, 200, 0, start);
    const later = line(2000, 1000, 200, 0, { ...first.at(-1)!, time: 1800 });
    expect(states(prepare([start, ...first, ...later], 'run').samples)).toContain(HIDDEN);
  });

  it('calls a ride that climbs hard mountain biking', () => {
    const start: TrackPoint = { lat: 49.6, lon: 20, ele: 400, time: 0 };
    const climb = line(0, 4000, 1600, 200, start);
    const descent = line(1600, 4000, 600, -200, climb.at(-1)!);
    expect(prepare([start, ...climb, ...descent], 'bike').meta.kind).toBe('mountain');
  });

  it('refuses a track that never moves forward in time', () => {
    const p: TrackPoint = { lat: 50, lon: 20, ele: 0, time: 100 };
    expect(() => prepare([p, { ...p, lat: 50.01 }], 'bike')).toThrow(PrepareError);
  });
});

describe('smoothStates', () => {
  it('folds short flips into the state before them', () => {
    const points = Array.from({ length: 10 }, (_, i) => ({ t: i * 10 }));
    const flags = [false, false, false, true, true, false, false, false, false, false];
    expect(smoothStates(points, flags).every((s) => !s)).toBe(true);
  });

  it('keeps long stretches', () => {
    const points = Array.from({ length: 12 }, (_, i) => ({ t: i * 10 }));
    const flags = [false, false, true, true, true, true, true, true, true, false, false, false];
    expect(
      smoothStates(points, flags)
        .slice(2, 9)
        .every((s) => s),
    ).toBe(true);
  });
});
