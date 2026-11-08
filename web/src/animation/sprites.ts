// The flat figures: trees and houses, each a sprite that faces the camera, placed in the scene and
// drawn by toonFigures.ts. Sizes are in screen pixels at the wide view, times `scale`, so they grow
// as the camera comes closer. A sprite is 3 vec4: foot + kind, unused, and the tree's snow or the
// house's roof shade + size. The lift and every rider are solid (meshes.ts, rig.ts).

import tgpu, { type TgpuRoot } from 'typegpu';
import * as d from 'typegpu/data';
import * as std from 'typegpu/std';
import type { FigureFrame, Pine, Stage, Vec3 } from './stage.ts';
import { SAMPLES } from './terrainLayer.ts';
import { houseFigure, pineTree } from './toonFigures.ts';

const FLOATS = 12;
const PINE = 1,
  HOUSE = 2;
const PROP_NUDGE = d.f32(8); // props count as this much nearer, in figure units, not to sink into the ground they stand on
const SpriteParams = d.struct({ viewProj: d.mat4x4f, viewPx: d.vec2f, scale: d.f32, unit: d.f32, eye: d.vec3f });

function createSpriteList(capacity: number) {
  const data = new Float32Array(Math.max(1, capacity) * FLOATS);
  const list = {
    data,
    count: 0,
    add(kind: number, a: Vec3, b: readonly [number, number, number, number], c: readonly [number, number, number, number]) {
      data.set([...a, kind, ...b, ...c], list.count++ * FLOATS);
    },
  };
  return list;
}

function createSpriteLayer(root: TgpuRoot, list: ReturnType<typeof createSpriteList>, depthFormat: GPUTextureFormat, unit: number) {
  const buffer = root.createBuffer(d.arrayOf(d.vec4f, list.data.length / 4)).$usage('storage');
  const sprites = buffer.as('readonly');
  const params = root.createUniform(SpriteParams);

  /** Clip position of a world point, pulled slightly toward the camera so it wins against the ground. */
  const toClip = (p: d.v3f) => {
    'use gpu';
    const c = params.$.viewProj.mul(d.vec4f(p, 1));
    return d.vec4f(c.xy, c.z - 0.0015 * c.w, c.w);
  };
  /** CSS pixels from the bottom-left corner (y up) of a clip position. */
  const toPx = (c: d.v4f) => {
    'use gpu';
    return c.xy.div(c.w).mul(0.5).add(0.5).mul(params.$.viewPx);
  };

  const vertex = tgpu.vertexFn({
    in: { vertexIndex: d.builtin.vertexIndex, instanceIndex: d.builtin.instanceIndex },
    out: { pos: d.builtin.position, uv: d.vec2f, kind: d.f32, a: d.vec4f },
  })(({ vertexIndex, instanceIndex }) => {
    'use gpu';
    const one = d.vec4f(sprites.$[instanceIndex * 3]!);
    const three = d.vec4f(sprites.$[instanceIndex * 3 + 2]!);
    const kind = one.w;
    const scale = params.$.scale;
    let cx = d.f32(-1);
    let cy = d.f32(-1);
    if (vertexIndex === 1 || vertexIndex === 4 || vertexIndex === 5) {
      cx = 1;
    }
    if (vertexIndex === 2 || vertexIndex === 3 || vertexIndex === 5) {
      cy = 1;
    }
    const c = toClip(one.xyz);
    let pos = d.vec4f(2, 2, 2, 1);
    let uv = d.vec2f(cx, cy);
    let a = d.vec4f(0, 0, 0, 0);
    if (c.w > 0) {
      // Props work in pixels at the wide view, measured from the corner of the screen.
      const g = toPx(c).div(scale);
      a = d.vec4f(g, three.w, three.x);
      const lo = g.add(d.vec2f(-three.w * 0.5, -2));
      const hi = g.add(d.vec2f(three.w * 0.5, three.w * 1.08));
      uv = d.vec2f(std.mix(lo.x, hi.x, (cx + 1) * 0.5), std.mix(lo.y, hi.y, (cy + 1) * 0.5));
      // Depth of the foot, so the prop is not cut by the ground it stands on. The nudge is a real
      // distance: a fixed amount of depth is hundreds of metres, and brings trees through ridges.
      const nearer = one.xyz.add(std.normalize(params.$.eye.sub(one.xyz)).mul(PROP_NUDGE * params.$.unit));
      const depth = params.$.viewProj.mul(d.vec4f(nearer, 1));
      pos = d.vec4f(uv.mul(scale).div(params.$.viewPx).mul(2).sub(1), depth.z / depth.w, 1);
    }
    return { pos, uv, kind, a };
  });

  const fragment = tgpu.fragmentFn({
    in: { uv: d.vec2f, kind: d.f32, a: d.vec4f },
    out: d.vec4f,
  })(({ uv, kind, a }) => {
    'use gpu';
    const aa = 1 / params.$.scale;
    if (kind < 1.5) {
      return pineTree(uv, a.xy, a.z, a.w, aa);
    }
    return houseFigure(uv, a.xy, a.z, a.w, aa);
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
    depthStencil: { format: depthFormat, depthWriteEnabled: false, depthCompare: 'less-equal' },
    multisample: { count: SAMPLES },
  });

  return {
    upload() {
      buffer.write(list.data.buffer as ArrayBuffer);
    },
    draw(frame: FigureFrame, color: GPUTextureView, depth: GPUTextureView) {
      params.write({ viewProj: frame.viewProj, viewPx: frame.viewPx, scale: frame.scale, unit, eye: frame.eye });
      pipeline
        .withColorAttachment({ view: color, loadOp: 'load', storeOp: 'store' })
        .withDepthStencilAttachment({ view: depth, depthLoadOp: 'load', depthStoreOp: 'store' })
        .draw(6, list.count);
    },
  };
}

/** Trees and houses (`pines`, bare on a ride, snowy otherwise). `unit` is world metres per figure unit. */
export function createToonStage(pines: Pine[], unit: number, ride = false): Stage {
  const trees = createSpriteList(pines.length);
  pines.forEach(({ foot, size, house, shade = 0 }) => {
    trees.add(house ? HOUSE : PINE, foot, [0, 0, 0, 0], [house ? shade : ride ? 0 : 1, 0, 0, size]);
  });

  return {
    clear() {},
    chair() {},
    skier() {},
    layers(root, depthFormat) {
      const treeLayer = createSpriteLayer(root, trees, depthFormat, unit);
      treeLayer.upload();
      return {
        drawFixed: () => {},
        drawTrees: (frame, color, depth) => treeLayer.draw(frame, color, depth),
        drawMoving: () => {},
      };
    },
  };
}
