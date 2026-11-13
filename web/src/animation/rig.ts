// The solid figures' layer: rigid parts on a small skeleton, posed each frame by the Rust core
// (models.ts, core/trailrider-core/src/models) and drawn like the 3D lift, with an ink outline and
// a white halo. Model units are the chair's: x to the figure's right, y up, z forward, feet at the
// origin; LOOK.skierMesh.scale brings them down to the lift's size.

import tgpu, { type TgpuRoot } from 'typegpu';
import * as d from 'typegpu/data';
import * as std from 'typegpu/std';
import { hexToVec3, rgb, vec3Of } from './common.ts';
import { LOOK } from './look.ts';
import { MESH_FLOATS, type Mesh, painted } from './models.ts';
import { FOVY } from './orbit.ts';
import { ModelLook, realModelColor, TOON_LOOK } from './realistic.ts';
import type { FigureFrame, Stage, Vec3 } from './stage.ts';
import { SAMPLES } from './terrainLayer.ts';

/** A column-major 4×4 matrix. */
// biome-ignore format: sixteen numbers
export type M4 = [number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number];

const SCALE = LOOK.skierMesh.scale;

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
const INK = hexToVec3(LOOK.toon.ink);
const HALO = d.vec3f(1, 1, 1);
// Two bands of light and a slight highlight, as on the solid models (LOOK.shading.models).
const M = LOOK.shading.models;
const SHADE = vec3Of(M.shade);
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
  // A struct in a uniform starts on 16 bytes: Firefox (naga) refuses the shader otherwise, Chrome lets it by.
  look: d.align(16, ModelLook),
});

type Place = Parameters<Stage['skier']>[0];

function createFigureLayer(root: TgpuRoot, figure: Figure, capacity: number, unit: number, depthFormat: GPUTextureFormat) {
  const { mesh, bones: BONES } = figure;
  const cap = Math.max(1, capacity);
  const data = new Float32Array(cap * FLOATS);
  const boneData = new Float32Array(cap * BONES * 16);
  const vertices = root.createBuffer(d.arrayOf(d.vec4f, mesh.data.length / 4)).$usage('storage');
  vertices.write(painted(mesh).buffer as ArrayBuffer);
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
    const lit = SHADE.add(params.$.sunColor.mul(M.sunTint));
    const band = std.smoothstep(M.bandFrom, M.bandTo, sun);
    const bright = 1 + M.highlight * std.smoothstep(M.highlightFrom, M.highlightTo, sun);
    const toon = color.mul(std.mix(SHADE, lit, band)).mul(bright);
    const L = params.$.look;
    const real = realModelColor(color, normal, params.$.sunDir, params.$.sunColor, L.exposure, L.tonemap, L.sunStrength, L.skyStrength);
    return d.vec4f(std.select(toon, real, L.realistic === 1), 1);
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
      const look = frame.look ?? TOON_LOOK;
      params.write({ viewProj: frame.viewProj, sunDir: frame.sunDir, sunColor: frame.sunColor, viewPx: frame.viewPx, unit, count, look });
      // On the realistic map, no outline: only the body.
      const passes = look.realistic
        ? ([[body, 0]] as const)
        : ([
            [halo, count],
            [body, 0],
            [outline, 0],
          ] as const);
      for (const [pipeline, first] of passes) {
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
