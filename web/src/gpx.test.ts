import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { km, outputLength, rideLength } from './format';
import { GpxError, detectActivity, parseGpx } from './gpx';
import { createI18n, pickLanguage } from './i18n';
import { LIBRARY, libraryMeta, outputSeconds } from './model';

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
  const pl = createI18n('pl');
  const en = createI18n('en');

  it('matches the design in Polish', () => {
    expect(rideLength(8040, pl)).toBe('2 h 14 min');
    expect(rideLength(2520, pl)).toBe('42 min');
    expect(outputLength(outputSeconds({ kind: 'speed', factor: 120 }, 8040), pl)).toBe('1 min 07 s');
    expect(outputLength(30, pl)).toBe('30 s');
    expect(km(12_400, pl)).toBe('12,4');
  });

  it('uses English number formatting', () => {
    expect(km(12_400, en)).toBe('12.4');
    expect(en.t('generating_loaded', { count: 4812 })).toBe('Route loaded · 4,812 points');
  });

  it('uses all Polish plural forms', () => {
    const points = (count: number) => pl.t('generating_loaded', { count });
    expect(points(1)).toBe('Wczytano trasę · 1 punkt');
    expect(points(3)).toBe('Wczytano trasę · 3 punkty');
    expect(points(22)).toBe('Wczytano trasę · 22 punkty');
    expect(points(5)).toBe('Wczytano trasę · 5 punktów');
    expect(points(12)).toBe('Wczytano trasę · 12 punktów');
  });

  it('uses English plural forms', () => {
    expect(en.t('generating_loaded', { count: 1 })).toBe('Route loaded · 1 point');
    expect(en.t('generating_loaded', { count: 600 })).toBe('Route loaded · 600 points');
  });

  it('formats library dates per language', () => {
    const today = new Date(2026, 10, 2);
    expect(libraryMeta(LIBRARY[0]!, pl, today)).toBe('Narty · wczoraj · 120×');
    expect(libraryMeta(LIBRARY[1]!, pl, today)).toBe('Rower · 28 paź · 30 s');
    expect(libraryMeta(LIBRARY[1]!, en, today)).toBe('Bike · Oct 28 · 30 s');
  });
});

describe('pickLanguage', () => {
  it.each([
    [['pl-PL', 'en'], 'pl'],
    [['en-GB'], 'en'],
    [['de-DE', 'en-US'], 'en'],
    [['de-DE'], 'pl'],
    [[], 'pl'],
  ])('%j → %s', (preferred, expected) => {
    expect(pickLanguage(preferred)).toBe(expected);
  });
});
