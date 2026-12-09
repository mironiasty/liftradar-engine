// The solid models, as the core builds them (core/trailrider-core/src/models, through models.ts):
// every lift, tree, house and figure's vertices, the palette their colors index, and each figure's
// bones in a few poses. Kept in shared/fixtures/models, which the TypeScript the core replaced
// wrote first; `npm run fixtures` writes it again, and shared/fixtures/README.md describes the files.

import { join } from 'node:path';
import { describe, it } from 'vitest';
import { bytes, json, keep, SHARED } from '../core/fixtureFiles';
import * as core from '../core/wasm/core.js';
import { cableLoop, type Mesh, type ModelName, model } from './models.ts';
import type { FigurePose } from './rig.ts';
import type { Vec3 } from './stage.ts';

const OUT = join(SHARED, 'fixtures/models');

/** A closed loop for the cables: up one side, round, down the other, with a dip. */
const LOOP: Vec3[] = [
  [-8, 0, 0],
  [-8, 30, 200],
  [-8, 55, 420],
  [8, 55, 420],
  [8, 26, 210],
  [8, 0, 0],
];

const NAMES: ModelName[] = [
  'chair',
  'riddenChair',
  'gondola',
  'riddenGondola',
  'tBar',
  'riddenTBar',
  'pylon',
  'gondolaPylon',
  'tBarPylon',
  'station',
  'middleStation',
  'pine',
  'snowyPine',
  'house',
  'houseOrange',
  'houseBrown',
  'ropeChair',
  'riddenRopeChair',
  'ropeCabin',
  'riddenRopeCabin',
  'ropeTBar',
  'riddenRopeTBar',
  'ropeTower',
  'stonePier',
  'ropePost',
  'ropeStation',
  'ropeMiddleStation',
  'fir',
  'snowyFir',
  'cottage',
  'cottageMoss',
  'cottageDark',
  'watchtower',
  'keep',
  'windmill',
  'windmillSails',
  'well',
  'shrine',
  'oak',
  'birch',
  'deadTree',
  'standingStones',
  'spruce',
  'snowySpruce',
  'realChair',
  'riddenRealChair',
  'realGondola',
  'riddenRealGondola',
  'realTBar',
  'riddenRealTBar',
  'realPylon',
  'realGondolaPylon',
  'realTBarPylon',
  'realStation',
  'realMiddleStation',
  'realPlatter',
  'riddenRealPlatter',
  'realJBar',
  'riddenRealJBar',
  'realRopePost',
  'realRopeStation',
  'realRopeMiddleStation',
  'riddenRealRopeTow',
  'realCarpet',
  'realCarpetStation',
  'realCarpetMiddleStation',
  'riddenRealCarpet',
  'realChair2',
  'riddenRealChair2',
  'realChair3',
  'riddenRealChair3',
  'realChair4',
  'riddenRealChair4',
  'realChair6',
  'riddenRealChair6',
  'realChair6Bubble',
  'riddenRealChair6Bubble',
  'realChair8',
  'riddenRealChair8',
  'realChair8Bubble',
  'riddenRealChair8Bubble',
  'realGondolaSmall',
  'riddenRealGondolaSmall',
  'realGondolaBig',
  'riddenRealGondolaBig',
  'realGondolaLarge',
  'riddenRealGondolaLarge',
  'realPylonWide',
  'realStationWide',
  'realMiddleStationWide',
  'realTramCabin',
  'realTramTower',
  'realTramStation',
  'realFunicularCar',
  'realTrain',
  'realTrack',
  'realRailStation',
  'realCarpetRib',
  'realCarpetGallery',
  'realLiftExit',
  'realTunnelPortal',
  'statusBall',
];

const FIGURES = [
  'skier',
  'fantasySkier',
  'snowboarder',
  'fantasySnowboarder',
  'cyclist',
  'mountainBiker',
  'runner',
  'fantasyRunner',
  'horseRider',
  'ponyRider',
  'realSkier',
  'realSnowboarder',
];

/** Upright and still, middling, then crouched, leaning, turned (past the most a body turns), on slopes, mid-stride. */
const POSES: FigurePose[] = [
  { crouch: 0, lean: 0, turn: 0, slope: 0, phase: 0 },
  { crouch: 0.5, lean: 0, turn: 0, slope: 0, phase: 0 },
  { crouch: 1, lean: 0.8, turn: 0.4, slope: -0.45, phase: 1.3 },
  { crouch: 0.3, lean: -1.2, turn: -1.5, slope: 0.15, phase: 2.9 },
  { crouch: 0.8, lean: 0.3, turn: 2, slope: -0.8, phase: 4.4 },
  { crouch: 0.6, lean: -0.4, turn: -0.3, slope: -0.2, phase: 5.9 },
];

describe('model fixtures', () => {
  it('keeps the palette', () => {
    keep(OUT, 'palette.json', json(JSON.parse(core.modelPalette())));
  });

  it('keeps every mesh', () => {
    const meshes: [string, Mesh][] = [
      ...NAMES.map((name): [string, Mesh] => [name, model(name)]),
      ['cable', cableLoop(LOOP)],
      ['rope', cableLoop(LOOP, true)],
    ];
    const counts: Record<string, number> = {};
    for (const [name, mesh] of meshes) {
      counts[name] = mesh.count;
      keep(join(OUT, 'meshes'), `${name}.f32`, bytes(mesh.data));
    }
    keep(OUT, 'meshes.json', json({ loop: LOOP, counts }));
  });

  it('keeps every figure, and its bones in each pose', () => {
    const figures: Record<string, { bones: number; height: number; count: number }> = {};
    for (const name of FIGURES) {
      const figure = new core.FigureModel(name);
      const mesh = figure.mesh;
      figures[name] = { bones: figure.bones, height: figure.height, count: mesh.length / 16 };
      keep(join(OUT, 'figures'), `${name}.f32`, bytes(mesh));
      const size = figure.bones * 16;
      const bones = new Float32Array(POSES.length * size);
      POSES.forEach(({ crouch, lean, turn, slope, phase }, i) => {
        figure.pose(crouch, lean, turn, slope, phase, bones.subarray(i * size, (i + 1) * size));
      });
      figure.free();
      keep(join(OUT, 'figures'), `${name}.poses.f32`, bytes(bones));
    }
    keep(OUT, 'figures.json', json({ poses: POSES, figures }));
  });
});
