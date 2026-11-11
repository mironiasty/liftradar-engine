// The terrain, smooth and cel-shaded, with flat bands of light and ink along the ridges, as snow
// (ski days) or a street map draped on the land (bike rides). On the fantasy map both are drawn
// like a map in an old book instead: parchment shaded with brown ink and hatching, with contour
// lines, and the finished frame toned, grained and darkened at its edges (createTargets). The height grid is centred on the world origin
// (x east, y up, z south, metres). It is lit by a movable sun: every frame, the shadows the
// mountains cast are ray-marched into a light map. A tracks texture marks where you have skied.

import tgpu, { type TgpuRoot } from 'typegpu';
import * as d from 'typegpu/data';
import * as std from 'typegpu/std';
import type { MapStyle } from '../animation-api';
import { hexToVec3, rgb, vec3Of } from './common.ts';
import { LOOK } from './look.ts';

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

// Light, shade and ink, the same in every engine (LOOK.shading, docs/look-spec.md).
const S = LOOK.shading;
const SKY = vec3Of(S.sky); // pale winter sky
const SKY_RGBA = [...S.sky, 1] as const;

// How water is repainted, from the shore out, with the distances in pixels of the map.
const SHALLOWS = vec3Of(S.water.shallows);
const WATER = vec3Of(S.water.water);
const DEEP = vec3Of(S.water.deep);
const SHALLOWS_PX = d.f32(S.water.shallowsPx);
const DEEP_PX = d.f32(S.water.deepPx);
const GLINT = vec3Of(S.water.glint);
const GLINT_STRENGTH = S.water.glintStrength;
const EDGE_HAZE = d.f32(S.edgeHaze); // of the map's width: the land melts into the sky over this much

const [BAND_FROM_1, BAND_FROM_2, BAND_FROM_3] = S.bandsFrom as [number, number, number];
const [BAND_TO_1, BAND_TO_2, BAND_TO_3] = S.bandsTo as [number, number, number];
const [BAND_WEIGHT_1, BAND_WEIGHT_2, BAND_WEIGHT_3] = S.bandsWeight as [number, number, number];
const SNOW_SHADE = vec3Of(S.snowShade);
const ROCK_SHADE = vec3Of(S.rock.shade);
const ROCK_LIT = vec3Of(S.rock.lit);
const BARE_FROM = S.rock.steepFrom;
const BARE_TO = S.rock.steepTo;
const RIDGE_INK = vec3Of(S.ridgeInk.color);
const RIDGE_STRENGTH = S.ridgeInk.strength;
const FACING_FROM = S.ridgeInk.facingFrom;
const FACING_TO = S.ridgeInk.facingTo;
const G = S.groove;
const WALL_IN_SHADOW = G.wallInShadow;
const PACKED = vec3Of(G.packed);
const PACKED_FAST = vec3Of(G.packedFast);
const FLOOR_FROM = G.floorFrom;
const FLOOR_TO = G.floorTo;
const WALL_SHADE = vec3Of(G.wallShade);
const WALL_STRENGTH = G.wallStrength;
const STREET_SHADE = S.street.shade;
const STREET_LIT = S.street.lit;

export type Ground = 'snow' | 'street';

// The fantasy map's inks and papers (LOOK.fantasyMap).
const F = LOOK.fantasyMap;
const PAPER = hexToVec3(F.paper),
  STAIN = hexToVec3(F.paperStain),
  LOWLAND = hexToVec3(F.lowland),
  ROCK = hexToVec3(F.rock);
const TRACK_INK = hexToVec3(F.trail[2]!);
const GROOVE_STEEP = G.steep; // how steeply a groove's walls tilt the ground's light
const INK = hexToVec3(F.ink),
  FOREST = hexToVec3(F.forest),
  OLD_WATER = hexToVec3(F.water),
  OLD_DEEP = hexToVec3(F.waterDeep);
const PAPER_SHADE = d.vec3f(...(rgb(F.shade).map((v, i) => v / rgb(F.paper)[i]!) as [number, number, number])); // what paper turns to in shadow, as a tint
const FANTASY_SKY = hexToVec3(F.sky);
const FANTASY_SKY_RGBA = [...rgb(F.sky), 1] as const;
const CONTOUR_M = d.f32(F.contourM);
const TREELINE_M = d.f32(LOOK.pines.treelineM);

const hash2 = (p: d.v2f) => {
  'use gpu';
  return std.fract(std.sin(std.dot(p, d.vec2f(127.1, 311.7))) * 43758.5453);
};

/** Smooth value noise, about 0 to 1, varying once per unit. */
const valueNoise = (p: d.v2f) => {
  'use gpu';
  const i = std.floor(p);
  const f = std.fract(p);
  const u = f.mul(f).mul(d.vec2f(3, 3).sub(f.mul(2)));
  const top = std.mix(hash2(i), hash2(i.add(d.vec2f(1, 0))), u.x);
  const bottom = std.mix(hash2(i.add(d.vec2f(0, 1))), hash2(i.add(d.vec2f(1, 1))), u.x);
  return std.mix(top, bottom, u.y);
};

/**
 * How much of a pixel an ink line covers where `v` crosses a whole number, the line `width` pixels
 * wide. Lines fade out where they'd crowd closer than a few pixels, so the far land doesn't shimmer.
 */
const isoLine = (v: number, width: number) => {
  'use gpu';
  const f = std.fract(v);
  const dist = std.min(f, 1 - f);
  const w = std.fwidth(v);
  return (1 - std.smoothstep(w * width * 0.5, w * (width * 0.5 + 1), dist)) * (1 - std.smoothstep(0.12, 0.3, w));
};

export const SAMPLES = 4; // per pixel on screen, so edges are smooth
const LIGHT_FORMAT = 'rgba8unorm';
const SHADOW_STEPS = 48;

/**
 * `tracks` is a texture over the terrain square: r = groove (0..1), g = its outline, a little wider,
 * a = how fast you went there (0..1).
 */
export function createTerrainLayer(
  root: TgpuRoot,
  depthFormat: GPUTextureFormat,
  tracks: TerrainTracks,
  ground: Ground,
  map: MapStyle = 'cartoon',
) {
  const fantasy = map === 'fantasy';
  const sky = fantasy ? FANTASY_SKY : SKY;
  const skyRgba = fantasy ? FANTASY_SKY_RGBA : SKY_RGBA;
  const params = root.createUniform(TerrainParams);
  const linear = root.createSampler({ magFilter: 'linear', minFilter: 'linear' });
  const trackMap = tracks;
  const trackStep = 1.5 / tracks.size; // how far apart the groove's slope is measured, in uv
  let draw: ((color: GPUTextureView, depth: GPUTextureView) => void) | null = null;

  return {
    /** Replace the terrain with an n x n row-major height grid. */
    set(heightData: Float32Array, n: number, map?: ImageData) {
      const heightBuffer = root.createBuffer(d.arrayOf(d.f32, n * n)).$usage('storage');
      heightBuffer.write(heightData.buffer as ArrayBuffer);
      const heights = heightBuffer.as('readonly');
      // Sunlight per spot (1 lit, 0 in a mountain's shadow), at twice the grid resolution.
      const lightSize = 2 * (n - 1);
      const lightMap = root.createTexture({ size: [lightSize, lightSize], format: LIGHT_FORMAT }).$usage('sampled', 'render');
      lightMap.clear([1, 1, 1, 1]);
      const lightView = lightMap.createView();
      const mapTexture = root
        .createTexture({ size: [map?.width ?? 1, map?.height ?? 1], format: LIGHT_FORMAT })
        .$usage('sampled', 'render');
      // No picture: plain white, which leaves the snow as it is.
      mapTexture.write((map?.data ?? new Uint8ClampedArray([255, 255, 255, 255])).buffer as ArrayBuffer);
      const mapView = mapTexture.createView();

      const heightAtCell = (col: number, row: number) => {
        'use gpu';
        const c = std.clamp(col, 0, d.i32(params.$.gridN) - 1);
        const r = std.clamp(row, 0, d.i32(params.$.gridN) - 1);
        return heights.$[d.u32(r) * params.$.gridN + d.u32(c)]!;
      };

      /** Bilinear terrain height at a world x, z. */
      const heightAtWorld = (x: number, z: number) => {
        'use gpu';
        const halfSize = d.f32(params.$.gridN - 1) * params.$.gridSpacing * 0.5;
        const fx = (x + halfSize) / params.$.gridSpacing;
        const fz = (z + halfSize) / params.$.gridSpacing;
        const c = d.i32(std.floor(fx));
        const r = d.i32(std.floor(fz));
        const tx = fx - std.floor(fx);
        const tz = fz - std.floor(fz);
        const top = std.mix(heightAtCell(c, r), heightAtCell(c + 1, r), tx);
        const bottom = std.mix(heightAtCell(c, r + 1), heightAtCell(c + 1, r + 1), tx);
        return std.mix(top, bottom, tz);
      };

      /** Texture coordinates of a world x, z on the terrain square. */
      const terrainUv = (world: d.v3f) => {
        'use gpu';
        const size = d.f32(params.$.gridN - 1) * params.$.gridSpacing;
        return world.xz.div(size).add(0.5);
      };

      // Shadow pass: one full-screen triangle over the light map. Each texel marches toward the
      // sun over the height grid; a soft edge comes from how narrowly the ray clears the ground.
      const shadowVertex = tgpu.vertexFn({
        in: { vertexIndex: d.builtin.vertexIndex },
        out: { pos: d.builtin.position },
      })(({ vertexIndex }) => {
        'use gpu';
        let pos = d.vec4f(-1, -1, 0, 1);
        if (vertexIndex === 1) {
          pos = d.vec4f(3, -1, 0, 1);
        }
        if (vertexIndex === 2) {
          pos = d.vec4f(-1, 3, 0, 1);
        }
        return { pos };
      });

      const shadowFragment = tgpu.fragmentFn({
        in: { pos: d.builtin.position },
        out: d.vec4f,
      })(({ pos }) => {
        'use gpu';
        const halfSize = d.f32(params.$.gridN - 1) * params.$.gridSpacing * 0.5;
        const uv = pos.xy.div(d.f32(lightSize));
        const x = uv.x * 2 * halfSize - halfSize;
        const z = uv.y * 2 * halfSize - halfSize;
        const sun = params.$.sunDir;
        const start = d.vec3f(x, heightAtWorld(x, z) + params.$.gridSpacing * 0.5, z);
        let light = d.f32(1);
        let t = params.$.gridSpacing;
        for (let i = 0; i < SHADOW_STEPS; i++) {
          const p = start.add(sun.mul(t));
          if (std.abs(p.x) > halfSize || std.abs(p.z) > halfSize) {
            break;
          }
          light = std.min(light, (10 * (p.y - heightAtWorld(p.x, p.z))) / t);
          t = t * 1.1 + params.$.gridSpacing * 0.5;
        }
        return d.vec4f(d.vec3f(std.smoothstep(0, 1, std.clamp(light, 0, 1))), 1);
      });

      const fogged = (rgb: d.v3f, world: d.v3f) => {
        'use gpu';
        const fog = std.smoothstep(params.$.fogNear, params.$.fogFar, std.length(world.sub(params.$.eye)));
        return d.vec4f(std.mix(rgb, sky, fog), 1);
      };

      const smoothVertex = tgpu.vertexFn({
        in: { vertexIndex: d.builtin.vertexIndex },
        out: { pos: d.builtin.position, normal: d.vec3f, world: d.vec3f },
      })(({ vertexIndex }) => {
        'use gpu';
        const quad = std.intdiv(vertexIndex, 6);
        const corner = vertexIndex % 6;
        const cells = params.$.gridN - 1;
        let col = d.i32(quad % cells);
        let row = d.i32(std.intdiv(quad, cells));
        if (corner === 1 || corner === 4 || corner === 5) {
          col = col + 1;
        }
        if (corner === 2 || corner === 3 || corner === 5) {
          row = row + 1;
        }
        const h = heightAtCell(col, row);
        const halfSize = d.f32(params.$.gridN - 1) * params.$.gridSpacing * 0.5;
        const world = d.vec3f(d.f32(col) * params.$.gridSpacing - halfSize, h, d.f32(row) * params.$.gridSpacing - halfSize);
        const dx = heightAtCell(col + 1, row) - heightAtCell(col - 1, row);
        const dz = heightAtCell(col, row + 1) - heightAtCell(col, row - 1);
        const normal = std.normalize(d.vec3f(-dx, 2 * params.$.gridSpacing, -dz));
        return { pos: params.$.viewProj.mul(d.vec4f(world, 1)), normal, world };
      });

      /** Cel shading: 1 in full light, down in flat steps. */
      const bands = (light: number) => {
        'use gpu';
        return (
          BAND_WEIGHT_1 * std.smoothstep(BAND_FROM_1, BAND_TO_1, light) +
          BAND_WEIGHT_2 * std.smoothstep(BAND_FROM_2, BAND_TO_2, light) +
          BAND_WEIGHT_3 * std.smoothstep(BAND_FROM_3, BAND_TO_3, light)
        );
      };

      const toonFragment = tgpu.fragmentFn({
        in: { normal: d.vec3f, world: d.vec3f },
        out: d.vec4f,
      })(({ normal, world }) => {
        'use gpu';
        const n = std.normalize(normal);
        const uv = terrainUv(world);
        const sunlight = std.textureSample(lightView.$, linear.$, uv).x;
        const track = std.textureSample(trackMap.view.$, linear.$, uv);
        // Your tracks are a groove pressed into the snow: its walls bend the ground's normal, so the
        // wall turned from the sun falls into shade and the one facing it catches the light.
        const across = d.vec2f(
          std.textureSample(trackMap.view.$, linear.$, uv.add(d.vec2f(trackStep, 0))).x -
            std.textureSample(trackMap.view.$, linear.$, uv.sub(d.vec2f(trackStep, 0))).x,
          std.textureSample(trackMap.view.$, linear.$, uv.add(d.vec2f(0, trackStep))).x -
            std.textureSample(trackMap.view.$, linear.$, uv.sub(d.vec2f(0, trackStep))).x,
        );
        const pressed = std.normalize(n.add(d.vec3f(across.x, 0, across.y).mul(GROOVE_STEEP)));
        const wall = (std.dot(pressed, params.$.sunDir) - std.dot(n, params.$.sunDir)) * std.mix(WALL_IN_SHADOW, 1, sunlight);
        const light = bands(std.max(std.dot(n, params.$.sunDir), 0) * sunlight);
        // The pistes tint the snow, light and shade and all (pistes.ts; white where there are none).
        const piste = std.textureSample(mapView.$, linear.$, uv).xyz;
        const snow = std.mix(SNOW_SHADE, d.vec3f(1, 1, 1).mul(params.$.sunColor), light).mul(piste);
        const rock = std.mix(ROCK_SHADE, ROCK_LIT.mul(params.$.sunColor), light);
        const bare = std.smoothstep(BARE_FROM, BARE_TO, n.y);
        // Its floor packed snow, a little greyer the faster you went, and the wall in shade a soft
        // grey-blue, smoothly rather than in the land's bands.
        const floor = std.mix(snow, snow.mul(std.mix(PACKED, PACKED_FAST, track.w)), std.smoothstep(FLOOR_FROM, FLOOR_TO, track.x));
        const shaded = std.mix(floor, floor.mul(WALL_SHADE), std.clamp(-wall * WALL_STRENGTH, 0, 1));
        // An ink line where the land turns away from you: ridges and the edges of the mountain.
        const facing = std.dot(n, std.normalize(params.$.eye.sub(world)));
        const ink = 1 - std.smoothstep(FACING_FROM, FACING_TO, facing);
        const rgb = std.mix(std.mix(shaded, rock, bare), RIDGE_INK, ink * RIDGE_STRENGTH);
        return fogged(rgb, world);
      });

      /** The land melting into the sky near the edge of the scene, so it doesn't end in a straight line. */
      const hazed = (rgb: d.v4f, uv: d.v2f) => {
        'use gpu';
        const edge = std.max(std.abs(uv.x - 0.5), std.abs(uv.y - 0.5));
        return d.vec4f(std.mix(rgb.xyz, sky, std.smoothstep(0.5 - EDGE_HAZE, 0.5 - 0.01, edge)), 1);
      };

      /** Old paper, blotched with age, over the land. */
      const parchment = (world: d.v3f) => {
        'use gpu';
        const p = world.xz.div(params.$.gridSpacing * 9);
        const blot = valueNoise(p) * 0.65 + valueNoise(p.mul(2.7)) * 0.35;
        return std.mix(PAPER, STAIN, std.smoothstep(0.35, 0.9, blot) * 0.55);
      };

      /** Ink over the shaded paper: contour lines, bolder every fifth, and hatching in the shadows. */
      const inked = (rgb: d.v3f, world: d.v3f, light: number, strength: number) => {
        'use gpu';
        const shaded = std.mix(rgb.mul(PAPER_SHADE), rgb, 0.3 + 0.7 * light);
        // Hatching only in the deeper shadows, as an engraver would.
        const hatch = isoLine((world.x - world.z) / (params.$.gridSpacing * 1.4), 1.1) * (1 - std.smoothstep(0.3, 0.6, light)) * 0.25;
        const contour = std.max(isoLine(world.y / CONTOUR_M, 1) * 0.3, isoLine(world.y / (CONTOUR_M * 5), 1.8) * 0.5);
        return std.mix(shaded, INK, std.max(hatch, contour) * strength);
      };

      // The fantasy map on a ski day: the snow is the paper itself, olive below the treeline, brown
      // rock where it's too steep for snow, the slopes shaded with ink.
      const fantasySnowFragment = tgpu.fragmentFn({
        in: { normal: d.vec3f, world: d.vec3f },
        out: d.vec4f,
      })(({ normal, world }) => {
        'use gpu';
        const n = std.normalize(normal);
        const uv = terrainUv(world);
        const sunlight = std.textureSample(lightView.$, linear.$, uv).x;
        const track = std.textureSample(trackMap.view.$, linear.$, uv);
        const light = bands(std.max(std.dot(n, params.$.sunDir), 0) * sunlight);
        const paper = parchment(world);
        const below = 1 - std.smoothstep(TREELINE_M - 700, TREELINE_M - 100, world.y);
        const land = std.mix(paper, std.mix(paper, LOWLAND, 0.6), below);
        const bare = std.smoothstep(BARE_FROM, BARE_TO, n.y);
        // The pistes as a wash of colour on the page, paler than on the cartoon map.
        const piste = std.textureSample(mapView.$, linear.$, uv).xyz;
        const washed = land.mul(std.mix(d.vec3f(1, 1, 1), piste, 0.6));
        const groundColor = std.mix(washed, ROCK, bare * 0.85);
        const drawn = inked(groundColor, world, light, 1);
        // Your tracks drawn on the page in ink and filled in the map's red, deeper the faster you went.
        const outlined = std.mix(drawn, INK, std.smoothstep(0.35, 0.55, track.y) * 0.9);
        const grooved = std.mix(outlined, std.mix(drawn, TRACK_INK, std.mix(0.55, 0.95, track.w)), std.smoothstep(0.4, 0.6, track.x));
        const facing = std.dot(n, std.normalize(params.$.eye.sub(world)));
        const ink = 1 - std.smoothstep(FACING_FROM, FACING_TO, facing);
        return hazed(fogged(std.mix(grooved, INK, ink * 0.85), world), uv);
      });

      // The fantasy map on a ride: the street map retold in sepia, its woods in olive, its water
      // a muted green-blue with ripple lines along the shore, like an old chart.
      const fantasyStreetFragment = tgpu.fragmentFn({
        in: { normal: d.vec3f, world: d.vec3f },
        out: d.vec4f,
      })(({ normal, world }) => {
        'use gpu';
        const uv = terrainUv(world);
        const mapColor = std.textureSample(mapView.$, linear.$, uv);
        const street = mapColor.xyz;
        const sunlight = std.textureSample(lightView.$, linear.$, uv).x;
        const light = bands(std.max(std.dot(std.normalize(normal), params.$.sunDir), 0) * sunlight);
        const lum = std.dot(street, d.vec3f(0.3, 0.59, 0.11));
        const woods = std.smoothstep(0.02, 0.1, street.y - std.max(street.x, street.z));
        const paper = parchment(world);
        const toned = std.mix(ROCK, paper, std.smoothstep(0.1, 0.8, lum));
        const land = inked(std.mix(toned, FOREST.mul(paper), woods * 0.5), world, std.mix(0.55, 1, light), 0.7);
        const shore = mapColor.w * 255; // how far out on the water, in pixels of the map
        const isLake = std.smoothstep(0.3, 1.3, shore);
        const water = std.mix(OLD_WATER, OLD_DEEP, std.smoothstep(SHALLOWS_PX, DEEP_PX, shore));
        const lake = std.mix(water, INK, isoLine(shore / 6, 1) * 0.35 * (1 - std.smoothstep(18, 30, shore)));
        return hazed(fogged(std.mix(land, lake, isLake), world), uv);
      });

      // The street map, with just enough light and shade on it to feel the land.
      const streetFragment = tgpu.fragmentFn({
        in: { normal: d.vec3f, world: d.vec3f },
        out: d.vec4f,
      })(({ normal, world }) => {
        'use gpu';
        const uv = terrainUv(world);
        const map = std.textureSample(mapView.$, linear.$, uv);
        const street = map.xyz;
        const sunlight = std.textureSample(lightView.$, linear.$, uv).x;
        const light = std.max(std.dot(std.normalize(normal), params.$.sunDir), 0) * sunlight;
        const land = street.mul(std.mix(STREET_SHADE, STREET_LIT, bands(light)));
        const shore = map.w * 255; // how far out on the water, in pixels of the map
        const isLake = std.smoothstep(0.3, 1.3, shore);
        const blue = std.mix(
          std.mix(SHALLOWS, WATER, std.smoothstep(SHALLOWS_PX - 1, SHALLOWS_PX + 1, shore)),
          DEEP,
          std.smoothstep(DEEP_PX - 1, DEEP_PX + 1, shore),
        );
        // Slow glints that drift across the water.
        const ripple = world.xz.div(params.$.gridSpacing * 4);
        const t = params.$.time;
        const glint =
          std.sin(ripple.x + t * 0.8 + std.sin(ripple.y * 0.7) * 2) * std.sin(ripple.y * 1.7 - t * 0.5 + std.sin(ripple.x * 0.5));
        const lake = std.mix(blue, GLINT, std.smoothstep(0.93, 0.98, glint) * GLINT_STRENGTH);
        return hazed(fogged(std.mix(land, lake, isLake), world), uv);
      });

      const pipeline = root.createRenderPipeline({
        vertex: smoothVertex,
        fragment: ground === 'street' ? (fantasy ? fantasyStreetFragment : streetFragment) : fantasy ? fantasySnowFragment : toonFragment,
        primitive: { topology: 'triangle-list' },
        multisample: { count: SAMPLES },
        depthStencil: { format: depthFormat, depthWriteEnabled: true, depthCompare: 'less' },
      });
      const shadowPipeline = root.createRenderPipeline({
        vertex: shadowVertex,
        fragment: shadowFragment,
        targets: { format: LIGHT_FORMAT },
      });
      const vertexCount = (n - 1) * (n - 1) * 6;
      draw = (color, depth) => {
        shadowPipeline.withColorAttachment({ view: lightMap, loadOp: 'clear', storeOp: 'store' }).draw(3);
        pipeline
          .withColorAttachment({ view: color, clearValue: [...skyRgba], loadOp: 'clear', storeOp: 'store' })
          .withDepthStencilAttachment({ view: depth, depthClearValue: 1, depthLoadOp: 'clear', depthStoreOp: 'store' })
          .draw(vertexCount);
      };
    },

    get ready() {
      return draw !== null;
    },

    /** Clears color and depth, then draws the terrain. */
    draw(value: d.Infer<typeof TerrainParams>, color: GPUTextureView, depth: GPUTextureView) {
      if (!draw) return;
      params.write(value);
      draw(color, depth);
    },
  };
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
 * The fantasy map's finish over the whole frame, figures and all: toned warm toward sepia, a paper
 * grain fixed on the page, and the edges darkened and browned, a little unevenly, like old paper.
 */
const FINISH_WGSL = /* wgsl */ `
@group(0) @binding(0) var frame: texture_2d<f32>;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  let corners = array<vec2f, 3>(vec2f(-1.0, -1.0), vec2f(3.0, -1.0), vec2f(-1.0, 3.0));
  return vec4f(corners[i], 0.0, 1.0);
}

fn hash(p: vec2f) -> f32 { return fract(sin(dot(p, vec2f(127.1, 311.7))) * 43758.5453); }
fn noise(p: vec2f) -> f32 {
  let i = floor(p);
  let f = fract(p);
  let u = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash(i), hash(i + vec2f(1.0, 0.0)), u.x), mix(hash(i + vec2f(0.0, 1.0)), hash(i + vec2f(1.0, 1.0)), u.x), u.y);
}

@fragment fn fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
  let size = vec2f(textureDimensions(frame));
  let c = textureLoad(frame, vec2i(pos.xy), 0).rgb;
  let lum = dot(c, vec3f(0.299, 0.587, 0.114));
  let sepia = mix(vec3f(0.24, 0.15, 0.08), vec3f(1.0, 0.94, 0.8), lum);
  var rgb = mix(c, sepia, 0.22) * vec3f(1.03, 0.98, 0.9);
  let grain = hash(floor(pos.xy)) * 0.4 + noise(pos.xy / 6.0) * 0.6;
  rgb = rgb * (0.95 + 0.08 * grain);
  let uv = pos.xy / size;
  let round = (uv - 0.5) * 2.0 * size / max(size.x, size.y);
  let burn = smoothstep(0.85, 1.45, length(round) + (noise(uv * 9.0) - 0.5) * 0.18);
  rgb = mix(rgb, rgb * vec3f(0.58, 0.42, 0.27), burn);
  return vec4f(rgb, 1.0);
}`;

/**
 * What a frame is drawn into: color and depth that follow the canvas size, with SAMPLES samples per
 * pixel. `present` resolves the finished color onto the canvas, on the fantasy map through its finish.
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
  // The fantasy finish reads the resolved frame from a texture of its own.
  const module = map === 'fantasy' ? device.createShaderModule({ code: FINISH_WGSL }) : null;
  const finish =
    module &&
    device.createRenderPipeline({
      layout: 'auto',
      vertex: { module, entryPoint: 'vs' },
      fragment: { module, entryPoint: 'fs', targets: [{ format: colorFormat }] },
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
            bind: device.createBindGroup({
              layout: finish.getBindGroupLayout(0),
              entries: [{ binding: 0, resource: texture.createView() }],
            }),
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
