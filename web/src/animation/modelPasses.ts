// The solid models' and figures' passes, from shared/shaders/models.wgsl (the phones draw them with the
// same shaders): the halo first, leaving no depth, then the body, then the ink outline; on the realistic
// map the body only. Vertices are 4 vec4 (models.ts MESH_FLOATS), instances 2 vec4 read at `offsets`.

import type { TgpuRoot } from 'typegpu';
import { rgb } from './common.ts';
import { MODELS_LAYOUT, MODELS_WGSL, ModelParams } from './generated/shaders.ts';
import { LOOK } from './look.ts';
import { FOVY } from './orbit.ts';
import { TOON_LOOK } from './realistic.ts';
import { bindGroup, bindGroupLayout, dataTexture, uniformBuffer } from './shaderBindings.ts';
import type { FigureFrame } from './stage.ts';
import { SAMPLES } from './terrainLayer.ts';

const INK = rgb(LOOK.toon.ink);
const HALO = [1, 1, 1];
const INK_WIDTH = LOOK.lift3d.inkWidth;
const HALO_WIDTH = LOOK.lift3d.inkWidth + LOOK.lift3d.haloWidth;
const INK_PX = LOOK.skierMesh.inkMinPx;
const HALO_PX = LOOK.skierMesh.inkMinPx + LOOK.skierMesh.haloMinPx;
const PX_PER_UNIT_DEPTH = 0.5 / Math.tan(FOVY / 2); // times the view height, over clip w

type Kind = 'mesh' | 'figure';
type Pipelines = { body: GPURenderPipeline; outline: GPURenderPipeline; halo: GPURenderPipeline; layout: GPUBindGroupLayout };
const made = new WeakMap<GPUDevice, Map<string, Pipelines>>();

function pipelines(device: GPUDevice, depthFormat: GPUTextureFormat, kind: Kind, stride: number, offsets: [number, number]): Pipelines {
  const key = `${depthFormat} ${kind} ${stride} ${offsets}`;
  const byKey = made.get(device) ?? new Map<string, Pipelines>();
  made.set(device, byKey);
  const known = byKey.get(key);
  if (known) return known;
  const module = device.createShaderModule({ code: MODELS_WGSL });
  const layout = bindGroupLayout(device, MODELS_LAYOUT);
  const pipelineLayout = device.createPipelineLayout({ bindGroupLayouts: [layout] });
  const buffers: GPUVertexBufferLayout[] = [
    {
      arrayStride: 64,
      stepMode: 'vertex',
      attributes: [0, 1, 2, 3].map((k) => ({ shaderLocation: k, offset: k * 16, format: 'float32x4' as const })),
    },
    {
      arrayStride: stride,
      stepMode: 'instance',
      attributes: offsets.map((offset, k) => ({ shaderLocation: 4 + k, offset, format: 'float32x4' as const })),
    },
  ];
  const colorFormat = navigator.gpu.getPreferredCanvasFormat();
  const pipeline = (cullMode: GPUCullMode, depthWriteEnabled: boolean) =>
    device.createRenderPipeline({
      layout: pipelineLayout,
      vertex: { module, entryPoint: kind === 'mesh' ? 'meshVertex' : 'figureVertex', buffers },
      fragment: { module, entryPoint: 'modelFragment', targets: [{ format: colorFormat }] },
      primitive: { topology: 'triangle-list', cullMode },
      depthStencil: { format: depthFormat, depthWriteEnabled, depthCompare: 'less-equal' },
      multisample: { count: SAMPLES },
    });
  const p = { body: pipeline('back', true), outline: pipeline('front', true), halo: pipeline('front', false), layout };
  byKey.set(key, p);
  return p;
}

/** What a draw of a layer's instances needs. */
export type ModelDraw = {
  vertices: GPUBuffer;
  vertexCount: number;
  instances: GPUBuffer;
  count: number;
  unit: number;
  /** A figure's bones (a row an instance) and its height for the smallest size on screen. */
  bones?: GPUTextureView;
  height?: number;
};

/** A layer's three passes; `stride` bytes an instance, its two vec4 at `offsets`. */
export function createModelPasses(root: TgpuRoot, depthFormat: GPUTextureFormat, kind: Kind, stride: number, offsets: [number, number]) {
  const device = root.device;
  const p = pipelines(device, depthFormat, kind, stride, offsets);
  const noBones = dataTexture(device, new Float32Array(4)).createView();
  // A uniform buffer a pass, so each keeps its own outline.
  const passes = (['halo', 'body', 'outline'] as const).map((name) => {
    const params = new ModelParams();
    const buffer = uniformBuffer(device, params.data);
    return { name, params, buffer, binds: new Map<GPUTextureView, GPUBindGroup>() };
  });
  return {
    draw(frame: FigureFrame, d: ModelDraw, color: GPUTextureView, depth: GPUTextureView) {
      if (d.count === 0) return;
      const look = frame.look ?? TOON_LOOK;
      const bones = d.bones ?? noBones;
      const encoder = device.createCommandEncoder();
      const pass = encoder.beginRenderPass({
        colorAttachments: [{ view: color, loadOp: 'load', storeOp: 'store' }],
        depthStencilAttachment: { view: depth, depthLoadOp: 'load', depthStoreOp: 'store' },
      });
      pass.setVertexBuffer(0, d.vertices);
      pass.setVertexBuffer(1, d.instances);
      // On the realistic map, no outline: only the body.
      for (const { name, params, buffer, binds } of look.realistic ? [passes[1]!] : passes) {
        const flat = name !== 'body';
        params.viewProj = frame.viewProj;
        params.sunDir = frame.sunDir;
        params.unit = d.unit;
        params.sunColor = frame.sunColor;
        params.grow = name === 'halo' ? HALO_WIDTH : name === 'outline' ? INK_WIDTH : 0;
        params.flatColor = name === 'halo' ? HALO : INK;
        params.flat = flat ? 1 : 0;
        params.realistic = look.realistic;
        params.exposure = look.exposure;
        params.tonemap = look.tonemap;
        params.sunStrength = look.sunStrength;
        params.skyStrength = look.skyStrength;
        params.viewPxY = frame.viewPx.y;
        params.height = d.height ?? 1;
        params.inkPx = name === 'halo' ? HALO_PX : name === 'outline' ? INK_PX : 0;
        params.pxPerUnitDepth = PX_PER_UNIT_DEPTH;
        params.seconds = (frame.time ?? 0) % 3600; // what pulses (models.wgsl), kept small for f32
        device.queue.writeBuffer(buffer, 0, params.data);
        const bind = binds.get(bones) ?? bindGroup(device, p.layout, MODELS_LAYOUT, { model: { buffer }, bones });
        binds.set(bones, bind);
        pass.setPipeline(p[name]);
        pass.setBindGroup(0, bind);
        pass.draw(d.vertexCount, d.count);
      }
      pass.end();
      device.queue.submit([encoder.finish()]);
    },
  };
}
