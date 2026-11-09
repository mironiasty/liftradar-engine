// Fetching the land under a day: the elevation tiles for its heights (built in heights.ts), and the
// street map of a ride, repainted in flat cartoon colors.

import { type DayMeta, MAP_TILES } from './common.ts';
import { type HeightGrid, HeightGridBuilder, heightTileUrl } from './heights.ts';
import { LOOK } from './look.ts';
import { FOREST, HOUSE, NONE } from './props.ts';

const TILE_SIZE = 256;
const MAP_WATER = [170, 211, 223] as const; // the color OpenStreetMap paints water
const WATER_MATCH = 36;
const WATER_GAP_PX = 2; // ferry lines this thin on the water are ignored: much more drowns land between ponds
const LABEL_LAND_SHARE = 0.3; // a patch inside the water with less of its area in land colors is a label

/** How far every cell of a square is from the nearest set cell, in cells: two sweeps across it. */
function distanceTo(set: Uint8Array, n: number) {
  const far = new Float32Array(n * n).fill(1e6);
  for (let k = 0; k < n * n; k++) if (set[k]) far[k] = 0;
  const sweep = (start: number, step: number) => {
    for (let r = start; r >= 0 && r < n; r += step) {
      for (let c = start; c >= 0 && c < n; c += step) {
        const k = r * n + c;
        const from = (dr: number, dc: number, cost: number) => {
          const [rr, cc] = [r + dr, c + dc];
          if (rr >= 0 && rr < n && cc >= 0 && cc < n) far[k] = Math.min(far[k]!, far[rr * n + cc]! + cost);
        };
        from(-step, 0, 1);
        from(0, -step, 1);
        from(-step, -step, Math.SQRT2);
        from(-step, step, Math.SQRT2);
      }
    }
  };
  sweep(0, 1);
  sweep(n - 1, -1);
  return far;
}

/** Writes each pixel's distance from land into the map's alpha, up to 255: 0 is land. */
function markWater(image: ImageData) {
  const n = image.width,
    data = image.data;
  const water = new Uint8Array(n * n);
  for (let k = 0; k < n * n; k++) {
    const miss =
      Math.abs(data[k * 4]! - MAP_WATER[0]) + Math.abs(data[k * 4 + 1]! - MAP_WATER[1]) + Math.abs(data[k * 4 + 2]! - MAP_WATER[2]);
    water[k] = miss < WATER_MATCH ? 1 : 0;
  }
  // Close up lines on the water: grow it over thin things, then shrink it back.
  const toWater = distanceTo(water, n);
  const grown = toWater.map((d) => (d > WATER_GAP_PX ? 1 : 0));
  const shrunk = distanceTo(Uint8Array.from(grown), n).map((d) => (d > WATER_GAP_PX ? 0 : 1));
  // What's left inside the water is a label or an island. Only an island has the colors of land.
  const seen = new Uint8Array(n * n);
  for (let k = 0; k < n * n; k++) {
    if (seen[k] || !shrunk[k]) continue;
    const patch = [k];
    seen[k] = 1;
    let [lands, edge] = [0, false];
    for (let i = 0; i < patch.length; i++) {
      const at = patch[i]!,
        r = Math.floor(at / n),
        c = at % n;
      if (isLandColor(data[at * 4]!, data[at * 4 + 1]!, data[at * 4 + 2]!)) lands++;
      edge ||= r === 0 || c === 0 || r === n - 1 || c === n - 1;
      for (const next of [c > 0 ? at - 1 : -1, c < n - 1 ? at + 1 : -1, r > 0 ? at - n : -1, r < n - 1 ? at + n : -1]) {
        if (next >= 0 && shrunk[next] && !seen[next]) {
          seen[next] = 1;
          patch.push(next);
        }
      }
    }
    if (!edge && lands < patch.length * LABEL_LAND_SHARE) for (const at of patch) shrunk[at] = 0;
  }
  const fromLand = distanceTo(Uint8Array.from(shrunk), n);
  for (let k = 0; k < n * n; k++) data[k * 4 + 3] = Math.min(255, Math.round(fromLand[k]!));
  return image;
}

// OpenStreetMap's colors for what's on the ground, and which of LOOK.rides.land paints each. A few
// are lines rather than areas: they are kept as they are, and everything else thin goes.
const MAP_AREAS: [number, number, number, keyof typeof LOOK.rides.land, boolean?][] = [
  [242, 239, 233, 'ground'],
  [238, 240, 213, 'field'],
  [205, 235, 176, 'meadow'],
  [223, 240, 205, 'meadow'],
  [214, 217, 159, 'scrub'],
  [200, 215, 171, 'scrub'],
  [173, 209, 158, 'forest'],
  [157, 202, 138, 'forest'],
  [174, 223, 163, 'forest'],
  [200, 250, 204, 'park'],
  [181, 227, 181, 'park'],
  [224, 223, 223, 'town'],
  [242, 218, 217, 'town'],
  [255, 214, 209, 'town'],
  [235, 219, 232, 'works'],
  [217, 208, 201, 'roofs'],
  [255, 241, 186, 'beach'],
  [234, 216, 189, 'beach'],
  [232, 146, 162, 'bigRoad', true],
  [249, 178, 156, 'bigRoad', true],
  [252, 214, 164, 'bigRoad', true],
  [247, 250, 191, 'road', true],
];
const AREA_MATCH = 300; // squared distance in color: anything further off is text, a halo or a thin line
const SPECK_RADIUS = 2; // an area's smallest pieces are smoothed away over this many pixels

const isLandColor = (r: number, g: number, b: number) =>
  MAP_AREAS.some(([ar, ag, ab]) => (r - ar) ** 2 + (g - ag) ** 2 + (b - ab) ** 2 < AREA_MATCH);

/** Repaints the map's areas in flat cartoon colors. Water stays marked in the alpha. */
function paintLand(image: ImageData) {
  const land = LOOK.rides.land;
  const n = image.width,
    data = image.data;
  const paints = MAP_AREAS.map(([, , , name]) => hexRgb(land[name]));
  const unknown = 255;
  const known = new Map<number, number>();
  const classOf = (r: number, g: number, b: number) => {
    const key = (r << 16) | (g << 8) | b;
    let found = known.get(key);
    if (found === undefined) {
      let best = AREA_MATCH;
      found = unknown;
      MAP_AREAS.forEach(([ar, ag, ab], k) => {
        const miss = (r - ar) ** 2 + (g - ag) ** 2 + (b - ab) ** 2;
        if (miss < best) {
          best = miss;
          found = k;
        }
      });
      known.set(key, found);
    }
    return found;
  };
  const kinds = new Uint8Array(n * n);
  for (let k = 0; k < n * n; k++) kinds[k] = classOf(data[k * 4]!, data[k * 4 + 1]!, data[k * 4 + 2]!);

  // What couldn't be placed takes the nearest area that could.
  const far = new Float32Array(n * n);
  for (let k = 0; k < n * n; k++) far[k] = kinds[k] === unknown ? 1e6 : 0;
  const sweep = (start: number, step: number) => {
    for (let r = start; r >= 0 && r < n; r += step) {
      for (let c = start; c >= 0 && c < n; c += step) {
        const k = r * n + c;
        for (const [dr, dc, cost] of [
          [-step, 0, 1],
          [0, -step, 1],
          [-step, -step, Math.SQRT2],
          [-step, step, Math.SQRT2],
        ] as const) {
          const [rr, cc] = [r + dr, c + dc];
          if (rr < 0 || rr >= n || cc < 0 || cc >= n) continue;
          const from = rr * n + cc;
          if (far[from]! + cost < far[k]!) {
            far[k] = far[from]! + cost;
            kinds[k] = kinds[from]!;
          }
        }
      }
    }
  };
  sweep(0, 1);
  sweep(n - 1, -1);

  // The commonest area around each pixel, so what's left of labels doesn't show as specks.
  const smooth = kinds.slice();
  const count = new Uint16Array(MAP_AREAS.length);
  for (let r = SPECK_RADIUS; r < n - SPECK_RADIUS; r++) {
    for (let c = SPECK_RADIUS; c < n - SPECK_RADIUS; c++) {
      const k = r * n + c;
      if (MAP_AREAS[kinds[k]!]?.[4]) continue;
      count.fill(0);
      let top = kinds[k]!,
        most = 0;
      for (let dr = -SPECK_RADIUS; dr <= SPECK_RADIUS; dr++) {
        for (let dc = -SPECK_RADIUS; dc <= SPECK_RADIUS; dc++) {
          const kind = kinds[k + dr * n + dc]!;
          if (MAP_AREAS[kind]?.[4]) continue;
          if (++count[kind]! > most) {
            most = count[kind]!;
            top = kind;
          }
        }
      }
      smooth[k] = top;
    }
  }
  for (let k = 0; k < n * n; k++) {
    const paint = paints[smooth[k]!] ?? paints[0]!;
    data[k * 4] = paint[0];
    data[k * 4 + 1] = paint[1];
    data[k * 4 + 2] = paint[2];
  }
  // What may stand on each pixel: trees in forests, houses in towns, nothing on water or elsewhere.
  const props = new Uint8Array(n * n);
  for (let k = 0; k < n * n; k++) {
    const kind = data[k * 4 + 3]! > 0 ? 'water' : (MAP_AREAS[smooth[k]!]?.[3] ?? 'ground');
    props[k] = kind === 'town' || kind === 'roofs' ? HOUSE : kind === 'forest' ? FOREST : NONE;
  }
  return { image, land: { n, props } };
}
export type MapLand = ReturnType<typeof paintLand>;

const hexRgb = (hex: string): [number, number, number] => {
  const at = (i: number) => parseInt(hex.slice(i, i + 2), 16);
  return [at(1), at(3), at(5)];
};

/** The street map of a square area as one picture, `size` pixels wide, north up, its alpha marking water. */
export async function loadMapImage(meta: DayMeta, cx: number, cy: number, half: number, size: number, onPainting: () => void) {
  const span = (2 * half) / meta.unit_m; // of the whole world
  const zoom = Math.min(16, Math.floor(Math.log2(size / TILE_SIZE / span)));
  const scale = 2 ** zoom;
  const worldPx = (x: number, offset: number) => (offset + x / meta.unit_m) * scale * TILE_SIZE;
  const [x0, y0] = [worldPx(cx - half, meta.origin[0]), worldPx(cy - half, meta.origin[1])];
  const shrink = size / (span * scale * TILE_SIZE);
  const canvas = new OffscreenCanvas(size, size);
  const ctx = canvas.getContext('2d')!;
  ctx.fillStyle = '#eef0e6';
  ctx.fillRect(0, 0, size, size);
  const [first, last] = [Math.floor(x0 / TILE_SIZE), Math.floor((x0 + span * scale * TILE_SIZE) / TILE_SIZE)];
  const [top, bottom] = [Math.floor(y0 / TILE_SIZE), Math.floor((y0 + span * scale * TILE_SIZE) / TILE_SIZE)];
  const jobs = [];
  for (let tx = first; tx <= last; tx++) {
    for (let ty = top; ty <= bottom; ty++) {
      const url = MAP_TILES.replace('{z}', String(zoom)).replace('{x}', String(tx)).replace('{y}', String(ty));
      jobs.push(
        fetch(url)
          .then((r) => r.blob())
          .then(createImageBitmap)
          .then((bitmap) => {
            const place = (t: number, from: number) => (t * TILE_SIZE - from) * shrink;
            ctx.drawImage(bitmap, place(tx, x0), place(ty, y0), TILE_SIZE * shrink + 1, TILE_SIZE * shrink + 1);
          }),
      );
    }
  }
  await Promise.all(jobs);
  onPainting();
  await new Promise((done) => setTimeout(done, 60)); // time for the page to show that: painting holds it up
  return paintLand(markWater(ctx.getImageData(0, 0, size, size)));
}

/** A tile's pixels, decoded: RGBA, TILE_SIZE by TILE_SIZE. */
async function tilePixels(url: string): Promise<Uint8ClampedArray> {
  const bitmap = await createImageBitmap(await (await fetch(url)).blob());
  const ctx = new OffscreenCanvas(TILE_SIZE, TILE_SIZE).getContext('2d', { willReadFrequently: true })!;
  ctx.drawImage(bitmap, 0, 0, TILE_SIZE, TILE_SIZE);
  return ctx.getImageData(0, 0, TILE_SIZE, TILE_SIZE).data;
}

/**
 * The heights over a square (heights.ts builds them): fetches the elevation tiles the builder asks
 * for, round after round, as an empty tile asks for the one above it.
 */
export async function loadHeightGrid(meta: DayMeta, cx: number, cy: number, half: number, n: number, zoom: number): Promise<HeightGrid> {
  const builder = new HeightGridBuilder(meta, cx, cy, half, n, zoom);
  for (let wanted = builder.wanted(); wanted.length > 0; wanted = builder.wanted()) {
    const pixels = await Promise.all(wanted.map((id) => tilePixels(heightTileUrl(id))));
    wanted.forEach((id, k) => {
      builder.provide(id, pixels[k]!);
    });
  }
  return builder.build();
}
