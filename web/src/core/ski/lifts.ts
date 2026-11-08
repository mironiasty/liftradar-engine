// Which lift each ride went up: matched to the lifts on the map, and drawn where they really are.

import type { Day, LiftKind, RecognisedLift } from '@animation';
import { frame, median, polyline } from './geo';
import type { LiftRide, P, SkiLift } from './types';

const MIN_RIDE_S = 60; // shorter lift stretches are misdetections (the engine's MIN_LIFT_S)
const NEAR_M = 200; // lifts whose line passes this close to a ride are candidates
const MATCH_M = 60; // a ride's points lie this close to its lift's line, as a median
const MIN_COVER = 0.5; // and go up at least this part of it...
const CLOSE_M = 20; // ...or, this close, at least CLOSE_ALONG_M of it: a ride cut short (got off at a
const CLOSE_ALONG_M = 150; // middle station, or a flatter stretch split it in two) is still on that lift
const EXTEND_M = 25; // samples next to a ride this close to its lift's line, still going up it, are on it too
const TWIN_M = 30; // lifts of a kind whose stations are both this close are one lift in the animation

/** OpenSkiData's lift types as the engine's three kinds of lift; the others go up as chairlifts. */
export function liftKind(type: string | undefined): LiftKind {
  switch (type) {
    case 'gondola':
    case 'cable_car':
    case 'mixed_lift':
      return 'gondola';
    case 't-bar':
    case 'j-bar':
    case 'platter':
    case 'drag_lift':
    case 'rope_tow':
      return 'tbar';
    default:
      return 'chair';
  }
}

/** The day's rides: unbroken stretches of lift samples, long enough to be one. */
export function ridesOf(day: Day): { from: number; to: number }[] {
  const { meta, samples } = day;
  const out: { from: number; to: number }[] = [];
  for (const a of meta.activities) {
    const end = a.offset + a.count;
    for (let i = a.offset; i < end; i++) {
      if (samples[i * 4 + 3] !== 1) continue;
      let j = i;
      while (j + 1 < end && samples[(j + 1) * 4 + 3] === 1) j++;
      if ((j - i) * meta.sample_s >= MIN_RIDE_S) out.push({ from: i, to: j });
      i = j;
    }
  }
  return out;
}

/**
 * Which lift each ride went up: the one whose line its points follow most closely (a median within
 * MATCH_M), going up it, over at least MIN_COVER of it, or over CLOSE_ALONG_M within CLOSE_M. A ride
 * on no lift on the map is left out.
 */
export function matchRides(day: Day, lifts: SkiLift[]): LiftRide[] {
  const { ground, local } = frame(day);
  const { samples } = day;
  const lines = lifts.map((lift) => {
    const points = lift.c.map(([lon, lat]) => {
      const [x, y] = local(lon, lat);
      return [x * ground, y * ground] as P;
    });
    const xs = points.map((p) => p[0]),
      ys = points.map((p) => p[1]);
    const box: [number, number, number, number] = [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)];
    return { lift, line: polyline(points), box };
  });
  const out: LiftRide[] = [];
  for (const ride of ridesOf(day)) {
    const points: P[] = [];
    for (let i = ride.from; i <= ride.to; i++) points.push([samples[i * 4]! * ground, samples[i * 4 + 1]! * ground]);
    const xs = points.map((p) => p[0]),
      ys = points.map((p) => p[1]);
    const [x0, y0, x1, y1] = [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)];
    let best: { lift: SkiLift; score: number } | null = null;
    for (const { lift, line, box } of lines) {
      if (box[0] > x1 + NEAR_M || box[2] < x0 - NEAR_M || box[1] > y1 + NEAR_M || box[3] < y0 - NEAR_M) continue;
      const near = points.map(line.nearest);
      const distance = median(near.map((n) => n.d));
      const along = near[near.length - 1]!.s - near[0]!.s;
      const cover = line.length > 0 ? along / line.length : 0;
      const onIt = distance <= MATCH_M && cover >= MIN_COVER;
      const partly = distance <= CLOSE_M && along >= CLOSE_ALONG_M;
      if (!onIt && !partly) continue;
      const score = distance + MATCH_M * (1 - Math.min(1, cover));
      if (!best || score < best.score) best = { lift, score };
    }
    if (best) out.push({ ...ride, lift: best.lift });
  }
  return out;
}

/**
 * Each matched ride stretched over the samples either side that are still on its lift: within
 * EXTEND_M of its line, and going up it. Climbing speed alone misses a lift's flatter ends, so the
 * rider would ski up under the cable and board past the station, or get off before the top.
 * Standing still (the queue) ends it. Returns a copy of the samples, those marked as on a lift.
 */
export function extendRides(day: Day, rides: LiftRide[]): { samples: Float32Array; rides: LiftRide[] } {
  const { ground, local } = frame(day);
  const samples = new Float32Array(day.samples);
  const at = (i: number): P => [samples[i * 4]! * ground, samples[i * 4 + 1]! * ground];
  const lines = new Map<SkiLift, ReturnType<typeof polyline>>();
  const lineOf = (lift: SkiLift) => {
    if (!lines.has(lift))
      lines.set(
        lift,
        polyline(
          lift.c.map(([lon, lat]) => {
            const [x, y] = local(lon, lat);
            return [x * ground, y * ground] as P;
          }),
        ),
      );
    return lines.get(lift)!;
  };
  const out = rides.map((ride) => ({ ...ride }));
  out.forEach((ride, k) => {
    const activity = day.meta.activities.find((a) => ride.from >= a.offset && ride.from < a.offset + a.count)!;
    const first = Math.max(activity.offset, k > 0 ? out[k - 1]!.to + 1 : 0);
    const last = Math.min(activity.offset + activity.count - 1, k + 1 < out.length ? out[k + 1]!.from - 1 : Infinity);
    const line = lineOf(ride.lift);
    const onIt = (i: number, beyond: number, way: 1 | -1) => {
      if (samples[i * 4 + 3] !== 0) return null; // already a lift, or a gap
      const { d, s } = line.nearest(at(i));
      return d <= EXTEND_M && (s - beyond) * way > 0.5 ? s : null;
    };
    for (let i = ride.from - 1, s = line.nearest(at(ride.from)).s; i >= first; i--) {
      const next = onIt(i, s, -1);
      if (next === null) break;
      [ride.from, s] = [i, next];
    }
    for (let i = ride.to + 1, s = line.nearest(at(ride.to)).s; i <= last; i++) {
      const next = onIt(i, s, 1);
      if (next === null) break;
      [ride.to, s] = [i, next];
    }
    for (let i = ride.from; i <= ride.to; i++) samples[i * 4 + 3] = 1;
  });
  return { samples, rides: out };
}

/**
 * The engine's view of the matched rides: each lift's kind and its line in the samples' units.
 * Twins, the two tracks of a double T-bar for one, are one lift: of a kind, both their stations
 * within TWIN_M of each other's, which is less than the animation's lift is wide. Their line runs
 * between theirs.
 */
export function recognisedLifts(day: Day, rides: LiftRide[]): RecognisedLift[] {
  const { ground, local } = frame(day);
  const ends = (lift: SkiLift): [P, P] => {
    const [bottom, top] = [lift.c[0]!, lift.c[lift.c.length - 1]!];
    return [local(bottom[0], bottom[1]), local(top[0], top[1])];
  };
  const apart = (a: P, b: P) => Math.hypot(a[0] - b[0], a[1] - b[1]) * ground;
  const twins = (a: SkiLift, b: SkiLift) => {
    const [[a0, a1], [b0, b1]] = [ends(a), ends(b)];
    return liftKind(a.type) === liftKind(b.type) && apart(a0, b0) <= TWIN_M && apart(a1, b1) <= TWIN_M;
  };
  // Each lift ridden, with the twins ridden before it.
  const groups: SkiLift[][] = [];
  for (const { lift } of rides) {
    if (groups.some((g) => g.includes(lift))) continue;
    const group = groups.find((g) => g.some((other) => twins(lift, other)));
    if (group) group.push(lift);
    else groups.push([lift]);
  }
  const ids = new Map<SkiLift[], string>();
  return rides.map(({ from, to, lift }) => {
    const group = groups.find((g) => g.includes(lift))!;
    if (!ids.has(group)) ids.set(group, group[0]!.osm ?? `lift-${ids.size}`);
    const mean = (k: 0 | 1): P => {
      const points = group.map((l) => ends(l)[k]);
      return [points.reduce((sum, p) => sum + p[0], 0) / points.length, points.reduce((sum, p) => sum + p[1], 0) / points.length];
    };
    return { from, to, kind: liftKind(lift.type), id: ids.get(group)!, line: [mean(0), mean(1)] };
  });
}
