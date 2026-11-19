import { describe, expect, it } from 'vitest';
import { inside, midway } from './mapLabels.ts';
import type { Vec3 } from './stage.ts';

/** Whether (x, z) is inside the ring, on the ground plane. */
const holds = (ring: Vec3[], x: number, z: number) => {
  let odd = false;
  for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
    const [a, b] = [ring[i]!, ring[j]!];
    if (a[2] > z !== b[2] > z && x < ((b[0] - a[0]) * (z - a[2])) / (b[2] - a[2]) + a[0]) odd = !odd;
  }
  return odd;
};

describe('a piste drawn as an area', () => {
  // A long bent band, as Hintertux's Schwarze Pfanne: a U whose corners' mean is in the gap between its arms.
  const band: Vec3[] = [
    [0, 0, 0],
    [100, 0, 0],
    [100, 0, 1000],
    [900, 0, 1000],
    [900, 0, 0],
    [1000, 0, 0],
    [1000, 0, 1100],
    [0, 0, 1100],
  ];

  it('has its name inside it, though its corners’ mean is outside', () => {
    const mean = [band.reduce((a, p) => a + p[0], 0) / band.length, band.reduce((a, p) => a + p[2], 0) / band.length];
    expect(holds(band, mean[0]!, mean[1]!)).toBe(false);
    const at = inside(band)!;
    expect(holds(band, at[0], at[1])).toBe(true);
  });

  it('has none with too few corners', () => {
    expect(inside(band.slice(0, 2))).toBeNull();
  });
});

describe('a line', () => {
  it('has its name halfway along it by length, not by its points', () => {
    expect(
      midway([
        [0, 0, 0],
        [10, 0, 0],
        [20, 0, 0],
        [100, 10, 0],
      ]),
    ).toEqual([50, 3.75, 0]);
  });
});
