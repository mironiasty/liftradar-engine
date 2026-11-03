// Draws solid models (liftModel.ts) as cartoons: flat bands of light and shade, with an ink outline
// and a thin white halo, like the sprites in toonFigures.ts. Both outlines are the model's back
// faces, pushed out along the normals; the halo goes first and leaves no depth, so the model covers
// all of it but its outer edge. Each mesh has its own list of instances, each 2 vec4: position +
// yaw, pitch + stretch.

import tgpu, { type TgpuRoot } from "typegpu";
import * as d from "typegpu/data";
import * as std from "typegpu/std";
import { hexToVec3 } from "./common.ts";
import { LOOK } from "./look.ts";
import { MESH_FLOATS, cableLoop, chair, middleStation, pylon, riddenChair, station, type Mesh } from "./liftModel.ts";
import type { FigureFrame, Pylon, Stage, Station, Vec3 } from "./stage.ts";
import { SAMPLES } from "./terrainLayer.ts";

const FLOATS = 8;
const INK = hexToVec3(LOOK.toon.ink);
const HALO = d.vec3f(1, 1, 1);
const SHADE = d.vec3f(0.74, 0.77, 0.87);
const INK_WIDTH = d.f32(LOOK.lift3d.inkWidth);
const HALO_WIDTH = d.f32(LOOK.lift3d.inkWidth + LOOK.lift3d.haloWidth);

const MeshParams = d.struct({
  viewProj: d.mat4x4f,
  sunDir: d.vec3f,
  sunColor: d.vec3f,
  unit: d.f32, // world metres per model unit
  count: d.u32, // instances; the outline pipelines tell ink from halo by indices from here on
});

type Instance = { at: Vec3; yaw: number; pitch?: number; stretch?: number };

function createMeshLayer(root: TgpuRoot, mesh: Mesh, capacity: number, unit: number, depthFormat: GPUTextureFormat) {
  const data = new Float32Array(Math.max(1, capacity) * FLOATS);
  const vertices = root.createBuffer(d.arrayOf(d.vec4f, mesh.data.length / 4)).$usage("storage");
  vertices.write(mesh.data.buffer as ArrayBuffer);
  const instances = root.createBuffer(d.arrayOf(d.vec4f, data.length / 4)).$usage("storage");
  const vertexData = vertices.as("readonly");
  const instanceData = instances.as("readonly");
  const params = root.createUniform(MeshParams);
  const stride = d.u32(MESH_FLOATS / 4);
  let count = 0;

  /** Turns a model direction by an instance's pitch, then yaw. */
  const turn = (v: d.v3f, yaw: number, pitch: number) => {
    "use gpu";
    const y = v.y * std.cos(pitch) + v.z * std.sin(pitch);
    const z = v.z * std.cos(pitch) - v.y * std.sin(pitch);
    return d.vec3f(v.x * std.cos(yaw) + z * std.sin(yaw), y, z * std.cos(yaw) - v.x * std.sin(yaw));
  };

  /** Clip position of a model vertex, pushed out `grow` model units. */
  const toClip = (vertex: number, instance: number, grow: number) => {
    "use gpu";
    const one = instanceData.$[instance * 2];
    const two = instanceData.$[instance * 2 + 1];
    const position = vertexData.$[vertex * stride];
    const outward = vertexData.$[vertex * stride + 3].xyz;
    const local = d.vec3f(position.x, position.y - position.w * two.y, position.z).add(outward.mul(grow));
    const world = one.xyz.add(turn(local, one.w, two.x).mul(params.$.unit));
    return params.$.viewProj.mul(d.vec4f(world, 1));
  };

  const bodyVertex = tgpu.vertexFn({
    in: { vertexIndex: d.builtin.vertexIndex, instanceIndex: d.builtin.instanceIndex },
    out: { pos: d.builtin.position, normal: d.vec3f, color: d.vec3f },
  })(({ vertexIndex, instanceIndex }) => {
    "use gpu";
    const normal = vertexData.$[vertexIndex * stride + 1].xyz;
    const yaw = instanceData.$[instanceIndex * 2].w;
    const pitch = instanceData.$[instanceIndex * 2 + 1].x;
    return { pos: toClip(vertexIndex, instanceIndex, d.f32(0)), normal: turn(normal, yaw, pitch), color: vertexData.$[vertexIndex * stride + 2].xyz };
  });

  const bodyFragment = tgpu.fragmentFn({
    in: { normal: d.vec3f, color: d.vec3f },
    out: d.vec4f,
  })(({ normal, color }) => {
    "use gpu";
    const sun = std.dot(std.normalize(normal), params.$.sunDir);
    const lit = SHADE.add(params.$.sunColor.mul(0.3));
    const band = std.smoothstep(0.02, 0.1, sun);
    const bright = 1 + 0.07 * std.smoothstep(0.62, 0.7, sun);
    return d.vec4f(color.mul(std.mix(SHADE, lit, band)).mul(bright), 1);
  });

  const outlineVertex = tgpu.vertexFn({
    in: { vertexIndex: d.builtin.vertexIndex, instanceIndex: d.builtin.instanceIndex },
    out: { pos: d.builtin.position, color: d.vec3f },
  })(({ vertexIndex, instanceIndex }) => {
    "use gpu";
    const halo = instanceIndex >= params.$.count;
    const grow = std.select(INK_WIDTH, HALO_WIDTH, halo);
    return { pos: toClip(vertexIndex, instanceIndex % params.$.count, grow), color: std.select(INK, HALO, halo) };
  });

  const outlineFragment = tgpu.fragmentFn({
    in: { color: d.vec3f },
    out: d.vec4f,
  })(({ color }) => {
    "use gpu";
    return d.vec4f(color, 1);
  });

  const depthStencil = { format: depthFormat, depthWriteEnabled: true, depthCompare: "less-equal" } as const;
  const multisample = { count: SAMPLES };
  const body = root.createRenderPipeline({
    vertex: bodyVertex, fragment: bodyFragment,
    primitive: { topology: "triangle-list", cullMode: "back" }, depthStencil, multisample,
  });
  const outline = root.createRenderPipeline({
    vertex: outlineVertex, fragment: outlineFragment,
    primitive: { topology: "triangle-list", cullMode: "front" }, depthStencil, multisample,
  });
  const halo = root.createRenderPipeline({
    vertex: outlineVertex, fragment: outlineFragment,
    primitive: { topology: "triangle-list", cullMode: "front" },
    depthStencil: { ...depthStencil, depthWriteEnabled: false }, multisample,
  });

  return {
    clear() { count = 0; },
    add({ at, yaw, pitch = 0, stretch = 0 }: Instance) {
      if (count * FLOATS < data.length) data.set([...at, yaw, pitch, stretch, 0, 0], count++ * FLOATS);
    },
    upload() { instances.write(data.buffer as ArrayBuffer); },
    draw(frame: FigureFrame, color: GPUTextureView, depth: GPUTextureView) {
      if (count === 0) return;
      params.write({ viewProj: frame.viewProj, sunDir: frame.sunDir, sunColor: frame.sunColor, unit, count });
      for (const [pipeline, first] of [[halo, count], [body, 0], [outline, 0]] as const) {
        pipeline
          .withColorAttachment({ view: color, loadOp: "load", storeOp: "store" })
          .withDepthStencilAttachment({ view: depth, depthLoadOp: "load", depthStoreOp: "store" })
          .draw(mesh.count, count, 0, first);
      }
    },
  };
}

/** The lift as solid models, `unit` world metres per model unit. Skiers are not part of it. */
export function createLiftStage(pylons: Pylon[], stations: Station[], chairCount: number, unit: number,
                                cable: Vec3[] = [], riders = 1): Stage {
  const empty: Instance[] = [], ridden: Instance[] = [];

  return {
    clear() { empty.length = 0; ridden.length = 0; },
    chair({ at, yaw, pitch, occupied }) { (occupied ? ridden : empty).push({ at, yaw, pitch }); },
    skier() {},
    layers(root, depthFormat) {
      const fixed = [
        createMeshLayer(root, pylon, pylons.length, unit, depthFormat),
        createMeshLayer(root, station, stations.length, unit, depthFormat),
        createMeshLayer(root, middleStation, stations.length, unit, depthFormat),
      ];
      const [pylonLayer, stationLayer, middleLayer] = fixed;
      pylons.forEach(({ foot, top, yaw }) => pylonLayer.add({ at: top, yaw, stretch: (top[1] - foot[1]) / unit - LOOK.lift3d.cableHeight }));
      stations.forEach(({ at, yaw, pitch, middle }) => (middle ? middleLayer : stationLayer).add({ at, yaw, pitch }));
      if (cable.length) {
        const cableLayer = createMeshLayer(root, cableLoop(cable), 1, unit, depthFormat);
        cableLayer.add({ at: [0, 0, 0], yaw: 0 });
        fixed.push(cableLayer);
      }
      fixed.forEach(layer => layer.upload());
      const chairLayer = createMeshLayer(root, chair, chairCount, unit, depthFormat);
      const riddenLayer = createMeshLayer(root, riddenChair, riders, unit, depthFormat);
      return {
        drawFixed: (frame, color, depth) => fixed.forEach(layer => layer.draw(frame, color, depth)),
        drawTrees: () => {},
        drawMoving: (frame, color, depth) => {
          for (const [layer, list] of [[chairLayer, empty], [riddenLayer, ridden]] as const) {
            layer.clear();
            list.forEach(instance => layer.add(instance));
            layer.upload();
            layer.draw(frame, color, depth);
          }
        },
      };
    },
  };
}

/** The cartoon stage with its lift replaced by the solid one. */
export function withLift(toon: Stage, lift: Stage): Stage {
  return {
    clear() { toon.clear(); lift.clear(); },
    chair: lift.chair,
    skier: toon.skier,
    layers(root, depthFormat) {
      const [toonLayers, liftLayers] = [toon.layers(root, depthFormat), lift.layers(root, depthFormat)];
      return {
        drawFixed: (frame, color, depth) => liftLayers.drawFixed(frame, color, depth),
        drawTrees: toonLayers.drawTrees,
        drawMoving: (frame, color, depth) => {
          liftLayers.drawMoving(frame, color, depth);
          toonLayers.drawMoving(frame, color, depth);
        },
      };
    },
  };
}
