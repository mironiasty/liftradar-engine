import type { Activity, Day, DayMeta } from '@animation';
import type { TrackPoint } from './gpx';

// Turns a GPX track into what the animation plays: samples every SAMPLE_S seconds, each marked as
// moving, on a lift, or a recording gap. Ported from offline-map's daygen/generate.py.

const SAMPLE_S = 3;
const LIFT_WINDOW_S = 20; // vertical speed over this long each way: robust to barometer noise, still sharp at a lift's ends
const LIFT_VERTICAL_SPEED = 0.3; // m/s sustained climb; skiing never climbs this fast
const MIN_STATE_S = 45; // shorter run/lift flips are GPS or altitude noise
const MAX_GAP_S = 60; // longer recording gaps (lunch, a paused watch) hide the rider...
const GAP_LIFT_CLIMB_M = 40; // ...unless they climbed this much (the smallest lift), and
const GAP_LIFT_RATE = 0.1; // at least this fast in m/s: with Auto Run a watch pauses on every lift
const GAP_LIFT_MPS = 2.5; // such a ride goes no slower than this; any time left was spent queueing first
const SPEED_WINDOW = 3; // samples each side used for speed
const CLIMB_NOISE_M = 3; // elevation wobble smaller than this doesn't count as climbing
const MOUNTAIN_M_PER_KM = 20; // a ride climbing this much is mountain biking...
const MOUNTAIN_MIN_KM = 5; // ...over at least this far
const EARTH_CIRCUMFERENCE_M = 40_075_016.686;
const EARTH_RADIUS_M = 6_371_000;
/** For a file without timestamps: a steady speed per sport, in m/s. */
const ASSUMED_MPS: Record<Activity, number> = { ski: 7, board: 6, bike: 5, run: 2.8 };

export const RUN = 0;
export const LIFT = 1;
export const HIDDEN = -1;

export class PrepareError extends Error {}

interface Fix {
  t: number;
  lat: number;
  lon: number;
  alt: number;
}

/** Web mercator, 0 to 1 across, y growing southwards. */
export function toMercator(lon: number, lat: number): [number, number] {
  const phi = (lat * Math.PI) / 180;
  return [(lon + 180) / 360, (1 - Math.log(Math.tan(phi) + 1 / Math.cos(phi)) / Math.PI) / 2];
}

function haversine(a: { lat: number; lon: number }, b: { lat: number; lon: number }): number {
  const rad = Math.PI / 180;
  const h = Math.sin(((b.lat - a.lat) * rad) / 2) ** 2 +
    Math.cos(a.lat * rad) * Math.cos(b.lat * rad) * Math.sin(((b.lon - a.lon) * rad) / 2) ** 2;
  return 2 * EARTH_RADIUS_M * Math.asin(Math.sqrt(h));
}

/**
 * Times and heights for every point. Without timestamps the route is ridden at a steady speed for
 * the sport; a missing height takes its neighbours', and a file with none is flat.
 */
function fixes(points: TrackPoint[], activity: Activity): { fixes: Fix[]; hasElevation: boolean; timed: boolean } {
  const timed = points.filter((p) => p.time !== null).length >= 2;
  const known = points.flatMap((p, i) => (p.ele === null ? [] : [i]));
  // Missing heights run straight between the known ones either side, in one pass.
  const heights: number[] = [];
  let next = 0;
  points.forEach((p, i) => {
    while (next < known.length && known[next]! < i) next++;
    if (p.ele !== null) return heights.push(p.ele);
    const before = known[next - 1];
    const after = known[next];
    if (before === undefined && after === undefined) return heights.push(0);
    if (before === undefined) return heights.push(points[after!]!.ele!);
    if (after === undefined) return heights.push(points[before]!.ele!);
    const [a, b] = [points[before]!.ele!, points[after]!.ele!];
    return heights.push(a + ((b - a) * (i - before)) / (after - before));
  });
  const heightAt = (i: number): number => heights[i]!;
  const out: Fix[] = [];
  let clock = 0;
  points.forEach((p, i) => {
    if (i > 0) clock += haversine(points[i - 1]!, p) / ASSUMED_MPS[activity];
    const t = timed ? p.time : clock;
    if (t === null) return; // a timed file's odd point without a time
    const last = out[out.length - 1];
    if (last && t <= last.t) return; // time must go forward
    out.push({ t, lat: p.lat, lon: p.lon, alt: heightAt(i) });
  });
  return { fixes: out, hasElevation: known.length >= 2, timed };
}

/** Climbing faster than a skier can, over LIFT_WINDOW_S each way: on a lift. */
function liftFlags(points: Fix[]): boolean[] {
  let lo = 0;
  let hi = 0;
  return points.map((p) => {
    while (points[lo]!.t < p.t - LIFT_WINDOW_S) lo++;
    while (hi + 1 < points.length && points[hi + 1]!.t <= p.t + LIFT_WINDOW_S) hi++;
    const [a, b] = [points[lo]!, points[hi]!];
    return b.t > a.t && (b.alt - a.alt) / (b.t - a.t) > LIFT_VERTICAL_SPEED;
  });
}

/** Run/lift stretches shorter than MIN_STATE_S take the state before them. */
export function smoothStates(points: { t: number }[], flags: boolean[]): boolean[] {
  const states = [...flags];
  let i = 0;
  while (i < points.length) {
    let j = i;
    while (j + 1 < points.length && states[j + 1] === states[i]) j++;
    if (i > 0 && points[j]!.t - points[i]!.t < MIN_STATE_S) {
      for (let k = i; k <= j; k++) states[k] = states[i - 1]!;
    }
    i = j + 1;
  }
  return states;
}

/** How far a route climbs, ignoring wobble under CLIMB_NOISE_M. */
function climbed(points: Fix[]): number {
  let reference = points[0]?.alt ?? 0;
  let total = 0;
  for (const { alt } of points) {
    if (alt > reference + CLIMB_NOISE_M) {
      total += alt - reference;
      reference = alt;
    } else if (alt < reference - CLIMB_NOISE_M) {
      reference = alt;
    }
  }
  return total;
}

/** The local date and time of day of a moment, by this browser's clock. */
function local(t: number): { date: string; tod: number; offset: number } {
  const when = new Date(t * 1000);
  const offset = -when.getTimezoneOffset() * 60 || 0; // UTC itself is 0, not -0
  const shifted = new Date((t + offset) * 1000);
  return { date: shifted.toISOString().slice(0, 10), tod: (((t + offset) % 86_400) + 86_400) % 86_400, offset };
}

/**
 * The samples the animation plays, for a sport. Skiing and snowboarding find lifts, including the
 * rides a watch on Auto Run left unrecorded; cycling is mountain biking when it climbs enough.
 */
export function prepare(points: TrackPoint[], activity: Activity): Day {
  const { fixes: track, hasElevation, timed } = fixes(points, activity);
  if (track.length < 2) throw new PrepareError('too few points');
  const snow = activity === 'ski' || activity === 'board';
  const lifts = snow && hasElevation;
  const states = lifts ? smoothStates(track, liftFlags(track)) : track.map(() => false);

  const origin = toMercator(Math.min(...track.map((p) => p.lon)), Math.max(...track.map((p) => p.lat)));
  const xy = track.map((p) => {
    const [mx, my] = toMercator(p.lon, p.lat);
    return [(mx - origin[0]) * EARTH_CIRCUMFERENCE_M, (my - origin[1]) * EARTH_CIRCUMFERENCE_M] as const;
  });

  // [x, y, km/h, state, altitude] every SAMPLE_S.
  const samples: [number, number, number, number, number][] = [];
  const first = track[0]!;
  const end = track[track.length - 1]!.t;
  let j = 0;
  for (let t = first.t; t <= end; t += SAMPLE_S) {
    while (j + 1 < track.length && track[j + 1]!.t <= t) j++;
    const k = Math.min(j + 1, track.length - 1);
    const [a, b] = [track[j]!, track[k]!];
    const [p, q] = [xy[j]!, xy[k]!];
    const gap = b.t - a.t;
    const climb = b.alt - a.alt;
    const unrecordedLift = lifts && climb >= GAP_LIFT_CLIMB_M && climb >= GAP_LIFT_RATE * gap;
    const along = (f: number, state: number): [number, number, number, number, number] =>
      [p[0] + (q[0] - p[0]) * f, p[1] + (q[1] - p[1]) * f, 0, state, a.alt + climb * f];
    // Only a recorded time can show a gap: made-up times are evenly paced.
    if (timed && gap > MAX_GAP_S && !unrecordedLift) {
      samples.push([p[0], p[1], 0, HIDDEN, a.alt]);
    } else if (unrecordedLift) {
      const rideS = Math.min(gap, (Math.hypot(q[0] - p[0], q[1] - p[1]) * Math.cos((a.lat * Math.PI) / 180)) / GAP_LIFT_MPS);
      const queueing = t - a.t < gap - rideS;
      samples.push(along(queueing ? 0 : 1 - (b.t - t) / Math.max(rideS, 1), queueing ? RUN : LIFT));
    } else {
      samples.push(along(gap === 0 ? 0 : (t - a.t) / gap, states[j] ? LIFT : RUN));
    }
  }

  // Mercator metres are stretched by 1/cos(lat): back to ground metres for speed.
  const groundScale = Math.cos((first.lat * Math.PI) / 180);
  const n = samples.length;
  for (let i = 0; i < n; i++) {
    const [lo, hi] = [Math.max(0, i - SPEED_WINDOW), Math.min(n - 1, i + SPEED_WINDOW)];
    const [s, a, b] = [samples[i]!, samples[lo]!, samples[hi]!];
    if (s[3] === HIDDEN || hi === lo || a[3] === HIDDEN || b[3] === HIDDEN) continue;
    s[2] = ((Math.hypot(b[0] - a[0], b[1] - a[1]) * groundScale) / ((hi - lo) * SAMPLE_S)) * 3.6;
  }

  const packed = new Float32Array(n * 4);
  const altitude = new Float32Array(n);
  samples.forEach((s, i) => {
    packed.set([s[0], s[1], s[2], s[3]], i * 4);
    altitude[i] = s[4];
  });

  const km = track.slice(1).reduce((sum, p, i) => sum + haversine(track[i]!, p), 0) / 1000;
  const mountain = hasElevation && km >= MOUNTAIN_MIN_KM && climbed(track) / km >= MOUNTAIN_M_PER_KM;
  const kind: DayMeta['kind'] = activity === 'bike' ? (mountain ? 'mountain' : 'road') : activity === 'run' ? 'run' : undefined;
  const { date, tod, offset } = local(first.t);
  const meta: DayMeta = {
    date,
    utc_offset_s: offset,
    origin,
    unit_m: EARTH_CIRCUMFERENCE_M,
    sample_s: SAMPLE_S,
    samples: n,
    activities: [{ offset: 0, count: n, start_tod: tod }],
  };
  if (kind) meta.kind = kind;
  if (snow && !hasElevation) meta.one_run = true;
  return { meta, samples: packed, altitude };
}
