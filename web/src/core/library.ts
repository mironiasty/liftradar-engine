// What the apps keep of a GPX file in their library, from the core (core/trailrider-core/src/library.rs), so
// all three name and draw a file the same: its id, its route's outline and when it started.
import { type GpxTrack, packPoints } from './gpx';
import * as core from './wasm/core.js';

/** A file's id: the same text gets the same id on every device. */
export const fileIdOf = (text: string): string => core.fileId(text);

/**
 * The route seen from above, squeezed into a unit square along its longer side, centred across the
 * shorter, y down: up to 121 points, rounded to thousandths (the core's library.rs).
 */
export function outlineOf(track: Pick<GpxTrack, 'points'>): [number, number][] {
  const flat = core.routeOutline(packPoints(track.points));
  return Array.from({ length: flat.length / 2 }, (_, i) => [flat[i * 2]!, flat[i * 2 + 1]!]);
}

/** When a track starts, ms since 1970: its first timed point, or null for a file without times. */
export const startOf = (track: Pick<GpxTrack, 'points'>): number | null => {
  const time = track.points.find((p) => p.time !== null)?.time;
  return time == null ? null : time * 1000;
};
