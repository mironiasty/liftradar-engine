// The solid models (the lifts, trees and houses, the fantasy countryside, the figures and how
// they are posed), as the Rust core builds them (core/trailrider-core/src/models), run as
// WebAssembly. Coordinates are model units: one is a pixel of the wide view, like every cartoon
// size, with x to the model's right, y up, z forward. meshes.ts draws the models, rig.ts the
// figures; shared/fixtures/models holds what each is made of.

import * as core from '../core/wasm/core.js';
import { rgb } from './common.ts';
import type { Figure } from './rig.ts';
import type { Vec3 } from './stage.ts';

export const MESH_FLOATS = 16; // per vertex: position + stretch, normal + bone, palette index + 0 + 0 + tint, outline direction

export type Mesh = { data: Float32Array; count: number }; // `count` vertices, three per triangle

/** Every model the core builds, by name. */
export type ModelName =
  | 'chair'
  | 'riddenChair'
  | 'gondola'
  | 'riddenGondola'
  | 'tBar'
  | 'riddenTBar'
  | 'pylon'
  | 'gondolaPylon'
  | 'tBarPylon'
  | 'station'
  | 'middleStation'
  | 'pine'
  | 'snowyPine'
  | 'house'
  | 'houseOrange'
  | 'houseBrown'
  | 'ropeChair'
  | 'riddenRopeChair'
  | 'ropeCabin'
  | 'riddenRopeCabin'
  | 'ropeTBar'
  | 'riddenRopeTBar'
  | 'ropeTower'
  | 'stonePier'
  | 'ropePost'
  | 'ropeStation'
  | 'ropeMiddleStation'
  | 'fir'
  | 'snowyFir'
  | 'cottage'
  | 'cottageMoss'
  | 'cottageDark'
  | 'watchtower'
  | 'keep'
  | 'windmill'
  | 'windmillSails'
  | 'well'
  | 'shrine'
  | 'oak'
  | 'birch'
  | 'deadTree'
  | 'standingStones'
  | 'spruce'
  | 'snowySpruce'
  | 'realChair'
  | 'riddenRealChair'
  | 'realGondola'
  | 'riddenRealGondola'
  | 'realTBar'
  | 'riddenRealTBar'
  | 'realPylon'
  | 'realGondolaPylon'
  | 'realTBarPylon'
  | 'realStation'
  | 'realMiddleStation'
  | 'realPlatter'
  | 'riddenRealPlatter'
  | 'realJBar'
  | 'riddenRealJBar'
  | 'realRopePost'
  | 'realRopeStation'
  | 'realRopeMiddleStation'
  | 'riddenRealRopeTow'
  | 'realCarpet'
  | 'realCarpetStation'
  | 'realCarpetMiddleStation'
  | 'riddenRealCarpet'
  | 'realChair2'
  | 'riddenRealChair2'
  | 'realChair3'
  | 'riddenRealChair3'
  | 'realChair4'
  | 'riddenRealChair4'
  | 'realChair6'
  | 'riddenRealChair6'
  | 'realChair6Bubble'
  | 'riddenRealChair6Bubble'
  | 'realChair8'
  | 'riddenRealChair8'
  | 'realChair8Bubble'
  | 'riddenRealChair8Bubble'
  | 'realGondolaSmall'
  | 'riddenRealGondolaSmall'
  | 'realGondolaBig'
  | 'riddenRealGondolaBig'
  | 'realGondolaLarge'
  | 'riddenRealGondolaLarge'
  | 'realPylonWide'
  | 'realStationWide'
  | 'realMiddleStationWide'
  | 'realTramCabin'
  | 'realTramTower'
  | 'realTramStation'
  | 'realFunicularCar'
  | 'realTrain'
  | 'realTrack'
  | 'realRailStation'
  | 'realCarpetRib'
  | 'realCarpetGallery'
  | 'realLiftExit'
  | 'realTunnelPortal'
  | 'statusBall';

/** How tall a tree or house is in its own units; an instance's size scales it. */
export const PROP_SIZE = core.propSize();

/** The models' colors, from shared/look.json: a vertex holds its color's index here. */
const PALETTE = (JSON.parse(core.modelPalette()) as [string, string][]).map(([, hex]) => rgb(hex));

/** A mesh's vertices as the GPU draws them: each palette index replaced by its color. */
export function painted({ data }: Mesh): Float32Array {
  const out = data.slice();
  for (let at = 0; at < out.length; at += MESH_FLOATS) out.set(PALETTE[out[at + 8]!]!, at + 8);
  return out;
}

const asMesh = (data: Float32Array): Mesh => ({ data, count: data.length / MESH_FLOATS });

const built = new Map<ModelName, Mesh>();
/** A model by name, built once. */
export function model(name: ModelName): Mesh {
  const kept = built.get(name);
  if (kept) return kept;
  const mesh = asMesh(core.modelMesh(name));
  built.set(name, mesh);
  return mesh;
}

/** A lift's cable through the points, round in a closed loop: steel, or the fantasy world's rope. */
export const cableLoop = (points: Vec3[], rope = false): Mesh => asMesh(core.cableMesh(Float64Array.from(points.flat()), rope));

/** A posable figure, as the core builds and poses it. */
function figure(name: string): Figure {
  const handle = new core.FigureModel(name);
  const bones = handle.bones;
  return {
    mesh: asMesh(handle.mesh),
    bones,
    height: handle.height,
    pose: ({ crouch, lean, turn, slope, phase }, out, at) => {
      handle.pose(crouch, lean, turn, slope, phase, out.subarray(at, at + bones * 16));
    },
  };
}

// The figures, after the trailrider app's icons, all the same person: the skier; the snowboarder,
// sideways on a board; a road cyclist bent low over the bars and a mountain biker sitting upright
// in a full-face helmet, pedalling with `phase`; and the runner, striding with it.
export const skier = figure('skier');
export const snowboarder = figure('snowboarder');
export const cyclist = figure('cyclist');
export const mountainBiker = figure('mountainBiker');
export const runner = figure('runner');

/**
 * Each figure's fantasy counterpart, part for part: the scene draws the one on the right in the
 * fantasy world. The skier, snowboarder and runner hooded, on wood and in leather; the cyclists a
 * hooded rider on a horse, and on a sturdier pony for the mountain biker.
 */
export const FANTASY_FIGURE = new Map<Figure, Figure>([
  [skier, figure('fantasySkier')],
  [snowboarder, figure('fantasySnowboarder')],
  [runner, figure('fantasyRunner')],
  [cyclist, figure('horseRider')],
  [mountainBiker, figure('ponyRider')],
]);

/**
 * The realistic map's skier and snowboarder (ski days only): the same skeletons and poses, with a
 * grown-up's proportions, a white helmet and goggles, dark ski trousers.
 */
export const REAL_FIGURE = new Map<Figure, Figure>([
  [skier, figure('realSkier')],
  [snowboarder, figure('realSnowboarder')],
]);
