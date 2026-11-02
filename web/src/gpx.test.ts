import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { count, outputLength, rideLength } from './format';
import { GpxError, detectActivity, parseGpx } from './gpx';
import { outputSeconds } from './model';

const sample = (name: string) =>
  readFileSync(join(__dirname, '../../shared/samples', name), 'utf8');

describe('parseGpx', () => {
  it('reads the full sample', () => {
    const t = parseGpx(sample('kasprowy-zjazd.gpx'), 'kasprowy-zjazd.gpx');
    expect(t.pointCount).toBe(600);
    expect(t.distanceM).toBeGreaterThan(12_300);
    expect(t.distanceM).toBeLessThan(12_500);
    expect(t.durationS).toBe(8040);
    expect(t.descentM).toBeGreaterThan(930);
    expect(t.descentM).toBeLessThan(950);
    expect(t.activity).toBe('ski');
  });

  it('copes with no timestamps, elevation or activity', () => {
    const t = parseGpx(sample('bez-czasu.gpx'), 'bez-czasu.gpx');
    expect(t.pointCount).toBe(40);
    expect(t.durationS).toBeNull();
    expect(t.descentM).toBeNull();
    expect(t.activity).toBeNull();
  });

  it('falls back to route points', () => {
    const gpx = `<gpx xmlns="http://www.topografix.com/GPX/1/1"><rte>
      <rtept lat="50" lon="20"/><rtept lat="50.01" lon="20"/></rte></gpx>`;
    expect(Math.round(parseGpx(gpx, 'r.gpx').distanceM)).toBe(1112);
  });

  it.each([
    ['text', sample('niepoprawny.gpx')],
    ['other xml', '<kml><Placemark/></kml>'],
    ['no points', '<gpx><trk><trkseg/></trk></gpx>'],
    ['one point', '<gpx><trk><trkseg><trkpt lat="1" lon="2"/></trkseg></trk></gpx>'],
  ])('rejects %s', (_name, text) => {
    expect(() => parseGpx(text, 'x.gpx')).toThrow(GpxError);
  });
});

describe('detectActivity', () => {
  it.each([
    ['alpine_skiing', 'ski'],
    ['AlpineSki', 'ski'],
    ['Snowboard', 'board'],
    ['snowboarding', 'board'],
    ['Ride', 'bike'],
    ['cycling', 'bike'],
    ['mountain_biking', 'bike'],
    ['1', 'bike'],
    ['Run', 'run'],
    ['trail_running', 'run'],
    ['9', 'run'],
    ['swimming', null],
    ['', null],
  ])('%s → %s', (type, expected) => {
    expect(detectActivity(type)).toBe(expected);
  });
});

describe('formatting', () => {
  it('matches the design', () => {
    expect(rideLength(8040)).toBe('2 h 14 min');
    expect(rideLength(2520)).toBe('42 min');
    expect(outputLength(outputSeconds({ kind: 'speed', factor: 120 }, 8040))).toBe('1 min 07 s');
    expect(outputLength(30)).toBe('30 s');
    expect(count(4812)).toBe('4 812');
  });
});
