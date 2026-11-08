// The runner, after the trailrider icon: the skier's face with dark hair under a pink headband and
// slim glasses, a short-sleeved shirt, shorts with bare legs, rust shoes. Legs and arms swing with
// `phase`, a longer stride the faster they go (`crouch`), and the lowest foot always stands on the
// ground, which gives the bounce. The shoulders swing against the hips. `fantasyRunner` is the
// same runner, part for part, dressed for the fantasy world: a hood, a tunic with sleeves to the
// elbow, trousers and boots.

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
  limb,
  type M4,
  mul,
  rollBy,
  SHIN,
  sides,
  THIGH,
  TORSO,
  times,
  torso,
  UPPER_ARM,
  type V3,
  yawBy,
} from './rig.ts';

const SOLE = 1.1; // the ankle above the bottom of the shoe
const HIP_APART = 1.5;
const MAX_TURN = 0.6;
const LEAN = 0.3; // radians per unit of lean

const B = { thighL: 0, thighR: 1, shinL: 2, shinR: 3, torso: 4, head: 5, upperArmL: 6, upperArmR: 7, forearmL: 8, forearmR: 9 };
const BONES = 10;

type Part = Parameters<typeof buildParts>[0][number];

const meshFor = (dress: Dress) => {
  const c = DRESS[dress];
  const fantasy = dress === 'fantasy';
  return buildParts([
    ...sides.flatMap(([, k]): Part[] => [
      { bone: B[`thigh${k}`], draw: limb(THIGH, 1.55, 1.3, c.leg) },
      {
        bone: B[`shin${k}`],
        draw: (s) => {
          limb(SHIN, 1.15, 1, c.shin)(s);
          s.box([-1.1, SHIN - 0.4, -1.3], [1.1, SHIN + 1, 2.6], c.shoe, 0.7);
        },
      },
      {
        bone: B[`upperArm${k}`],
        tint: true,
        draw: (s) => {
          s.ball([0, 0, 0], 1.15, 'torso');
          limb(UPPER_ARM * 0.55, 1.1, 1, 'torso')(s);
        },
      },
      // The bare upper arm below the sleeve; in the fantasy world the sleeve goes down to the elbow.
      { bone: B[`upperArm${k}`], tint: fantasy, draw: limb(UPPER_ARM, 0.85, 0.85, fantasy ? 'torso' : 'skin') },
      {
        bone: B[`forearm${k}`],
        draw: ({ rod, ball }) => {
          rod([0, 0, 0], [0, FOREARM - 0.3, 0], 0.85, 'skin', 0.8);
          ball([0, FOREARM, 0], 0.95, 'skin');
        },
      },
    ]),
    { bone: B.torso, draw: (s) => hips(s, c.leg) },
    { bone: B.torso, tint: true, draw: torso },
    { bone: B.head, draw: head(fantasy ? 'hood' : 'band') },
  ]);
};

function pose({ crouch: c, lean, turn, phase }: FigurePose, out: Float32Array, at: number) {
  const stride = 0.45 + 0.35 * c;
  const legs = sides.map(([s, k]) => {
    const p = phase + (s < 0 ? 0 : Math.PI);
    const thigh = stride * Math.sin(p); // forward of straight down
    const fold = 0.2 + (1 + 0.5 * c) * Math.max(0, Math.cos(p)); // the knee folds most as the leg swings through
    const hipSide: V3 = [s * HIP_APART, 0, 0];
    const knee = add(hipSide, times([0, -Math.cos(thigh), Math.sin(thigh)], THIGH));
    const ankle = add(knee, times([0, -Math.cos(thigh - fold), Math.sin(thigh - fold)], SHIN));
    return { k, hipSide, knee, ankle };
  });
  // Stand the lowest foot on the ground.
  const lift: V3 = [0, SOLE - Math.min(...legs.map((l) => l.ankle[1])), 0];
  const bones: M4[] = new Array(BONES);
  for (const { k, hipSide, knee, ankle } of legs) {
    bones[B[`thigh${k}`]] = aim(add(hipSide, lift), add(knee, lift), [0, 0, 1]);
    bones[B[`shin${k}`]] = aim(add(knee, lift), add(ankle, lift), [0, 0, 1]);
  }
  const hip = lift;
  const forward = 0.12 + 0.15 * c;
  const neck = add(hip, times([0, Math.cos(forward), Math.sin(forward)], TORSO));
  const upper = about(hip, yawBy(-0.15 * Math.sin(phase) + Math.max(-MAX_TURN, Math.min(MAX_TURN, turn)) * 0.5));
  const torsoM = aim(hip, neck, [0, -Math.sin(forward), Math.cos(forward)]);
  bones[B.torso] = mul(upper, torsoM);
  bones[B.head] = mul(upper, aim(neck, add(neck, [0, 1, 0.05]), [0, 0, 1]));
  for (const [s, k] of sides) {
    // Each arm swings against the leg on its side, the elbow bent about square.
    const q = phase + (s < 0 ? Math.PI : 0);
    const swing = 0.1 + 0.9 * stride * Math.sin(q);
    const shoulder = apply(torsoM, [s * 2.7, 5, 0]);
    const elbow = add(shoulder, times([s * 0.2, -Math.cos(swing), Math.sin(swing)], UPPER_ARM));
    const hand = add(elbow, times([-s * 0.25, -Math.cos(swing + 1.45), Math.sin(swing + 1.45)], FOREARM));
    bones[B[`upperArm${k}`]] = mul(upper, aim(shoulder, elbow, [0, 0, 1]));
    bones[B[`forearm${k}`]] = mul(upper, aim(elbow, hand, [0, 0, 1]));
  }
  const roll = rollBy(lean * LEAN);
  bones.forEach((bone, i) => {
    out.set(mul(roll, bone), at + i * 16);
  });
}

export const runner: Figure = { mesh: meshFor('modern'), bones: BONES, pose, height: 0 };
runner.height = heightOf(runner, B.head);
export const fantasyRunner: Figure = { ...runner, mesh: meshFor('fantasy') };
