// GPU side of the day: the snow terrain, the figures of the chosen style (see stage.ts), and every
// run, either all pushing off at the same moment or each at the time it was skied. On a ski day the
// runs so far are drawn every frame into a tracks texture, which the terrain shades as a groove in
// the snow, outlined, and deeper the faster you went. A ride is drawn as a trail over the street
// map instead: through the recorded points, so only the newest piece moves, outlined in white,
// with normal blending and a red speed ramp.

import tgpu from 'typegpu';
import * as d from 'typegpu/data';
import * as std from 'typegpu/std';
import type { MapStyle } from '../animation-api';
import { hexToVec3, SPEED_STOPS, speedRampData } from './common.ts';
import { LOOK } from './look.ts';
import { createPointerLayer, type Pointer } from './pointer.ts';
import { realLook } from './realistic.ts';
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
const GROOVE_OUTLINE = LOOK.shading.groove.outline; // the dark edge around a groove reaches this many times its half width
const GROOVE_FAST_KMH = LOOK.shading.groove.fastKmh; // the groove is at its deepest at this speed

export const TrackParams = d.struct({
  time: d.f32,
  stagger: d.f32,
  sampleS: d.f32,
  halfSize: d.f32, // half the terrain square, metres
  maxCount: d.u32,
  halfM: d.f32, // half the width of a track
});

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
  const TRAIL_OUTLINE = fantasy ? hexToVec3(LOOK.fantasyMap.trailOutline) : d.vec3f(1, 1, 1);

  const RUN_COUNT = d.u32(runs.length);
  const figures = stage.layers(root, DEPTH_FORMAT);
  const marker = createPointerLayer(root, DEPTH_FORMAT, people);

  const pointBuffer = root.createBuffer(d.arrayOf(d.vec4f, points.length / 4)).$usage('storage');
  pointBuffer.write(points.buffer as ArrayBuffer);
  const samples = pointBuffer.as('readonly');
  const runData = root.createReadonly(d.arrayOf(Run, runs.length), runs);
  const params = root.createUniform(Params);
  const speedRamp = root.createUniform(d.arrayOf(d.vec4f, SPEED_STOPS.length), speedRampData(trailColors));

  /** Interpolated (x, y, z, km/h) at a fractional sample index of a run. */
  const sampleAt = (run: number, f: number) => {
    'use gpu';
    const r = runData.$[run]!;
    const i = d.u32(std.floor(f));
    const s0 = samples.$[r.offset + i]!;
    const s1 = samples.$[r.offset + std.min(i + 1, r.count - 1)]!;
    return std.mix(s0, s1, f - std.floor(f));
  };

  const speedColor = (kmh: number) => {
    'use gpu';
    let color = speedRamp.$[0]!.xyz;
    for (let i = d.u32(1); i < SPEED_STOPS.length; i++) {
      const lo = speedRamp.$[i - 1]!;
      const hi = speedRamp.$[i]!;
      if (kmh > lo.w) {
        color = std.mix(lo.xyz, hi.xyz, std.clamp((kmh - lo.w) / (hi.w - lo.w), 0, 1));
      }
    }
    return color;
  };

  /** Clip position of a world point, pulled slightly toward the camera so it wins against the ground. */
  const toClip = (p: d.v4f) => {
    'use gpu';
    const c = params.$.viewProj.mul(d.vec4f(p.xyz, 1));
    return d.vec4f(c.xy, c.z - 0.0015 * c.w, c.w);
  };

  const vertex = tgpu.vertexFn({
    in: { vertexIndex: d.builtin.vertexIndex, instanceIndex: d.builtin.instanceIndex },
    out: { pos: d.builtin.position, color: d.vec4f, uv: d.vec2f },
  })(({ vertexIndex, instanceIndex }) => {
    'use gpu';
    const perRun = params.$.trailCount + 1;
    const allTrails = perRun * RUN_COUNT;
    const outline = params.$.outlined === 1 && instanceIndex < allTrails;
    const piece = instanceIndex % allTrails;
    const run = std.intdiv(piece, perRun);
    const seg = piece % perRun;
    const r = runData.$[run]!;

    let cx = d.f32(-1);
    let cy = d.f32(-1);
    if (vertexIndex === 1 || vertexIndex === 4 || vertexIndex === 5) {
      cx = 1;
    }
    if (vertexIndex === 2 || vertexIndex === 3 || vertexIndex === 5) {
      cy = 1;
    }

    let pos = d.vec4f(2, 2, 2, 1);
    let color = d.vec4f(0, 0, 0, 0);
    const now = (params.$.time - params.$.stagger * r.start) / params.$.sampleS; // fractional sample index
    const last = d.f32(r.count - 1);

    if (seg > 0 && now >= 0) {
      // Newest piece goes from the dot to the last point it passed; the rest connect recorded points.
      const fHead = std.min(now, last);
      const iHead = d.i32(std.floor(fHead));
      let newerF = fHead;
      let olderIndex = iHead;
      if (seg > 1) {
        newerF = d.f32(iHead - d.i32(seg) + 2);
        olderIndex = iHead - d.i32(seg) + 1;
      }
      if (olderIndex >= 0) {
        const s0 = sampleAt(run, newerF);
        const s1 = sampleAt(run, d.f32(olderIndex));
        const c0 = toClip(s0);
        const c1 = toClip(s1);
        let dir = c1.xy.div(c1.w).sub(c0.xy.div(c0.w)).mul(params.$.viewPx);
        if (std.length(dir) < 0.0001) {
          dir = d.vec2f(1, 0);
        }
        dir = std.normalize(dir);
        const age = std.clamp((now - newerF) / d.f32(params.$.trailCount), 0, 1);
        const halfWidth =
          params.$.trailWidthPx * 0.5 * (1 - age * std.select(d.f32(0.6), d.f32(0.3), params.$.outlined === 1)) +
          std.select(d.f32(0.5), d.f32(2.2), outline);
        const c = std.select(c0, c1, cy > 0);
        const offset = d
          .vec2f(-dir.y, dir.x)
          .mul(halfWidth * cx * 2)
          .div(params.$.viewPx);
        pos = d.vec4f(c.xy.add(offset.mul(c.w)), c.z, c.w);
        const fade = std.max(std.pow(1 - age, params.$.fadePower), params.$.minAlpha) * 0.9;
        color = d.vec4f(std.select(speedColor(s0.w), TRAIL_OUTLINE, outline), fade);
      }
    }

    return { pos, color, uv: d.vec2f(cx, cy) };
  });

  const fragment = tgpu.fragmentFn({
    in: { color: d.vec4f, uv: d.vec2f },
    out: d.vec4f,
  })(({ color, uv }) => {
    'use gpu';
    const alpha = color.w * std.smoothstep(1, 0.15, std.abs(uv.x));
    return d.vec4f(color.xyz.mul(alpha), alpha);
  });

  const pipeline = root.createRenderPipeline({
    vertex,
    fragment,
    targets: {
      blend: {
        // premultiplied "over": overlapping trails stay their own color instead of adding up
        color: { srcFactor: 'one', dstFactor: 'one-minus-src-alpha', operation: 'add' },
        alpha: { srcFactor: 'one', dstFactor: 'one-minus-src-alpha', operation: 'add' },
      },
    },
    primitive: { topology: 'triangle-list', cullMode: 'none' },
    depthStencil: { format: DEPTH_FORMAT, depthWriteEnabled: false, depthCompare: 'less-equal' },
    multisample: { count: SAMPLES },
  });

  // Lift cables, as thin lines in the scene.
  const liftColor = hexToVec3(fantasy ? LOOK.fantasyMap.rope : LOOK.lift.cable);
  // A picked lift's cable: amber, on a dark edge, so it shows on snow, rock and the pistes' colours alike.
  const PICKED_CABLE = hexToVec3('#ffb400');
  const PICKED_EDGE = hexToVec3('#1a1a1a');
  let cables: { draw: (color: GPUTextureView, depth: GPUTextureView) => void } | null = null;

  // A picked lift's cables over the others', wider and in a strong colour on a dark edge (setPickedCables).
  let pickedCables: { draw: (color: GPUTextureView, depth: GPUTextureView) => void }[] = [];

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

  /** Cables as lines `halfPx` CSS pixels each side of their middle, in `rgb` at `alpha`; null for none. */
  function cableLayer(segments: Float32Array, halfPx: number, rgb: d.v3f, alpha: number) {
    const count = segments.length / 8;
    if (count === 0) return null;
    const buffer = root.createBuffer(d.arrayOf(d.vec4f, count * 2)).$usage('storage');
    buffer.write(segments.buffer as ArrayBuffer);
    const ends = buffer.as('readonly');

    const cableVertex = tgpu.vertexFn({
      in: { vertexIndex: d.builtin.vertexIndex, instanceIndex: d.builtin.instanceIndex },
      out: { pos: d.builtin.position, across: d.f32 },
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
      // True depth, unlike a trail: cables hang clear of the ground, and pass under station roofs.
      const c0 = params.$.viewProj.mul(d.vec4f(ends.$[instanceIndex * 2]!.xyz, 1));
      const c1 = params.$.viewProj.mul(d.vec4f(ends.$[instanceIndex * 2 + 1]!.xyz, 1));
      let dir = c1.xy.div(c1.w).sub(c0.xy.div(c0.w)).mul(params.$.viewPx);
      if (std.length(dir) < 0.0001) {
        dir = d.vec2f(1, 0);
      }
      dir = std.normalize(dir);
      const c = std.select(c0, c1, cy > 0);
      const offset = d
        .vec2f(-dir.y, dir.x)
        .mul(2 * halfPx * cx)
        .div(params.$.viewPx);
      return { pos: d.vec4f(c.xy.add(offset.mul(c.w)), c.z, c.w), across: cx };
    });

    const cableFragment = tgpu.fragmentFn({
      in: { across: d.f32 },
      out: d.vec4f,
    })(({ across }) => {
      'use gpu';
      return d.vec4f(rgb, alpha * std.smoothstep(1, 0.3, std.abs(across)));
    });

    const cablePipeline = root.createRenderPipeline({
      vertex: cableVertex,
      fragment: cableFragment,
      targets: {
        blend: {
          color: { srcFactor: 'src-alpha', dstFactor: 'one-minus-src-alpha', operation: 'add' },
          alpha: { srcFactor: 'one', dstFactor: 'one-minus-src-alpha', operation: 'add' },
        },
      },
      primitive: { topology: 'triangle-list', cullMode: 'none' },
      depthStencil: { format: DEPTH_FORMAT, depthWriteEnabled: false, depthCompare: 'less-equal' },
      multisample: { count: SAMPLES },
    });

    return {
      draw: (color: GPUTextureView, depth: GPUTextureView) =>
        cablePipeline
          .withColorAttachment({ view: color, loadOp: 'load', storeOp: 'store' })
          .withDepthStencilAttachment({ view: depth, depthLoadOp: 'load', depthStoreOp: 'store' })
          .draw(6, count),
    };
  }

  // Tracks in the snow: every piece of every run skied so far as a capsule in the texture over
  // the terrain square. Max blending, so crossing tracks do not dig deeper than one.
  const trackParams = root.createUniform(TrackParams);
  const maxCount = Math.max(...runs.map((r) => r.count));

  const trackVertex = tgpu.vertexFn({
    in: { vertexIndex: d.builtin.vertexIndex, instanceIndex: d.builtin.instanceIndex },
    out: { pos: d.builtin.position, local: d.vec2f, length: d.f32, speed: d.f32 },
  })(({ vertexIndex, instanceIndex }) => {
    'use gpu';
    const tp = trackParams.$;
    const run = std.intdiv(instanceIndex, tp.maxCount);
    const i = instanceIndex % tp.maxCount;
    const r = runData.$[run]!;
    const now = (tp.time - tp.stagger * r.start) / tp.sampleS;
    let pos = d.vec4f(2, 2, 2, 1);
    let local = d.vec2f(0, 0);
    let length = d.f32(0);
    let speed = d.f32(0);
    if (i + 1 < r.count && d.f32(i) < now) {
      const a = sampleAt(run, d.f32(i));
      const b = sampleAt(run, std.min(d.f32(i + 1), now));
      let along = b.xz.sub(a.xz);
      length = std.length(along);
      if (length < 0.001) {
        along = d.vec2f(1, 0);
      }
      along = std.normalize(along);
      const across = d.vec2f(-along.y, along.x);
      let cx = d.f32(-1);
      let cy = d.f32(-1);
      if (vertexIndex === 1 || vertexIndex === 4 || vertexIndex === 5) {
        cx = 1;
      }
      if (vertexIndex === 2 || vertexIndex === 3 || vertexIndex === 5) {
        cy = 1;
      }
      // A box around the piece, padded by the outline's width on every side; `local` is in metres
      // from the piece's start, along and across it.
      const padM = tp.halfM * GROOVE_OUTLINE;
      const alongM = std.select(-padM, length + padM, cx > 0);
      const acrossM = cy * padM;
      const world = a.xz.add(along.mul(alongM)).add(across.mul(acrossM));
      const uv = world.div(2 * tp.halfSize).add(0.5);
      pos = d.vec4f(uv.x * 2 - 1, 1 - uv.y * 2, 0, 1);
      local = d.vec2f(alongM, acrossM);
      speed = std.clamp(b.w / GROOVE_FAST_KMH, 0, 1);
    }
    return { pos, local, length, speed };
  });

  const trackFragment = tgpu.fragmentFn({
    in: { local: d.vec2f, length: d.f32, speed: d.f32 },
    out: d.vec4f,
  })(({ local, length, speed }) => {
    'use gpu';
    const halfM = trackParams.$.halfM;
    const dist = std.length(d.vec2f(local.x - std.clamp(local.x, 0, length), local.y));
    const groove = std.smoothstep(halfM, halfM * 0.7, dist);
    const outline = std.smoothstep(halfM * GROOVE_OUTLINE, halfM * (GROOVE_OUTLINE - 0.25), dist);
    // The speed over the outline's whole width, so the groove inside reads it whole.
    return d.vec4f(groove, outline, 0, outline * speed);
  });

  const trackPipeline = root.createRenderPipeline({
    vertex: trackVertex,
    fragment: trackFragment,
    targets: {
      format: TRACKS_FORMAT,
      blend: {
        color: { srcFactor: 'one', dstFactor: 'one', operation: 'max' },
        alpha: { srcFactor: 'one', dstFactor: 'one', operation: 'max' },
      },
    },
    primitive: { topology: 'triangle-list', cullMode: 'none' },
  });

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
    render(
      value: d.Infer<typeof Params>,
      land: d.Infer<typeof TerrainParams>,
      scale: number,
      showLifts: boolean,
      grooves: { halfM: number } | null,
      pointers: Pointer[],
      realTime: number,
    ) {
      if (!terrain.ready) return;
      const { color, depth } = targets.views();
      const halfSize = ((land.gridN - 1) * land.gridSpacing) / 2;
      if (grooves) {
        trackParams.write({ time: value.time, stagger: value.stagger, sampleS: value.sampleS, halfSize, maxCount, halfM: grooves.halfM });
      }
      trackPipeline
        .withColorAttachment({ view: tracks.texture, clearValue: [0, 0, 0, 0], loadOp: 'clear', storeOp: 'store' })
        .draw(6, grooves ? runs.length * maxCount : 0);
      terrain.draw(land, color, depth);
      params.write(value);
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
        cables?.draw(color, depth);
        for (const layer of pickedCables) layer.draw(color, depth);
      }
      pipeline
        .withColorAttachment({ view: color, loadOp: 'load', storeOp: 'store' })
        .withDepthStencilAttachment({ view: depth, depthLoadOp: 'load', depthStoreOp: 'store' })
        .draw(6, value.trailCount > 0 ? runs.length * (value.trailCount + 1) * (1 + value.outlined) : 0);
      figures.drawMoving(frame, color, depth);
      if (pointers.length) marker.draw(frame, pointers, realTime, color, depth);
      targets.present();
    },
  };
}
