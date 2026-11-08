// The cyclists, after the trailrider icon: the skier's face, a short-sleeved jersey, shorts with
// bare shins, on a bike with dark tyres and an orange crank. The pedals turn with `phase` and the
// feet stay on them; the hands stay on the bars. In a turn the bike and rider lean in together,
// and on a slope the whole bike tips with the ground.
//   cyclist: a road bike in rust, a bike helmet with a white stripe, bent low over the bars.
//   mountainBiker: an orange mountain bike with fat tyres and a wide flat bar, sitting more
//   upright, in a full-face helmet with goggles.

import { buildParts, type Shapes } from './liftModel.ts';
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
  type V3,
} from './rig.ts';

const WHEEL = 5; // radius
const REAR: V3 = [0, WHEEL, -8.5],
  FRONT: V3 = [0, WHEEL, 9.5]; // hubs
const CRANK_AT: V3 = [0, WHEEL, 0]; // the bottom bracket
const SEAT_TOP: V3 = [0, 12, -2.4],
  HEAD_TOP: V3 = [0, 12.2, 7];
const SADDLE: V3 = [0, 13, -3.2];
const CRANK = 2.2; // crank length
const PEDAL_OUT = 1.9; // each pedal from the middle
const LEAN = 0.5; // radians per unit of lean

const B = {
  bike: 0,
  crank: 1,
  thighL: 2,
  thighR: 3,
  shinL: 4,
  shinR: 5,
  torso: 6,
  head: 7,
  upperArmL: 8,
  upperArmR: 9,
  forearmL: 10,
  forearmR: 11,
};
const BONES = 12;

type Part = Parameters<typeof buildParts>[0][number];

type Kind = {
  frame: 'frame' | 'mtbFrame';
  tyre: number; // half the tyre's thickness
  bar: V3; // the middle of the handlebar
  barHalf: number;
  bend: number; // the torso forward of upright, more as they go faster
  helmet: 'bike' | 'fullFace';
};

const ROAD: Kind = { frame: 'frame', tyre: 0.8, bar: [0, 14.4, 7.2], barHalf: 2.4, bend: 1.1, helmet: 'bike' };
const MOUNTAIN: Kind = { frame: 'mtbFrame', tyre: 1.3, bar: [0, 15.4, 6.6], barHalf: 3.1, bend: 0.9, helmet: 'fullFace' };

/** A tyre round the x axis through `at`. */
const tyre = ({ lathe, ball }: Shapes, at: V3, thick: number) => {
  const steps = 14;
  const ring = Array.from({ length: steps + 1 }, (_, i) => {
    const t = -Math.PI / 2 + (2 * Math.PI * i) / steps;
    return [WHEEL - thick + thick * Math.cos(t), thick * Math.sin(t)] as const;
  });
  lathe(at, [1, 0, 0], ring, 'tyre', 28, true);
  ball(at, 0.7, 'steel');
};

function makeCyclist(kind: Kind): Figure {
  const { bar, barHalf } = kind;
  const mesh = buildParts([
    {
      bone: B.bike,
      draw: (s) => {
        tyre(s, REAR, kind.tyre);
        tyre(s, FRONT, kind.tyre);
        const tube = (a: V3, b: V3) => s.rod(a, b, 0.55, kind.frame);
        tube(REAR, CRANK_AT);
        tube(CRANK_AT, HEAD_TOP);
        tube(CRANK_AT, SEAT_TOP);
        tube(SEAT_TOP, HEAD_TOP);
        tube(REAR, SEAT_TOP);
        tube(HEAD_TOP, FRONT);
        tube(SEAT_TOP, SADDLE);
        tube(HEAD_TOP, bar);
        s.box([-1, SADDLE[1], SADDLE[2] - 2], [1, SADDLE[1] + 0.8, SADDLE[2] + 1.6], 'gear', 0.35);
        s.rod([-barHalf, bar[1], bar[2]], [barHalf, bar[1], bar[2]], 0.5, 'gear');
      },
    },
    // The chainring and two crank arms with their pedals, turning about the bottom bracket.
    {
      bone: B.crank,
      draw: ({ rod, box }) => {
        rod([0.6, 0, 0], [1.1, 0, 0], 1.9, 'crank', 1.9, 16);
        rod([-PEDAL_OUT + 0.6, 0, 0], [-PEDAL_OUT + 0.6, CRANK, 0], 0.4, 'crank');
        rod([PEDAL_OUT - 0.6, 0, 0], [PEDAL_OUT - 0.6, -CRANK, 0], 0.4, 'crank');
        box([-PEDAL_OUT - 0.7, CRANK - 0.3, -0.8], [-PEDAL_OUT + 0.5, CRANK + 0.3, 0.8], 'gear', 0.2);
        box([PEDAL_OUT - 0.5, -CRANK - 0.3, -0.8], [PEDAL_OUT + 0.7, -CRANK + 0.3, 0.8], 'gear', 0.2);
      },
    },
    ...sides.flatMap(([, k]): Part[] => [
      { bone: B[`thigh${k}`], draw: limb(THIGH, 1.55, 1.3, 'leg') },
      {
        bone: B[`shin${k}`],
        draw: (s) => {
          limb(SHIN, 1.1, 1, 'skin')(s);
          s.box([-1, SHIN - 0.3, -1.2], [1, SHIN + 1, 2.4], 'gear', 0.6);
        },
      },
      {
        bone: B[`upperArm${k}`],
        tint: true,
        draw: (s) => {
          s.ball([0, 0, 0], 1.15, 'torso');
          limb(UPPER_ARM * 0.6, 1.1, 1, 'torso')(s);
        },
      },
      { bone: B[`upperArm${k}`], draw: limb(UPPER_ARM, 0.85, 0.85, 'skin') },
      {
        bone: B[`forearm${k}`],
        draw: ({ rod, ball }) => {
          rod([0, 0, 0], [0, FOREARM - 0.3, 0], 0.85, 'skin', 0.8);
          ball([0, FOREARM, 0], 1.05, 'gear');
        },
      },
    ]),
    { bone: B.torso, draw: hips },
    { bone: B.torso, tint: true, draw: torso },
    { bone: B.head, draw: head(kind.helmet) },
  ]);

  const pose = ({ crouch: c, lean, slope, phase }: FigurePose, out: Float32Array, at: number) => {
    const bones: M4[] = new Array(BONES);
    bones[B.bike] = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
    bones[B.crank] = mul([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, ...CRANK_AT, 1], pitchBy(phase));
    const hip = add(SADDLE, [0, 1.3, -0.3]);
    for (const [s, k] of sides) {
      // The left pedal at `phase` (0 at the top, going forward), the right one opposite.
      const a = phase + (s < 0 ? 0 : Math.PI);
      const pedal: V3 = [s * PEDAL_OUT, CRANK_AT[1] + CRANK * Math.cos(a), CRANK_AT[2] + CRANK * Math.sin(a)];
      const ankle = add(pedal, [0, 1, -0.6]);
      const hipSide = add(hip, [s * 1.5, 0, 0]);
      const knee = joint(hipSide, ankle, THIGH, SHIN, [s * 0.15, 0.2, 1]);
      bones[B[`thigh${k}`]] = aim(hipSide, knee, [0, 0, 1]);
      bones[B[`shin${k}`]] = aim(knee, ankle, [0, 0, 1]);
    }
    const bend = kind.bend + 0.15 * c;
    const neck = add(hip, times([0, Math.cos(bend), Math.sin(bend)], TORSO));
    const torsoM = aim(hip, neck, [0, -Math.sin(bend), Math.cos(bend)]);
    bones[B.torso] = torsoM;
    bones[B.head] = aim(neck, add(neck, [0, 1, 0.55]), [0, -0.3, 1]);
    for (const [s, k] of sides) {
      const shoulder = apply(torsoM, [s * 2.7, 5, 0]);
      const hand: V3 = [s * (barHalf - 0.4), bar[1] + 0.6, bar[2]];
      const elbow = joint(shoulder, hand, UPPER_ARM, FOREARM, [s, -0.4, -0.4]);
      bones[B[`upperArm${k}`]] = aim(shoulder, elbow, [0, 0, 1]);
      bones[B[`forearm${k}`]] = aim(elbow, hand, [0, 0, 1]);
    }
    // Bike and rider tip together: onto the slope, then into the turn.
    const tilt = mul(rollBy(lean * LEAN), about([0, 0, 0], pitchBy(-slope)));
    bones.forEach((bone, i) => {
      out.set(mul(tilt, bone), at + i * 16);
    });
  };

  const figure: Figure = { mesh, bones: BONES, pose, height: 0 };
  figure.height = heightOf(figure, B.head);
  return figure;
}

export const cyclist = makeCyclist(ROAD);
export const mountainBiker = makeCyclist(MOUNTAIN);
