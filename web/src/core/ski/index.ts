// The lifts and ski areas around a ski day, from liftradar.eu's ski tiles (OpenSkiData cut into
// zoom-10 tiles, see liftradar's README "Ski tiles"): which lift each ride went up, so the animation
// shows it where it really is and as what it is, and the resort the day was in, by liftradar's name
// for it, and its pistes, to paint on the snow. Only the tiles' numbers leave the browser, as with
// the terrain tiles, never the route.

import type { Day } from '@animation';
import { loadSkiData } from './data';
import { extendRides, matchRides, recognisedLifts } from './lifts';
import { matchDescents, pistesOf } from './pistes';
import { resortOf } from './resort';
import type { Recognised } from './types';

export { LIFTRADAR, loadSkiData, SKI_BASE, tilesFor } from './data';
export { extendRides, liftKind, matchRides, recognisedLifts, ridesOf } from './lifts';
export { matchDescents, pisteColour, pistesOf, withPistes } from './pistes';
export { resortOf } from './resort';
export type { DescentStretch, Descents, LiftRide, Recognised, Resort, SkiArea, SkiData, SkiLift, SkiRun } from './types';

/**
 * The day with its lifts and resort recognised from liftradar.eu's ski tiles. Skiing and
 * snowboarding only; a day it can't read the tiles for plays as before, with no resort.
 */
export async function recognise(day: Day, fetcher: typeof fetch = fetch): Promise<Recognised> {
  const none: Recognised = { day, rides: [], resort: null, descents: null, attribution: null };
  if (day.meta.kind || day.meta.one_run) return none;
  const data = await loadSkiData(day, fetcher);
  if (!data) return none;
  const matched = matchRides(day, data.lifts);
  const resort = await resortOf(day, matched, data, fetcher);
  const { samples, rides } = extendRides(day, matched);
  const lifts = recognisedLifts(day, rides);
  const pistes = pistesOf(day, data.runs);
  const descents = pistes.length ? matchDescents({ ...day, samples }, data.runs) : null;
  const meta = { ...day.meta, ...(lifts.length ? { lifts } : {}), ...(pistes.length ? { pistes } : {}) };
  return {
    day: lifts.length || pistes.length ? { ...day, samples, meta } : day,
    rides,
    resort,
    descents,
    attribution: rides.length || resort || pistes.length ? data.attribution : null,
  };
}
