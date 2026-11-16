import { describe, expect, it } from 'vitest';
import { pickAt } from './resortPick';
import type { Vec3 } from './stage';

// Looking straight down: x across the screen, z down it, a pixel a metre.
const project = ([x, , z]: Vec3) => ({ x, y: z });
const line = (...points: [number, number][]): Vec3[] => points.map(([x, z]) => [x, 0, z]);

describe('pickAt', () => {
  const shapes = {
    lifts: [line([0, 0], [100, 0])],
    pisteLines: [line([0, 50], [100, 50]), null],
    pisteAreas: [null, [line([200, 0], [300, 0], [300, 100], [200, 100])]],
  };

  it('picks a lift near its line before anything else', () => {
    expect(pickAt(shapes, project, 50, 8)).toEqual({ kind: 'lift', index: 0, at: [50, 0, 0] });
  });

  it('picks a piste near its line, or inside its area', () => {
    expect(pickAt(shapes, project, 50, 45)).toEqual({ kind: 'piste', index: 0, at: [50, 0, 50] });
    expect(pickAt(shapes, project, 250, 50)).toEqual({ kind: 'piste', index: 1, at: null });
  });

  it('picks nothing away from them all', () => {
    expect(pickAt(shapes, project, 150, 150)).toBeNull();
  });
});
