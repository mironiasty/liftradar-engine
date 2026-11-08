// Height grid for a square area, decoded from the same free Terrarium elevation tiles
// the maps use (height = R * 256 + G + B / 256 - 32768 metres).

import { type DayMeta, MAP_TILES, TERRAIN_TILES } from './common.ts';
import { LOOK } from './look.ts';

const TILE_SIZE = 256;
const SPIKE_M = 150; // a pixel this far below all its neighbours is bad data
const MAX_FALLBACK = 4; // an empty elevation tile looks this many zooms up for heights
const SEAM_REACH_PX = 4; // how far either side of a whole degree the elevation data can't be trusted

export type HeightGrid = {
  n: number; // grid is n x n
  heights: Float32Array; // row-major, row = local y (south), column = local x (east)
  x0: number;
  y0: number; // local mercator metres of grid[0][0]
  step: number; // local units between grid points
};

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
  /** What's at a spot of the map, from 0 to 1 across it. */
  const landAt = (u: number, v: number) => {
    const k = Math.min(n - 1, Math.max(0, Math.floor(v * n))) * n + Math.min(n - 1, Math.max(0, Math.floor(u * n)));
    return data[k * 4 + 3]! > 0 ? 'water' : (MAP_AREAS[smooth[k]!]?.[3] ?? 'ground');
  };
  return { image, landAt };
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

/**
 * One elevation tile's pixels. Some tiles of the dataset are empty, all black (two at zoom 14 by
 * Kasprowy Wierch, on 20°E): those are filled from the coarser tile above, up to MAX_FALLBACK zooms
 * up, each pixel doubled rather than blended, as blending would scramble the heights packed in the
 * colors.
 */
async function heightTile(zoom: number, tx: number, ty: number, depth = 0): Promise<ImageData> {
  const url = TERRAIN_TILES.replace('{z}', String(zoom)).replace('{x}', String(tx)).replace('{y}', String(ty));
  const bitmap = await createImageBitmap(await (await fetch(url)).blob());
  const ctx = new OffscreenCanvas(TILE_SIZE, TILE_SIZE).getContext('2d', { willReadFrequently: true })!;
  ctx.drawImage(bitmap, 0, 0, TILE_SIZE, TILE_SIZE);
  const data = ctx.getImageData(0, 0, TILE_SIZE, TILE_SIZE);
  if (!isEmptyTile(data) || depth >= MAX_FALLBACK || zoom === 0) return data;
  const parent = await heightTile(zoom - 1, tx >> 1, ty >> 1, depth + 1);
  const half = TILE_SIZE / 2,
    [ox, oy] = [(tx & 1) * half, (ty & 1) * half];
  for (let y = 0; y < TILE_SIZE; y++) {
    for (let x = 0; x < TILE_SIZE; x++) {
      const from = ((oy + (y >> 1)) * TILE_SIZE + ox + (x >> 1)) * 4,
        to = (y * TILE_SIZE + x) * 4;
      data.data.set(parent.data.subarray(from, from + 4), to);
    }
  }
  return data;
}

/** A tile with no heights: every pixel black, which decodes to -32768 m. */
function isEmptyTile({ data }: ImageData) {
  for (let i = 0; i < data.length; i += 4) if (data[i] || data[i + 1] || data[i + 2]) return false;
  return true;
}

/** `zoom` 13 is ~19 m per pixel at Alpine latitudes; use 14 (~10 m) for small scenes. */
export async function loadHeightGrid(meta: DayMeta, cx: number, cy: number, half: number, n: number, zoom = 13): Promise<HeightGrid> {
  const scale = 2 ** zoom;
  const toMerc = (x: number, y: number): [number, number] => [meta.origin[0] + x / meta.unit_m, meta.origin[1] + y / meta.unit_m];
  const [mx0, my0] = toMerc(cx - half, cy - half);
  const [mx1, my1] = toMerc(cx + half, cy + half);
  const tx0 = Math.floor(mx0 * scale),
    tx1 = Math.floor(mx1 * scale);
  const ty0 = Math.floor(my0 * scale),
    ty1 = Math.floor(my1 * scale);

  const tiles = new Map<string, ImageData>();
  await Promise.all(
    Array.from({ length: (tx1 - tx0 + 1) * (ty1 - ty0 + 1) }, async (_, k) => {
      const tx = tx0 + (k % (tx1 - tx0 + 1));
      const ty = ty0 + Math.floor(k / (tx1 - tx0 + 1));
      tiles.set(`${tx}/${ty}`, await heightTile(zoom, tx, ty));
    }),
  );

  // The elevation data was built in 1 degree squares, and some of their seams are narrow false
  // trenches, 60 m deep along 20°E. Pixels on a whole degree are bridged from the good ones beside them.
  const worldPx = scale * TILE_SIZE;
  const degreesBetween = (from: number, to: number) =>
    Array.from({ length: Math.ceil(to) - Math.floor(from) + 1 }, (_, k) => Math.floor(from) + k);
  const lngOf = (mx: number) => mx * 360 - 180;
  const latOf = (my: number) => (Math.atan(Math.sinh(Math.PI * (1 - 2 * my))) * 180) / Math.PI;
  const seamColumns = degreesBetween(lngOf(mx0), lngOf(mx1)).map((lng) => ((lng + 180) / 360) * worldPx);
  const seamRows = degreesBetween(latOf(my1), latOf(my0)).map((lat) => {
    const s = Math.sin((lat * Math.PI) / 180);
    return (0.5 - Math.log((1 + s) / (1 - s)) / (4 * Math.PI)) * worldPx;
  });
  const seamNear = (v: number, seams: number[]) => seams.find((seam) => Math.abs(v - seam) <= SEAM_REACH_PX);

  /** Height at a global pixel, with seams bridged. */
  const pixel = (gx: number, gy: number): number => {
    const column = seamNear(gx, seamColumns);
    if (column !== undefined) {
      const [a, b] = [Math.floor(column - SEAM_REACH_PX - 1), Math.ceil(column + SEAM_REACH_PX + 1)];
      return pixel(a, gy) + ((pixel(b, gy) - pixel(a, gy)) * (gx - a)) / (b - a);
    }
    const row = seamNear(gy, seamRows);
    if (row !== undefined) {
      const [a, b] = [Math.floor(row - SEAM_REACH_PX - 1), Math.ceil(row + SEAM_REACH_PX + 1)];
      return pixel(gx, a) + ((pixel(gx, b) - pixel(gx, a)) * (gy - a)) / (b - a);
    }
    return sound(gx, gy);
  };

  // The elevation data has odd pixels kilometres deep (one at -5330 m on Kasprowy Wierch), doubled
  // into little blocks where a tile was filled from a coarser one: a pixel far below the pixels two
  // away on all four sides takes their middle height instead.
  const sound = (gx: number, gy: number) => {
    const h = rawPixel(gx, gy);
    const around: [number, number, number, number] = [
      rawPixel(gx - 2, gy),
      rawPixel(gx + 2, gy),
      rawPixel(gx, gy - 2),
      rawPixel(gx, gy + 2),
    ];
    around.sort((a, b) => a - b);
    return h < around[0] - SPIKE_M ? (around[1] + around[2]) / 2 : h;
  };

  // Height at a global pixel of the tile mosaic (clamped to the tiles we have).
  const rawPixel = (gx: number, gy: number) => {
    gx = Math.min(Math.max(gx, tx0 * TILE_SIZE), (tx1 + 1) * TILE_SIZE - 1);
    gy = Math.min(Math.max(gy, ty0 * TILE_SIZE), (ty1 + 1) * TILE_SIZE - 1);
    const tile = tiles.get(`${Math.floor(gx / TILE_SIZE)}/${Math.floor(gy / TILE_SIZE)}`)!;
    const o = ((gy % TILE_SIZE) * TILE_SIZE + (gx % TILE_SIZE)) * 4;
    return tile.data[o]! * 256 + tile.data[o + 1]! + tile.data[o + 2]! / 256 - 32768;
  };

  // Bilinear between pixels: nearest-pixel sampling makes flat terraces that show as stripes.
  const heights = new Float32Array(n * n);
  const step = (2 * half) / (n - 1);
  for (let row = 0; row < n; row++) {
    for (let col = 0; col < n; col++) {
      const [mx, my] = toMerc(cx - half + col * step, cy - half + row * step);
      const fx = mx * scale * TILE_SIZE - 0.5,
        fy = my * scale * TILE_SIZE - 0.5;
      const x = Math.floor(fx),
        y = Math.floor(fy),
        tx = fx - x,
        ty = fy - y;
      heights[row * n + col] =
        (pixel(x, y) * (1 - tx) + pixel(x + 1, y) * tx) * (1 - ty) + (pixel(x, y + 1) * (1 - tx) + pixel(x + 1, y + 1) * tx) * ty;
    }
  }
  return { n, heights, x0: cx - half, y0: cy - half, step };
}

/** Bilinear height at a local position (clamped to the grid). */
export function heightAt(grid: HeightGrid, x: number, y: number) {
  const fx = Math.min(grid.n - 1.001, Math.max(0, (x - grid.x0) / grid.step));
  const fy = Math.min(grid.n - 1.001, Math.max(0, (y - grid.y0) / grid.step));
  const c = Math.floor(fx),
    r = Math.floor(fy),
    tx = fx - c,
    ty = fy - r;
  const h = (rr: number, cc: number) => grid.heights[rr * grid.n + cc]!;
  return (h(r, c) * (1 - tx) + h(r, c + 1) * tx) * (1 - ty) + (h(r + 1, c) * (1 - tx) + h(r + 1, c + 1) * tx) * ty;
}
