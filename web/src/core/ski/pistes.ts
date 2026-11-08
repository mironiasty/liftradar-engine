// The pistes around a ski day, painted on the snow, and which one each stretch of a descent was on.

import type { Day, Piste, PisteColour } from '@animation';
import { frame, inside } from './geo';
import type { DescentStretch, Descents, P, SkiRun } from './types';

const PISTE_NEAR_M = 3000; // pistes this far around the route are painted (the scene is smaller)
const SHARED_M = 30; // a piste and a stretch it shares with another touch within this
const ON_PISTE_M = 50; // skiing this close to a piste's line (its middle: pistes are wide), or inside its area, is on it
const MIN_STRETCH_M = 80; // a shorter stretch on another piste (crossing one) stays with its neighbours
const GRID_M = 250; // the cells pistes are looked up by

/**
 * A downhill piste's colour on the signs: Europe's blue, red and black (green for nursery slopes),
 * North America's green, blue and black, Japan's green, red and black; freeride is orange. None for
 * a piste of no known difficulty.
 */
export function pisteColour(run: Pick<SkiRun, 'difficulty' | 'conv'>): PisteColour | null {
  const { difficulty, conv } = run;
  if (difficulty === 'freeride' || difficulty === 'extreme') return 'orange';
  if (difficulty === 'advanced' || difficulty === 'expert') return 'black';
  if (difficulty === 'novice') return 'green';
  if (difficulty === 'easy') return conv === 'north_america' || conv === 'japan' ? 'green' : 'blue';
  if (difficulty === 'intermediate') return conv === 'north_america' ? 'blue' : 'red';
  return null;
}

/** A piste's colour, if it's one: downhill, or a connection between pistes, of a known difficulty. */
const colourOf = (run: SkiRun) => (run.uses?.some((use) => use === 'downhill' || use === 'connection') ? pisteColour(run) : null);

/** The downhill pistes within PISTE_NEAR_M of the route, in the samples' units, for the engine to paint. */
export function pistesOf(day: Day, runs: SkiRun[]): Piste[] {
  const { ground, local } = frame(day);
  const { samples } = day;
  let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity];
  for (let i = 0; i < day.meta.samples; i++) {
    x0 = Math.min(x0, samples[i * 4]!);
    x1 = Math.max(x1, samples[i * 4]!);
    y0 = Math.min(y0, samples[i * 4 + 1]!);
    y1 = Math.max(y1, samples[i * 4 + 1]!);
  }
  const pad = PISTE_NEAR_M / ground;
  const near = (points: P[]) => points.some(([x, y]) => x >= x0 - pad && x <= x1 + pad && y >= y0 - pad && y <= y1 + pad);
  const toLocal = (points: [number, number][]) => points.map(([lon, lat]) => local(lon, lat));
  const out: Piste[] = [];
  for (const run of runs) {
    const colour = colourOf(run);
    if (!colour) continue;
    const also = sharedWith(run, colour, runs);
    if (run.poly?.length) {
      const areas = run.poly.map(toLocal);
      if (areas.some(near)) out.push({ colour, areas, ...(also ? { also } : {}) });
    } else if (run.c && run.c.length >= 2) {
      const line = toLocal(run.c);
      if (near(line)) out.push({ colour, line, ...(also ? { also } : {}) });
    }
  }
  return out;
}

const HARDER: PisteColour[] = ['green', 'blue', 'red', 'black', 'orange'];

const refsOf = (run: SkiRun) => (run.ref ?? '').split(/\s*[,;]\s*/).filter(Boolean);

/**
 * The hardest piste sharing `run`'s stretch, if harder than it. OpenSkiData makes a stretch two
 * pistes share a run of its own, numbered for both ("22, 19") and as hard as the easier: the other
 * is a piste with one of those numbers that starts or ends within SHARED_M of it.
 */
function sharedWith(run: SkiRun, colour: PisteColour, runs: SkiRun[]): PisteColour | undefined {
  const refs = refsOf(run);
  const ends = run.c ? [run.c[0]!, run.c[run.c.length - 1]!] : [];
  if (refs.length < 2 || ends.length === 0) return undefined;
  let hardest: PisteColour | undefined;
  for (const other of runs) {
    const theirs = refsOf(other);
    if (theirs.length !== 1 || !refs.includes(theirs[0]!) || !other.c) continue;
    const c = colourOf(other);
    if (!c || HARDER.indexOf(c) <= HARDER.indexOf(hardest ?? colour)) continue;
    const touches = [other.c[0]!, other.c[other.c.length - 1]!].some((a) => ends.some((b) => metresApart(a, b) <= SHARED_M));
    if (touches) hardest = c;
  }
  return hardest;
}

/** Ground metres between two [lon, lat] points close together. */
function metresApart(a: number[], b: number[]): number {
  const kx = Math.cos((a[1]! * Math.PI) / 180) * 111_320;
  return Math.hypot((a[0]! - b[0]!) * kx, (a[1]! - b[1]!) * 111_320);
}

/**
 * The piste each stretch of the day's descents was on: inside its area, or within ON_PISTE_M of its
 * line, the nearest. A stretch on another piste shorter than MIN_STRETCH_M (crossing it) goes to the
 * piste before it; pieces of one piste (OpenStreetMap splits them) are joined. Lifts and recording
 * gaps are no descent.
 */
export function matchDescents(day: Day, runs: SkiRun[]): Descents {
  const { ground, local } = frame(day);
  const { samples } = day;
  const n = day.meta.samples;
  const toGround = (points: [number, number][]) =>
    points.map(([lon, lat]) => {
      const [x, y] = local(lon, lat);
      return [x * ground, y * ground] as P;
    });
  const pistes = runs.flatMap((run) => {
    const colour = colourOf(run);
    if (!colour) return [];
    const rings = run.poly?.length ? run.poly.map(toGround) : null;
    const line = !rings && run.c && run.c.length >= 2 ? toGround(run.c) : null;
    return rings || line ? [{ run, colour, rings, line }] : [];
  });
  // What is near each cell: a piste's areas whole, its line segment by segment, ON_PISTE_M around.
  type Near = { k: number; ring?: P[]; a?: P; b?: P };
  const cells = new Map<string, Near[]>();
  const cell = (x: number, y: number) => `${Math.floor(x / GRID_M)},${Math.floor(y / GRID_M)}`;
  const index = (points: P[], near: Near) => {
    const xs = points.map((p) => p[0]),
      ys = points.map((p) => p[1]);
    for (let x = Math.floor((Math.min(...xs) - ON_PISTE_M) / GRID_M); x <= Math.floor((Math.max(...xs) + ON_PISTE_M) / GRID_M); x++) {
      for (let y = Math.floor((Math.min(...ys) - ON_PISTE_M) / GRID_M); y <= Math.floor((Math.max(...ys) + ON_PISTE_M) / GRID_M); y++) {
        const key = `${x},${y}`;
        const list = cells.get(key);
        if (list) list.push(near);
        else cells.set(key, [near]);
      }
    }
  };
  pistes.forEach(({ rings, line }, k) => {
    for (const ring of rings ?? []) index(ring, { k, ring });
    line?.slice(1).forEach((b, j) => {
      index([line[j]!, b], { k, a: line[j]!, b });
    });
  });
  const at = (i: number): P => [samples[i * 4]! * ground, samples[i * 4 + 1]! * ground];
  const toSegment = (p: P, a: P, b: P) => {
    const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
    const len2 = dx * dx + dy * dy;
    const f = len2 === 0 ? 0 : Math.max(0, Math.min(1, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2));
    return Math.hypot(p[0] - a[0] - dx * f, p[1] - a[1] - dy * f);
  };
  /** The piste a point is on: inside an area first, else the nearest line within ON_PISTE_M; -1 for none. */
  const pisteAt = (p: P) => {
    let best = -1,
      bestD = ON_PISTE_M,
      area = false;
    for (const { k, ring, a, b } of cells.get(cell(...p)) ?? []) {
      if (ring) {
        if (!area && inside(p, ring)) [best, bestD, area] = [k, 0, true];
      } else if (!area) {
        const d = toSegment(p, a!, b!);
        if (d < bestD) [best, bestD] = [k, d];
      }
    }
    return best;
  };
  // Each sample's piste: -2 for no descent, -1 off the pistes.
  const on = new Int32Array(n).fill(-2);
  for (const a of day.meta.activities) {
    for (let i = a.offset; i < a.offset + a.count; i++) if (samples[i * 4 + 3] === 0) on[i] = pisteAt(at(i));
  }
  const step = (i: number) => (i > 0 && on[i - 1] !== -2 ? Math.hypot(at(i)[0] - at(i - 1)[0], at(i)[1] - at(i - 1)[1]) : 0);
  // Stretches of one value, then the short ones given to the one before (or after, for a descent's first).
  type Stretch = { from: number; to: number; k: number; metres: number };
  const stretchesOf = () => {
    const out: Stretch[] = [];
    for (let i = 0; i < n; i++) {
      const last = out[out.length - 1];
      if (last && last.k === on[i] && last.to === i - 1) {
        last.to = i;
        last.metres += step(i);
      } else out.push({ from: i, to: i, k: on[i]!, metres: 0 });
    }
    return out;
  };
  const key = (k: number) => {
    if (k < 0) return String(k);
    const { run, colour } = pistes[k]!;
    return run.name || run.ref ? `${run.name ?? ''}|${run.ref ?? ''}|${colour}` : `#${k}`;
  };
  for (let pass = 0; pass < 3; pass++) {
    const list = stretchesOf();
    list.forEach((s, j) => {
      if (s.k === -2 || s.metres >= MIN_STRETCH_M) return;
      const before = list[j - 1],
        after = list[j + 1];
      const into = before && before.k !== -2 && before.to === s.from - 1 ? before.k : after && after.k !== -2 ? after.k : s.k;
      for (let i = s.from; i <= s.to; i++) on[i] = into;
    });
  }
  // Pieces of one piste, one after another, are one stretch.
  const stretches: DescentStretch[] = [];
  const stretchAt = new Int32Array(n).fill(-1);
  for (const s of stretchesOf()) {
    if (s.k === -2) continue;
    const last = stretches[stretches.length - 1];
    const lastK = last ? on[last.to]! : -3;
    if (last && last.to === s.from - 1 && key(lastK) === key(s.k)) {
      last.to = s.to;
      last.metres += s.metres + step(s.from);
    } else {
      stretches.push({
        from: s.from,
        to: s.to,
        run: s.k >= 0 ? pistes[s.k]!.run : null,
        colour: s.k >= 0 ? pistes[s.k]!.colour : null,
        metres: s.metres,
      });
    }
    for (let i = s.from; i <= s.to; i++) stretchAt[i] = stretches.length - 1;
  }
  const metres: Descents['metres'] = { green: 0, blue: 0, red: 0, black: 0, orange: 0, off: 0 };
  for (const s of stretches) metres[s.colour ?? 'off'] += s.metres;
  return { stretches, metres, stretchAt };
}

/** The day as the engine gets it: without its pistes when they are hidden, so the snow stays white. */
export function withPistes(day: Day, shown: boolean): Day {
  if (shown || !day.meta.pistes) return day;
  const { pistes: _, ...meta } = day.meta;
  return { ...day, meta };
}
