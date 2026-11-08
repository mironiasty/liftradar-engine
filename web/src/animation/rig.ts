// What every solid figure shares: rigid parts on a small skeleton, posed on the CPU each frame and
// drawn like the 3D lift, with an ink outline and a white halo. A figure (skierMesh.ts,
// snowboarderMesh.ts, cyclistMesh.ts, runnerMesh.ts) provides its mesh and how to pose it; this
// file has the maths, the parts they share (head, torso, limbs) and the layer that draws them.
// Model units are the chair's, like the rider in liftModel.ts: x to the figure's right, y up,
// z forward, feet at the origin. LOOK.skierMesh.scale brings them down to the lift's size.

import tgpu, { type TgpuRoot } from 'typegpu';
import * as d from 'typegpu/data';
import * as std from 'typegpu/std';
import { hexToVec3, rgb } from './common.ts';
import { MESH_FLOATS, type Mesh } from './liftModel.ts';
import { LOOK } from './look.ts';

export { FOREARM, head, hips, limb, SHIN, THIGH, TORSO, torso, UPPER_ARM } from './parts.ts';

import { FOVY } from './orbit.ts';
import type { FigureFrame, Stage, Vec3 } from './stage.ts';
import { SAMPLES } from './terrainLayer.ts';

/** A column-major 4×4 matrix. */
// biome-ignore format: sixteen numbers
export type M4 = [number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number];
export type V3 = [number, number, number];

const SCALE = LOOK.skierMesh.scale;
export const sides = [
  [-1, 'L'],
  [1, 'R'],
] as const;

/**
 * How a figure stands this frame. `crouch` 0 is the most upright, 1 the deepest (or fastest);
 * `lean` tips it into a turn, positive to the right; `turn` is how far the upper body faces from
 * the feet; `slope` is the ground's pitch, negative downhill; `phase` is where a pedalling or
 * running figure is in its cycle, in radians.
 */
export type FigurePose = { crouch: number; lean: number; turn: number; slope: number; phase: number };

export type Figure = {
  mesh: Mesh;
  bones: number;
  height: number; // at a middling pose, in scaled model units, for the smallest size on screen
  pose(p: FigurePose, out: Float32Array, at: number): void;
};

// Column-major 4x4 helpers.
export const mul = (a: M4, b: M4): M4 => {
  const out = new Array<number>(16).fill(0) as M4;
  for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) for (let k = 0; k < 4; k++) out[c * 4 + r]! += a[k * 4 + r]! * b[c * 4 + k]!;
  return out;
};
export const move = ([x, y, z]: V3): M4 => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, x, y, z, 1];
/** Tips +y toward +z by `a`. */
export const pitchBy = (a: number): M4 => [1, 0, 0, 0, 0, Math.cos(a), Math.sin(a), 0, 0, -Math.sin(a), Math.cos(a), 0, 0, 0, 0, 1];
/** Turns +z toward +x by `a`, like an instance's yaw. */
export const yawBy = (a: number): M4 => [Math.cos(a), 0, -Math.sin(a), 0, 0, 1, 0, 0, Math.sin(a), 0, Math.cos(a), 0, 0, 0, 0, 1];
/** Tips +y toward +x by `a`. */
export const rollBy = (a: number): M4 => [Math.cos(a), -Math.sin(a), 0, 0, Math.sin(a), Math.cos(a), 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
/** `m` applied about `pivot` instead of the origin. */
export const about = (pivot: V3, m: M4) => mul(move(pivot), mul(m, move([-pivot[0], -pivot[1], -pivot[2]])));
/** `v` tipped by pitchBy(a), then moved to `from`. */
export const along = (from: V3, a: number, [x, y, z]: V3): V3 => [
  from[0] + x,
  from[1] + y * Math.cos(a) - z * Math.sin(a),
  from[2] + y * Math.sin(a) + z * Math.cos(a),
];
/** A point through a matrix. */
export const apply = (m: M4, [x, y, z]: V3): V3 => [
  m[0] * x + m[4] * y + m[8] * z + m[12],
  m[1] * x + m[5] * y + m[9] * z + m[13],
  m[2] * x + m[6] * y + m[10] * z + m[14],
];

export const add = (a: V3, b: V3): V3 => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
export const sub = (a: V3, b: V3): V3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
export const times = (a: V3, k: number): V3 => [a[0] * k, a[1] * k, a[2] * k];
export const dot = (a: V3, b: V3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
export const cross = (a: V3, b: V3): V3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
export const unit = (a: V3): V3 => times(a, 1 / (Math.hypot(...a) || 1));

/** A bone at `from` whose +y points at `to`, with its +z (the part's front) as near `front` as it can be. */
export function aim(from: V3, to: V3, front: V3): M4 {
  const y = unit(sub(to, from));
  let x = cross(y, front);
  if (Math.hypot(...x) < 1e-6) x = cross(y, [0, 0, 1]);
  x = unit(x);
  const z = cross(x, y);
  return [...x, 0, ...y, 0, ...z, 0, ...from, 1];
}

/** Where the knee (or elbow) goes between `hip` and `foot`, bending toward `bend`. */
export function joint(hip: V3, foot: V3, upper: number, lower: number, bend: V3): V3 {
  const span = sub(foot, hip);
  const dist = Math.min(Math.hypot(...span), upper + lower - 0.001);
  const dir = unit(span);
  const a = (upper * upper - lower * lower + dist * dist) / (2 * dist);
  const h = Math.sqrt(Math.max(0, upper * upper - a * a));
  const side = unit(sub(bend, times(dir, dot(bend, dir))));
  return add(add(hip, times(dir, a)), times(side, h));
}

/** A figure's height at `pose`, from the top of its head bone (`top` model units above the neck). */
export function heightOf(figure: Pick<Figure, 'bones' | 'pose'>, headBone: number, top = 7.9) {
  const bones = new Float32Array(figure.bones * 16);
  figure.pose({ crouch: 0.5, lean: 0, turn: 0, slope: 0, phase: 0 }, bones, 0);
  const h = bones.subarray(headBone * 16, headBone * 16 + 16);
  return (h[13]! + h[5]! * top) * SCALE;
}

const FLOATS = 12; // per instance: position + yaw, nothing yet, jacket
const INK = hexToVec3(LOOK.toon.ink);
const HALO = d.vec3f(1, 1, 1);
const SHADE = d.vec3f(0.74, 0.77, 0.87);
const INK_WIDTH = d.f32(LOOK.lift3d.inkWidth);
const INK_HALO = d.f32(LOOK.lift3d.inkWidth + LOOK.lift3d.haloWidth);
const INK_PX = d.f32(LOOK.skierMesh.inkMinPx);
const INK_HALO_PX = d.f32(LOOK.skierMesh.inkMinPx + LOOK.skierMesh.haloMinPx);
const MIN_HEIGHT_PX = d.f32(LOOK.skierMesh.minHeightPx);
const SCALE_F = d.f32(SCALE);
const PX_PER_UNIT_DEPTH = d.f32(0.5 / Math.tan(FOVY / 2)); // times the view height, over clip w

const Params = d.struct({
  viewProj: d.mat4x4f,
  sunDir: d.vec3f,
  sunColor: d.vec3f,
  viewPx: d.vec2f,
  unit: d.f32, // world metres per model unit
  count: d.u32, // instances; the outline pipelines tell ink from halo by indices from here on
});

type Place = Parameters<Stage['skier']>[0];

function createFigureLayer(root: TgpuRoot, figure: Figure, capacity: number, unit: number, depthFormat: GPUTextureFormat) {
  const { mesh, bones: BONES } = figure;
  const cap = Math.max(1, capacity);
  const data = new Float32Array(cap * FLOATS);
  const boneData = new Float32Array(cap * BONES * 16);
  const vertices = root.createBuffer(d.arrayOf(d.vec4f, mesh.data.length / 4)).$usage('storage');
  vertices.write(mesh.data.buffer as ArrayBuffer);
  const instances = root.createBuffer(d.arrayOf(d.vec4f, data.length / 4)).$usage('storage');
  const boneBuffer = root.createBuffer(d.arrayOf(d.mat4x4f, cap * BONES)).$usage('storage');
  const vertexData = vertices.as('readonly');
  const instanceData = instances.as('readonly');
  const boneMatrices = boneBuffer.as('readonly');
  const params = root.createUniform(Params);
  const stride = d.u32(MESH_FLOATS / 4);
  const BONES_U = d.u32(BONES);
  const HEIGHT_F = d.f32(figure.height);
  let count = 0;

  /** Turns a model direction by an instance's yaw. */
  const turn = (v: d.v3f, yaw: number) => {
    'use gpu';
    return d.vec3f(v.x * std.cos(yaw) + v.z * std.sin(yaw), v.y, v.z * std.cos(yaw) - v.x * std.sin(yaw));
  };

  /** Model units per CSS pixel at an instance, and how much it grows to stay readable. */
  const sizing = (instance: number) => {
    'use gpu';
    const at = instanceData.$[instance * 3]!.xyz;
    const c = params.$.viewProj.mul(d.vec4f(at, 1));
    const pxPerUnit = (params.$.unit * params.$.viewPx.y * PX_PER_UNIT_DEPTH) / std.max(c.w, 0.0001);
    const grow = std.max(1, MIN_HEIGHT_PX / (HEIGHT_F * pxPerUnit));
    return d.vec2f(1 / (pxPerUnit * grow), grow);
  };

  /** Clip position of a vertex, its outline pushed out `inkPx`/`ink` (whichever is wider) beyond it. */
  const toClip = (vertex: number, instance: number, ink: number, inkPx: number) => {
    'use gpu';
    const one = instanceData.$[instance * 3]!;
    const bone = boneMatrices.$[instance * BONES_U + d.u32(vertexData.$[vertex * stride + 1]!.w)]!;
    const size = sizing(instance);
    const posed = bone.mul(d.vec4f(vertexData.$[vertex * stride]!.xyz, 1)).xyz.mul(SCALE_F);
    const outward = bone.mul(d.vec4f(vertexData.$[vertex * stride + 3]!.xyz, 0)).xyz;
    const local = posed.add(outward.mul(std.max(ink, inkPx * size.x)));
    const world = one.xyz.add(turn(local, one.w).mul(params.$.unit * size.y));
    return params.$.viewProj.mul(d.vec4f(world, 1));
  };

  const bodyVertex = tgpu.vertexFn({
    in: { vertexIndex: d.builtin.vertexIndex, instanceIndex: d.builtin.instanceIndex },
    out: { pos: d.builtin.position, normal: d.vec3f, color: d.vec3f },
  })(({ vertexIndex, instanceIndex }) => {
    'use gpu';
    const bone = boneMatrices.$[instanceIndex * BONES_U + d.u32(vertexData.$[vertexIndex * stride + 1]!.w)]!;
    const normal = bone.mul(d.vec4f(vertexData.$[vertexIndex * stride + 1]!.xyz, 0)).xyz;
    const paint = vertexData.$[vertexIndex * stride + 2]!;
    const color = std.select(paint.xyz, instanceData.$[instanceIndex * 3 + 2]!.xyz, paint.w > 0.5);
    return {
      pos: toClip(vertexIndex, instanceIndex, d.f32(0), d.f32(0)),
      normal: turn(normal, instanceData.$[instanceIndex * 3]!.w),
      color,
    };
  });

  const bodyFragment = tgpu.fragmentFn({
    in: { normal: d.vec3f, color: d.vec3f },
    out: d.vec4f,
  })(({ normal, color }) => {
    'use gpu';
    const sun = std.dot(std.normalize(normal), params.$.sunDir);
    const lit = SHADE.add(params.$.sunColor.mul(0.3));
    const band = std.smoothstep(0.02, 0.1, sun);
    const bright = 1 + 0.07 * std.smoothstep(0.62, 0.7, sun);
    return d.vec4f(color.mul(std.mix(SHADE, lit, band)).mul(bright), 1);
  });

  const outlineVertex = tgpu.vertexFn({
    in: { vertexIndex: d.builtin.vertexIndex, instanceIndex: d.builtin.instanceIndex },
    out: { pos: d.builtin.position, color: d.vec3f },
  })(({ vertexIndex, instanceIndex }) => {
    'use gpu';
    const halo = instanceIndex >= params.$.count;
    const ink = std.select(INK_WIDTH, INK_HALO, halo);
    const inkPx = std.select(INK_PX, INK_HALO_PX, halo);
    return { pos: toClip(vertexIndex, instanceIndex % params.$.count, ink, inkPx), color: std.select(INK, HALO, halo) };
  });

  const outlineFragment = tgpu.fragmentFn({
    in: { color: d.vec3f },
    out: d.vec4f,
  })(({ color }) => {
    'use gpu';
    return d.vec4f(color, 1);
  });

  const depthStencil = { format: depthFormat, depthWriteEnabled: true, depthCompare: 'less-equal' } as const;
  const multisample = { count: SAMPLES };
  const body = root.createRenderPipeline({
    vertex: bodyVertex,
    fragment: bodyFragment,
    primitive: { topology: 'triangle-list', cullMode: 'back' },
    depthStencil,
    multisample,
  });
  const outline = root.createRenderPipeline({
    vertex: outlineVertex,
    fragment: outlineFragment,
    primitive: { topology: 'triangle-list', cullMode: 'front' },
    depthStencil,
    multisample,
  });
  const halo = root.createRenderPipeline({
    vertex: outlineVertex,
    fragment: outlineFragment,
    primitive: { topology: 'triangle-list', cullMode: 'front' },
    depthStencil: { ...depthStencil, depthWriteEnabled: false },
    multisample,
  });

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
      instances.write(data.buffer as ArrayBuffer);
      boneBuffer.write(boneData.buffer as ArrayBuffer);
      params.write({ viewProj: frame.viewProj, sunDir: frame.sunDir, sunColor: frame.sunColor, viewPx: frame.viewPx, unit, count });
      for (const [pipeline, first] of [
        [halo, count],
        [body, 0],
        [outline, 0],
      ] as const) {
        pipeline
          .withColorAttachment({ view: color, loadOp: 'load', storeOp: 'store' })
          .withDepthStencilAttachment({ view: depth, depthLoadOp: 'load', depthStoreOp: 'store' })
          .draw(mesh.count, count, 0, first);
      }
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
