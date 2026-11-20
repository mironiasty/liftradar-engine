// The solid figures' layer: rigid parts on a small skeleton, posed each frame by the Rust core
// (models.ts, core/trailrider-core/src/models) and drawn like the 3D lift, with an ink outline and
// a white halo. Model units are the chair's: x to the figure's right, y up, z forward, feet at the
// origin; LOOK.skierMesh.scale brings them down to the lift's size.

import type { TgpuRoot } from 'typegpu';
import { rgb } from './common.ts';
import { LOOK } from './look.ts';
import { createModelPasses } from './modelPasses.ts';
import { type Mesh, painted } from './models.ts';
import type { FigureFrame, Stage, Vec3 } from './stage.ts';

/** A column-major 4×4 matrix. */
// biome-ignore format: sixteen numbers
export type M4 = [number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number];

/**
 * How a figure stands this frame. `crouch` 0 is the most upright, 1 the deepest (or fastest);
 * `lean` tips it into a turn, positive to the right; `turn` is how far the upper body faces from
 * the feet; `slope` is the ground's pitch, negative downhill; `phase` is where a pedalling or
 * running figure is in its cycle, in radians.
 */
export type FigurePose = { crouch: number; lean: number; turn: number; slope: number; phase: number };

/** A figure's mesh, its bones, and how to pose them: 16 floats a bone into `out` from `at`. */
export type Figure = {
  mesh: Mesh;
  bones: number;
  height: number; // at a middling pose, in scaled model units, for the smallest size on screen
  pose(p: FigurePose, out: Float32Array, at: number): void;
};

const FLOATS = 12; // per instance: position + yaw, nothing yet, jacket

type Place = Parameters<Stage['skier']>[0];

function createFigureLayer(root: TgpuRoot, figure: Figure, capacity: number, unit: number, depthFormat: GPUTextureFormat) {
  const { mesh, bones: BONES } = figure;
  const device = root.device;
  const cap = Math.max(1, capacity);
  const data = new Float32Array(cap * FLOATS);
  // A row an instance, 4 texels (a matrix's columns) a bone (shared/shaders/models.wgsl).
  const boneData = new Float32Array(cap * BONES * 16);
  const painting = painted(mesh);
  const vertices = device.createBuffer({ size: Math.max(16, painting.byteLength), usage: GPUBufferUsage.VERTEX | GPUBufferUsage.COPY_DST });
  device.queue.writeBuffer(vertices, 0, painting);
  const instances = device.createBuffer({ size: data.byteLength, usage: GPUBufferUsage.VERTEX | GPUBufferUsage.COPY_DST });
  const bones = device.createTexture({
    size: [BONES * 4, cap],
    format: 'rgba32float',
    usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.COPY_DST,
  });
  const boneView = bones.createView();
  const passes = createModelPasses(root, depthFormat, 'figure', FLOATS * 4, [0, 32]);
  let count = 0;

  return {
    clear() {
      count = 0;
    },
    add({ at, yaw, body, pitch, lean, crouch, tint, phase = 0 }: Place) {
      if (count >= cap) return;
      data.set([...at, yaw, 0, 0, 0, 0, ...tint, 0], count * FLOATS);
      // The body's way relative to the feet, the short way round.
      const turnBy = Math.atan2(Math.sin(body - yaw), Math.cos(body - yaw));
      figure.pose({ crouch: Math.min(1, Math.max(0, crouch)), lean, turn: turnBy, slope: pitch, phase }, boneData, count * BONES * 16);
      count++;
    },
    draw(frame: FigureFrame, color: GPUTextureView, depth: GPUTextureView) {
      if (count === 0) return;
      device.queue.writeBuffer(instances, 0, data);
      device.queue.writeTexture({ texture: bones }, boneData, { bytesPerRow: BONES * 64 }, [BONES * 4, count]);
      passes.draw(
        frame,
        { vertices, vertexCount: mesh.count, instances, count, unit, bones: boneView, height: figure.height },
        color,
        depth,
      );
    },
  };
}

/**
 * `stage` with its skiers drawn as solid `figure`s (skiers, snowboarders, cyclists or runners),
 * `unit` world metres per model unit, each day in its own jacket.
 */
export function withFigures(
  stage: Stage,
  figure: Figure,
  capacity: number,
  unit: number,
  jackets: Vec3[] = [rgb(LOOK.skierLook.torso)],
): Stage {
  const placed: Place[] = [];
  return {
    ...stage,
    clear() {
      stage.clear();
      placed.length = 0;
    },
    skier(place) {
      placed.push({ ...place, tint: jackets[(place.day ?? 0) % jackets.length]! });
    },
    layers(root, depthFormat) {
      const inner = stage.layers(root, depthFormat);
      const figures = createFigureLayer(root, figure, capacity, unit, depthFormat);
      return {
        ...inner,
        drawMoving: (frame, color, depth) => {
          inner.drawMoving(frame, color, depth);
          figures.clear();
          placed.forEach((place) => {
            figures.add(place);
          });
          figures.draw(frame, color, depth);
        },
      };
    },
  };
}
