// The pistes' and lifts' names on the snow (shared/shaders/ground_text.wgsl; core/trailrider-core/src/ground_text.rs), as
// the apps draw them (the Android engine's SnowNames.kt): the names' characters drawn once in the browser's bold
// font into an atlas, handed to the core, which lays the names out along their pistes; drawn each frame with the
// land, at the sizes the core's groundShown gives for the zoom.
import type { PisteColour } from '../animation-api';
import * as core from '../core/wasm/core.js';
import { GROUND_TEXT_LAYOUT, GROUND_TEXT_WGSL, GroundTextParams } from './generated/shaders.ts';
import { bindGroup, bindGroupLayout, uniformBuffer } from './shaderBindings.ts';

/** An em of the atlas, pixels, and the room round each glyph its distance field spreads into. */
const EM_PX = 64;
const PAD_PX = 10;
/** The edge round each letter, ems (inside the field's spread: PAD_PX / EM_PX). */
const EDGE_EM = 0.11;
/** Over the snow, metres. */
const LIFT_M = 0.6;
/** A glyph's vertices: its 4 × 2 grid of quads (ground_text.wgsl's GRID_U, GRID_V). */
const VERTICES = 4 * 2 * 6;
/** A glyph's floats (the core's GLYPH_FLOATS): 6 vec4. */
const GLYPH_FLOATS = 24;

/** A piste's or lift's name to write: a piste's colour on the signs, whether it's a lift's, its line on the snow (scene x, z, metres). */
export type SnowName = { name: string; colour?: PisteColour | undefined; lift?: boolean; line: [number, number][] };

/** The names laid out: the distance field (a byte a pixel), the glyphs, and each name's sizes (a bit each). */
export type SnowText = {
  width: number;
  height: number;
  field: Uint8Array;
  spreadPx: number;
  emPx: number;
  glyphs: Float32Array;
  written: Uint8Array;
};

/** The names laid out from the browser's bold font; null for nothing to write. */
export function layOutSnowNames(names: SnowName[]): SnowText | null {
  const characters = [...new Set(names.flatMap((n) => [...n.name]))].join('');
  if (!characters) return null;
  const chars = [...characters];
  const font = `bold ${EM_PX}px system-ui, -apple-system, "Segoe UI", Roboto, sans-serif`;
  const probe = new OffscreenCanvas(1, 1).getContext('2d')!;
  probe.font = font;
  const advances = chars.map((c) => probe.measureText(c).width);
  const m = probe.measureText('Hg');
  const ascent = m.fontBoundingBoxAscent ?? EM_PX * 0.93;
  const descent = m.fontBoundingBoxDescent ?? EM_PX * 0.24;
  const cellW = Math.ceil(Math.max(EM_PX, ...advances)) + 2 * PAD_PX;
  const cellH = Math.ceil(ascent + descent) + 2 * PAD_PX;
  const columns = Math.max(1, Math.min(chars.length, Math.ceil(Math.sqrt((chars.length * cellH) / cellW))));
  const rows = Math.ceil(chars.length / columns);
  const canvas = new OffscreenCanvas(columns * cellW, rows * cellH);
  const ctx = canvas.getContext('2d')!;
  ctx.font = font;
  ctx.fillStyle = '#fff';
  ctx.textBaseline = 'alphabetic';
  const baseline = PAD_PX + ascent;
  chars.forEach((c, i) => {
    ctx.fillText(c, (i % columns) * cellW + PAD_PX, Math.floor(i / columns) * cellH + baseline);
  });
  const rgba = ctx.getImageData(0, 0, canvas.width, canvas.height).data;
  const alpha = new Uint8Array(rgba.length / 4);
  for (let i = 0; i < alpha.length; i++) alpha[i] = rgba[i * 4 + 3]!;
  const atlas = {
    characters,
    advances: advances.map((a) => a / EM_PX),
    columns,
    cellW,
    cellH,
    emPx: EM_PX,
    baselinePx: baseline,
    padPx: PAD_PX,
  };
  const laid = core.groundText(
    JSON.stringify(names.map((n) => ({ name: n.name, colour: n.colour ?? null, lift: n.lift ?? false, line: n.line }))),
    JSON.stringify(atlas),
    alpha,
  );
  if (!laid) return null;
  const text = {
    width: laid.width,
    height: laid.height,
    field: laid.field,
    spreadPx: laid.spreadPx,
    emPx: EM_PX,
    glyphs: laid.glyphs,
    written: laid.written,
  };
  laid.free();
  return text;
}

/** The sizes (metres an em) and how much each shows at `metresPerPx`. */
export function snowNamesShown(metresPerPx: number): { ems: number[]; fades: number[] } {
  return { ems: [...core.groundEms()], fades: [...core.groundShown(metresPerPx)] };
}

/** Whether a name written at `written` (a bit a size) shows at least half at `fades`: then it has no pill. */
export function onTheSnow(written: number, fades: readonly number[]): boolean {
  return fades.reduce((sum, f, k) => sum + (written & (1 << k) ? f : 0), 0) >= 0.5;
}

/** What a frame needs of the land for the names. */
export type SnowFrame = {
  viewProj: ArrayLike<number>;
  eye: ArrayLike<number>;
  gridN: number;
  gridSpacing: number;
  fogNear: number;
  fogFar: number;
};

/** The names' pipeline, into `colorFormat` and `depthFormat` targets of `samples` samples. */
export function createSnowNamesLayer(device: GPUDevice, colorFormat: GPUTextureFormat, depthFormat: GPUTextureFormat, samples: number) {
  const module = device.createShaderModule({ code: GROUND_TEXT_WGSL });
  const layout = bindGroupLayout(device, GROUND_TEXT_LAYOUT);
  const attributes: GPUVertexAttribute[] = Array.from({ length: 6 }, (_, k) => ({
    shaderLocation: k,
    offset: k * 16,
    format: 'float32x4',
  }));
  const pipeline = device.createRenderPipeline({
    layout: device.createPipelineLayout({ bindGroupLayouts: [layout] }),
    vertex: {
      module,
      entryPoint: 'glyphVertex',
      buffers: [{ arrayStride: GLYPH_FLOATS * 4, stepMode: 'instance', attributes }],
    },
    fragment: {
      module,
      entryPoint: 'glyphFragment',
      targets: [
        {
          format: colorFormat,
          blend: {
            color: { srcFactor: 'src-alpha', dstFactor: 'one-minus-src-alpha', operation: 'add' },
            alpha: { srcFactor: 'one', dstFactor: 'one-minus-src-alpha', operation: 'add' },
          },
        },
      ],
    },
    primitive: { topology: 'triangle-list', cullMode: 'none' },
    depthStencil: { format: depthFormat, depthWriteEnabled: false, depthCompare: 'less-equal' },
    multisample: { count: samples },
  });
  const sampler = device.createSampler({
    magFilter: 'linear',
    minFilter: 'linear',
    mipmapFilter: 'linear',
    addressModeU: 'repeat',
    addressModeV: 'repeat',
  });
  const params = new GroundTextParams();
  const buffer = uniformBuffer(device, params.data);
  let names: { glyphs: GPUBuffer; atlas: GPUTexture; count: number; spreadPx: number; emPx: number } | null = null;
  let bound: { heights: GPUTextureView; group: GPUBindGroup } | null = null;

  return {
    /** The names to draw; null for none. */
    set(text: SnowText | null) {
      names?.glyphs.destroy();
      names?.atlas.destroy();
      names = null;
      bound = null;
      if (!text || text.glyphs.length === 0) return;
      const glyphs = device.createBuffer({
        size: text.glyphs.byteLength,
        usage: GPUBufferUsage.VERTEX | GPUBufferUsage.COPY_DST,
      });
      device.queue.writeBuffer(glyphs, 0, text.glyphs as Float32Array<ArrayBuffer>);
      names = {
        glyphs,
        atlas: fieldTexture(device, text.field, text.width, text.height),
        count: text.glyphs.length / GLYPH_FLOATS,
        spreadPx: text.spreadPx,
        emPx: text.emPx,
      };
    },

    /** The names at sizes `ems` as much as `fades` says, on the land in `heights`, into `pass`. */
    draw(pass: GPURenderPassEncoder, frame: SnowFrame, heights: GPUTextureView, ems: readonly number[], fades: readonly number[]) {
      if (!names || !fades.some((f) => f > 0)) return;
      if (bound?.heights !== heights) {
        bound = {
          heights,
          group: bindGroup(device, layout, GROUND_TEXT_LAYOUT, {
            text: { buffer },
            heights,
            atlas: names.atlas.createView(),
            linearRepeatMip: sampler,
          }),
        };
      }
      params.viewProj = frame.viewProj;
      params.eye = frame.eye;
      params.spacing = frame.gridSpacing;
      params.n = frame.gridN;
      params.fogNear = frame.fogNear;
      params.fogFar = frame.fogFar;
      params.ems = [0, 1, 2, 3].map((k) => ems[k] ?? 0);
      params.fades = [0, 1, 2, 3].map((k) => fades[k] ?? 0);
      params.spreadPx = names.spreadPx;
      params.emPx = names.emPx;
      params.edgeEm = EDGE_EM;
      params.lift = LIFT_M;
      device.queue.writeBuffer(buffer, 0, params.data);
      pass.setPipeline(pipeline);
      pass.setBindGroup(0, bound.group);
      pass.setVertexBuffer(0, names.glyphs);
      pass.draw(VERTICES, names.count);
    },
  };
}

/** The distance field as an r8unorm texture with its mipmaps (each a 2 × 2 average of the one above). */
function fieldTexture(device: GPUDevice, field: Uint8Array, width: number, height: number): GPUTexture {
  const levels = Math.floor(Math.log2(Math.max(width, height))) + 1;
  const texture = device.createTexture({
    size: [width, height],
    format: 'r8unorm',
    mipLevelCount: levels,
    usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.COPY_DST,
  });
  let [w, h, level] = [width, height, field];
  for (let mip = 0; mip < levels; mip++) {
    device.queue.writeTexture({ texture, mipLevel: mip }, level as Uint8Array<ArrayBuffer>, { bytesPerRow: w }, [w, h]);
    const [nw, nh] = [Math.max(1, w >> 1), Math.max(1, h >> 1)];
    const next = new Uint8Array(nw * nh);
    for (let y = 0; y < nh; y++) {
      for (let x = 0; x < nw; x++) {
        const [x0, y0] = [Math.min(2 * x, w - 1), Math.min(2 * y, h - 1)];
        const [x1, y1] = [Math.min(x0 + 1, w - 1), Math.min(y0 + 1, h - 1)];
        next[y * nw + x] = (level[y0 * w + x0]! + level[y0 * w + x1]! + level[y1 * w + x0]! + level[y1 * w + x1]! + 2) >> 2;
      }
    }
    [w, h, level] = [nw, nh, next];
  }
  return texture;
}
