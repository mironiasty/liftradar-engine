// The resort's pistes as one picture over the terrain square, for the snow to be tinted with: white
// where there is none, each piste in its sign's colour, pale (LOOK.pistes). Easier pistes go first, so
// where pistes overlap the harder one shows, as it does on a piste map.

import type { DayMeta, Piste, PisteColour } from '../animation-api';
import { LOOK } from './look.ts';

const ORDER: PisteColour[] = ['green', 'blue', 'red', 'orange', 'black'];

/**
 * The pistes of `meta` over the square of half-width `half` (in the samples' units) around (cx, cy),
 * `size` pixels wide, north up, as the street map is. `groundScale` turns those units into metres on
 * the ground. Null when there are none.
 */
export function paintPistes(meta: DayMeta, cx: number, cy: number, half: number, groundScale: number, size: number) {
  const pistes = meta.pistes;
  if (!pistes?.length) return null;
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
  const image = ctx.getImageData(0, 0, size, size);
  /** Whether world (x, z), metres from the square's centre, is on a piste. */
  const onPiste = (x: number, z: number, halfM: number) => {
    const [i, j] = [Math.floor((x / (2 * halfM) + 0.5) * size), Math.floor((z / (2 * halfM) + 0.5) * size)];
    if (i < 0 || j < 0 || i >= size || j >= size) return false;
    const k = (j * size + i) * 4;
    return image.data[k]! < 250 || image.data[k + 1]! < 250 || image.data[k + 2]! < 250;
  };
  return { image, onPiste };
}

function darker(hex: string, by: number) {
  const channel = (i: number) =>
    Math.round(parseInt(hex.slice(i, i + 2), 16) * by)
      .toString(16)
      .padStart(2, '0');
  return `#${channel(1)}${channel(3)}${channel(5)}`;
}
