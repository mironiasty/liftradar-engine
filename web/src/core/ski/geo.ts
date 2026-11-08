// Where things are: the day's local metres and the tiles' longitude and latitude, and the
// distances between points and lines.

import type { Day } from '@animation';
import type { P } from './types';

/** Web mercator, 0 to 1 across, y growing southwards. */
export function mercator(lon: number, lat: number): [number, number] {
  const phi = (lat * Math.PI) / 180;
  return [(lon + 180) / 360, (1 - Math.log(Math.tan(phi) + 1 / Math.cos(phi)) / Math.PI) / 2];
}

function lonLat(mx: number, my: number): [number, number] {
  return [mx * 360 - 180, (Math.atan(Math.sinh(Math.PI * (1 - 2 * my))) * 180) / Math.PI];
}

/** How the day's samples map to ground metres and back to the map. */
export function frame(day: Day) {
  const { origin, unit_m: unitM } = day.meta;
  const { samples } = day;
  const n = day.meta.samples;
  let lat = 0;
  for (let i = 0; i < n; i++) lat += lonLat(origin[0], origin[1] + samples[i * 4 + 1]! / unitM)[1] / n;
  const ground = Math.cos((lat * Math.PI) / 180); // mercator metres → ground metres
  /** A [lon, lat] in the samples' units. */
  const local = (lon: number, lat: number): [number, number] => {
    const [mx, my] = mercator(lon, lat);
    return [(mx - origin[0]) * unitM, (my - origin[1]) * unitM];
  };
  const toLonLat = (x: number, y: number) => lonLat(origin[0] + x / unitM, origin[1] + y / unitM);
  return { ground, local, toLonLat };
}

/** A line in ground metres, with how far along it each vertex is. */
export function polyline(points: P[]) {
  const at = [0];
  for (let k = 1; k < points.length; k++)
    at.push(at[k - 1]! + Math.hypot(points[k]![0] - points[k - 1]![0], points[k]![1] - points[k - 1]![1]));
  /** The distance from p to the line, and how far along it p's nearest point is. */
  const nearest = (p: P) => {
    let best = { d: Infinity, s: 0 };
    for (let k = 1; k < points.length; k++) {
      const [a, b] = [points[k - 1]!, points[k]!];
      const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
      const len2 = dx * dx + dy * dy;
      const f = len2 === 0 ? 0 : Math.max(0, Math.min(1, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2));
      const d = Math.hypot(p[0] - a[0] - dx * f, p[1] - a[1] - dy * f);
      if (d < best.d) best = { d, s: at[k - 1]! + f * Math.sqrt(len2) };
    }
    return best;
  };
  return { length: at[at.length - 1]!, nearest };
}

export const median = (values: number[]) => {
  const sorted = [...values].sort((a, b) => a - b);
  return sorted[sorted.length >> 1] ?? Infinity;
};

export function inside([x, y]: P, ring: P[]): boolean {
  let hit = false;
  for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
    const [[ax, ay], [bx, by]] = [ring[i]!, ring[j]!];
    if (ay > y !== by > y && x < ((bx - ax) * (y - ay)) / (by - ay) + ax) hit = !hit;
  }
  return hit;
}
