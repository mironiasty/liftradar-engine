// What the core makes of the land for the realistic map (core/trailrider-core/src/terrain_look.rs):
// the texture over the made-up height grid of shared/fixtures/heights, with trees here and there,
// and the detail tile every realistic day shares.
// Kept in shared/fixtures/terrain-look, the contract for every build of the core; `npm run fixtures`
// writes it again.

import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { json, keep, SHARED } from '../core/fixtureFiles';
import * as core from '../core/wasm/core.js';

const OUT = join(SHARED, 'fixtures/terrain-look');
const N = 48;
const SIZE_M = (N - 1) * 20;

/** Trees in two stands and a few on their own, metres from the square's middle. */
const TREES = [
  ...Array.from({ length: 12 }, (_, k) => [-200 + (k % 4) * 35, -150 + Math.floor(k / 4) * 40]),
  ...Array.from({ length: 9 }, (_, k) => [180 + (k % 3) * 50, 120 + Math.floor(k / 3) * 45]),
  [0, 0],
  [-460, 455],
  [470, -470],
].flat();

describe('terrain look fixtures', () => {
  it('works out the land once, as every build of the core does', () => {
    // Copied out: a small file's Buffer can be a slice of a larger shared one.
    const file = readFileSync(join(SHARED, 'fixtures/heights/heights.f32'));
    const heights = new Float32Array(file.buffer.slice(file.byteOffset, file.byteOffset + file.byteLength));
    expect(heights.length).toBe(N * N);
    const look = core.terrainLook(heights, N, SIZE_M, Float64Array.from(TREES));
    expect(look.length).toBe(N * N * 4);
    keep(OUT, 'spec.json', json({ heights: 'fixtures/heights/heights.f32', n: N, sizeM: SIZE_M, trees: TREES }));
    keep(OUT, 'look.rgba', look);
  });

  it('makes the same detail tile', () => {
    keep(OUT, 'detail.json', json(Array.from(core.detailFrame())));
    keep(OUT, 'detail.rgba', core.detailTexture());
  });
});
