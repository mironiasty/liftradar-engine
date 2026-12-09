// GPU side of the day: the snow terrain, the figures of the chosen style (see stage.ts), and every
// run, either all pushing off at the same moment or each at the time it was skied. On a ski day the
// runs so far are drawn every frame into a tracks texture, which the terrain shades as a groove in
// the snow, outlined, and deeper the faster you went. A ride is drawn as a trail over the street
// map instead: through the recorded points, so only the newest piece moves, outlined in white,
// with normal blending and a red speed ramp.

import tgpu from 'typegpu';
import * as d from 'typegpu/data';
import type { MapStyle } from '../animation-api';
import { rgb, speedRampData } from './common.ts';
import { CableParams, GROOVE_LAYOUT, GROOVE_WGSL, GrooveParams, LINES_LAYOUT, LINES_WGSL, TrailParams } from './generated/shaders.ts';
import { LOOK } from './look.ts';
import { createPointerLayer, type Pointer } from './pointer.ts';
import { realLook } from './realistic.ts';
import { bindGroup, bindGroupLayout, dataTexture, uniformBuffer } from './shaderBindings.ts';
import { createSnowNamesLayer } from './snowNames.ts';
import type { Stage } from './stage.ts';
import {
  createTargets,
  createTerrainLayer,
  createTerrainTracks,
  type Ground,
  SAMPLES,
  type TerrainParams,
  TRACKS_FORMAT,
} from './terrainLayer.ts';

export const Run = d.struct({ offset: d.u32, count: d.u32, start: d.f32 }); // start: seconds after the first run

export const Params = d.struct({
  viewProj: d.mat4x4f,
  viewPx: d.vec2f,
  time: d.f32, // seconds since the replay began
  stagger: d.f32, // 0: every run pushes off at time 0; 1: each run at its own start
  sampleS: d.f32,
  trailCount: d.u32,
  fadePower: d.f32,
  minAlpha: d.f32,
  trailWidthPx: d.f32,
  outlined: d.u32, // 1 draws every trail a second time first, wider and white
});

const DEPTH_FORMAT = 'depth24plus';
export const LIFT_PIECES = 24; // straight pieces per cable, so it can clear the ground in between
const TRACKS_SIZE = 2048;

/** `points` holds vec4 (world x, y, z, km/h) per sample, already lifted slightly above the ground. */
export async function createDayScene(
  canvas: HTMLCanvasElement,
  points: Float32Array,
  runs: d.Infer<typeof Run>[],
  stage: Stage,
  people: number,
  ground: Ground,
  map: MapStyle = 'cartoon',
  keepPixels = false,
) {
  const root = await tgpu.init();
  const context = root.configureContext({
    canvas,
    alphaMode: 'opaque',
    // Kept pixels are copied out of the canvas's own texture.
    usage: GPUTextureUsage.RENDER_ATTACHMENT | (keepPixels ? GPUTextureUsage.COPY_SRC : 0),
  });
  const fantasy = map === 'fantasy';
  // The fantasy map tones the finished frame like an old page; the cartoon one shows it as drawn.
  const targets = createTargets(root, canvas, context, DEPTH_FORMAT, map, keepPixels);
  const tracks = createTerrainTracks(root, TRACKS_SIZE);
  const terrain = createTerrainLayer(root, DEPTH_FORMAT, tracks, ground, map);
  // Trails in the map's ink: red-brown on parchment, outlined in paper rather than white.
  const trailColors = fantasy ? LOOK.fantasyMap.trail : LOOK.trail.speedColors;
  const TRAIL_OUTLINE = fantasy ? rgb(LOOK.fantasyMap.trailOutline) : [1, 1, 1];

  const figures = stage.layers(root, DEPTH_FORMAT);
  const marker = createPointerLayer(root, DEPTH_FORMAT, people);

  const device = root.device;
  const colorFormat = navigator.gpu.getPreferredCanvasFormat();
  // The runs' samples and the runs themselves, as data textures (shared/shaders/runs.wgsl).
  const pointView = dataTexture(device, points).createView();
  const runView = dataTexture(device, Float32Array.from(runs.flatMap((r) => [r.offset, r.count, r.start, 0]))).createView();
  const ramp = speedRampData(trailColors).flatMap((v) => [v.x, v.y, v.z, v.w]);

  // Trails and cables, from shared/shaders/lines.wgsl.
  const linesModule = device.createShaderModule({ code: LINES_WGSL });
  const linesLayout = bindGroupLayout(device, LINES_LAYOUT);
  const linesPipelineLayout = device.createPipelineLayout({ bindGroupLayouts: [linesLayout] });
  const linePipeline = (vertex: string, fragment: string, blend: GPUBlendState) =>
    device.createRenderPipeline({
      layout: linesPipelineLayout,
      vertex: { module: linesModule, entryPoint: vertex },
      fragment: { module: linesModule, entryPoint: fragment, targets: [{ format: colorFormat, blend }] },
      primitive: { topology: 'triangle-list', cullMode: 'none' },
      depthStencil: { format: DEPTH_FORMAT, depthWriteEnabled: false, depthCompare: 'less-equal' },
      multisample: { count: SAMPLES },
    });
  // Premultiplied "over": overlapping trails stay their own color instead of adding up.
  const trailPipeline = linePipeline('trailVertex', 'trailFragment', {
    color: { srcFactor: 'one', dstFactor: 'one-minus-src-alpha', operation: 'add' },
    alpha: { srcFactor: 'one', dstFactor: 'one-minus-src-alpha', operation: 'add' },
  });
  const cablePipeline = linePipeline('cableVertex', 'cableFragment', {
    color: { srcFactor: 'src-alpha', dstFactor: 'one-minus-src-alpha', operation: 'add' },
    alpha: { srcFactor: 'one', dstFactor: 'one-minus-src-alpha', operation: 'add' },
  });
  const trail = new TrailParams();
  const trailBuffer = uniformBuffer(device, trail.data);
  /** A group for the lines' program: the trail's uniforms, a cable layer's, and its pieces. */
  const linesBind = (cableBuffer: GPUBuffer, ends: GPUTextureView) =>
    bindGroup(device, linesLayout, LINES_LAYOUT, {
      trail: { buffer: trailBuffer },
      cable: { buffer: cableBuffer },
      points: pointView,
      runs: runView,
      ends,
    });
  const noCable = uniformBuffer(device, new CableParams().data);
  const trailBind = linesBind(noCable, dataTexture(device, new Float32Array(8)).createView());
  // The pistes' names on the snow (snowNames.ts), with the land.
  const snowNames = createSnowNamesLayer(device, colorFormat, DEPTH_FORMAT, SAMPLES);

  /** A raw render pass over the frame, kept as drawn. */
  const overFrame = (color: GPUTextureView, depth: GPUTextureView, draw: (pass: GPURenderPassEncoder) => void) => {
    const encoder = device.createCommandEncoder();
    const pass = encoder.beginRenderPass({
      colorAttachments: [{ view: color, loadOp: 'load', storeOp: 'store' }],
      depthStencilAttachment: { view: depth, depthLoadOp: 'load', depthStoreOp: 'store' },
    });
    draw(pass);
    pass.end();
    device.queue.submit([encoder.finish()]);
  };

  // Lift cables, as thin lines in the scene.
  const liftColor = rgb(fantasy ? LOOK.fantasyMap.rope : LOOK.lift.cable);
  // A picked lift's cable: amber, on a dark edge, so it shows on snow, rock and the pistes' colours alike.
  const PICKED_CABLE = rgb('#ffb400');
  const PICKED_EDGE = rgb('#1a1a1a');
  type CableLayer = { draw: (viewProj: ArrayLike<number>, viewPx: ArrayLike<number>, pass: GPURenderPassEncoder) => void };
  let cables: CableLayer | null = null;

  // A picked lift's cables over the others', wider and in a strong colour on a dark edge (setPickedCables).
  let pickedCables: CableLayer[] = [];

  /** `segments` holds two vec4 (x, y, z, 0) per straight piece of cable. */
  const setCables = (segments: Float32Array) => {
    cables = cableLayer(segments, 1.1, liftColor, 0.9);
  };
  /** A picked lift's cables (as setCables's), drawn over the others; none for none. */
  const setPickedCables = (segments: Float32Array | null) => {
    pickedCables = segments?.length
      ? [cableLayer(segments, 3.2, PICKED_EDGE, 1), cableLayer(segments, 2, PICKED_CABLE, 1)].filter((layer) => layer !== null)
      : [];
  };

  /** Cables as lines `halfPx` CSS pixels each side of their middle, in `color` at `alpha`; null for none. */
  function cableLayer(segments: Float32Array, halfPx: number, color: readonly number[], alpha: number): CableLayer | null {
    const count = segments.length / 8;
    if (count === 0) return null;
    const params = new CableParams();
    const buffer = uniformBuffer(device, params.data);
    const bind = linesBind(buffer, dataTexture(device, segments).createView());
    return {
      draw: (viewProj, viewPx, pass) => {
        params.viewProj = viewProj;
        params.viewPx = viewPx;
        params.halfPx = halfPx;
        params.color = [...color, alpha];
        device.queue.writeBuffer(buffer, 0, params.data);
        pass.setPipeline(cablePipeline);
        pass.setBindGroup(0, bind);
        pass.draw(6, count);
      },
    };
  }

  // Tracks in the snow (shared/shaders/groove.wgsl), into the texture over the terrain square.
  const grooveModule = device.createShaderModule({ code: GROOVE_WGSL });
  const grooveLayout = bindGroupLayout(device, GROOVE_LAYOUT);
  const groovePipeline = device.createRenderPipeline({
    layout: device.createPipelineLayout({ bindGroupLayouts: [grooveLayout] }),
    vertex: { module: grooveModule, entryPoint: 'grooveVertex' },
    fragment: {
      module: grooveModule,
      entryPoint: 'grooveFragment',
      targets: [
        {
          format: TRACKS_FORMAT,
          // Max blending, so crossing tracks do not dig deeper than one.
          blend: {
            color: { srcFactor: 'one', dstFactor: 'one', operation: 'max' },
            alpha: { srcFactor: 'one', dstFactor: 'one', operation: 'max' },
          },
        },
      ],
    },
    primitive: { topology: 'triangle-list', cullMode: 'none' },
  });
  const grooveParams = new GrooveParams();
  const grooveBuffer = uniformBuffer(device, grooveParams.data);
  const grooveBind = bindGroup(device, grooveLayout, GROOVE_LAYOUT, { groove: { buffer: grooveBuffer }, points: pointView, runs: runView });
  const trackView = (root.unwrap(tracks.texture as never) as unknown as GPUTexture).createView();
  const maxCount = Math.max(...runs.map((r) => r.count));

  return {
    /** Frees the GPU: the scene can't draw again. */
    destroy: () => root.destroy(),
    /** Resolves once the GPU has finished everything asked of it so far. */
    settled: () => root.device.queue.onSubmittedWorkDone(),
    /** The last frame drawn, as RGBA, when the scene was made to keep its pixels. */
    pixels: targets.pixels,
    setTerrain: terrain.set,
    setCables,
    setPickedCables,
    /** The picked piste's mask over the terrain (pistes.ts paintPicked); null for none. */
    setPickedPiste: terrain.setPicked,
    /** The pistes' names on the snow (snowNames.ts layOutSnowNames); null for none. */
    setSnowNames: snowNames.set,
    render(
      value: d.Infer<typeof Params>,
      land: d.Infer<typeof TerrainParams>,
      scale: number,
      showLifts: boolean,
      grooves: { halfM: number } | null,
      pointers: Pointer[],
      realTime: number,
      /** The names on the snow: their sizes, metres an em, how much each shows (snowNamesShown), and the pistes' and lifts'. */
      snow?: { ems: readonly number[]; fades: readonly number[]; kinds: readonly number[] },
    ) {
      if (!terrain.ready) return;
      const { color, depth } = targets.views();
      const halfSize = ((land.gridN - 1) * land.gridSpacing) / 2;
      if (grooves) {
        grooveParams.time = value.time;
        grooveParams.stagger = value.stagger;
        grooveParams.sampleS = value.sampleS;
        grooveParams.halfSize = halfSize;
        grooveParams.maxCount = maxCount;
        grooveParams.halfM = grooves.halfM;
        device.queue.writeBuffer(grooveBuffer, 0, grooveParams.data);
      }
      const encoder = device.createCommandEncoder();
      const groovePass = encoder.beginRenderPass({
        colorAttachments: [{ view: trackView, clearValue: [0, 0, 0, 0], loadOp: 'clear', storeOp: 'store' }],
      });
      if (grooves) {
        groovePass.setPipeline(groovePipeline);
        groovePass.setBindGroup(0, grooveBind);
        groovePass.draw(6, runs.length * maxCount);
      }
      groovePass.end();
      device.queue.submit([encoder.finish()]);
      terrain.draw(land, color, depth);
      const heights = terrain.heights;
      if (snow && heights) {
        overFrame(color, depth, (pass) =>
          snowNames.draw(pass, { ...land, eye: [land.eye.x, land.eye.y, land.eye.z] }, heights, snow.ems, snow.fades, snow.kinds),
        );
      }
      const frame = {
        viewProj: value.viewProj,
        viewPx: value.viewPx,
        eye: land.eye,
        sunDir: land.sunDir,
        sunColor: land.sunColor,
        scale,
        time: realTime,
        look: map === 'realistic' ? realLook() : undefined,
      };
      figures.drawTrees(frame, color, depth);
      if (showLifts) {
        figures.drawFixed(frame, color, depth);
        overFrame(color, depth, (pass) => {
          cables?.draw(value.viewProj, value.viewPx, pass);
          for (const layer of pickedCables) layer.draw(value.viewProj, value.viewPx, pass);
        });
      }
      if (value.trailCount > 0) {
        trail.viewProj = value.viewProj;
        trail.viewPx = value.viewPx;
        trail.time = value.time;
        trail.stagger = value.stagger;
        trail.sampleS = value.sampleS;
        trail.trailCount = value.trailCount;
        trail.fadePower = value.fadePower;
        trail.minAlpha = value.minAlpha;
        trail.trailWidthPx = value.trailWidthPx;
        trail.outlined = value.outlined;
        trail.runCount = runs.length;
        trail.outline = TRAIL_OUTLINE;
        trail.ramp = ramp;
        device.queue.writeBuffer(trailBuffer, 0, trail.data);
        overFrame(color, depth, (pass) => {
          pass.setPipeline(trailPipeline);
          pass.setBindGroup(0, trailBind);
          pass.draw(6, runs.length * (value.trailCount + 1) * (1 + value.outlined));
        });
      }
      figures.drawMoving(frame, color, depth);
      if (pointers.length) marker.draw(frame, pointers, realTime, color, depth);
      targets.present();
    },
  };
}
