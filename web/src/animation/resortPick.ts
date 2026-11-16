// What's under a click in the resort view (resort.ts): the lift or piste nearest it on screen.
// Lifts first, within LIFT_PX of their line; then a piste drawn as an area the click is inside, or
// one drawn as a line within PISTE_PX of it.

import type { Vec3 } from './stage.ts';

const LIFT_PX = 12;
const PISTE_PX = 9;

/** A lift's and a piste's lines (and a piste's areas, outer rings first) in the scene, to pick from. */
export type PickShapes = { lifts: Vec3[][]; pisteLines: (Vec3[] | null)[]; pisteAreas: (Vec3[][] | null)[] };

/** A point on screen in CSS pixels, null behind the camera. */
type Project = (p: Vec3) => { x: number; y: number } | null;

/** What was picked, and the point of it nearest the click in the scene (null for an area: the caller finds the ground). */
export type PickHit = { kind: 'lift' | 'piste'; index: number; at: Vec3 | null } | null;

/** How far a click is from a line on screen, in pixels (infinity when none of it is in front), and the point of it nearest. */
function distanceTo(line: Vec3[], project: Project, x: number, y: number) {
  let best = { d: Infinity, at: line[0] ?? ([0, 0, 0] as Vec3) };
  let last = null as { x: number; y: number } | null;
  line.forEach((p, k) => {
    const s = project(p);
    if (s && last) {
      const [dx, dy] = [s.x - last.x, s.y - last.y];
      const t = Math.max(0, Math.min(1, ((x - last.x) * dx + (y - last.y) * dy) / (dx * dx + dy * dy || 1)));
      const d = Math.hypot(x - (last.x + dx * t), y - (last.y + dy * t));
      const q = line[k - 1]!;
      if (d < best.d) best = { d, at: [q[0] + (p[0] - q[0]) * t, q[1] + (p[1] - q[1]) * t, q[2] + (p[2] - q[2]) * t] };
    } else if (s) {
      const d = Math.hypot(x - s.x, y - s.y);
      if (d < best.d) best = { d, at: p };
    }
    last = s;
  });
  return best;
}

/** Whether a click is inside a ring as seen on screen (a ring partly behind the camera never holds it). */
function inside(ring: Vec3[], project: Project, x: number, y: number) {
  const points = ring.map(project);
  if (points.some((p) => !p)) return false;
  let holds = false;
  for (let i = 0, j = points.length - 1; i < points.length; j = i++) {
    const [a, b] = [points[i]!, points[j]!];
    if (a.y > y !== b.y > y && x < ((b.x - a.x) * (y - a.y)) / (b.y - a.y) + a.x) holds = !holds;
  }
  return holds;
}

/** The lift or piste at (x, y) on screen, if any. */
export function pickAt(shapes: PickShapes, project: Project, x: number, y: number): PickHit {
  let lift = { index: -1, d: LIFT_PX, at: null as Vec3 | null };
  shapes.lifts.forEach((line, index) => {
    const { d, at } = distanceTo(line, project, x, y);
    if (d < lift.d) lift = { index, d, at };
  });
  if (lift.index >= 0) return { kind: 'lift', index: lift.index, at: lift.at };
  let piste = { index: -1, d: PISTE_PX, at: null as Vec3 | null };
  shapes.pisteLines.forEach((line, index) => {
    if (!line) return;
    const { d, at } = distanceTo(line, project, x, y);
    if (d < piste.d) piste = { index, d, at };
  });
  if (piste.index >= 0) return { kind: 'piste', index: piste.index, at: piste.at };
  const area = shapes.pisteAreas.findIndex((rings) => rings?.[0] && inside(rings[0], project, x, y));
  return area >= 0 ? { kind: 'piste', index: area, at: null } : null;
}
