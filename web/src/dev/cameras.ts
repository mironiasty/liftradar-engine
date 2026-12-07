// The apps' camera choices, as the dev pages pick them (?camera=): how close each one follows, from TrailRider's
// web app (src/core/model.ts, CAMERAS), without the labels.
import type { ShotTuning } from '@animation';

export type Camera = 'far' | 'mid' | 'close' | 'closest';

const SHOTS: Record<Camera, ShotTuning> = {
  far: {},
  mid: { zoom: 0.45, reachS: 0.4, frame: 0.33 },
  close: { zoom: 0.35, reachS: 0.25, frame: 0.36 },
  closest: { zoom: 0.25, reachS: 0.15, frame: 0.38 },
};

export const cameraOf = (id: Camera) => ({ id, shot: SHOTS[id] });
