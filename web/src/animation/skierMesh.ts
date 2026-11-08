// The skier: rigid parts on a small skeleton (rig.ts), posed from crouch, lean, the upper body's
// own direction and the slope. `fantasySkier` is the same skier, part for part, dressed for the
// fantasy world (DRESS in parts.ts): a hood, wooden skis and staffs, leather and wool.

import { buildParts } from './liftModel.ts';
import { LOOK } from './look.ts';
import { DRESS, type Dress } from './parts.ts';
import {
  about,
  along,
  type Figure,
  type FigurePose,
  FOREARM,
  head,
  heightOf,
  hips,
  type M4,
  move,
  mul,
  pitchBy,
  rollBy,
  SHIN,
  sides,
  THIGH,
  TORSO,
  torso,
  UPPER_ARM,
  type V3,
  withFigures,
  yawBy,
} from './rig.ts';
import type { Stage, Vec3 } from './stage.ts';

const { poleLength: POLE } = LOOK.skierMesh;
const FEET_APART = 1.7; // each leg from the middle
const ANKLE = 1.6; // above the snow
const SHOULDER: V3 = [2.7, 5, 0]; // on the torso, from the hip
const ELBOW: V3 = [0.9, -UPPER_ARM, 0]; // from the shoulder, so the hands stand out to the sides
const HAND: V3 = [0.9, -FOREARM, 0]; // from the elbow
const POLE_SPLAY = 0.15; // the poles lean out, so seen from the front they are not stilts
const MAX_TURN = 1; // the upper body turns at most this far from the skis
const LEAN = 0.4,
  LEAN_UPPER = 0.25; // radians per unit of lean: the whole skier, then the upper body back

// Bones, each a rigid part. L/R pairs are the left (-x) and right (+x) side.
const B = {
  skiL: 0,
  skiR: 1,
  shinL: 2,
  shinR: 3,
  thighL: 4,
  thighR: 5,
  torso: 6,
  head: 7,
  upperArmL: 8,
  upperArmR: 9,
  forearmL: 10,
  forearmR: 11,
  poleL: 12,
  poleR: 13,
};
const BONES = 14;

type Part = Parameters<typeof buildParts>[0][number];

const meshFor = (dress: Dress) => {
  const c = DRESS[dress];
  return buildParts([
    ...sides.flatMap(([s, k]): Part[] => [
      // Skis and boots, from the snow under the ankle.
      {
        bone: B[`ski${k}`],
        draw: ({ box, rod }) => {
          box([-0.65, 0, -8.5], [0.65, 0.6, 9.5], c.ski, 0.25);
          rod([0, 0.3, 9.4], [0, 1.7, 11.2], 0.55, c.ski, 0.3, 6);
          box([-1.3, 0.6, -2], [1.3, 3, 2.3], c.boot, 0.9);
        },
      },
      {
        bone: B[`shin${k}`],
        draw: ({ rod, ball }) => {
          rod([0, 0, 0], [0, SHIN, 0], 1.3, c.leg, 1.4);
          ball([0, SHIN, 0], 1.4, c.leg);
        },
      },
      {
        bone: B[`thigh${k}`],
        draw: ({ rod, ball }) => {
          rod([0, 0, 0], [0, THIGH, 0], 1.4, c.leg, 1.6);
          ball([0, THIGH, 0], 1.6, c.leg);
        },
      },
      {
        bone: B[`upperArm${k}`],
        tint: true,
        draw: ({ rod, ball }) => {
          ball([0, 0, 0], 1.15, 'torso');
          rod([0, 0, 0], [s * ELBOW[0], ELBOW[1], 0], 1.05, 'torso', 1);
          ball([s * ELBOW[0], ELBOW[1], 0], 1, 'torso');
        },
      },
      { bone: B[`forearm${k}`], tint: true, draw: ({ rod }) => rod([0, 0, 0], [s * HAND[0], HAND[1] + 0.3, 0], 1, 'torso', 0.95) },
      { bone: B[`forearm${k}`], draw: ({ ball }) => ball([s * HAND[0], HAND[1], 0], 1.15, c.glove) },
      {
        bone: B[`pole${k}`],
        draw: ({ rod }) => {
          rod([0, 1.2, 0], [0, -POLE, 0], 0.42, c.pole);
          rod([0, -POLE + 1.3, 0], [0, -POLE + 1.6, 0], 1, c.basket, 1, 8);
        },
      },
    ]),
    { bone: B.torso, draw: (s) => hips(s, c.leg) },
    { bone: B.torso, tint: true, draw: torso },
    { bone: B.head, draw: head(dress === 'fantasy' ? 'hood' : 'helmet') },
  ]);
};

/**
 * The skis lie on the slope and the body stands halfway between it and upright, so steep runs
 * don't look like a dive. In a turn the whole skier leans in and the upper body comes back part way.
 */
function pose({ crouch: c, lean, turn, slope }: FigurePose, out: Float32Array, at: number) {
  const ski = -slope;
  const tip = ski * 0.5;
  const shinA = 0.3 + 0.4 * c + tip;
  const thighA = -(0.35 + 0.65 * c) + tip;
  const torsoA = 0.3 + 0.5 * c + tip;
  const headA = 0.1 + 0.15 * c + ski * 0.25;
  const upperArmA = torsoA - 0.85 - 0.2 * c;
  const forearmA = torsoA - 1.6 - 0.1 * c;

  const bones: M4[] = new Array(BONES);
  let hip: V3 = [0, 0, 0];
  for (const [s, k] of sides) {
    const ankle = along([s * FEET_APART, 0, 0], ski, [0, ANKLE, 0]);
    const knee = along(ankle, shinA, [0, SHIN, 0]);
    const top = along(knee, thighA, [0, THIGH, 0]);
    hip = [0, top[1], top[2]];
    bones[B[`ski${k}`]] = mul(pitchBy(ski), move([s * FEET_APART, 0, 0]));
    bones[B[`shin${k}`]] = mul(move(ankle), pitchBy(shinA));
    bones[B[`thigh${k}`]] = mul(move(knee), pitchBy(thighA));
  }
  const upper = about(hip, mul(rollBy(-lean * LEAN_UPPER), yawBy(Math.max(-MAX_TURN, Math.min(MAX_TURN, turn)))));
  const neck = along(hip, torsoA, [0, TORSO, 0]);
  bones[B.torso] = mul(upper, mul(move(hip), pitchBy(torsoA)));
  bones[B.head] = mul(upper, mul(move(neck), pitchBy(headA)));
  for (const [s, k] of sides) {
    const shoulder = along(hip, torsoA, [s * SHOULDER[0], SHOULDER[1], SHOULDER[2]]);
    const elbow = along(shoulder, upperArmA, [s * ELBOW[0], ELBOW[1], 0]);
    const hand = along(elbow, forearmA, [s * HAND[0], HAND[1], 0]);
    // The pole leans back until its tip reaches the snow behind, which is higher going downhill.
    let lo = 0,
      hi = 1.45;
    for (let i = 0; i < 20; i++) {
      const a = (lo + hi) / 2;
      const tipAt = along(hand, a, [0, -POLE, 0]);
      if (tipAt[1] < -tipAt[2] * Math.tan(ski)) lo = a;
      else hi = a;
    }
    bones[B[`upperArm${k}`]] = mul(upper, mul(move(shoulder), pitchBy(upperArmA)));
    bones[B[`forearm${k}`]] = mul(upper, mul(move(elbow), pitchBy(forearmA)));
    bones[B[`pole${k}`]] = mul(upper, mul(move(hand), mul(pitchBy(hi), rollBy(-s * POLE_SPLAY))));
  }
  const roll = rollBy(lean * LEAN);
  bones.forEach((bone, i) => {
    out.set(mul(roll, bone), at + i * 16);
  });
}

export const skier: Figure = { mesh: meshFor('modern'), bones: BONES, pose, height: 0 };
skier.height = heightOf(skier, B.head);
export const fantasySkier: Figure = { ...skier, mesh: meshFor('fantasy') };

/** The skier's height at a middling crouch, in scaled model units. */
export const HEIGHT = skier.height;

/** `stage` with its skiers drawn as solid figures. */
export const withMeshSkiers = (stage: Stage, capacity: number, unit: number, jackets?: Vec3[]) =>
  withFigures(stage, skier, capacity, unit, jackets);
