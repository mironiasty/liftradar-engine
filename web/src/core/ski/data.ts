// Fetching the ski tiles around a day. Only the tiles' numbers leave the browser, never the route.

import type { Day } from '@animation';
import { frame, mercator } from './geo';
import type { SkiArea, SkiData, SkiLift, SkiRun, Tile } from './types';

export const SKI_BASE = 'https://liftradar.eu/ski/v1/';
export const LIFTRADAR = 'https://liftradar.eu/';
const ZOOM = 10;
const MAX_TILES = 9; // a ski day needs one to four; a longer route isn't a ski day
const MARGIN_M = 1000; // tiles this far around the route too, for a lift just outside it
const FETCH_TIMEOUT_MS = 5000;

/** The zoom-10 tiles under the day, with a margin, or none for a route far too big for a ski day. */
export function tilesFor(day: Day): [number, number][] {
  const { toLonLat } = frame(day);
  const { samples } = day;
  let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity];
  for (let i = 0; i < day.meta.samples; i++) {
    x0 = Math.min(x0, samples[i * 4]!);
    x1 = Math.max(x1, samples[i * 4]!);
    y0 = Math.min(y0, samples[i * 4 + 1]!);
    y1 = Math.max(y1, samples[i * 4 + 1]!);
  }
  if (!Number.isFinite(x0)) return [];
  const [west, north] = toLonLat(x0, y0);
  const [east, south] = toLonLat(x1, y1);
  const pad = MARGIN_M / 111_320;
  const padLon = pad / Math.cos((((north + south) / 2) * Math.PI) / 180);
  const n = 2 ** ZOOM;
  const tile = (lon: number, lat: number) => {
    const [mx, my] = mercator(lon, lat);
    return [Math.min(n - 1, Math.max(0, Math.floor(mx * n))), Math.min(n - 1, Math.max(0, Math.floor(my * n)))];
  };
  const [tx0, ty0] = tile(west - padLon, north + pad);
  const [tx1, ty1] = tile(east + padLon, south - pad);
  if ((tx1! - tx0! + 1) * (ty1! - ty0! + 1) > MAX_TILES) return [];
  const out: [number, number][] = [];
  for (let x = tx0!; x <= tx1!; x++) for (let y = ty0!; y <= ty1!; y++) out.push([x, y]);
  return out;
}

export async function getJson<T>(url: string, fetcher: typeof fetch): Promise<T | null> {
  const abort = new AbortController();
  const timer = setTimeout(() => abort.abort(), FETCH_TIMEOUT_MS);
  try {
    const response = await fetcher(url, { signal: abort.signal });
    return response.ok ? ((await response.json()) as T) : null; // 404: nothing in that tile
  } finally {
    clearTimeout(timer);
  }
}

/**
 * The lifts, areas and runs of the tiles under the day. One in several tiles comes once. Null when
 * the tiles can't be read (offline, or liftradar.eu down): the day plays as it always did.
 */
export async function loadSkiData(day: Day, fetcher: typeof fetch = fetch): Promise<SkiData | null> {
  const tiles = tilesFor(day);
  if (tiles.length === 0) return null;
  try {
    const meta = await getJson<{ build: string; attribution: string }>(`${SKI_BASE}meta.json`, fetcher);
    if (!meta) return null;
    const read = await Promise.all(
      tiles.map(([x, y]) => getJson<Tile>(`${SKI_BASE}${ZOOM}/${x}/${y}.json?b=${encodeURIComponent(meta.build)}`, fetcher)),
    );
    const lifts = new Map<string, SkiLift>();
    const areas = new Map<string, SkiArea>();
    const runs = new Map<string, SkiRun>();
    read.forEach((tile, t) => {
      if (tile?.v !== 1) return;
      // The same area in another tile is the same object, so a lift's areas compare equal.
      const own = tile.areas.map((area, k) => {
        const key = area.osm ?? `${area.name ?? ''}@${area.p.join(',')}`;
        if (!areas.has(key)) areas.set(key, area);
        return areas.get(key) ?? tile.areas[k]!;
      });
      tile.lifts.forEach((lift, k) => {
        const key = lift.osm ?? `${t}:${k}`;
        if (!lifts.has(key) && lift.c.length >= 2) lifts.set(key, { ...lift, areas: lift.areas.map((i) => own[i]!).filter(Boolean) });
      });
      // OpenSkiData cuts one way into several runs where it is shared with another piste, all with
      // its id: a run is its id and where it starts.
      (tile.runs ?? []).forEach((run, k) => {
        const start = run.c?.[0] ?? run.poly?.[0]?.[0];
        const key = run.osm ? `${run.osm}@${start?.slice(0, 2).join(',')}` : `${t}:${k}`;
        if (!runs.has(key)) runs.set(key, run);
      });
    });
    return { lifts: [...lifts.values()], areas: [...areas.values()], runs: [...runs.values()], attribution: meta.attribution };
  } catch {
    return null;
  }
}
