// The names written over a resort's land each frame (resort.ts): its places' (towns.ts), its lifts' and
// its pistes', each layer on or off, and each shown by the zoom as a map's are: from afar the places
// only, closer every lift too, closer still every piste (LabelZoom). As the core's screen_labels
// (trailrider-ffi scene.rs) does for the places: those in front of the camera and on the canvas, not
// behind the land, nor too far; the places first, then the lifts (the longer first), then the pistes,
// each nearer first. A place's name is left out where it would cover one already written; a lift's or a
// piste's is moved up or down a line instead (left out only where no line is free), so at a zoom where
// they show, all of them do. A name isn't repeated close by.
// A trial (liftradar's lift and piste names on the 3D map): only the web has it yet.
// Each station of a lift whose status the details files give has its mark too ('station', no name): a
// green dot or a red ring with ×, first (under the names), never moved or left out for them: the names move
// off them instead. Only from afar (STATION_MARKS_ZOOM): closer, the stations' roofs show it in the same colours.

import type { PisteColour } from '../animation-api';
import { FOVY, projectToScreen } from './orbit.ts';
import type { Vec3 } from './stage.ts';
import type { TownLabel } from './towns.ts';

export type LabelKind = 'place' | 'lift' | 'piste' | 'station';

/** Which names are written. */
export type LabelLayers = { places: boolean; lifts: boolean; pistes: boolean };
export const PLACES_ONLY: LabelLayers = { places: true, lifts: false, pistes: false };

/** The zoom (metres a CSS pixel, at the camera's target) closer than which every lift's name, and every piste's, is written. */
export type LabelZoom = { lifts: number; pistes: number };
export const LABEL_ZOOM: LabelZoom = { lifts: 12, pistes: 5 };
/** The zoom (metres a CSS pixel) closer than which the stations' marks are left out: their roofs show their lift's status. */
export const STATION_MARKS_ZOOM = 3;

/** A name to write, where it stands in the scene. */
export type MapLabel = {
  kind: LabelKind;
  name: string;
  at: Vec3;
  /** Within a kind, the higher first: a place's size (0 a hamlet … 3 a city), a lift's length in km. */
  rank: number;
  /** A place's: how far it's written, as many times the whole resort's view. */
  reach: number;
  /** A lift's OpenSkiData type, for its picture. */
  liftType?: string;
  /** A piste's colour on the signs. */
  colour?: PisteColour;
  /** A station's: its lift runs (true) or doesn't (false). */
  open?: boolean;
};

/** A name to write this frame, centred at `x, y` on the canvas (CSS pixels); `major` for a village or bigger. */
export type ScreenLabel = {
  kind: LabelKind;
  name: string;
  x: number;
  y: number;
  major: boolean;
  liftType?: string;
  colour?: PisteColour;
  /** A station's mark: its lift runs (true) or doesn't (false). */
  open?: boolean;
};

/** Written this far over where it stands, so a fold of the land in front doesn't hide it. */
const RISE_M: Record<LabelKind, number> = { place: 30, lift: 12, piste: 8, station: 14 };
/** Steps of the way to the eye tested against the land. */
const STEPS = 40;
/** At most this many names at once. */
const MOST = 150;
/** A lift's or piste's name isn't written further than this many times the camera's distance (the fog's there). */
const FAR = 4;
/** Where a lift's or piste's name goes when where it stands is taken: up or down this many pixels. */
const NUDGE = [0, -22, 22, -44, 44];
/** A name isn't written twice this close (pixels): a piste in many pieces, a lift's two sections. */
const REPEAT_PX = 220;
/** Half the room a station's mark takes, which the names keep off (it's drawn 12 across). */
const STATION_HALF_PX = 7;
const ORDER: Record<LabelKind, number> = { station: 0, place: 1, lift: 2, piste: 3 };
/** How far a place's name is written, by its size: a hamlet's nearer, a town's further. */
const PLACE_REACH = [0.8, 2, 4, 4];

/** The places' names, as towns.ts has them. */
export const placeLabels = (labels: TownLabel[]): MapLabel[] =>
  labels.map(({ name, rank, at }) => ({ kind: 'place', name, at, rank, reach: PLACE_REACH[rank] ?? 2 }));

/** The point halfway along a line, by its length. */
export function midway(line: Vec3[]): Vec3 | null {
  if (!line.length) return null;
  const legs = line.slice(1).map((p, k) => Math.hypot(p[0] - line[k]![0], p[2] - line[k]![2]));
  let left = legs.reduce((a, b) => a + b, 0) / 2;
  for (let k = 0; k < legs.length; k++) {
    if (left <= legs[k]!) {
      const [a, b, f] = [line[k]!, line[k + 1]!, legs[k]! ? left / legs[k]! : 0];
      return [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f, a[2] + (b[2] - a[2]) * f];
    }
    left -= legs[k]!;
  }
  return line[line.length - 1]!;
}

/** Where a ring's name goes: a point inside it, as far from its edges as a few dozen tried are (a long
 * bent area's middle can be outside it). Null for a ring with nothing inside. */
export function inside(ring: Vec3[]): [number, number] | null {
  if (ring.length < 3) return null;
  const xs = ring.map((p) => p[0]);
  const zs = ring.map((p) => p[2]);
  const [x0, x1, z0, z1] = [Math.min(...xs), Math.max(...xs), Math.min(...zs), Math.max(...zs)];
  const holds = (x: number, z: number) => {
    let odd = false;
    for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
      const [a, b] = [ring[i]!, ring[j]!];
      if (a[2] > z !== b[2] > z && x < ((b[0] - a[0]) * (z - a[2])) / (b[2] - a[2]) + a[0]) odd = !odd;
    }
    return odd;
  };
  const edge = (x: number, z: number) => {
    let best = Infinity;
    for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
      const [a, b] = [ring[j]!, ring[i]!];
      const [dx, dz] = [b[0] - a[0], b[2] - a[2]];
      const t = Math.max(0, Math.min(1, ((x - a[0]) * dx + (z - a[2]) * dz) / (dx * dx + dz * dz || 1)));
      best = Math.min(best, Math.hypot(x - a[0] - dx * t, z - a[2] - dz * t));
    }
    return best;
  };
  const N = 24;
  let best: { d: number; at: [number, number] } | null = null;
  for (let i = 0; i <= N; i++) {
    for (let j = 0; j <= N; j++) {
      const [x, z] = [x0 + ((x1 - x0) * (i + 0.5)) / (N + 1), z0 + ((z1 - z0) * (j + 0.5)) / (N + 1)];
      if (!holds(x, z)) continue;
      const d = edge(x, z);
      if (!best || d > best.d) best = { d, at: [x, z] };
    }
  }
  return best?.at ?? null;
}

/** The names to write this frame, of the layers that are on, at the zoom (`metresPerPx`) the camera is at. */
export function screenLabels(
  labels: MapLabel[],
  layers: LabelLayers,
  viewProj: Parameters<typeof projectToScreen>[0],
  eye: Vec3,
  w: number,
  h: number,
  wide: number,
  heightAt: (x: number, z: number) => number,
  metresPerPx: number,
  zoom: LabelZoom = LABEL_ZOOM,
): ScreenLabel[] {
  const on = {
    place: layers.places,
    lift: layers.lifts && metresPerPx < zoom.lifts,
    piste: layers.pistes && metresPerPx < zoom.pistes,
    station: metresPerPx >= STATION_MARKS_ZOOM,
  };
  // How far the camera's target is: metresPerPx × the canvas's height across, seen at FOVY.
  const distance = (metresPerPx * h) / (2 * Math.tan(FOVY / 2));
  const seen: { far: number; label: MapLabel; x: number; y: number }[] = [];
  for (const label of labels) {
    if (!on[label.kind]) continue;
    const { at } = label;
    const p: Vec3 = [at[0], at[1] + RISE_M[label.kind], at[2]];
    const far = Math.hypot(p[0] - eye[0], p[1] - eye[1], p[2] - eye[2]);
    if (label.kind === 'place' ? far > wide * label.reach : far > distance * FAR) continue;
    const s = projectToScreen(viewProj, [...p], w, h);
    if (!s || s.x < 0 || s.x > w || s.y < 0 || s.y > h) continue;
    let hidden = false;
    for (let k = 1; k < STEPS && !hidden; k++) {
      const t = k / STEPS;
      const q = [p[0] + (eye[0] - p[0]) * t, p[1] + (eye[1] - p[1]) * t, p[2] + (eye[2] - p[2]) * t];
      hidden = heightAt(q[0]!, q[2]!) > q[1]!;
    }
    if (!hidden) seen.push({ far, label, x: s.x, y: s.y });
  }
  seen.sort((a, b) => ORDER[a.label.kind] - ORDER[b.label.kind] || b.label.rank - a.label.rank || a.far - b.far);
  const boxes: [number, number, number, number][] = [];
  const out: ScreenLabel[] = [];
  let marks = 0;
  for (const { label, x: where, y: at } of seen) {
    const { kind, name } = label;
    if (kind === 'station') {
      out.push({ kind, name: '', x: where, y: at, major: false, ...(label.open !== undefined ? { open: label.open } : {}) });
      boxes.push([where - STATION_HALF_PX, at - STATION_HALF_PX, where + STATION_HALF_PX, at + STATION_HALF_PX]);
      marks++;
      continue;
    }
    const major = kind !== 'place' || label.rank > 0;
    if (out.some((o) => o.name === name && Math.hypot(o.x - where, o.y - at) < REPEAT_PX)) continue;
    // The pill's half width: the text, its padding, and a lift's picture or a piste's dot before it.
    const halfW = [...name].length * (kind === 'place' && major ? 4.2 : 3.6) + 10 + (kind === 'lift' ? 9 : kind === 'piste' ? 6 : 0);
    // Kept whole on the canvas: one near its edge moved in.
    const x = Math.min(Math.max(where, halfW + 4), w - halfW - 4);
    const free = (kind === 'place' ? [0] : NUDGE).map((dy): [number, number, number, number] => [
      x - halfW - 2,
      at + dy - 11,
      x + halfW + 2,
      at + dy + 11,
    ]);
    const b = free.find((b) => !boxes.some((o) => b[0] < o[2] && o[0] < b[2] && b[1] < o[3] && o[1] < b[3]));
    if (!b) continue;
    const y = (b[1] + b[3]) / 2;
    boxes.push(b);
    out.push({
      kind,
      name,
      x,
      y,
      major,
      ...(label.liftType ? { liftType: label.liftType } : {}),
      ...(label.colour ? { colour: label.colour } : {}),
    });
    if (out.length - marks >= MOST) break;
  }
  return out;
}
