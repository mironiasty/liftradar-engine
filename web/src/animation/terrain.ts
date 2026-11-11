// Fetching the land under a day: the elevation tiles for its heights (built in heights.ts), and the
// street map of a ride, repainted in flat cartoon colors (streetMap.ts).

import type { DayMeta } from './common.ts';
import { type HeightGrid, HeightGridBuilder, heightTileUrl } from './heights.ts';
import { MAP_BACKGROUND, mapTiles, mapTileUrl, paintStreetMap } from './streetMap.ts';

const TILE_SIZE = 256;
/** A ride's street map (streetMap.ts): the picture, and what may stand on each of its pixels. */
export type MapLand = { image: ImageData; land: { n: number; props: Uint8Array } };

/** The street map of a square area as one picture, `size` pixels wide, north up, its alpha marking water. */
export async function loadMapImage(
  meta: DayMeta,
  cx: number,
  cy: number,
  half: number,
  size: number,
  onPainting: () => void,
): Promise<MapLand> {
  const { zoom, tiles } = mapTiles(meta, cx, cy, half, size);
  const ctx = new OffscreenCanvas(size, size).getContext('2d')!;
  ctx.fillStyle = MAP_BACKGROUND;
  ctx.fillRect(0, 0, size, size);
  const bitmaps = await Promise.all(tiles.map(async ({ x, y }) => createImageBitmap(await (await fetch(mapTileUrl(zoom, x, y))).blob())));
  // In the core's order, whichever came first: the tiles overlap by a pixel, and the map is the
  // same every time only if the same one ends on top.
  tiles.forEach(({ left, top, size: side }, k) => {
    ctx.drawImage(bitmaps[k]!, left, top, side, side);
  });
  onPainting();
  await new Promise((done) => setTimeout(done, 60)); // time for the page to show that: painting holds it up
  const image = ctx.getImageData(0, 0, size, size);
  return { image, land: { n: size, props: paintStreetMap(image.data, size) } };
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
