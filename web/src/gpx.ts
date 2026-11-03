import type { Activity } from './model';

export interface GpxTrack {
  fileName: string;
  pointCount: number;
  distanceM: number;
  /** Null when the file has no usable timestamps. */
  durationS: number | null;
  /** Null when the file has no elevation data. */
  descentM: number | null;
  /** Null when the file doesn't name a recognised activity. */
  activity: Activity | null;
  /** Every point, in the file's order, for the animation. */
  points: TrackPoint[];
}

export class GpxError extends Error {}

export interface TrackPoint {
  lat: number;
  lon: number;
  /** Metres, null when the point has none. */
  ele: number | null;
  /** Unix seconds, null when the point has none. */
  time: number | null;
}
type Point = TrackPoint;

const EARTH_RADIUS_M = 6_371_000;
/** Ignores GPS elevation noise smaller than this when summing descent. */
const DESCENT_NOISE_M = 3;

export function parseGpx(text: string, fileName: string): GpxTrack {
  const doc = new DOMParser().parseFromString(text, 'application/xml');
  if (doc.querySelector('parsererror') || doc.documentElement.localName !== 'gpx') {
    throw new GpxError('not a GPX document');
  }
  let elements = [...doc.getElementsByTagNameNS('*', 'trkpt')];
  if (elements.length === 0) elements = [...doc.getElementsByTagNameNS('*', 'rtept')];

  const points = elements.flatMap((el): Point[] => {
    const lat = Number(el.getAttribute('lat'));
    const lon = Number(el.getAttribute('lon'));
    if (!el.hasAttribute('lat') || !el.hasAttribute('lon')) return [];
    if (!Number.isFinite(lat) || !Number.isFinite(lon)) return [];
    return [{ lat, lon, ele: childNumber(el, 'ele'), time: childTime(el) }];
  });
  if (points.length < 2) throw new GpxError('no track points');

  const type = doc.getElementsByTagNameNS('*', 'type')[0]?.textContent ?? '';
  return {
    fileName,
    pointCount: points.length,
    distanceM: distance(points),
    durationS: duration(points),
    descentM: descent(points),
    activity: detectActivity(type),
    points,
  };
}

/** Maps a GPX `<type>` value, as written by Strava, Garmin and others. */
export function detectActivity(type: string): Activity | null {
  const t = type.trim().toLowerCase();
  if (t === '') return null;
  if (t === '1') return 'bike'; // Strava's numeric activity ids
  if (t === '9') return 'run';
  if (t.includes('snowboard')) return 'board';
  if (t.includes('ski')) return 'ski';
  if (t.includes('rid') || t.includes('cycl') || t.includes('bik')) return 'bike';
  if (t.includes('run') || t.includes('jog')) return 'run';
  return null;
}

function childNumber(el: Element, name: string): number | null {
  const text = el.getElementsByTagNameNS('*', name)[0]?.textContent?.trim();
  if (!text) return null;
  const value = Number(text);
  return Number.isFinite(value) ? value : null;
}

function childTime(el: Element): number | null {
  const text = el.getElementsByTagNameNS('*', 'time')[0]?.textContent?.trim();
  if (!text) return null;
  const value = Date.parse(text);
  return Number.isNaN(value) ? null : value / 1000;
}

function distance(points: Point[]): number {
  let total = 0;
  for (let i = 1; i < points.length; i++) total += haversine(points[i - 1]!, points[i]!);
  return total;
}

function haversine(a: Point, b: Point): number {
  const rad = Math.PI / 180;
  const dLat = (b.lat - a.lat) * rad;
  const dLon = (b.lon - a.lon) * rad;
  const h =
    Math.sin(dLat / 2) ** 2 +
    Math.cos(a.lat * rad) * Math.cos(b.lat * rad) * Math.sin(dLon / 2) ** 2;
  return 2 * EARTH_RADIUS_M * Math.asin(Math.sqrt(h));
}

function duration(points: Point[]): number | null {
  const times = points.flatMap((p) => (p.time === null ? [] : [p.time]));
  if (times.length < 2) return null;
  const seconds = times[times.length - 1]! - times[0]!;
  return seconds > 0 ? seconds : null;
}

function descent(points: Point[]): number | null {
  const elevations = points.flatMap((p) => (p.ele === null ? [] : [p.ele]));
  if (elevations.length < 2) return null;
  let reference = elevations[0]!;
  let total = 0;
  for (const ele of elevations) {
    if (ele < reference - DESCENT_NOISE_M) {
      total += reference - ele;
      reference = ele;
    } else if (ele > reference + DESCENT_NOISE_M) {
      reference = ele;
    }
  }
  return total;
}
