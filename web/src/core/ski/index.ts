// The lifts and ski areas around a ski day, from liftradar.eu's ski tiles (OpenSkiData cut into
// zoom-10 tiles, see liftradar's README "Ski tiles"): which lift each ride went up, so the animation
// shows it where it really is and as what it is, and the resort the day was in, by liftradar's name
// for it, and its pistes, to paint on the snow. Only the tiles' numbers leave the browser, as with
// the terrain tiles, never the route.
//
// Recognising them is the Rust core's (core/trailrider-core/src/ski), run as WebAssembly: this only
// fetches what it asks for and turns its answer back into objects.

import type { Day, PisteColour, RecognisedLift } from '@animation';
import type { LiftKind } from '../../animation-api';
import * as core from '../wasm/core.js';
import type { DescentStretch, Descents, LiftRide, Recognised, Resort, SkiData, SkiLift, SkiRun } from './types';

export type { DescentStretch, Descents, LiftRide, Recognised, Resort, SkiArea, SkiData, SkiLift, SkiRun } from './types';

export const SKI_BASE = core.skiBase();
const FETCH_TIMEOUT_MS = 5000;

const args = (day: Day) => [JSON.stringify(day.meta), day.samples, day.altitude] as const;

const pairs = (flat: Uint32Array): [number, number][] =>
  Array.from({ length: flat.length / 2 }, (_, i) => [flat[i * 2]!, flat[i * 2 + 1]!]);

/** The zoom-10 tiles under the day, with a margin, or none for a route far too big for a ski day. */
export const tilesFor = (day: Day) => pairs(core.tilesFor(...args(day)));

/** OpenSkiData's lift types as the engine's three kinds of lift; the others go up as chairlifts. */
export const liftKind = (type: string | undefined) => core.liftKind(type) as LiftKind;

/** A downhill piste's colour on the signs, in its country's convention; none of no known difficulty. */
export const pisteColour = (run: Pick<SkiRun, 'difficulty' | 'conv'>) =>
  (core.pisteColour(run.difficulty, run.conv) as PisteColour | undefined) ?? null;

async function fetched(url: string, fetcher: typeof fetch): Promise<Response | null> {
  const abort = new AbortController();
  const timer = setTimeout(() => abort.abort(), FETCH_TIMEOUT_MS);
  try {
    const response = await fetcher(url, { signal: abort.signal });
    return response.ok ? response : null; // 404: nothing there
  } finally {
    clearTimeout(timer);
  }
}

/**
 * The tiles under the day, merged. Null for a day that isn't a ski day, or when the tiles can't be
 * read (offline, or liftradar.eu down): the day plays as it always did.
 */
async function tilesOf(day: Day, fetcher: typeof fetch): Promise<core.SkiTiles | null> {
  const tiles = pairs(core.skiTiles(...args(day)));
  if (tiles.length === 0) return null;
  try {
    const meta = (await (await fetched(core.skiMetaUrl(), fetcher))?.json()) as { build: string; attribution: string } | undefined;
    if (!meta) return null;
    const texts = await Promise.all(
      tiles.map(async ([x, y]) => (await (await fetched(core.skiTileUrl(x, y, meta.build), fetcher))?.text()) ?? ''),
    );
    return core.mergeSkiTiles(meta.attribution, texts);
  } catch {
    return null;
  }
}

/** The lifts, areas and runs of the tiles under the day, each once; null as for `recognise`. */
export async function loadSkiData(day: Day, fetcher: typeof fetch = fetch): Promise<SkiData | null> {
  const tiles = await tilesOf(day, fetcher);
  if (!tiles) return null;
  try {
    return JSON.parse(tiles.json()) as SkiData;
  } finally {
    tiles.free();
  }
}

/** What core's SkiRecognition.finish() writes. */
interface Finished {
  rides: { from: number; to: number; lift: number }[];
  lifts: Record<string, SkiLift>;
  runs: Record<string, SkiRun>;
  recognised: RecognisedLift[];
  resort_lifts: NonNullable<Day['meta']['resort_lifts']>;
  pistes: NonNullable<Day['meta']['pistes']>;
  descents: { stretches: (Omit<DescentStretch, 'run'> & { run: number | null })[]; metres: Descents['metres'] } | null;
  attribution: string | null;
  resort: Resort | null;
}

/**
 * The day with its lifts and resort recognised from liftradar.eu's ski tiles. Skiing and
 * snowboarding only; a day it can't read the tiles for plays as before, with no resort.
 */
export async function recognise(day: Day, fetcher: typeof fetch = fetch): Promise<Recognised> {
  const none: Recognised = { day, rides: [], resort: null, descents: null, attribution: null };
  const tiles = await tilesOf(day, fetcher);
  if (!tiles) return none;
  let found: core.SkiRecognition;
  try {
    found = tiles.recognise(...args(day));
  } finally {
    tiles.free();
  }
  try {
    // A liftradar resort the tiles have no name for: its name from liftradar.eu, if it answers.
    let name: string | undefined;
    if (found.lookup) {
      const response = await fetched(core.resortJsonUrl(found.lookup), fetcher).catch(() => null);
      name = ((await response?.json().catch(() => null)) as { name?: string } | null)?.name;
    }
    const out: Finished = JSON.parse(found.finish(name));
    const lift = (k: number) => out.lifts[k]!;
    const rides: LiftRide[] = out.rides.map(({ from, to, lift: k }) => ({ from, to, lift: lift(k) }));
    const descents: Descents | null = out.descents && {
      stretches: out.descents.stretches.map(({ from, to, run, colour, metres }) => ({
        from,
        to,
        run: run === null ? null : out.runs[run]!,
        colour,
        metres,
      })),
      metres: out.descents.metres,
      stretchAt: found.stretchAt,
    };
    const { recognised: lifts, resort_lifts, pistes } = out;
    const meta = {
      ...day.meta,
      ...(lifts.length ? { lifts } : {}),
      ...(resort_lifts.length ? { resort_lifts } : {}),
      ...(pistes.length ? { pistes } : {}),
    };
    const samples = lifts.length || pistes.length ? found.samples : day.samples;
    return {
      day: lifts.length || pistes.length || resort_lifts.length ? { ...day, samples, meta } : day,
      rides,
      resort: out.resort,
      descents,
      attribution: out.attribution,
    };
  } finally {
    found.free();
  }
}

/** The day as the engine gets it: without its pistes when they are hidden, so the snow stays white. */
export function withPistes(day: Day, shown: boolean): Day {
  if (shown || !day.meta.pistes) return day;
  const { pistes: _, ...meta } = day.meta;
  return { ...day, meta };
}
