// The resort's pistes as one picture over the terrain square, for the snow to be tinted with: white
// where there is none, each piste in its sign's colour, pale (LOOK.pistes). Easier pistes go first, so
// where pistes overlap the harder one shows, as it does on a piste map.

import type { DayMeta, Piste, PisteColour } from '../animation-api';
import { LOOK } from './look.ts';

const ORDER: PisteColour[] = ['green', 'blue', 'red', 'orange', 'black'];

/**
 * What goes on the picture under the pistes, in the same units: the villages' patches, and over them the
 * roads that matter, the smaller first (towns.ts), as the apps paint them (trailrider-ffi scene.rs).
 */
export type UnderPistes = { villages: [number, number][][]; roads: { widthM: number; line: [number, number][] }[] };

/** A village's patch: pale cream, which the land's shader washes the snow with only partly, so it stays light. */
const VILLAGE_FILL = '#f6f0e6';
/** A road: cleared tarmac, and its edge. */
const ROAD_FILL = '#736f69';
const ROAD_EDGE = '#4e4b47';

/**
 * The pistes of `meta` over the square of half-width `half` (in the samples' units) around (cx, cy),
 * `size` pixels wide, north up, as the street map is. `groundScale` turns those units into metres on
 * the ground. `under`: the villages and roads round a resort, painted first. Null when there's nothing.
 */
export function paintPistes(meta: DayMeta, cx: number, cy: number, half: number, groundScale: number, size: number, under?: UnderPistes) {
  const pistes = meta.pistes ?? [];
  if (!pistes.length && !under?.villages.length && !under?.roads.length) return null;
  const canvas = new OffscreenCanvas(size, size);
  const ctx = canvas.getContext('2d', { willReadFrequently: true })!;
  ctx.fillStyle = '#ffffff';
  ctx.fillRect(0, 0, size, size);
  const px = size / (2 * half); // pixels per unit
  const at = ([x, y]: [number, number]): [number, number] => [(x - cx + half) * px, (y - cy + half) * px];
  const path = (points: [number, number][], close: boolean) => {
    ctx.beginPath();
    points.forEach((p, k) => {
      if (k) ctx.lineTo(...at(p));
      else ctx.moveTo(...at(p));
    });
    if (close) ctx.closePath();
  };
  const width = (LOOK.pistes.widthM / groundScale) * px;
  ctx.lineJoin = ctx.lineCap = 'round';
  for (const ring of under?.villages ?? []) {
    path(ring, true);
    ctx.fillStyle = ctx.strokeStyle = VILLAGE_FILL;
    ctx.lineWidth = 1;
    ctx.fill();
    ctx.stroke();
  }
  for (const road of under?.roads ?? []) {
    const w = (road.widthM / groundScale) * px;
    path(road.line, false);
    ctx.strokeStyle = ROAD_EDGE;
    ctx.lineWidth = Math.max(2, w * 1.3);
    ctx.stroke();
    ctx.strokeStyle = ROAD_FILL;
    ctx.lineWidth = Math.max(1.5, w);
    ctx.stroke();
  }
  const byColour = (piste: Piste) => ORDER.indexOf(piste.colour);
  for (const piste of [...pistes].sort((a, b) => byColour(a) - byColour(b))) {
    const fill = LOOK.pistes[piste.colour];
    // A stretch shared with a harder piste has that one's colour for its edges, so it carries on.
    const edge = piste.also ? darker(LOOK.pistes[piste.also], LOOK.pistes.sharedEdge) : darker(fill, LOOK.pistes.edge);
    const band = piste.also ? 1.3 : 1;
    if (piste.areas) {
      for (const ring of piste.areas) {
        path(ring, true);
        ctx.fillStyle = fill;
        ctx.fill();
        ctx.strokeStyle = edge;
        ctx.lineWidth = Math.max(1, width * (piste.also ? 0.25 : 0.08));
        ctx.stroke();
      }
    } else if (piste.line) {
      // A darker band under a narrower fill: the piste with its edges.
      path(piste.line, false);
      ctx.strokeStyle = edge;
      ctx.lineWidth = Math.max(2, width * band);
      ctx.stroke();
      ctx.strokeStyle = fill;
      ctx.lineWidth = Math.max(1, width * 0.84 * (piste.also ? 0.85 : 1));
      ctx.stroke();
    }
  }
  return { image: ctx.getImageData(0, 0, size, size) };
}

/**
 * The pistes' mask (a picked piste's pieces), white on black, `size` pixels a side over the same square as paintPistes's picture
 * (the terrain's): its areas filled, its line a little wider than painted, so the picture's own edges
 * bound it where the terrain draws it in full colour (terrainLayer's setPicked).
 */
export function paintPicked(picked: Piste[], cx: number, cy: number, half: number, groundScale: number, size: number) {
  const canvas = new OffscreenCanvas(size, size);
  const ctx = canvas.getContext('2d', { willReadFrequently: true })!;
  ctx.fillStyle = '#000000';
  ctx.fillRect(0, 0, size, size);
  const px = size / (2 * half);
  const at = ([x, y]: [number, number]): [number, number] => [(x - cx + half) * px, (y - cy + half) * px];
  const path = (points: [number, number][], close: boolean) => {
    ctx.beginPath();
    points.forEach((p, k) => {
      if (k) ctx.lineTo(...at(p));
      else ctx.moveTo(...at(p));
    });
    if (close) ctx.closePath();
  };
  ctx.fillStyle = ctx.strokeStyle = '#ffffff';
  ctx.lineJoin = ctx.lineCap = 'round';
  const width = (LOOK.pistes.widthM / groundScale) * px;
  for (const piste of picked) {
    for (const ring of piste.areas ?? []) {
      path(ring, true);
      ctx.fill();
      ctx.lineWidth = Math.max(2, width * 0.3);
      ctx.stroke();
    }
    if (piste.line) {
      path(piste.line, false);
      ctx.lineWidth = Math.max(3, width * 1.6);
      ctx.stroke();
    }
  }
  return ctx.getImageData(0, 0, size, size);
}

function darker(hex: string, by: number) {
  const channel = (i: number) =>
    Math.round(parseInt(hex.slice(i, i + 2), 16) * by)
      .toString(16)
      .padStart(2, '0');
  return `#${channel(1)}${channel(3)}${channel(5)}`;
}
