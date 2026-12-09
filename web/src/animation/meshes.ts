// Draws solid models (models.ts) as cartoons: flat bands of light and shade, with an ink outline
// and a thin white halo, like the sprites in toonFigures.ts. Both outlines are the model's back
// faces, pushed out along the normals; the halo goes first and leaves no depth, so the model covers
// all of it but its outer edge. Each mesh has its own list of instances, each 2 vec4: position +
// yaw, pitch + stretch + size.

import type { TgpuRoot } from 'typegpu';
import { LOOK } from './look.ts';
import { createModelPasses } from './modelPasses.ts';
import { cableLoop, type Mesh, type ModelName, model, PROP_SIZE, painted } from './models.ts';
import type { FigureFrame, LiftType, Mark, Pine, Pylon, Stage, Station, Vec3 } from './stage.ts';

const FLOATS = 8;

/** `status`: a lift station's, painting its canopy (models.wgsl): 0 none, 1 open, 2 closed. */
export type Instance = { at: Vec3; yaw: number; pitch?: number; stretch?: number; size?: number; status?: number };

/** `unit` is world metres per model unit, or how to find it on each frame. */
export function createMeshLayer(
  root: TgpuRoot,
  mesh: Mesh,
  capacity: number,
  unit: number | (() => number),
  depthFormat: GPUTextureFormat,
) {
  const device = root.device;
  const data = new Float32Array(Math.max(1, capacity) * FLOATS);
  const painting = painted(mesh);
  const vertices = device.createBuffer({ size: Math.max(16, painting.byteLength), usage: GPUBufferUsage.VERTEX | GPUBufferUsage.COPY_DST });
  device.queue.writeBuffer(vertices, 0, painting);
  const instances = device.createBuffer({ size: data.byteLength, usage: GPUBufferUsage.VERTEX | GPUBufferUsage.COPY_DST });
  const passes = createModelPasses(root, depthFormat, 'mesh', FLOATS * 4, [0, 16]);
  let count = 0;

  return {
    clear() {
      count = 0;
    },
    add({ at, yaw, pitch = 0, stretch = 0, size = 1, status = 0 }: Instance) {
      if (count * FLOATS < data.length) data.set([...at, yaw, pitch, stretch, size, status], count++ * FLOATS);
    },
    upload() {
      device.queue.writeBuffer(instances, 0, data);
    },
    draw(frame: FigureFrame, color: GPUTextureView, depth: GPUTextureView) {
      const u = typeof unit === 'number' ? unit : unit();
      passes.draw(frame, { vertices, vertexCount: mesh.count, instances, count, unit: u }, color, depth);
    },
  };
}

/** The models a lift is built from, all to the same measurements (LOOK.lift3d), and whether its cable is rope. */
export type LiftKit = {
  pylon: ModelName;
  station: ModelName;
  middleStation: ModelName;
  chair: ModelName;
  riddenChair: ModelName;
  rope: boolean;
};
/** The steel chairlift of the ski days. */
export const STEEL_LIFT: LiftKit = {
  pylon: 'pylon',
  station: 'station',
  middleStation: 'middleStation',
  chair: 'chair',
  riddenChair: 'riddenChair',
  rope: false,
};
/** The gondola: cabins, on heavier pylons. */
export const GONDOLA_LIFT: LiftKit = { ...STEEL_LIFT, pylon: 'gondolaPylon', chair: 'gondola', riddenChair: 'riddenGondola' };
/** The T-bar: bars wound in going back, pulled out to the snow with you on them, on slim pylons. */
export const T_BAR_LIFT: LiftKit = { ...STEEL_LIFT, pylon: 'tBarPylon', chair: 'tBar', riddenChair: 'riddenTBar' };
/** The rope lift with swing benches, the chairlift's counterpart. */
export const ROPE_CHAIR_LIFT: LiftKit = {
  pylon: 'ropeTower',
  station: 'ropeStation',
  middleStation: 'ropeMiddleStation',
  chair: 'ropeChair',
  riddenChair: 'riddenRopeChair',
  rope: true,
};
/** The rope lift with cabins on stone piers, the gondola's counterpart. */
export const ROPE_GONDOLA_LIFT: LiftKit = { ...ROPE_CHAIR_LIFT, pylon: 'stonePier', chair: 'ropeCabin', riddenChair: 'riddenRopeCabin' };
/** The rope lift with wooden T-bars on single posts, the T-bar's counterpart. */
export const ROPE_T_BAR_LIFT: LiftKit = { ...ROPE_CHAIR_LIFT, pylon: 'ropePost', chair: 'ropeTBar', riddenChair: 'riddenRopeTBar' };

export type { LiftType };

/** Each kind of lift in each world, the one a counterpart of the other. */
/** The realistic map's lifts: a four-seat chair with a bubble, a glass gondola, steel pylons, flat canopies. */
const REAL_CHAIR_LIFT: LiftKit = {
  pylon: 'realPylon',
  station: 'realStation',
  middleStation: 'realMiddleStation',
  chair: 'realChair',
  riddenChair: 'riddenRealChair',
  rope: false,
};
const REAL_GONDOLA_LIFT: LiftKit = {
  ...REAL_CHAIR_LIFT,
  pylon: 'realGondolaPylon',
  chair: 'realGondola',
  riddenChair: 'riddenRealGondola',
};
const REAL_T_BAR_LIFT: LiftKit = { ...REAL_CHAIR_LIFT, pylon: 'realTBarPylon', chair: 'realTBar', riddenChair: 'riddenRealTBar' };
const REAL_PLATTER_LIFT: LiftKit = { ...REAL_T_BAR_LIFT, chair: 'realPlatter', riddenChair: 'riddenRealPlatter' };
const REAL_J_BAR_LIFT: LiftKit = { ...REAL_T_BAR_LIFT, chair: 'realJBar', riddenChair: 'riddenRealJBar' };
/** A rope tow carries no chairs, only you: its `chair` is never drawn. A magic carpet's are the ribs on its belt. */
const REAL_ROPE_TOW: LiftKit = {
  pylon: 'realRopePost',
  station: 'realRopeStation',
  middleStation: 'realRopeMiddleStation',
  chair: 'realTBar',
  riddenChair: 'riddenRealRopeTow',
  rope: false,
};
const REAL_CARPET: LiftKit = {
  pylon: 'realCarpet',
  station: 'realCarpetStation',
  middleStation: 'realCarpetMiddleStation',
  chair: 'realCarpetRib',
  riddenChair: 'riddenRealCarpet',
  rope: false,
};
/** A tramway's and a funicular's cars carry you unseen: their ridden car is the empty one. */
const REAL_TRAM: LiftKit = {
  pylon: 'realTramTower',
  station: 'realTramStation',
  middleStation: 'realTramStation',
  chair: 'realTramCabin',
  riddenChair: 'realTramCabin',
  rope: false,
};
const REAL_FUNICULAR: LiftKit = {
  pylon: 'realTrack',
  station: 'realRailStation',
  middleStation: 'realRailStation',
  chair: 'realFunicularCar',
  riddenChair: 'realFunicularCar',
  rope: false,
};
/**
 * The cartoon and fantasy maps draw only the first three kinds (the core turns the others into T-bars
 * there, and a tramway and a funicular into gondolas).
 */
const asTBars = (tbar: LiftKit, gondola: LiftKit) => ({
  platter: tbar,
  jbar: tbar,
  ropetow: tbar,
  carpet: tbar,
  tram: gondola,
  funicular: gondola,
});

export type LiftWorld = 'cartoon' | 'fantasy' | 'realistic';
export const LIFT_KITS: Record<LiftWorld, Record<LiftType, LiftKit>> = {
  cartoon: { chair: STEEL_LIFT, gondola: GONDOLA_LIFT, tbar: T_BAR_LIFT, ...asTBars(T_BAR_LIFT, GONDOLA_LIFT) },
  fantasy: { chair: ROPE_CHAIR_LIFT, gondola: ROPE_GONDOLA_LIFT, tbar: ROPE_T_BAR_LIFT, ...asTBars(ROPE_T_BAR_LIFT, ROPE_GONDOLA_LIFT) },
  realistic: {
    chair: REAL_CHAIR_LIFT,
    gondola: REAL_GONDOLA_LIFT,
    tbar: REAL_T_BAR_LIFT,
    platter: REAL_PLATTER_LIFT,
    jbar: REAL_J_BAR_LIFT,
    ropetow: REAL_ROPE_TOW,
    carpet: REAL_CARPET,
    tram: REAL_TRAM,
    funicular: REAL_FUNICULAR,
  },
};

/** The lift as solid models, `unit` world metres per model unit. Skiers are not part of it. */
export function createLiftStage(
  pylons: Pylon[],
  stations: Station[],
  chairCount: number,
  unit: number,
  cable: Vec3[] = [],
  riders = 1,
  kit: LiftKit = STEEL_LIFT,
): Stage {
  const empty: Instance[] = [],
    ridden: Instance[] = [];

  return {
    clear() {
      empty.length = 0;
      ridden.length = 0;
    },
    chair({ at, yaw, pitch, occupied, stretch }) {
      (occupied ? ridden : empty).push({ at, yaw, pitch, stretch });
    },
    skier() {},
    layers(root, depthFormat) {
      const pylonLayer = createMeshLayer(root, model(kit.pylon), pylons.length, unit, depthFormat);
      const stationLayer = createMeshLayer(root, model(kit.station), stations.length, unit, depthFormat);
      const middleLayer = createMeshLayer(root, model(kit.middleStation), stations.length, unit, depthFormat);
      const fixed = [pylonLayer, stationLayer, middleLayer];
      pylons.forEach(({ foot, top, yaw, pitch }) => {
        pylonLayer.add({ at: top, yaw, pitch, stretch: (top[1] - foot[1]) / unit - LOOK.lift3d.cableHeight });
      });
      stations.forEach(({ at, yaw, pitch, middle, status }) => {
        (middle ? middleLayer : stationLayer).add({ at, yaw, pitch, status });
      });
      if (cable.length) {
        const cableLayer = createMeshLayer(root, cableLoop(cable, kit.rope), 1, unit, depthFormat);
        cableLayer.add({ at: [0, 0, 0], yaw: 0 });
        fixed.push(cableLayer);
      }
      fixed.forEach((layer) => {
        layer.upload();
      });
      const chairLayer = createMeshLayer(root, model(kit.chair), chairCount, unit, depthFormat);
      const riddenLayer = createMeshLayer(root, model(kit.riddenChair), riders, unit, depthFormat);
      return {
        drawFixed: (frame, color, depth) =>
          fixed.forEach((layer) => {
            layer.draw(frame, color, depth);
          }),
        drawTrees: () => {},
        drawMoving: (frame, color, depth) => {
          for (const [layer, list] of [
            [chairLayer, empty],
            [riddenLayer, ridden],
          ] as const) {
            layer.clear();
            list.forEach((instance) => {
              layer.add(instance);
            });
            layer.upload();
            layer.draw(frame, color, depth);
          }
        },
      };
    },
  };
}

/**
 * One kind of lift's pylons, stations and how many chairs go round it, for createLiftsStage: of a
 * `variant` of it (the core's variant_of), 0 its first.
 */
export type LiftParts = { kind?: LiftType; variant?: number; pylons: Pylon[]; stations: Station[]; chairs: number };

/** Where a kind's variant is among a day's LiftParts: its kind's name, and `:variant` after it but for the first. */
export const partKey = (kind: LiftType, variant = 0) => (variant ? `${kind}:${variant}` : kind);

/**
 * The realistic map's variants of a kind (the core's variant_of, as the FFI's lift_look): chairs by
 * their seats and bubble, gondolas by their cabin, wider pylons and stations for six- and eight-seat
 * chairs and a mixed lift.
 */
const WIDE: Partial<LiftKit> = { pylon: 'realPylonWide', station: 'realStationWide', middleStation: 'realMiddleStationWide' };
const REAL_VARIANTS: Partial<Record<LiftType, Record<number, Partial<LiftKit>>>> = {
  chair: {
    1: { chair: 'realChair2', riddenChair: 'riddenRealChair2' },
    2: { chair: 'realChair3', riddenChair: 'riddenRealChair3' },
    3: { chair: 'realChair4', riddenChair: 'riddenRealChair4' },
    4: { ...WIDE, chair: 'realChair6', riddenChair: 'riddenRealChair6' },
    5: { ...WIDE, chair: 'realChair6Bubble', riddenChair: 'riddenRealChair6Bubble' },
    6: { ...WIDE, chair: 'realChair8', riddenChair: 'riddenRealChair8' },
    7: { ...WIDE, chair: 'realChair8Bubble', riddenChair: 'riddenRealChair8Bubble' },
  },
  gondola: {
    1: { chair: 'realGondolaSmall', riddenChair: 'riddenRealGondolaSmall' },
    2: { chair: 'realGondolaBig', riddenChair: 'riddenRealGondolaBig' },
    3: { chair: 'realGondolaLarge', riddenChair: 'riddenRealGondolaLarge' },
    4: WIDE,
  },
  funicular: { 1: { chair: 'realTrain', riddenChair: 'realTrain' } },
  carpet: { 1: { pylon: 'realCarpetGallery' } },
};

/** A kind's models in a world, as its variant has them: only the realistic map has variants. */
export const liftKit = (world: LiftWorld, kind: LiftType, variant = 0): LiftKit => ({
  ...LIFT_KITS[world][kind],
  ...(world === 'realistic' ? REAL_VARIANTS[kind]?.[variant] : undefined),
});

/**
 * A day's lifts, each kind (and variant) with its own models from the world's LIFT_KITS: a chair goes
 * to its `kind`'s and `variant`'s lift, a chairlift when unset. With no lifts at all it is an empty chairlift.
 */
export function createLiftsStage(parts: Record<string, LiftParts>, unit: number, world: LiftWorld, riders = 1): Stage {
  const keys = Object.keys(parts).filter((key) => parts[key]);
  if (keys.length === 0) keys.push('chair');
  const stages = new Map(
    keys.map((key) => {
      const { kind = key as LiftType, variant = 0, pylons, stations, chairs } = parts[key] ?? { pylons: [], stations: [], chairs: 0 };
      return [key, createLiftStage(pylons, stations, chairs, unit, [], riders, liftKit(world, kind, variant))] as const;
    }),
  );
  const all = [...stages.values()];
  return {
    clear() {
      all.forEach((stage) => {
        stage.clear();
      });
    },
    chair(place) {
      (stages.get(partKey(place.kind ?? 'chair', place.variant)) ?? all[0]!).chair(place);
    },
    skier() {},
    layers(root, depthFormat) {
      const layers = all.map((stage) => stage.layers(root, depthFormat));
      return {
        drawFixed: (frame, color, depth) =>
          layers.forEach((l) => {
            l.drawFixed(frame, color, depth);
          }),
        drawTrees: (frame, color, depth) =>
          layers.forEach((l) => {
            l.drawTrees(frame, color, depth);
          }),
        drawMoving: (frame, color, depth) =>
          layers.forEach((l) => {
            l.drawMoving(frame, color, depth);
          }),
      };
    },
  };
}

/** The cartoon stage with its lift replaced by the solid one. */
/** `stage` with marks standing beside what it draws, `unit` world metres per model unit: each mark its own model. */
export function withMarks(stage: Stage, marks: Mark[], unit: number): Stage {
  if (!marks.length) return stage;
  return {
    ...stage,
    layers(root, depthFormat) {
      const layers = stage.layers(root, depthFormat);
      const models = [...new Set(marks.map((m) => m.model))];
      const own = models.map((name) => {
        const of = marks.filter((m) => m.model === name);
        const layer = createMeshLayer(root, model(name), of.length, unit, depthFormat);
        of.forEach(({ at, yaw, pitch, stretch, size, status }) => {
          layer.add({
            at,
            yaw,
            ...(pitch === undefined ? {} : { pitch }),
            ...(stretch === undefined ? {} : { stretch }),
            ...(size === undefined ? {} : { size }),
            ...(status === undefined ? {} : { status }),
          });
        });
        layer.upload();
        return layer;
      });
      return {
        ...layers,
        drawFixed: (frame, color, depth) => {
          layers.drawFixed(frame, color, depth);
          own.forEach((layer) => {
            layer.draw(frame, color, depth);
          });
        },
      };
    },
  };
}

export function withLift(toon: Stage, lift: Stage): Stage {
  return {
    clear() {
      toon.clear();
      lift.clear();
    },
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

/** The solid trees and houses of a world, each PROP_SIZE tall: a tree with snow and one without, and a house for each roof. */
export type PropKit = { snowyTree: ModelName; tree: ModelName; houses: ModelName[] };
export const CARTOON_PROPS: PropKit = { snowyTree: 'snowyPine', tree: 'pine', houses: ['house', 'houseOrange', 'houseBrown'] };
/** The fantasy world's: firs for pines, a cottage for each house, its thatch for the roof's color: fresh, mossy, weathered. */
export const FANTASY_PROPS: PropKit = { snowyTree: 'snowyFir', tree: 'fir', houses: ['cottage', 'cottageMoss', 'cottageDark'] };
/** The realistic map's: spruces for pines (the houses are the cartoon ones for now). */
export const REALISTIC_PROPS: PropKit = { snowyTree: 'snowySpruce', tree: 'spruce', houses: CARTOON_PROPS.houses };

/**
 * Trees and houses as solid models, in place of the flat ones (createToonStage in sprites.ts): the
 * same `pines`, bare on a ride, snowy otherwise. `unit` gives world metres per figure unit: the
 * flat ones keep their size in pixels, so the caller works out what matches them in the wide view.
 */
export function createSolidPropStage(pines: Pine[], unit: () => number, ride = false, kit: PropKit = CARTOON_PROPS): Stage {
  // Each turned its own way, the same on every load.
  const turn = ([x, , z]: Vec3) => ((Math.sin(x * 12.9898 + z * 78.233) * 43758.5453) % 1) * Math.PI * 2;
  const trees = pines.filter((p) => !p.house),
    built = pines.filter((p) => p.house);
  const roofOf = (shade = 0) => (shade < 0.4 ? 0 : shade < 0.75 ? 1 : 2);
  return {
    clear() {},
    chair() {},
    skier() {},
    layers(root, depthFormat) {
      const treeLayer = createMeshLayer(root, model(ride ? kit.tree : kit.snowyTree), trees.length, unit, depthFormat);
      trees.forEach(({ foot, size }) => {
        treeLayer.add({ at: foot, yaw: turn(foot), size: size / PROP_SIZE });
      });
      const houseLayers = kit.houses.map((name, roof) => {
        const mine = built.filter((p) => roofOf(p.shade) === roof);
        const layer = createMeshLayer(root, model(name), mine.length, unit, depthFormat);
        mine.forEach(({ foot, size, yaw }) => {
          layer.add({ at: foot, yaw: yaw ?? turn(foot), size: size / PROP_SIZE });
        });
        return layer;
      });
      const layers = [treeLayer, ...houseLayers];
      layers.forEach((layer) => {
        layer.upload();
      });
      return {
        drawFixed: () => {},
        drawTrees: (frame, color, depth) =>
          layers.forEach((layer) => {
            layer.draw(frame, color, depth);
          }),
        drawMoving: () => {},
      };
    },
  };
}
