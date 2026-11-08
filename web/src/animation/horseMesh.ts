// The fantasy world's riders, in place of the cyclists (cyclistMesh.ts), posed from the same values:
// a hooded rider on a horse, each part of the bike swapped for its counterpart and nothing added.
// The frame is the horse's body, the wheels its legs, the handlebar the reins, the pedals the
// stirrups, the saddle a saddle. `phase` (the pedals' turn) is the horse's stride, a trot, longer
// the faster it goes (`crouch`), its lowest hoof always on the ground, which gives the bob. In a
// turn horse and rider lean in together; on a slope the whole horse tips with the ground.
//   horseRider: on a bay horse, for the road cyclist.
//   ponyRider: on a sturdier dun pony, shorter in the leg, for the mountain biker.

import { cyclist, mountainBiker } from './cyclistMesh.ts';
import { buildParts, type Color } from './liftModel.ts';
import { DRESS } from './parts.ts';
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
  move,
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
  type V3,
} from './rig.ts';
import { fantasyRunner, runner } from './runnerMesh.ts';
import { fantasySkier, skier } from './skierMesh.ts';
import { fantasySnowboarder, snowboarder } from './snowboarderMesh.ts';

const LEAN = 0.5; // radians per unit of lean, as the cyclists
const B = {
  body: 0,
  neck: 1,
  tail: 2,
  upperFL: 3,
  upperFR: 4,
  upperHL: 5,
  upperHR: 6,
  lowerFL: 7,
  lowerFR: 8,
  lowerHL: 9,
  lowerHR: 10,
  thighL: 11,
  thighR: 12,
  shinL: 13,
  shinR: 14,
  torso: 15,
  head: 16,
  upperArmL: 17,
  upperArmR: 18,
  forearmL: 19,
  forearmR: 20,
};
const BONES = 21;
const LEGS = [
  ['F', -1, 'L'],
  ['F', 1, 'R'],
  ['H', -1, 'L'],
  ['H', 1, 'R'],
] as const;

type Kind = {
  coat: Color;
  leg: number; // each of the leg's two pieces, so the withers stand at about 2 × leg + 2
  girth: number; // the barrel's radius
  length: number; // from the rump to the chest
};
const HORSE: Kind = { coat: 'horse', leg: 6.2, girth: 4.3, length: 19 };
const PONY: Kind = { coat: 'pony', leg: 5.2, girth: 4.6, length: 17 };

type Part = Parameters<typeof buildParts>[0][number];

function makeRider(kind: Kind): Figure {
  const c = DRESS.fantasy;
  const { coat, leg, girth, length } = kind;
  const back = 2 * leg + girth + 0.6; // the top of the barrel
  const barrelY = back - girth; // its middle
  const hipZ = -length / 2 + 2.6,
    shoulderZ = length / 2 - 3; // where the legs meet it
  const legX = girth * 0.48;
  const saddleTop = back + 1;
  const neckAt: V3 = [0, barrelY + girth * 0.55, length / 2 - 1.6];
  // The stirrups hang on either side, the reins come back to the rider's hands from the bit.
  const stirrup = (s: number): V3 => [s * (girth + 0.9), barrelY - girth * 0.45, 1.2];
  const handAt = (s: number): V3 => [s * 1.4, saddleTop + 2.6, 5.8];
  const bitAt = (s: number): V3 => [s * 1.1, neckAt[1] + 2.4, neckAt[2] + 8];

  const mesh = buildParts([
    // The frame: the barrel, chest and rump, saddle, stirrups and reins.
    {
      bone: B.body,
      draw: ({ ball, box, lathe, rod }) => {
        lathe(
          [0, barrelY, -length / 2],
          [0, 0, 1],
          [
            [0, 0],
            [girth * 0.7, 0.4],
            [girth, 3],
            [girth, length - 4],
            [girth * 0.8, length - 1],
            [0, length],
          ],
          coat,
          14,
          true,
        );
        ball([0, barrelY + 0.5, -length / 2 + 2.8], girth * 0.95, coat, Math.PI, 12); // the rump
        ball([0, barrelY + 0.3, length / 2 - 3], girth * 0.9, coat, Math.PI, 12); // the chest
        box([-girth * 0.75, back - 0.4, -3.4], [girth * 0.75, saddleTop, 3], c.boot, 0.6);
        box([-1.6, saddleTop - 0.2, -3.6], [1.6, saddleTop + 1.1, -2.2], c.boot, 0.4); // the cantle
        for (const s of [-1, 1]) {
          rod([s * girth * 0.85, back - 0.6, 0.6], add(stirrup(s), [0, 0.8, 0]), 0.22, 'mane', 0.22, 4);
          box(add(stirrup(s), [-0.9, -0.3, -1]), add(stirrup(s), [0.9, 0.5, 1]), c.boot, 0.2);
          rod(bitAt(s), handAt(s), 0.2, 'saddle', 0.2, 4);
        }
      },
    },
    // The neck and head, nodding with the stride.
    {
      bone: B.neck,
      draw: ({ ball, box, rod }) => {
        rod([0, 0, 0], [0, 5.6, 3.4], girth * 0.55, coat, girth * 0.4, 10);
        rod([0, 5.6, 3.4], [0, 3.6, 8.6], girth * 0.42, coat, girth * 0.3, 10);
        ball([0, 3.4, 8.8], girth * 0.32, coat, Math.PI, 10); // the muzzle
        for (const s of [-1, 1]) {
          rod([s * 0.9, 6.6, 3.2], [s * 1.1, 8.4, 2.8], 0.5, coat, 0.15, 5); // an ear
          ball([s * 1.4, 5.6, 5.2], 0.35, 'eye', Math.PI, 8);
        }
        box([-0.5, 0.4, -1.6], [0.5, 7, 1.2], 'mane', 0.4, -0.55);
      },
    },
    { bone: B.tail, draw: ({ rod }) => rod([0, 0, 0], [0, 7, 0], 0.9, 'mane', 0.45, 6) },
    // The legs, each in two pieces down to a dark hoof.
    ...LEGS.flatMap(([end, , k]): Part[] => [
      { bone: B[`upper${end}${k}`], draw: limb(leg, end === 'H' ? 1.5 : 1.25, 0.9, coat) },
      {
        bone: B[`lower${end}${k}`],
        draw: ({ box, rod }) => {
          rod([0, 0, 0], [0, leg - 0.6, 0], 0.75, coat, 0.7, 7);
          box([-0.95, leg - 0.9, -0.9], [0.95, leg + 0.3, 1.1], 'mane', 0.35);
        },
      },
    ]),
    // The rider: the cyclist's parts, dressed as the fantasy runner.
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
          limb(UPPER_ARM, 1.05, 0.95, 'torso')(s);
        },
      },
      {
        bone: B[`forearm${k}`],
        draw: ({ rod, ball }) => {
          rod([0, 0, 0], [0, FOREARM - 0.3, 0], 0.85, 'skin', 0.8);
          ball([0, FOREARM, 0], 1.05, c.glove);
        },
      },
    ]),
    { bone: B.torso, draw: (s) => hips(s, c.leg) },
    { bone: B.torso, tint: true, draw: torso },
    { bone: B.head, draw: head('hood') },
  ]);

  const pose = ({ crouch: speed, lean, slope, phase }: FigurePose, out: Float32Array, at: number) => {
    const bones: M4[] = new Array(BONES);
    // A trot: diagonal pairs swing together, the front ones folding back at the knee, the hind
    // ones at the hock, most as each leg swings through.
    const stride = 0.32 + 0.3 * speed;
    const legs = LEGS.map(([end, s, k]) => {
      const diagonal = (end === 'F') === s < 0 ? 0 : Math.PI;
      const p = phase + diagonal;
      const swing = stride * Math.sin(p);
      const fold = (end === 'F' ? 1 : -0.7) * (0.15 + (0.8 + 0.4 * speed) * Math.max(0, Math.cos(p)));
      const top: V3 = [s * legX, barrelY - girth * 0.35, end === 'F' ? shoulderZ : hipZ];
      const knee = add(top, times([0, -Math.cos(swing), Math.sin(swing)], leg));
      const hoof = add(knee, times([0, -Math.cos(swing - fold), Math.sin(swing - fold)], leg));
      return { end, k, top, knee, hoof };
    });
    const lift: V3 = [0, 0.3 - Math.min(...legs.map((l) => l.hoof[1])), 0];
    for (const { end, k, top, knee, hoof } of legs) {
      bones[B[`upper${end}${k}`]] = aim(add(top, lift), add(knee, lift), [0, 0, 1]);
      bones[B[`lower${end}${k}`]] = aim(add(knee, lift), add(hoof, lift), [0, 0, 1]);
    }
    bones[B.body] = move(lift);
    bones[B.neck] = mul(move(add(neckAt, lift)), pitchBy(0.05 * Math.sin(2 * phase)));
    bones[B.tail] = mul(move(add([0, barrelY + girth * 0.6, -length / 2 + 0.4], lift)), pitchBy(-Math.PI * 0.86 + 0.1 * Math.sin(phase))); // hanging back

    // The rider sits the trot, feet in the stirrups, hands on the reins, leaning on at speed.
    const hip = add([0, saddleTop + 1.1, -0.8], lift);
    for (const [s, k] of sides) {
      const ankle = add(add(stirrup(s), [0, 1.2, -0.4]), lift);
      const hipSide = add(hip, [s * 1.8, 0, 0]);
      const knee = joint(hipSide, ankle, THIGH, SHIN, [s * 1.2, 0, 1]);
      bones[B[`thigh${k}`]] = aim(hipSide, knee, [0, 0, 1]);
      bones[B[`shin${k}`]] = aim(knee, ankle, [0, 0, 1]);
    }
    const bend = 0.15 + 0.25 * speed;
    const neck = add(hip, times([0, Math.cos(bend), Math.sin(bend)], TORSO));
    const torsoM = aim(hip, neck, [0, -Math.sin(bend), Math.cos(bend)]);
    bones[B.torso] = torsoM;
    bones[B.head] = aim(neck, add(neck, [0, 1, 0.1]), [0, 0, 1]);
    for (const [s, k] of sides) {
      const shoulder = apply(torsoM, [s * 2.7, 5, 0]);
      const hand = add(handAt(s), lift);
      const elbow = joint(shoulder, hand, UPPER_ARM, FOREARM, [s, -0.5, -0.5]);
      bones[B[`upperArm${k}`]] = aim(shoulder, elbow, [0, 0, 1]);
      bones[B[`forearm${k}`]] = aim(elbow, hand, [0, 0, 1]);
    }
    // Horse and rider tip together: onto the slope, then into the turn.
    const tilt = mul(rollBy(lean * LEAN), about([0, 0, 0], pitchBy(-slope)));
    bones.forEach((bone, i) => {
      out.set(mul(tilt, bone), at + i * 16);
    });
  };

  const figure: Figure = { mesh, bones: BONES, pose, height: 0 };
  figure.height = heightOf(figure, B.head);
  return figure;
}

export const horseRider = makeRider(HORSE);
export const ponyRider = makeRider(PONY);

/** Each figure's fantasy counterpart, one to one: the scene draws the one on the right in the fantasy world. */
export const FANTASY_FIGURE = new Map<Figure, Figure>([
  [skier, fantasySkier],
  [snowboarder, fantasySnowboarder],
  [runner, fantasyRunner],
  [cyclist, horseRider],
  [mountainBiker, ponyRider],
]);
