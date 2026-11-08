// The marker floating over you, like the one over a Sim: the bottom of a ski pole, pointing down at
// you. It keeps its size on screen and draws over everything, so you can't lose yourself. A trip
// has one per day. Each is 2 vec4: where it points + how tall that is, color.

import tgpu, { type TgpuRoot } from 'typegpu';
import * as d from 'typegpu/data';
import * as std from 'typegpu/std';
import { LOOK } from './look.ts';
import { FOVY } from './orbit.ts';
import type { Vec3 } from './stage.ts';
import { SAMPLES } from './terrainLayer.ts';
import { polePointer } from './toonFigures.ts';

const SIZE_PX = d.f32(LOOK.pointer.sizePx);
const GAP_PX = d.f32(LOOK.pointer.gapPx);
const BOB_PX = d.f32(LOOK.pointer.bobPx);
const MIN_HEIGHT_PX = d.f32(LOOK.skierMesh.minHeightPx); // the least a skier stands on screen
const CSS_PX_PER_UNIT_DEPTH = d.f32(0.5 / Math.tan(FOVY / 2)); // times the view height, over clip w

const PointerParams = d.struct({
  viewProj: d.mat4x4f,
  viewPx: d.vec2f,
  turn: d.f32, // seconds: it bobs and spins with these
});

export type Pointer = { at: Vec3; height: number; color: Vec3 }; // at: the bottom of what it points at; height: in world metres

export function createPointerLayer(root: TgpuRoot, depthFormat: GPUTextureFormat, capacity: number) {
  const params = root.createUniform(PointerParams);
  const data = new Float32Array(capacity * 8);
  const buffer = root.createBuffer(d.arrayOf(d.vec4f, capacity * 2)).$usage('storage');
  const markers = buffer.as('readonly');

  const vertex = tgpu.vertexFn({
    in: { vertexIndex: d.builtin.vertexIndex, instanceIndex: d.builtin.instanceIndex },
    out: { pos: d.builtin.position, uv: d.vec2f, color: d.vec3f, spin: d.f32 },
  })(({ vertexIndex, instanceIndex }) => {
    'use gpu';
    let cx = d.f32(-1);
    let cy = d.f32(-1);
    if (vertexIndex === 1 || vertexIndex === 4 || vertexIndex === 5) {
      cx = 1;
    }
    if (vertexIndex === 2 || vertexIndex === 3 || vertexIndex === 5) {
      cy = 1;
    }
    const p = params.$;
    const marker = markers.$[instanceIndex * 2]!;
    const turn = p.turn + d.f32(instanceIndex) * 0.9; // not all in step
    const c = p.viewProj.mul(d.vec4f(marker.xyz, 1));
    let pos = d.vec4f(2, 2, 2, 1);
    if (c.w > 0) {
      const stands = std.max((marker.w * p.viewPx.y * CSS_PX_PER_UNIT_DEPTH) / c.w, MIN_HEIGHT_PX);
      const above = stands + GAP_PX + BOB_PX * (1 + std.sin(turn * 2.4)) + SIZE_PX;
      pos = d.vec4f(
        c.xy.div(c.w).add(
          d
            .vec2f(cx * SIZE_PX, cy * SIZE_PX + above)
            .mul(2)
            .div(p.viewPx),
        ),
        0,
        1,
      );
    }
    return { pos, uv: d.vec2f(cx, cy), color: markers.$[instanceIndex * 2 + 1]!.xyz, spin: turn * 1.6 };
  });

  const fragment = tgpu.fragmentFn({
    in: { uv: d.vec2f, color: d.vec3f, spin: d.f32 },
    out: d.vec4f,
  })(({ uv, color, spin }) => {
    'use gpu';
    return polePointer(uv, spin, color, 1.5 / SIZE_PX);
  });

  const pipeline = root.createRenderPipeline({
    vertex,
    fragment,
    targets: {
      blend: {
        color: { srcFactor: 'src-alpha', dstFactor: 'one-minus-src-alpha', operation: 'add' },
        alpha: { srcFactor: 'one', dstFactor: 'one-minus-src-alpha', operation: 'add' },
      },
    },
    primitive: { topology: 'triangle-list', cullMode: 'none' },
    depthStencil: { format: depthFormat, depthWriteEnabled: false, depthCompare: 'always' },
    multisample: { count: SAMPLES },
  });

  return {
    draw(frame: { viewProj: d.m4x4f; viewPx: d.v2f }, pointers: Pointer[], turn: number, color: GPUTextureView, depth: GPUTextureView) {
      pointers.forEach(({ at, height, color: rgb }, k) => {
        data.set([...at, height, ...rgb, 0], k * 8);
      });
      buffer.write(data.buffer as ArrayBuffer);
      params.write({ viewProj: frame.viewProj, viewPx: frame.viewPx, turn });
      pipeline
        .withColorAttachment({ view: color, loadOp: 'load', storeOp: 'store' })
        .withDepthStencilAttachment({ view: depth, depthLoadOp: 'load', depthStoreOp: 'store' })
        .draw(6, pointers.length);
    },
  };
}
