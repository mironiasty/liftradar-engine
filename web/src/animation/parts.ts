// The body parts every figure shares, each drawn in its bone's frame: y along the bone from its
// joint, z the front. The posed figures (rig.ts) and the rider on the chair (liftModel.ts) are
// built from them, so all of them are the same person.

import type { Shapes } from './liftModel.ts';

export const SHIN = 5.4,
  THIGH = 5.4,
  TORSO = 6,
  UPPER_ARM = 3.4,
  FOREARM = 3.8; // short and chunky

/** A limb along +y from its joint, `length` long, rounded at the far end. */
export const limb =
  (length: number, r0: number, r1: number, color: Parameters<Shapes['rod']>[3]) =>
  ({ rod, ball }: Shapes) => {
    rod([0, 0, 0], [0, length, 0], r0, color, r1);
    ball([0, length, 0], r1, color);
  };

/** The hips, in shorts or trousers. Drawn with the torso's bone, from the hip. */
export const hips = ({ ball }: Shapes, color: Parameters<Shapes['ball']>[2] = 'leg') => ball([0, 0, -0.2], 2.8, color);

/** The torso, in the figure's jacket or shirt (a tint part), from the hip. */
export const torso = ({ rod, ball }: Shapes) => {
  rod([0, 0.6, 0], [0, 5.4, 0], 2.9, 'torso', 3.1, 12);
  ball([0, 5.4, 0], 3.1, 'torso');
};

/**
 * What a figure's parts are made of, in each world. The fantasy figures are the same figures with
 * the same parts, each swapped for its counterpart here, and nothing added: the mapping stays one
 * to one. Heads go the same way, every helmet or headband becoming the hood (head("hood")).
 */
export const DRESS = {
  modern: { ski: 'ski', boot: 'gear', leg: 'leg', shin: 'skin', glove: 'gear', pole: 'pole', basket: 'gear', shoe: 'shoe', board: 'board' },
  fantasy: {
    ski: 'woodSki',
    boot: 'boot',
    leg: 'trousers',
    shin: 'trousers',
    glove: 'glove',
    pole: 'staff',
    basket: 'glove',
    shoe: 'boot',
    board: 'woodSki',
  },
} as const;
export type Dress = keyof typeof DRESS;

/**
 * A round face from the neck, with blue lenses in a dark frame. `helmet`: a ski helmet that comes
 * down at the back, so from behind it hides the face. `bike`: a bike helmet with a white stripe and
 * slim glasses. `band`: dark hair under a pink headband, with slim glasses. `fullFace`: a mountain
 * biker's helmet round the whole head, with a chin guard, a peak, and big goggles in the opening.
 * `hood`: the fantasy figures' hood, deep, pointed at the back, its rim round the face, with eyes
 * where the lenses were.
 */
export const head =
  (kind: 'helmet' | 'bike' | 'band' | 'fullFace' | 'hood') =>
  ({ ball, box, rod, lathe }: Shapes) => {
    rod([0, -0.5, 0], [0, 2, 0.2], 1.2, 'skin');
    const [y, z] = [4.2, 0.6];
    ball([0, y, z], 3, 'skin');
    if (kind === 'hood') {
      lathe(
        [0, -0.6, -0.2],
        [0, 1, 0],
        [
          [0, 0],
          [3.4, 0],
          [3.1, 1.4],
          [0, 1.4],
        ],
        'hood',
        14,
      ); // the cowl round the neck
      ball([0, y + 0.35, z - 0.7], 3.6, 'hood', Math.PI * 0.72, 14);
      rod([0, y + 2.4, z - 2.4], [0, y + 1.2, z - 5], 1.5, 'hood', 0.3, 8); // the point, hanging back
      for (const side of [-1, 1]) {
        box([side * 2.75 - 0.4, y - 2.6, z + 0.2], [side * 2.75 + 0.4, y + 2.2, z + 2.4], 'hood', 0.4); // the rim round the face
        ball([side * 1.05, y + 0.1, z + 2.75], 0.42, 'eye', Math.PI, 8);
      }
      box([-2.75, y + 1.9, z + 0.4], [2.75, y + 2.7, z + 2.6], 'hood', 0.4);
      return;
    }
    if (kind === 'helmet') {
      ball([0, y + 0.2, z - 0.4], 3.45, 'helmet', Math.PI * 0.68);
      box([-2.4, y - 1.5, z + 1.8], [2.4, y + 0.2, z + 3.45], 'gear', 0.6);
      box([-2, y - 1.2, z + 3], [2, y - 0.1, z + 3.6], 'lens', 0.4);
      return;
    }
    if (kind === 'fullFace') {
      // The shell sits back, so the face only shows in front, where the goggles cover it.
      ball([0, y + 0.1, z - 0.55], 3.55, 'mtbHelmet', Math.PI, 14);
      box([-2.3, y - 3.3, z + 1.2], [2.3, y - 1.25, z + 3.75], 'mtbHelmet', 1); // the chin guard
      box([-1.1, y - 2.6, z + 3.5], [1.1, y - 1.8, z + 3.9], 'gear', 0.3); // its vent
      box([-2.7, y + 2.1, z + 1.2], [2.7, y + 2.55, z + 4.7], 'mtbHelmet', 0.25, 0.28); // the peak
      box([-2.7, y - 1.3, z + 2.2], [2.7, y + 1.1, z + 3.75], 'gear', 0.7);
      box([-2.25, y - 0.95, z + 3.3], [2.25, y + 0.75, z + 3.95], 'lens', 0.5);
      return;
    }
    if (kind === 'bike') {
      ball([0, y + 0.4, z - 0.5], 3.5, 'helmet', Math.PI * 0.55);
      box([-0.55, y + 3.1, z - 2.6], [0.55, y + 3.75, z + 1.6], 'snow', 0.3); // the stripe along the top
    } else {
      ball([0, y + 0.1, z - 0.3], 3.15, 'helmet', Math.PI * 0.6);
      lathe(
        [0, y + 0.8, z - 0.1],
        [0, 1, 0],
        [
          [0, 0],
          [3.22, 0],
          [3.22, 0.65],
          [0, 0.65],
        ],
        'pole',
        16,
      );
    }
    box([-2.4, y - 0.9, z + 2], [2.4, y + 0.15, z + 3.35], 'gear', 0.45);
    box([-2, y - 0.65, z + 2.95], [2, y - 0.05, z + 3.5], 'lens', 0.25);
  };
