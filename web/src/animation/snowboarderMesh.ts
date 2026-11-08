// The snowboarder, after the trailrider icon: the skier's face and outfit, standing sideways on a
// rust board, knees bent, arms out for balance, looking toward the nose. Posed from the same
// values as the skier: crouch (deeper at speed), lean (onto the toe or heel edge in a turn), the
// upper body's own direction, and the slope. The board runs along z, the rider faces +x (the toe
// edge), left foot forward.

import { buildParts } from './liftModel.ts';
import { DRESS, type Dress } from './parts.ts';
import {
  about,
  add,
  aim,
  apply,
  type Figure,
  type FigurePose,
  FOREARM,
  head,
  heightOf,
  hips,
  joint,
  limb,
  type M4,
  mul,
  pitchBy,
  rollBy,
  SHIN,
  sides,
  THIGH,
  TORSO,
  times,
  torso,
  UPPER_ARM,
  unit,
  type V3,
  yawBy,
} from './rig.ts';

const STANCE = 2.8; // each foot from the middle of the board
const ANKLE = 2; // above the snow
const HIP_APART = 1.6; // each leg from the middle of the hips
const SHOULDER: V3 = [2.7, 5, 0]; // on the torso, from the hip
const OPEN = 0.35; // the shoulders open this far toward the nose
const MAX_TURN = 0.6;
const LEAN = 0.4,
  LEAN_UPPER = 0.2; // radians per unit of lean: the whole rider, then the upper body back

const B = { board: 0, shinL: 1, shinR: 2, thighL: 3, thighR: 4, torso: 5, head: 6, upperArmL: 7, upperArmR: 8, forearmL: 9, forearmR: 10 };
const BONES = 11;

type Part = Parameters<typeof buildParts>[0][number];

const meshFor = (dress: Dress) => {
  const c = DRESS[dress];
  return buildParts([
    // A twin-tip board, both ends turned up, with a boot in its binding at each foot.
    {
      bone: B.board,
      draw: ({ box }) => {
        box([-1.8, 0, -7.6], [1.8, 0.6, 7.6], c.board, 0.3);
        box([-1.8, 0.1, 7.1], [1.8, 0.6, 10], c.board, 0.3, 0.35);
        box([-1.8, 0.1, -10], [1.8, 0.6, -7.1], c.board, 0.3, -0.35);
        for (const z of [-STANCE, STANCE]) box([-2, 0.6, z - 1.25], [2.1, 2.9, z + 1.25], c.boot, 0.9);
      },
    },
    ...sides.flatMap(([, k]): Part[] => [
      { bone: B[`thigh${k}`], draw: limb(THIGH, 1.6, 1.4, c.leg) },
      { bone: B[`shin${k}`], draw: limb(SHIN, 1.4, 1.3, c.leg) },
      {
        bone: B[`upperArm${k}`],
        tint: true,
        draw: (s) => {
          s.ball([0, 0, 0], 1.15, 'torso');
          limb(UPPER_ARM, 1.05, 1, 'torso')(s);
        },
      },
      { bone: B[`forearm${k}`], tint: true, draw: ({ rod }) => rod([0, 0, 0], [0, FOREARM - 0.3, 0], 1, 'torso', 0.95) },
      { bone: B[`forearm${k}`], draw: ({ ball }) => ball([0, FOREARM, 0], 1.15, c.glove) },
    ]),
    { bone: B.torso, draw: (s) => hips(s, c.leg) },
    { bone: B.torso, tint: true, draw: torso },
    { bone: B.head, draw: head(dress === 'fantasy' ? 'hood' : 'helmet') },
  ]);
};

/**
 * The board lies on the slope and the rider stands upright over it, sitting back toward the heel
 * edge as they crouch. In a turn the whole rider tips onto an edge and the upper body comes back
 * part way. The torso's +x is the board's tail, so the left side (-1) is the front foot.
 */
function pose({ crouch: c, lean, turn, slope }: FigurePose, out: Float32Array, at: number) {
  const boardM = pitchBy(-slope);
  const ankles = { L: apply(boardM, [0, ANKLE, STANCE]), R: apply(boardM, [0, ANKLE, -STANCE]) };
  const mid = times(add(ankles.L, ankles.R), 0.5);
  const hip: V3 = [-0.4 - 0.9 * c, mid[1] + (THIGH + SHIN) * (0.86 - 0.24 * c), mid[2]];

  const bones: M4[] = new Array(BONES);
  bones[B.board] = boardM;
  for (const [s, k] of sides) {
    const hipSide = add(hip, [0, 0, -s * HIP_APART]);
    const knee = joint(hipSide, ankles[k], THIGH, SHIN, [1, 0, -s * 0.35]);
    bones[B[`thigh${k}`]] = aim(hipSide, knee, [1, 0, 0]);
    bones[B[`shin${k}`]] = aim(knee, ankles[k], [1, 0, 0]);
  }

  const lean0 = 0.15 + 0.3 * c;
  const neck = add(hip, times([Math.sin(lean0), Math.cos(lean0), 0], TORSO));
  const torsoM = aim(hip, neck, [1, 0, 0]);
  const upper = about(hip, mul(rollBy(-lean * LEAN_UPPER), yawBy(-OPEN + Math.max(-MAX_TURN, Math.min(MAX_TURN, turn)) * 0.5)));
  bones[B.torso] = mul(upper, torsoM);
  // The head turns further, to look down the board.
  bones[B.head] = mul(upper, aim(neck, add(neck, [0.2, 1, 0.1]), unit([0.9, -0.1, 1])));
  const across: V3 = [torsoM[0], torsoM[1], torsoM[2]],
    up: V3 = [torsoM[4], torsoM[5], torsoM[6]],
    chest: V3 = [torsoM[8], torsoM[9], torsoM[10]];
  for (const [s, k] of sides) {
    // Arms out to the sides for balance, the front one a little higher, elbows bent forward.
    const shoulder = apply(torsoM, [s * SHOULDER[0], SHOULDER[1], SHOULDER[2]]);
    const drop = s < 0 ? 0.45 : 0.7;
    const elbow = add(shoulder, times(unit(add(add(times(across, s * 0.75), times(up, -drop)), times(chest, 0.25))), UPPER_ARM));
    const hand = add(elbow, times(unit(add(add(times(across, s * 0.6), times(up, -0.15)), times(chest, 0.6))), FOREARM));
    bones[B[`upperArm${k}`]] = mul(upper, aim(shoulder, elbow, chest));
    bones[B[`forearm${k}`]] = mul(upper, aim(elbow, hand, chest));
  }
  const roll = rollBy(lean * LEAN);
  bones.forEach((bone, i) => {
    out.set(mul(roll, bone), at + i * 16);
  });
}

export const snowboarder: Figure = { mesh: meshFor('modern'), bones: BONES, pose, height: 0 };
snowboarder.height = heightOf(snowboarder, B.head);
/** The same snowboarder, part for part, dressed for the fantasy world: a hood, a wooden board. */
export const fantasySnowboarder: Figure = { ...snowboarder, mesh: meshFor('fantasy') };
