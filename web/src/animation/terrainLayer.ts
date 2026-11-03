// The terrain, smooth and cel-shaded, with flat bands of light and ink along the ridges, as snow
// (ski days) or a street map draped on the land (bike rides). The height grid is centred on the world origin
// (x east, y up, z south, metres). It is lit by a movable sun: every frame, the shadows the
// mountains cast are ray-marched into a light map. A tracks texture marks where you have skied.

import tgpu, { type TgpuRoot } from "typegpu";
import * as d from "typegpu/data";
import * as std from "typegpu/std";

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

const SKY = d.vec3f(0.84, 0.88, 0.93); // pale winter sky
const SKY_RGBA = [0.84, 0.88, 0.93, 1] as const;

// How water is repainted, from the shore out, with the distances in pixels of the map.
const SHALLOWS = d.vec3f(0.56, 0.86, 0.87);
const WATER = d.vec3f(0.32, 0.72, 0.86);
const DEEP = d.vec3f(0.27, 0.64, 0.83);
const SHALLOWS_PX = d.f32(9);
const DEEP_PX = d.f32(30);
const EDGE_HAZE = d.f32(0.09); // of the map's width: the land melts into the sky over this much

export type Ground = "snow" | "street";

export const SAMPLES = 4; // per pixel on screen, so edges are smooth
const LIGHT_FORMAT = "rgba8unorm";
const SHADOW_STEPS = 48;

/** `tracks` is a texture over the terrain square: r = groove (0..1), g = how fresh it is, b = powder sprayed around it. */
export function createTerrainLayer(root: TgpuRoot, depthFormat: GPUTextureFormat, tracks: TerrainTracks, ground: Ground) {
  const params = root.createUniform(TerrainParams);
  const linear = root.createSampler({ magFilter: "linear", minFilter: "linear" });
  const trackMap = tracks;
  let draw: ((color: GPUTextureView, depth: GPUTextureView) => void) | null = null;

  return {
    /** Replace the terrain with an n x n row-major height grid. */
    set(heightData: Float32Array, n: number, map?: ImageData) {
      const heightBuffer = root.createBuffer(d.arrayOf(d.f32, n * n)).$usage("storage");
      heightBuffer.write(heightData.buffer as ArrayBuffer);
      const heights = heightBuffer.as("readonly");
      // Sunlight per spot (1 lit, 0 in a mountain's shadow), at twice the grid resolution.
      const lightSize = 2 * (n - 1);
      const lightMap = root.createTexture({ size: [lightSize, lightSize], format: LIGHT_FORMAT }).$usage("sampled", "render");
      lightMap.clear([1, 1, 1, 1]);
      const lightView = lightMap.createView();
      const mapTexture = root.createTexture({ size: [map?.width ?? 1, map?.height ?? 1], format: LIGHT_FORMAT }).$usage("sampled", "render");
      if (map) mapTexture.write(map.data.buffer as ArrayBuffer);
      const mapView = mapTexture.createView();

      const heightAtCell = (col: number, row: number) => {
        "use gpu";
        const c = std.clamp(col, 0, d.i32(params.$.gridN) - 1);
        const r = std.clamp(row, 0, d.i32(params.$.gridN) - 1);
        return heights.$[d.u32(r) * params.$.gridN + d.u32(c)];
      };

      /** Bilinear terrain height at a world x, z. */
      const heightAtWorld = (x: number, z: number) => {
        "use gpu";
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
        "use gpu";
        const size = d.f32(params.$.gridN - 1) * params.$.gridSpacing;
        return world.xz.div(size).add(0.5);
      };

      // Shadow pass: one full-screen triangle over the light map. Each texel marches toward the
      // sun over the height grid; a soft edge comes from how narrowly the ray clears the ground.
      const shadowVertex = tgpu.vertexFn({
        in: { vertexIndex: d.builtin.vertexIndex },
        out: { pos: d.builtin.position },
      })(({ vertexIndex }) => {
        "use gpu";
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
        "use gpu";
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
          light = std.min(light, 10 * (p.y - heightAtWorld(p.x, p.z)) / t);
          t = t * 1.1 + params.$.gridSpacing * 0.5;
        }
        return d.vec4f(d.vec3f(std.smoothstep(0, 1, std.clamp(light, 0, 1))), 1);
      });

      const fogged = (rgb: d.v3f, world: d.v3f) => {
        "use gpu";
        const fog = std.smoothstep(params.$.fogNear, params.$.fogFar, std.length(world.sub(params.$.eye)));
        return d.vec4f(std.mix(rgb, SKY, fog), 1);
      };

      const smoothVertex = tgpu.vertexFn({
        in: { vertexIndex: d.builtin.vertexIndex },
        out: { pos: d.builtin.position, normal: d.vec3f, world: d.vec3f },
      })(({ vertexIndex }) => {
        "use gpu";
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
        "use gpu";
        return 0.34 * std.smoothstep(0.17, 0.2, light) + 0.33 * std.smoothstep(0.42, 0.45, light) + 0.33 * std.smoothstep(0.68, 0.71, light);
      };

      const toonFragment = tgpu.fragmentFn({
        in: { normal: d.vec3f, world: d.vec3f },
        out: d.vec4f,
      })(({ normal, world }) => {
        "use gpu";
        const n = std.normalize(normal);
        const uv = terrainUv(world);
        const sunlight = std.textureSample(lightView.$, linear.$, uv).x;
        const track = std.textureSample(trackMap.view.$, linear.$, uv);
        const light = bands(std.max(std.dot(n, params.$.sunDir), 0) * sunlight);
        const snow = std.mix(d.vec3f(0.56, 0.68, 0.9), d.vec3f(1, 1, 1).mul(params.$.sunColor), light);
        const rock = std.mix(d.vec3f(0.34, 0.33, 0.4), d.vec3f(0.62, 0.57, 0.53).mul(params.$.sunColor), light);
        const bare = std.smoothstep(0.69, 0.68, n.y);
        // Painted tracks: a flat ribbon, with a splash of white where the powder just flew.
        const painted = std.mix(snow, snow.mul(d.vec3f(0.78, 0.84, 0.95)), std.smoothstep(0.35, 0.5, track.x));
        const sprayed = std.mix(painted, d.vec3f(1, 1, 1), std.smoothstep(0.3, 0.4, track.z));
        // An ink line where the land turns away from you: ridges and the edges of the mountain.
        const facing = std.dot(n, std.normalize(params.$.eye.sub(world)));
        const ink = 1 - std.smoothstep(0.1, 0.17, facing);
        const rgb = std.mix(std.mix(sprayed, rock, bare), d.vec3f(0.2, 0.27, 0.45), ink * 0.8);
        return fogged(rgb, world);
      });

      /** The land melting into the sky near the edge of the scene, so it doesn't end in a straight line. */
      const hazed = (rgb: d.v4f, uv: d.v2f) => {
        "use gpu";
        const edge = std.max(std.abs(uv.x - 0.5), std.abs(uv.y - 0.5));
        return d.vec4f(std.mix(rgb.xyz, SKY, std.smoothstep(0.5 - EDGE_HAZE, 0.5 - 0.01, edge)), 1);
      };

      // The street map, with just enough light and shade on it to feel the land.
      const streetFragment = tgpu.fragmentFn({
        in: { normal: d.vec3f, world: d.vec3f },
        out: d.vec4f,
      })(({ normal, world }) => {
        "use gpu";
        const uv = terrainUv(world);
        const map = std.textureSample(mapView.$, linear.$, uv);
        const street = map.xyz;
        const sunlight = std.textureSample(lightView.$, linear.$, uv).x;
        const light = std.max(std.dot(std.normalize(normal), params.$.sunDir), 0) * sunlight;
        const land = street.mul(std.mix(0.72, 1.06, bands(light)));
        const shore = map.w * 255; // how far out on the water, in pixels of the map
        const isLake = std.smoothstep(0.3, 1.3, shore);
        const blue = std.mix(std.mix(SHALLOWS, WATER, std.smoothstep(SHALLOWS_PX - 1, SHALLOWS_PX + 1, shore)), DEEP, std.smoothstep(DEEP_PX - 1, DEEP_PX + 1, shore));
        // Slow glints that drift across the water.
        const ripple = world.xz.div(params.$.gridSpacing * 4);
        const t = params.$.time;
        const glint = std.sin(ripple.x + t * 0.8 + std.sin(ripple.y * 0.7) * 2) * std.sin(ripple.y * 1.7 - t * 0.5 + std.sin(ripple.x * 0.5));
        const lake = std.mix(blue, d.vec3f(0.93, 0.98, 1), std.smoothstep(0.93, 0.98, glint) * 0.4);
        return hazed(fogged(std.mix(land, lake, isLake), world), uv);
      });

      const pipeline = root.createRenderPipeline({
        vertex: smoothVertex, fragment: ground === "street" ? streetFragment : toonFragment, primitive: { topology: "triangle-list" }, multisample: { count: SAMPLES },
        depthStencil: { format: depthFormat, depthWriteEnabled: true, depthCompare: "less" },
      });
      const shadowPipeline = root.createRenderPipeline({ vertex: shadowVertex, fragment: shadowFragment, targets: { format: LIGHT_FORMAT } });
      const vertexCount = (n - 1) * (n - 1) * 6;
      draw = (color, depth) => {
        shadowPipeline.withColorAttachment({ view: lightMap, loadOp: "clear", storeOp: "store" }).draw(3);
        pipeline
          .withColorAttachment({ view: color, clearValue: [...SKY_RGBA], loadOp: "clear", storeOp: "store" })
          .withDepthStencilAttachment({ view: depth, depthClearValue: 1, depthLoadOp: "clear", depthStoreOp: "store" })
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
  const texture = root.createTexture({ size: [size, size], format: TRACKS_FORMAT }).$usage("sampled", "render");
  texture.clear([0, 0, 0, 0]);
  return { texture, view: texture.createView(), size };
}

export const TRACKS_FORMAT = "rgba8unorm";
export type TerrainTracks = ReturnType<typeof createTerrainTracks>;

/**
 * What a frame is drawn into: color and depth that follow the canvas size, with SAMPLES samples per
 * pixel. `present` resolves the finished color onto the canvas.
 */
export function createTargets(root: TgpuRoot, canvas: HTMLCanvasElement, context: GPUCanvasContext, depthFormat: GPUTextureFormat) {
  const colorFormat = navigator.gpu.getPreferredCanvasFormat();
  let color: GPUTexture | null = null;
  let depth: GPUTexture | null = null;
  const create = (format: GPUTextureFormat) => root.device.createTexture({
    size: [canvas.width, canvas.height], format, sampleCount: SAMPLES, usage: GPUTextureUsage.RENDER_ATTACHMENT,
  });
  return {
    views() {
      if (!color || !depth || color.width !== canvas.width || color.height !== canvas.height) {
        color?.destroy();
        depth?.destroy();
        color = create(colorFormat);
        depth = create(depthFormat);
      }
      return { color: color.createView(), depth: depth.createView() };
    },
    present() {
      const encoder = root.device.createCommandEncoder();
      encoder.beginRenderPass({
        colorAttachments: [{ view: color!.createView(), resolveTarget: context.getCurrentTexture().createView(), loadOp: "load", storeOp: "store" }],
      }).end();
      root.device.queue.submit([encoder.finish()]);
    },
  };
}
