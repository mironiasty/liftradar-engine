// The resort the day was in: liftradar.eu's, else the ski area's.

import type { Day } from '@animation';
import { getJson, LIFTRADAR } from './data';
import { frame, inside } from './geo';
import type { LiftRide, P, Resort, SkiArea, SkiData } from './types';

const AREA_NEAR_M = 3000; // a day with no lift recognised is at a resort whose point is this close...
const AREA_SHARE = 0.3; // ...unless this much of the route is inside one resort's outline

const resortPage = (id: string) => `${LIFTRADAR}resort.html?r=${id}`;

/**
 * The resort the day was at: liftradar's, of most of the rides' lifts; else OpenSkiData's area of
 * most of them; else the area most of the route is inside, or whose point is nearest, within
 * AREA_NEAR_M. A liftradar resort a tile names no area for is looked up by its id.
 */
export async function resortOf(day: Day, rides: LiftRide[], data: SkiData, fetcher: typeof fetch = fetch): Promise<Resort | null> {
  const lr = mostCommon(rides.flatMap((r) => (r.lift.lr ? [r.lift.lr] : [])));
  if (lr) {
    let name = data.areas.find((a) => a.lr?.id === lr)?.lr?.name;
    name ??= (await getJson<{ name?: string }>(`${LIFTRADAR}json/${lr}.json`, fetcher).catch(() => null))?.name;
    if (name) return { name, lr, url: resortPage(lr) };
  }
  const area = mostCommon(rides.flatMap((r) => r.lift.areas.filter((a) => a.name || a.lr).slice(0, 1)));
  if (area) return areaResort(area);

  // No lift recognised: where the route is.
  const { toLonLat } = frame(day);
  const route: P[] = [];
  const step = Math.max(1, Math.floor(day.meta.samples / 300));
  for (let i = 0; i < day.meta.samples; i += step) route.push(toLonLat(day.samples[i * 4]!, day.samples[i * 4 + 1]!));
  const named = data.areas.filter((a) => a.name || a.lr);
  const insideOf = route.flatMap((p) => named.filter((a) => a.outline?.some((ring) => inside(p, ring))).slice(0, 1));
  const within = mostCommon(insideOf);
  if (within && insideOf.filter((a) => a === within).length >= AREA_SHARE * route.length) return areaResort(within);
  // Else the area nearest the day's highest point (a day's top is on its resort's lifts), or the
  // route's nearest one.
  let top = 0;
  for (let i = 1; i < day.meta.samples; i++) if (day.altitude[i]! > day.altitude[top]!) top = i;
  const highest = toLonLat(day.samples[top * 4]!, day.samples[top * 4 + 1]!);
  const metres = (a: P, b: P) => Math.hypot((a[0] - b[0]) * Math.cos((a[1] * Math.PI) / 180), a[1] - b[1]) * 111_320;
  const nearestTo = (points: P[]) => {
    let nearest: { area: SkiArea; d: number } | null = null;
    for (const area of named) {
      const d = Math.min(...points.map((p) => metres(p, area.p)));
      if (d <= AREA_NEAR_M && (!nearest || d < nearest.d)) nearest = { area, d };
    }
    return nearest?.area;
  };
  const found = nearestTo([highest]) ?? nearestTo(route);
  return found ? areaResort(found) : null;
}

function areaResort(area: SkiArea): Resort | null {
  if (area.lr) return { name: area.lr.name, lr: area.lr.id, url: resortPage(area.lr.id) };
  return area.name ? { name: area.name } : null;
}

/** The most common of `values`, the first one seen on a tie; undefined for none. */
function mostCommon<T>(values: T[]): T | undefined {
  const counts = new Map<T, number>();
  for (const v of values) counts.set(v, (counts.get(v) ?? 0) + 1);
  let best: T | undefined;
  counts.forEach((count, v) => {
    if (best === undefined || count > counts.get(best)!) best = v;
  });
  return best;
}
