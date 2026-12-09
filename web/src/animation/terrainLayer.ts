// The terrain, smooth and cel-shaded, with flat bands of light and ink along the ridges, as snow
// (ski days) or a street map draped on the land (bike rides). On the fantasy map both are drawn
// like a map in an old book instead: parchment shaded with brown ink and hatching, with contour
// lines, and the finished frame toned, grained and darkened at its edges (createTargets). The height grid is centred on the world origin
// (x east, y up, z south, metres). It is lit by a movable sun: every frame, the shadows the
// mountains cast are ray-marched into a light map. A tracks texture marks where you have skied.

import type { TgpuRoot } from 'typegpu';
import * as d from 'typegpu/data';
import type { MapStyle } from '../animation-api';
import { rgb } from './common.ts';
import {
  FINISH_LAYOUT,
  FINISH_WGSL,
  FinishParams,
  TerrainParams as LandData,
  RealParams as RealData,
  SHADOW_LAYOUT,
  SHADOW_WGSL,
  ShadowParams,
  TERRAIN_LAYOUT,
  TERRAIN_WGSL,
} from './generated/shaders.ts';
import { LOOK } from './look.ts';
import { DETAIL, invert4, REAL } from './realistic.ts';
import { bindGroup, bindGroupLayout, uniformBuffer } from './shaderBindings.ts';

export const TerrainParams = d.struct({
  viewProj: d.mat4x4f,
  eye: d.vec3f,
  gridN: d.u32,
  gridSpacing: d.f32, // world metres between height samples
  fogNear: d.f32, // distance where the terrain starts fading into the background
  fogFar: d.f32,
  sunDir: d.vec3f, // unit vector toward the sun
  sunColor: d.vec3f, // white at midday, warmer when the sun is low
  time: d.f32, // real seconds, for moving water
});

// The sky the land is cleared to, as each map has it (look.json shading.sky, fantasyMap.sky).
const SKY_RGBA = [...LOOK.shading.sky, 1] as const;
const FANTASY_SKY_RGBA = [...rgb(LOOK.fantasyMap.sky), 1] as const;

export type Ground = 'snow' | 'street';

export const SAMPLES = 4; // per pixel on screen, so edges are smooth
const LIGHT_FORMAT = 'rgba8unorm';
/** The picked piste's mask, this many pixels a side over the terrain square (the pistes' own picture is finer). */
export const PICKED_PX = 2048;

/**
 * The land, from shared/shaders/terrain.wgsl (its style's fragment entry point) and its shadows from
 * shadow.wgsl, the same shaders the phones draw with. `tracks` is a texture over the terrain square:
 * r = groove (0..1), g = its outline, a little wider, a = how fast you went there (0..1).
 */
export function createTerrainLayer(
  root: TgpuRoot,
  depthFormat: GPUTextureFormat,
  tracks: TerrainTracks,
  ground: Ground,
  map: MapStyle = 'cartoon',
) {
  const device = root.device;
  const fantasy = map === 'fantasy';
  const realistic = map === 'realistic';
  const skyRgba = fantasy ? FANTASY_SKY_RGBA : SKY_RGBA;
  const colorFormat = navigator.gpu.getPreferredCanvasFormat();
  const fragment =
    ground === 'street'
      ? fantasy
        ? 'fantasyStreetFragment'
        : 'streetFragment'
      : fantasy
        ? 'fantasySnowFragment'
        : realistic
          ? 'realSnowFragment'
          : 'toonFragment';
  const land = new LandData();
  const real = new RealData();
  const landBuffer = uniformBuffer(device, land.data);
  const realBuffer = uniformBuffer(device, real.data);
  const linearClamp = device.createSampler({ magFilter: 'linear', minFilter: 'linear' });
  // The realistic map's detail, the core's repeating tile, smoothly shrunk with distance.
  const linearRepeatMip = device.createSampler({
    magFilter: 'linear',
    minFilter: 'linear',
    mipmapFilter: 'linear',
    addressModeU: 'repeat',
    addressModeV: 'repeat',
  });
  const detailTexture = root
    .createTexture({
      size: realistic ? [DETAIL.size, DETAIL.size] : [1, 1],
      format: LIGHT_FORMAT,
      mipLevelCount: realistic ? Math.log2(DETAIL.size) + 1 : 1,
    })
    .$usage('sampled', 'render');
  if (realistic) {
    detailTexture.write(DETAIL.pixels().buffer as ArrayBuffer);
    detailTexture.generateMipmaps();
  }
  // The piste that was picked, white on black over the terrain square (setPicked): drawn in its colour in
  // full, not the others' paler wash. Black, none, till something is picked.
  const pickedTexture = root.createTexture({ size: [PICKED_PX, PICKED_PX], format: LIGHT_FORMAT }).$usage('sampled', 'render');
  pickedTexture.clear([0, 0, 0, 1]);
  const trackStep = 1.5 / tracks.size; // how far apart the groove's slope is measured, in uv
  // A TypeGPU texture's own, for the raw bind group.
  const view = (texture: object) => (root.unwrap(texture as never) as unknown as GPUTexture).createView();

  const terrainModule = device.createShaderModule({ code: TERRAIN_WGSL });
  const terrainLayout = bindGroupLayout(device, TERRAIN_LAYOUT);
  const pipelineLayout = device.createPipelineLayout({ bindGroupLayouts: [terrainLayout] });
  const pipeline = device.createRenderPipeline({
    layout: pipelineLayout,
    vertex: { module: terrainModule, entryPoint: 'terrainVertex' },
    fragment: { module: terrainModule, entryPoint: fragment, targets: [{ format: colorFormat }] },
    primitive: { topology: 'triangle-list' },
    multisample: { count: SAMPLES },
    depthStencil: { format: depthFormat, depthWriteEnabled: true, depthCompare: 'less' },
  });
  // The realistic map's sky, on the far plane: only where the land left the depth clear.
  const skyPipeline = realistic
    ? device.createRenderPipeline({
        layout: pipelineLayout,
        vertex: { module: terrainModule, entryPoint: 'skyVertex' },
        fragment: { module: terrainModule, entryPoint: 'skyFragment', targets: [{ format: colorFormat }] },
        primitive: { topology: 'triangle-list' },
        multisample: { count: SAMPLES },
        depthStencil: { format: depthFormat, depthWriteEnabled: false, depthCompare: 'less-equal' },
      })
    : null;
  const shadowModule = device.createShaderModule({ code: SHADOW_WGSL });
  const shadowLayout = bindGroupLayout(device, SHADOW_LAYOUT);
  const shadowPipeline = device.createRenderPipeline({
    layout: device.createPipelineLayout({ bindGroupLayouts: [shadowLayout] }),
    vertex: { module: shadowModule, entryPoint: 'fullScreen' },
    fragment: { module: shadowModule, entryPoint: 'shadowFragment', targets: [{ format: LIGHT_FORMAT }] },
    primitive: { topology: 'triangle-list' },
  });
  const shadow = new ShadowParams();
  const shadowBuffer = uniformBuffer(device, shadow.data);

  let draw: ((value: d.Infer<typeof TerrainParams>, color: GPUTextureView, depth: GPUTextureView) => void) | null = null;
  let heights: GPUTextureView | null = null;

  return {
    /** The picked piste's mask, PICKED_PX square over the terrain square (pistes.ts paintPicked); null for none. */
    setPicked(mask: ImageData | null) {
      if (mask) pickedTexture.write(mask.data.buffer as ArrayBuffer);
      else pickedTexture.clear([0, 0, 0, 1]);
    },
    /** Replace the terrain with an n x n row-major height grid. */
    /** `look` (realistic map only): the core's texture over the land, n x n (realistic.ts terrainLook). */
    set(heightData: Float32Array, n: number, picture?: ImageData, look?: Uint8Array) {
      // The heights, a texel a grid point, as on the phones.
      const heightTexture = device.createTexture({
        size: [n, n],
        format: 'r32float',
        usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.COPY_DST,
      });
      device.queue.writeTexture({ texture: heightTexture }, heightData.buffer as ArrayBuffer, { bytesPerRow: n * 4 }, [n, n]);
      // The highest point, above which the shadows' rays can stop.
      const top = heightData.reduce((a, b) => Math.max(a, b), -Infinity);
      // Sunlight per spot (1 lit, 0 in a mountain's shadow), at twice the grid resolution.
      const lightSize = 2 * (n - 1);
      const lightMap = device.createTexture({
        size: [lightSize, lightSize],
        format: LIGHT_FORMAT,
        usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.RENDER_ATTACHMENT,
      });
      const mapTexture = root
        .createTexture({ size: [picture?.width ?? 1, picture?.height ?? 1], format: LIGHT_FORMAT })
        .$usage('sampled', 'render');
      // No picture: plain white, which leaves the snow as it is.
      mapTexture.write((picture?.data ?? new Uint8ClampedArray([255, 255, 255, 255])).buffer as ArrayBuffer);
      // No texture: open, level land with no forest.
      const lookTexture = root.createTexture({ size: look ? [n, n] : [1, 1], format: LIGHT_FORMAT }).$usage('sampled');
      lookTexture.write((look ?? new Uint8Array([255, 128, 128, 0])).buffer as ArrayBuffer);

      const heightView = heightTexture.createView();
      heights = heightView;
      const terrainBind = bindGroup(device, terrainLayout, TERRAIN_LAYOUT, {
        land: { buffer: landBuffer },
        real: { buffer: realBuffer },
        heights: heightView,
        light: lightMap.createView(),
        tracks: view(tracks.texture),
        map: view(mapTexture),
        look: view(lookTexture),
        detail: view(detailTexture),
        picked: view(pickedTexture),
        linearClamp,
        linearRepeatMip,
      });
      const shadowBind = bindGroup(device, shadowLayout, SHADOW_LAYOUT, { shadow: { buffer: shadowBuffer }, heights: heightView });
      const indices = gridIndices(device, n);
      const indexCount = (n - 1) * (n - 1) * 6;
      const lightTarget = lightMap.createView();

      draw = (value, color, depth) => {
        shadow.sunDir = value.sunDir;
        shadow.spacing = value.gridSpacing;
        shadow.lightSize = lightSize;
        shadow.top = top;
        shadow.n = n;
        device.queue.writeBuffer(shadowBuffer, 0, shadow.data);
        land.viewProj = value.viewProj;
        land.eye = value.eye;
        land.spacing = value.gridSpacing;
        land.sunDir = value.sunDir;
        land.fogNear = value.fogNear;
        land.sunColor = value.sunColor;
        land.fogFar = value.fogFar;
        land.time = value.time;
        land.trackStep = trackStep;
        land.n = n;
        device.queue.writeBuffer(landBuffer, 0, land.data);
        if (realistic) {
          writeReal(real, value.viewProj);
          device.queue.writeBuffer(realBuffer, 0, real.data);
        }

        const encoder = device.createCommandEncoder();
        const shadows = encoder.beginRenderPass({ colorAttachments: [{ view: lightTarget, loadOp: 'clear', storeOp: 'store' }] });
        shadows.setPipeline(shadowPipeline);
        shadows.setBindGroup(0, shadowBind);
        shadows.draw(3);
        shadows.end();
        const pass = encoder.beginRenderPass({
          colorAttachments: [{ view: color, clearValue: [...skyRgba], loadOp: 'clear', storeOp: 'store' }],
          depthStencilAttachment: { view: depth, depthClearValue: 1, depthLoadOp: 'clear', depthStoreOp: 'store' },
        });
        pass.setPipeline(pipeline);
        pass.setBindGroup(0, terrainBind);
        pass.setIndexBuffer(indices, 'uint32');
        pass.drawIndexed(indexCount);
        if (skyPipeline) {
          pass.setPipeline(skyPipeline);
          pass.draw(3);
        }
        pass.end();
        device.queue.submit([encoder.finish()]);
      };
    },

    get ready() {
      return draw !== null;
    },

    /** The heights, a texel a grid point (r32float), once set. */
    get heights() {
      return heights;
    },

    /** Clears color and depth, then draws the terrain. */
    draw(value: d.Infer<typeof TerrainParams>, color: GPUTextureView, depth: GPUTextureView) {
      draw?.(value, color, depth);
    },
  };
}

/** The realistic map's numbers being tuned now (REAL), its sky's ray, and the detail tile's frame. */
function writeReal(real: RealData, viewProj: ArrayLike<number>) {
  real.invViewProj = Array.from(invert4(viewProj) as unknown as ArrayLike<number>);
  real.exposure = REAL.exposure;
  real.tonemap = REAL.tonemap;
  real.sunStrength = REAL.sunStrength;
  real.skyStrength = REAL.skyStrength;
  real.wrap = REAL.wrap;
  real.aoStrength = REAL.aoStrength;
  real.rockFrom = REAL.rockFrom;
  real.rockTo = REAL.rockTo;
  real.gullySnow = REAL.gullySnow;
  real.northSnow = REAL.northSnow;
  real.forest = REAL.forest;
  real.detail = REAL.detail;
  real.haze = REAL.haze;
  real.sparkle = REAL.sparkle;
  real.pisteAccent = REAL.pisteAccent;
  real.pisteFill = REAL.pisteFill;
  real.groomed = REAL.groomed;
  real.sunDisc = REAL.sunDisc;
  real.detailCells = DETAIL.cells;
  real.detailGain = DETAIL.gain;
  real.detailSide = DETAIL.size;
}

/** Two triangles a cell of the n×n grid, as indices of its points (row-major), as the phones draw it. */
function gridIndices(device: GPUDevice, n: number): GPUBuffer {
  const cells = n - 1;
  const indices = new Uint32Array(cells * cells * 6);
  let i = 0;
  for (let row = 0; row < cells; row++) {
    for (let col = 0; col < cells; col++) {
      const a = row * n + col;
      indices.set([a, a + 1, a + n, a + n, a + 1, a + n + 1], i);
      i += 6;
    }
  }
  const buffer = device.createBuffer({ size: indices.byteLength, usage: GPUBufferUsage.INDEX | GPUBufferUsage.COPY_DST });
  device.queue.writeBuffer(buffer, 0, indices);
  return buffer;
}

/** A texture over the whole terrain square that something else draws tracks into. */
export function createTerrainTracks(root: TgpuRoot, size: number) {
  const texture = root.createTexture({ size: [size, size], format: TRACKS_FORMAT }).$usage('sampled', 'render');
  texture.clear([0, 0, 0, 0]);
  return { texture, view: texture.createView(), size };
}

export const TRACKS_FORMAT = 'rgba8unorm';
export type TerrainTracks = ReturnType<typeof createTerrainTracks>;

/**
 * What a frame is drawn into: color and depth that follow the canvas size, with SAMPLES samples per
 * pixel. `present` resolves the finished color onto the canvas, on the fantasy and realistic maps
 * through their finish.
 * With `keepPixels` (the canvas configured with COPY_SRC), each frame is also copied out, for
 * `pixels` to read: a headless browser with no GPU surface draws a canvas but can't show it.
 */
export function createTargets(
  root: TgpuRoot,
  canvas: HTMLCanvasElement,
  context: GPUCanvasContext,
  depthFormat: GPUTextureFormat,
  map: MapStyle = 'cartoon',
  keepPixels = false,
) {
  const { device } = root;
  const colorFormat = navigator.gpu.getPreferredCanvasFormat();
  let color: GPUTexture | null = null;
  let depth: GPUTexture | null = null;
  const create = (format: GPUTextureFormat) =>
    device.createTexture({
      size: [canvas.width, canvas.height],
      format,
      sampleCount: SAMPLES,
      usage: GPUTextureUsage.RENDER_ATTACHMENT,
    });
  // The fantasy and realistic maps' finish (shared/shaders/finish.wgsl) reads the resolved frame from a
  // texture of its own.
  const fragment = map === 'fantasy' ? 'finishFragment' : map === 'realistic' ? 'realFinishFragment' : null;
  const finishLayout = bindGroupLayout(device, FINISH_LAYOUT);
  const finishParams = new FinishParams();
  const finishBuffer = uniformBuffer(device, finishParams.data);
  const finishModule = fragment ? device.createShaderModule({ code: FINISH_WGSL }) : null;
  const finish =
    finishModule &&
    device.createRenderPipeline({
      layout: device.createPipelineLayout({ bindGroupLayouts: [finishLayout] }),
      vertex: { module: finishModule, entryPoint: 'fullScreen' },
      fragment: { module: finishModule, entryPoint: fragment!, targets: [{ format: colorFormat }] },
      primitive: { topology: 'triangle-list' },
    });
  let resolved: { texture: GPUTexture; bind: GPUBindGroup } | null = null;
  let kept: { buffer: GPUBuffer; width: number; height: number; bytesPerRow: number } | null = null;
  return {
    views() {
      if (!color || !depth || color.width !== canvas.width || color.height !== canvas.height) {
        color?.destroy();
        depth?.destroy();
        resolved?.texture.destroy();
        color = create(colorFormat);
        depth = create(depthFormat);
        if (finish) {
          const texture = device.createTexture({
            size: [canvas.width, canvas.height],
            format: colorFormat,
            usage: GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.TEXTURE_BINDING,
          });
          resolved = {
            texture,
            bind: bindGroup(device, finishLayout, FINISH_LAYOUT, { finish: { buffer: finishBuffer }, frame: texture.createView() }),
          };
        }
      }
      return { color: color.createView(), depth: depth.createView() };
    },
    present() {
      const encoder = device.createCommandEncoder();
      const screen = context.getCurrentTexture().createView();
      encoder
        .beginRenderPass({
          colorAttachments: [
            {
              view: color!.createView(),
              resolveTarget: resolved ? resolved.texture.createView() : screen,
              loadOp: 'load',
              storeOp: 'store',
            },
          ],
        })
        .end();
      if (finish && resolved) {
        finishParams.vignette = REAL.vignette;
        device.queue.writeBuffer(finishBuffer, 0, finishParams.data);
        const pass = encoder.beginRenderPass({
          colorAttachments: [{ view: screen, loadOp: 'clear', clearValue: [0, 0, 0, 1], storeOp: 'store' }],
        });
        pass.setPipeline(finish);
        pass.setBindGroup(0, resolved.bind);
        pass.draw(3);
        pass.end();
      }
      if (keepPixels) {
        const { width, height } = canvas;
        if (!kept || kept.width !== width || kept.height !== height) {
          kept?.buffer.destroy();
          const bytesPerRow = Math.ceil((width * 4) / 256) * 256;
          const buffer = device.createBuffer({ size: bytesPerRow * height, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ });
          kept = { buffer, width, height, bytesPerRow };
        }
        encoder.copyTextureToBuffer({ texture: context.getCurrentTexture() }, { buffer: kept.buffer, bytesPerRow: kept.bytesPerRow }, [
          width,
          height,
        ]);
      }
      device.queue.submit([encoder.finish()]);
    },
    /** The last frame presented, as RGBA (needs `keepPixels`). */
    async pixels() {
      if (!kept) throw new Error('no frame kept: createTargets(..., keepPixels)');
      const { buffer, width, height, bytesPerRow } = kept;
      await buffer.mapAsync(GPUMapMode.READ);
      const rows = new Uint8Array(buffer.getMappedRange());
      const image = new ImageData(width, height);
      const bgra = colorFormat === 'bgra8unorm';
      for (let y = 0; y < height; y++) {
        for (let x = 0; x < width; x++) {
          const from = y * bytesPerRow + x * 4;
          const to = (y * width + x) * 4;
          image.data[to] = rows[from + (bgra ? 2 : 0)]!;
          image.data[to + 1] = rows[from + 1]!;
          image.data[to + 2] = rows[from + (bgra ? 0 : 2)]!;
          image.data[to + 3] = 255;
        }
      }
      buffer.unmap();
      return image;
    },
  };
}
