// The fantasy world's models: a rope lift for the ski days (swing benches, cabins or T-bars), and an old countryside of thatched cottages, a watchtower, a castle keep,
// a windmill, a well and a roadside shrine, with oaks, birches, firs, a dead tree and standing
// stones. Built from the same solid shapes as the lift (liftModel.ts) and drawn the same way
// (meshes.ts), in model units: a pixel of the wide view, with the pines PROP_SIZE (12) tall. Each
// stands on the origin, its front toward +z, and goes a little into the ground, for slopes.

import {
  build,
  buildRidden,
  CABIN,
  type Color,
  type Corner,
  cableLoop,
  drawDeck,
  drawTBar,
  type Emit,
  type Mesh,
  SEAT_Y,
  type Shapes,
  shapes,
  TBAR_OUT,
  TBAR_STRETCH_BELOW,
  type TBarColors,
  type Vec,
} from './liftModel.ts';
import { LOOK } from './look.ts';

const SINK = 2.5;

/**
 * Shapes drawn turned `yaw` radians about the vertical, then moved by `offset`, then tipped `roll`
 * radians about the x axis (for the windmill's sails).
 */
function placed(emit: Emit, yaw = 0, offset: Vec = [0, 0, 0], roll = 0): Shapes {
  const [c, s] = [Math.cos(yaw), Math.sin(yaw)];
  const [cr, sr] = [Math.cos(roll), Math.sin(roll)];
  const turn = ([x, y, z]: Vec): Vec => {
    const [tx, tz] = [x * c + z * s, z * c - x * s];
    return [tx, y * cr - tz * sr, y * sr + tz * cr];
  };
  return shapes((corners, color, thickness) =>
    emit(
      corners.map(([p, n]): Corner => [turn(p).map((v, i) => v + offset[i]!) as unknown as Vec, turn(n)]),
      color,
      thickness,
    ),
  );
}

/** A roof of two slabs from eaves at `eaveY`, `halfDepth` out from the middle, up to a ridge along x. */
function slabRoof({ box }: Shapes, halfWidth: number, halfDepth: number, eaveY: number, ridgeY: number, color: Color, thick = 1.4) {
  const slope = Math.atan2(ridgeY - eaveY, halfDepth);
  const length = Math.hypot(ridgeY - eaveY, halfDepth) + thick * 0.7;
  for (const side of [-1, 1]) {
    // Centred on its slope, lifted by half its thickness, then leant to the slope.
    const [z, y] = [(side * halfDepth) / 2, (eaveY + ridgeY) / 2];
    const [nz, ny] = [side * Math.sin(slope), Math.cos(slope)];
    const [cz, cy] = [z + (nz * thick) / 2, y + (ny * thick) / 2];
    // A positive lean lifts the +z end, so the front slab leans back toward the ridge.
    box([-halfWidth, cy - thick / 2, cz - length / 2], [halfWidth, cy + thick / 2, cz + length / 2], color, 0.5, -side * slope);
  }
}

/**
 * A thatched cottage: white walls in a dark timber frame on a stone footing, lit windows, a chimney.
 * The house's counterpart (liftModel.ts), about as tall, its thatch in place of the roof's color.
 */
function drawCottage(s: Shapes, emit: Emit, roof: Color) {
  const { box, rod } = s;
  const W = 6,
    D = 4.4,
    H = 6.4,
    ridge = 12.6;
  box([-W - 0.4, -SINK, -D - 0.4], [W + 0.4, 0.7, D + 0.4], 'stone', 0.5);
  box([-W, 0, -D], [W, H, D], 'plaster', 0.3);
  // The timber frame: corner posts, a rail at sill height, a beam under the eaves, braces.
  for (const x of [-W, W]) for (const z of [-D, D]) box([x - 0.45, 0.4, z - 0.45], [x + 0.45, H + 0.2, z + 0.45], 'timber', 0.2);
  for (const z of [-D, D]) {
    box([-W, 2.9, z - 0.35], [W, 3.5, z + 0.35], 'timber', 0.15);
    box([-W, H - 0.6, z - 0.35], [W, H, z + 0.35], 'timber', 0.15);
  }
  for (const side of [-1, 1]) rod([side * W, 3.2, D + 0.1], [side * (W - 2.4), H - 0.3, D + 0.1], 0.3, 'timber', 0.3, 6);
  // The door and two windows with shutters at the front, one at the back.
  box([-1.1, 0.4, D - 0.2], [1.1, 4.8, D + 0.35], 'timber', 0.2);
  for (const x of [-3.6, 3.6]) {
    box([x - 0.9, 3.7, D - 0.2], [x + 0.9, 5.4, D + 0.3], 'lamp', 0.15);
    for (const side of [-1, 1]) box([x + side * 1.5 - 0.5, 3.6, D + 0.2], [x + side * 1.5 + 0.5, 5.5, D + 0.5], 'timber', 0.15);
  }
  box([-0.9, 3.7, -D - 0.3], [0.9, 5.4, -D + 0.2], 'lamp', 0.15);
  // The gables, in plaster under the thatch, each with a king post.
  for (const side of [-1, 1]) {
    placed(emit, Math.PI / 2).prism(
      [
        [-D, H - 0.1],
        [D, H - 0.1],
        [0, ridge - 0.8],
      ],
      side > 0 ? W - 0.3 : -W - 0.1,
      side > 0 ? W + 0.1 : -W + 0.3,
      'plaster',
    );
    rod([side * (W + 0.15), H, 0], [side * (W + 0.15), ridge - 1.4, 0], 0.35, 'timber', 0.35, 6);
  }
  // A thick thatch, its edge darker, and a stone chimney through it.
  slabRoof(s, W + 1.3, D + 1.6, H - 0.6, ridge, roof, 1.8);
  box([-W - 1.3, ridge - 0.5, -0.9], [W + 1.3, ridge + 0.6, 0.9], roof === 'thatchDark' ? 'timber' : 'thatchDark', 0.5);
  box([W - 3.2, 4, -2.4], [W - 1.4, ridge + 2.6, -0.6], 'stone', 0.3);
  box([W - 3.4, ridge + 2.2, -2.6], [W - 1.2, ridge + 2.9, -0.4], 'stoneDark', 0.2);
}

/** The cottages, by the house they stand for: fresh thatch, mossy, weathered, as the houses' three roofs. */
export const cottages = (['thatch', 'moss', 'thatchDark'] as const).map((roof) => build((s, emit) => drawCottage(s, emit, roof)));

/** A wooden watchtower on four splayed legs, braced, with a railed lookout under a pointed roof. */
export const watchtower = build((s, emit) => {
  const { box, rod } = s;
  const deck = 16,
    foot = 3.4,
    top = 2.4;
  const legs = [
    [-1, -1],
    [1, -1],
    [1, 1],
    [-1, 1],
  ] as const;
  legs.forEach(([x, z]) => {
    rod([x * foot, -SINK, z * foot], [x * top, deck, z * top], 0.55, 'timber', 0.5, 6);
  });
  // Cross braces on each side, in two storeys.
  legs.forEach(([x, z], k) => {
    const [x2, z2] = legs[(k + 1) % 4]!;
    const at = (lx: number, lz: number, y: number): Vec => {
      const r = foot + ((top - foot) * (y + SINK)) / (deck + SINK);
      return [lx * r, y, lz * r];
    };
    for (const [y0, y1] of [
      [1, 8],
      [8, 15],
    ] as const) {
      rod(at(x, z, y0), at(x2, z2, y1), 0.28, 'timber', 0.28, 5);
      rod(at(x2, z2, y0), at(x, z, y1), 0.28, 'timber', 0.28, 5);
    }
  });
  box([-4, deck, -4], [4, deck + 1, 4], 'timber', 0.3);
  // A breastwork of planks, open above, then posts up to the roof.
  for (const side of [-1, 1]) {
    box([-3.8, deck + 1, side * 3.8 - 0.25], [3.8, deck + 2.6, side * 3.8 + 0.25], 'deadWood', 0.15);
    box([side * 3.8 - 0.25, deck + 1, -3.8], [side * 3.8 + 0.25, deck + 2.6, 3.8], 'deadWood', 0.15);
  }
  legs.forEach(([x, z]) => {
    rod([x * 3.5, deck + 1, z * 3.5], [x * 3.5, deck + 5.6, z * 3.5], 0.3, 'timber', 0.3, 5);
  });
  // The roof: a square pyramid of shingles, turned square to the deck, with a pennant on top.
  placed(emit, Math.PI / 4).lathe(
    [0, deck + 5.4, 0],
    [0, 1, 0],
    [
      [0, 0],
      [7, 0],
      [0, 6.4],
    ],
    'slate',
    4,
  );
  rod([0, deck + 11, 0], [0, deck + 14.5, 0], 0.18, 'timber', 0.18, 5);
  box([0.1, deck + 13, -0.12], [3, deck + 14.3, 0.12], 'banner', 0.05);
});

/** A round stone keep under a tall slate cone, crenellated, with a stub of curtain wall and a banner. */
export const keep = build((s, emit) => {
  const { box, lathe, rod } = s;
  const R = 7,
    top = 22;
  lathe(
    [0, -SINK, 0],
    [0, 1, 0],
    [
      [0, 0],
      [R + 0.8, 0],
      [R + 0.4, 3.2],
      [R, 4],
      [R - 0.4, top],
      [0, top],
    ],
    'stone',
    14,
  );
  // The wall walk sticks out on corbels, with merlons round it.
  lathe(
    [0, top - 1, 0],
    [0, 1, 0],
    [
      [0, 0],
      [R - 0.3, 0],
      [R + 0.9, 1.4],
      [R + 0.9, 3.2],
      [0, 3.2],
    ],
    'stone',
    14,
  );
  for (let k = 0; k < 10; k++) {
    const yaw = (k * 2 * Math.PI) / 10;
    placed(emit, yaw).box([-1, top + 2, R - 0.2], [1, top + 4.2, R + 0.9], 'stone', 0.25);
  }
  lathe(
    [0, top + 1.8, 0],
    [0, 1, 0],
    [
      [0, 0],
      [R - 1.2, 0],
      [0, 13],
    ],
    'slate',
    14,
  );
  rod([0, top + 14, 0], [0, top + 19, 0], 0.22, 'timber', 0.22, 5);
  box([0.1, top + 16.4, -0.15], [4.2, top + 18.6, 0.15], 'banner', 0.05);
  // Arrow slits and the door, toward the front.
  for (const [yaw, y] of [
    [0, 10],
    [0.8, 15],
    [-0.8, 15],
    [0, 17],
  ] as const) {
    placed(emit, yaw).box([-0.35, y, R - 0.6], [0.35, y + 2.6, R + 0.1], 'timber', 0.15);
  }
  box([-1.6, 0, R - 0.6], [1.6, 5.6, R + 0.5], 'timber', 0.3);
  rod([-1.6, 5.6, R + 0.1], [1.6, 5.6, R + 0.1], 0.5, 'stoneDark', 0.5, 6);
  // A length of curtain wall off to the side, with its own merlons.
  box([R - 1, -SINK, -2.2], [R + 13, 10, 2.2], 'stone', 0.4);
  for (let x = R + 0.5; x < R + 13; x += 2.8) box([x, 10, -2.2], [x + 1.6, 12, 2.2], 'stone', 0.25);
  box([R - 1, 8.2, -2.6], [R + 13, 8.8, 2.6], 'stoneDark', 0.2);
});

/** The windmill's tower: a tapering plastered tower on a stone footing, with a thatched cap. */
export const windmill = build((s) => {
  const { box, lathe } = s;
  lathe(
    [0, -SINK, 0],
    [0, 1, 0],
    [
      [0, 0],
      [5.6, 0],
      [5.4, 3.2],
      [0, 3.2],
    ],
    'stone',
    8,
  );
  lathe(
    [0, 0.6, 0],
    [0, 1, 0],
    [
      [0, 0],
      [4.8, 0],
      [3.4, 16],
      [0, 16],
    ],
    'plaster',
    8,
  );
  lathe(
    [0, 16.2, 0],
    [0, 1, 0],
    [
      [0, 0],
      [4.4, 0],
      [3.8, 1.6],
      [1.4, 4.6],
      [0, 5],
    ],
    'thatch',
    8,
  );
  box([-1, 0.6, 3.8], [1, 4.6, 4.9], 'timber', 0.2);
  box([-0.7, 8.6, 3.2], [0.7, 10.2, 4.3], 'lamp', 0.15);
  box([-0.6, 15.6, 3.2], [0.6, 18.2, 6.2], 'timber', 0.2); // the windshaft's housing
});

/** Where the sails' hub sits on the windmill's tower, which faces +z. */
export const WINDMILL_HUB: Vec = [0, 17, 6.4];

/**
 * The windmill's four sails round their hub at the origin, facing +x and turning about it, so an
 * instance's pitch turns them. Placed on a windmill, an instance is turned a quarter less than it.
 */
export const windmillSails = build((s, emit) => {
  s.ball([0, 0, 0], 1, 'timber');
  for (let k = 0; k < 4; k++) {
    // Each sail drawn pointing up, then turned into place round the hub.
    const sail = placed(emit, 0, [0, 0, 0], (k * Math.PI) / 2);
    sail.rod([0.3, 0, 0], [0.3, 14, 0], 0.35, 'timber', 0.3, 6);
    sail.box([0.1, 3, 0.4], [0.5, 13.6, 3.4], 'sail', 0.15);
    for (const y of [5.5, 8.5, 11.5]) sail.box([0.4, y - 0.15, 0.2], [0.7, y + 0.15, 3.6], 'timber', 0.05);
  }
});

/** A stone well under a little shingled roof, with its bucket. */
export const well = build((s, emit) => {
  const { lathe, rod } = s;
  lathe(
    [0, -SINK, 0],
    [0, 1, 0],
    [
      [2.6, 0],
      [3.2, 0],
      [3.2, SINK + 2.4],
      [2.6, SINK + 2.4],
    ],
    'stone',
    10,
  );
  lathe(
    [0, -SINK, 0],
    [0, 1, 0],
    [
      [0, SINK + 1.6],
      [2.7, SINK + 1.6],
      [0, SINK + 1.6],
    ],
    'stoneDark',
    10,
  );
  for (const side of [-1, 1]) rod([side * 2.9, 1.5, 0], [side * 2.9, 7.4, 0], 0.3, 'timber', 0.3, 6);
  rod([-3.3, 6.2, 0], [3.3, 6.2, 0], 0.22, 'timber', 0.22, 6);
  rod([0, 6.2, 0], [0, 4.2, 0], 0.06, 'stoneDark', 0.06, 4);
  lathe(
    [0, 3.2, 0],
    [0, 1, 0],
    [
      [0, 0],
      [0.7, 0],
      [0.8, 1.1],
      [0, 1.1],
    ],
    'timber',
    8,
  );
  placed(emit, Math.PI / 2).prism(
    [
      [-2.4, 7],
      [2.4, 7],
      [0, 9.4],
    ],
    -3.8,
    3.8,
    'slate',
  );
});

/** A roadside shrine: a small roofed niche with a lamp in it, on a post. */
export const shrine = build((s, emit) => {
  const { box, rod } = s;
  box([-0.45, -SINK, -0.45], [0.45, 4.6, 0.45], 'timber', 0.15);
  box([-1.5, 4.4, -1.1], [1.5, 7.2, 1.1], 'timber', 0.25);
  box([-1, 4.9, 0.6], [1, 6.7, 1.25], 'plaster', 0.15);
  box([-0.35, 5.2, 1], [0.35, 6.2, 1.4], 'lamp', 0.1);
  placed(emit, Math.PI / 2).prism(
    [
      [-1.9, 7],
      [1.9, 7],
      [0, 8.8],
    ],
    -2,
    2,
    'slate',
  );
  rod([0, 8.6, 0], [0, 9.8, 0], 0.15, 'timber', 0.15, 4);
});

/** A broad oak: a thick, forked trunk under a crown of round clumps. */
export const oak = build(({ ball, pipe, rod }) => {
  rod([0, -SINK, 0], [0, 6, 0], 1.5, 'timber', 1, 8);
  pipe(
    [
      [0, 5, 0],
      [2.8, 8, 0.6],
      [4.4, 9.4, 1],
    ],
    0.6,
    'timber',
  );
  pipe(
    [
      [0, 5.4, 0],
      [-2.6, 8.4, -0.8],
      [-4, 9.6, -1.2],
    ],
    0.6,
    'timber',
  );
  const clumps: [Vec, number, Color][] = [
    [[0, 11, 0], 5, 'leaf'],
    [[4, 9.6, 1.2], 3.6, 'leafDark'],
    [[-4, 10, -1], 3.8, 'leafDark'],
    [[1, 14, -1.2], 3.4, 'leaf'],
    [[-1.6, 9.2, 3.2], 3.2, 'leaf'],
    [[2, 9.6, -3], 3, 'leafDark'],
  ];
  clumps.forEach(([at, r, color]) => {
    ball(at, r, color, Math.PI, 10);
  });
});

/** A slim birch: a white trunk with dark marks, and a small, light crown. */
export const birch = build(({ ball, box, rod }) => {
  rod([0, -SINK, 0], [0.4, 12, 0], 0.6, 'birch', 0.35, 7);
  for (const [y, side] of [
    [1.6, 1],
    [3.4, -1],
    [5.6, 1],
    [7.4, -1],
  ] as const) {
    box([side * 0.2 - 0.45, y, 0.3], [side * 0.2 + 0.45, y + 0.35, 0.65], 'birchMark', 0.1);
  }
  for (const [at, r] of [
    [[0.3, 9.4, 0], 2.8],
    [[0.9, 11.6, 0.5], 2.2],
    [[-0.6, 12.6, -0.4], 1.7],
    [[1.4, 8.6, -1], 1.6],
  ] as const) {
    ball(at, r, 'birchLeaf', Math.PI, 9);
  }
});

/**
 * A dark fir, narrow, in four tiers, with snow on the top two if `snowy`: the pine's counterpart,
 * as tall as it (PROP_SIZE, 12).
 */
function drawFir({ lathe, rod }: Shapes, snowy: boolean) {
  rod([0, -SINK, 0], [0, 2, 0], 0.45, 'timber', 0.45, 6);
  const tiers = [
    [1.1, 5, 3.4],
    [3.5, 4.9, 2.8],
    [5.9, 4.5, 2.1],
    [8, 4, 1.45],
  ] as const;
  for (const [bottom, height, r] of tiers)
    lathe(
      [0, bottom, 0],
      [0, 1, 0],
      [
        [0, 0],
        [r, 0],
        [0, height],
      ],
      'fir',
      7,
    );
  if (!snowy) return;
  for (const [bottom, height, r] of tiers.slice(2)) {
    const from = bottom + height * 0.45,
      cap = r * 0.55 * 1.08;
    lathe(
      [0, from, 0],
      [0, 1, 0],
      [
        [0, 0],
        [cap, 0],
        [0, bottom + height - from + 0.25],
      ],
      'snow',
      7,
    );
  }
}
export const fir = build((s) => drawFir(s, false));
export const snowyFir = build((s) => drawFir(s, true));

/** A dead tree, bare and crooked, for the darker woods. */
export const deadTree = build(({ pipe, rod }) => {
  rod([0, -SINK, 0], [0.6, 5, 0.2], 1.1, 'deadWood', 0.7, 7);
  pipe(
    [
      [0.6, 5, 0.2],
      [-0.4, 8.6, -0.3],
      [0.8, 11.6, 0.4],
    ],
    0.6,
    'deadWood',
  );
  pipe(
    [
      [0.4, 6, 0.1],
      [3, 7.6, 0.8],
      [4.6, 10, 0.4],
      [5.8, 10.6, 0.8],
    ],
    0.38,
    'deadWood',
  );
  pipe(
    [
      [-0.2, 7.6, -0.2],
      [-3, 9.4, -1],
      [-3.8, 11.8, -0.6],
    ],
    0.34,
    'deadWood',
  );
  pipe(
    [
      [0.2, 9.8, 0],
      [1.8, 12.4, -1.4],
    ],
    0.26,
    'deadWood',
  );
});

/** Three standing stones, leaning a little, moss on their tops. */
export const standingStones = build((_, emit) => {
  const stones = [
    [-4, 0, 7, 0.1, 0.2],
    [1, -2, 9, -0.06, -0.3],
    [4.6, 2.4, 5.6, 0.14, 0.9],
  ] as const;
  for (const [x, z, h, tilt, yaw] of stones) {
    const stone = placed(emit, yaw, [x, 0, z]);
    stone.box([-1.2, -SINK, -0.8], [1.2, h, 0.8], 'stoneDark', 0.6, tilt);
    stone.box([-1.05, h - 0.6, -0.65], [1.05, h + 0.25, 0.65], 'moss', 0.4, tilt);
  }
});

/*
 * The rope lift: the steel lift's parts (liftModel.ts) remade in timber and rope, to the same
 * measurements, so it runs the same way: hemp rope over wooden pulleys on A-frame towers, wooden
 * carriers hanging from it (below), and terminals with a wooden bullwheel under a thatched roof. Everything
 * that holds a wheel up stands behind it, out of the way of the carriers swinging round.
 */
const { cableHeight, cableGap, middleGap } = LOOK.lift3d;

/** A wooden bullwheel at z, at rope height: a rim on spokes round an iron-banded hub. */
function woodenWheel({ lathe, rod }: Shapes, z: number) {
  const y = cableHeight,
    r = cableGap;
  lathe(
    [0, y, z],
    [0, 1, 0],
    [
      [r - 1.8, -1],
      [r + 0.4, -1],
      [r, 0],
      [r + 0.4, 1],
      [r - 1.8, 1],
      [r - 1.8, -1],
    ],
    'timber',
    20,
  );
  for (let k = 0; k < 8; k++) {
    const a = (k * Math.PI) / 4;
    rod([0, y, z], [(r - 1.2) * Math.cos(a), y, z + (r - 1.2) * Math.sin(a)], 0.6, 'deadWood', 0.5, 6);
  }
  lathe(
    [0, y - 2, z],
    [0, 1, 0],
    [
      [0, 0],
      [2, 0],
      [2, 1.4],
      [1.4, 2.2],
      [1.4, 5],
      [0, 5],
    ],
    'stoneDark',
    12,
  );
}

/** A thatched hood over a wheel from z0 to z1, on a ceiling of planks, ridge front to back. */
function hood(s: Shapes, emit: Emit, half: number, z0: number, z1: number) {
  const y = cableHeight;
  s.box([-half + 0.6, y + 2.4, z0 + 0.6], [half - 0.6, y + 3.6, z1 - 0.6], 'timber', 0.4);
  slabRoof(placed(emit, Math.PI / 2, [0, 0, (z0 + z1) / 2]), (z1 - z0) / 2 + 1, half + 1.6, y + 3.2, y + 10.5, 'thatch', 1.8);
  placed(emit, Math.PI / 2, [0, 0, (z0 + z1) / 2]).box(
    [-(z1 - z0) / 2 - 1, y + 9.9, -1],
    [(z1 - z0) / 2 + 1, y + 11.2, 1],
    'thatchDark',
    0.5,
  );
}

/** A tower: an A-frame of two timber legs on stone footings, a crossbeam, a pulley under each rope. */
export const ropeTower = build(({ ball, box, lathe, rod, wheel }) => {
  const foot = -cableHeight;
  const legAt = (y: number) => 7 + ((y - foot) * (2.6 - 7)) / (-4.5 - foot); // the leg's x at height y
  for (const side of [-1, 1]) {
    lathe(
      [side * 7, foot - 1, 0],
      [0, 1, 0],
      [
        [0, 0],
        [2.4, 0],
        [2.4, 2.2],
        [1.7, 3],
        [0, 3],
      ],
      'stone',
      8,
    );
    rod([side * 7, foot, 0], [side * 2.6, -4.5, 0], 1, 'timber', 0.8, 7);
    // A prop fore and aft keeps it standing against the pull of the rope.
    for (const z of [-1, 1]) rod([side * 5.6, foot, z * 5], [side * legAt(-12), -12, 0], 0.55, 'timber', 0.5, 6);
  }
  for (const [a, b] of [
    [-20, -10],
    [-10, -20],
  ] as const)
    rod([-legAt(a), a, 0], [legAt(b), b, 0], 0.45, 'timber', 0.45, 6);
  box([-cableGap - 2.8, -5.8, -1.2], [cableGap + 2.8, -3.4, 1.2], 'timber', 0.4);
  for (const side of [-1, 1]) {
    const x = side * cableGap;
    // Rope lashed round where the leg meets the beam, then the pulley in its cheeks.
    ball([side * 2.8, -4.6, 0], 1.2, 'rope', Math.PI, 8);
    box([x - 1.05, -3.8, -1], [x - 0.65, -0.8, 1], 'timber', 0.15);
    box([x + 0.65, -3.8, -1], [x + 1.05, -0.8, 1], 'timber', 0.15);
    wheel([x, -1.8, 0], [1, 0, 0], 1.8, 0.55, 'deadWood');
    ball([x, -1.8, 0], 0.5, 'stoneDark');
  }
  // A lantern hanging from the middle of the beam.
  rod([0, -5.8, 0], [0, -7.6, 0], 0.08, 'stoneDark', 0.08, 4);
  box([-0.6, -9.2, -0.6], [0.6, -7.6, 0.6], 'lamp', 0.2);
  box([-0.8, -7.8, -0.8], [0.8, -7.4, 0.8], 'stoneDark', 0.15);
}, -cableHeight + 3.5);

/** A terminal: the wheel under a thatched hood on a timber post, the winch hut and its treadwheel behind. */
export const ropeStation = build((s, emit) => {
  const { box, lathe, rod } = s;
  const y = cableHeight,
    half = cableGap + 3,
    back = -22,
    front = cableGap + 3;
  drawDeck(s, -10, 20, 'stone', 'timber', 'timber');
  woodenWheel(s, 0);
  lathe(
    [0, -1, -19.5],
    [0, 1, 0],
    [
      [0, 0],
      [4.4, 0],
      [4.4, 2.2],
      [3.4, 3.2],
      [0, 3.2],
    ],
    'stone',
    10,
  );
  rod([0, 0, -19.5], [0, y + 3, -19.5], 2.4, 'timber', 2.1, 10);
  rod([0, y - 6, -19.5], [0, y + 2.5, -8], 0.8, 'timber', 0.8, 6); // a brace up to the hood
  hood(s, emit, half, back, front);

  // The winch hut, timber-framed under thatch.
  const [h0, h1] = [-37, -24];
  box([-8.5, -SINK, h0 - 1], [8.5, 0.6, h1 + 1], 'stone', 0.6);
  box([-7.5, 0, h0], [7.5, 9.5, h1], 'plaster', 0.4);
  for (const x of [-7.5, 7.5]) for (const z of [h0, h1]) box([x - 0.5, 0.4, z - 0.5], [x + 0.5, 9.7, z + 0.5], 'timber', 0.2);
  box([-7.5, 4.4, h1 - 0.35], [7.5, 5, h1 + 0.35], 'timber', 0.15);
  box([-1.6, 0.4, h1 - 0.2], [1.6, 6.6, h1 + 0.4], 'timber', 0.3);
  box([3.4, 5.6, h1 - 0.2], [5.4, 7.6, h1 + 0.3], 'lamp', 0.15);
  slabRoof(placed(emit, 0, [0, 0, (h0 + h1) / 2]), 9.2, (h1 - h0) / 2 + 1.6, 8.8, 15.6, 'thatch', 1.8);

  // The treadwheel beside it, that winds the rope: a tall wheel on an axle between two trestles.
  const wheelAt: Vec = [-14, 9, -30],
    R = 8;
  lathe(
    wheelAt,
    [1, 0, 0],
    [
      [R - 1.2, -1.8],
      [R, -1.8],
      [R, 1.8],
      [R - 1.2, 1.8],
      [R - 1.2, -1.8],
    ],
    'timber',
    22,
  );
  for (let k = 0; k < 6; k++) {
    const a = (k * Math.PI) / 3;
    rod(
      [wheelAt[0], wheelAt[1], wheelAt[2]],
      [wheelAt[0], wheelAt[1] + (R - 0.6) * Math.sin(a), wheelAt[2] + (R - 0.6) * Math.cos(a)],
      0.45,
      'deadWood',
      0.4,
      5,
    );
  }
  rod([wheelAt[0] - 3, wheelAt[1], wheelAt[2]], [wheelAt[0] + 6.5, wheelAt[1], wheelAt[2]], 0.7, 'stoneDark', 0.7, 8);
  for (const dx of [-3, 3])
    for (const dz of [-4, 4]) {
      rod([wheelAt[0] + dx, -SINK, wheelAt[2] + dz], [wheelAt[0] + dx, wheelAt[1], wheelAt[2]], 0.6, 'timber', 0.5, 6);
    }
});

/** Where two lifts meet: a wheel for each under one long hood, its posts beside the middle, a hut to the side. */
export const ropeMiddleStation = build((s, emit) => {
  const { box, lathe, rod } = s;
  const y = cableHeight,
    half = middleGap / 2,
    hoodHalf = cableGap + 2.5,
    end = half + cableGap + 3;
  drawDeck(s, -half - 12, half + 12, 'stone', 'timber', 'timber');
  woodenWheel(s, -half);
  woodenWheel(s, half);
  for (const side of [-1, 1]) {
    lathe(
      [side * hoodHalf, -1, 0],
      [0, 1, 0],
      [
        [0, 0],
        [3.4, 0],
        [3.4, 2.2],
        [2.6, 3.2],
        [0, 3.2],
      ],
      'stone',
      10,
    );
    rod([side * hoodHalf, 0, 0], [side * hoodHalf, y + 3, 0], 2.1, 'timber', 1.8, 10);
  }
  hood(s, emit, hoodHalf + 0.5, -end, end);
  box([15.5, -SINK, -7.5], [29, 0.6, 7.5], 'stone', 0.6);
  box([16, 0, -6.5], [28, 9.5, 6.5], 'plaster', 0.4);
  for (const x of [16, 28]) for (const z of [-6.5, 6.5]) box([x - 0.5, 0.4, z - 0.5], [x + 0.5, 9.7, z + 0.5], 'timber', 0.2);
  box([15.7, 0.4, -1.8], [16.4, 6.6, 1.8], 'timber', 0.3);
  box([20, 5.4, 6.2], [24, 7.6, 6.8], 'lamp', 0.15);
  placed(emit, Math.PI / 2, [22, 0, 0]).prism(
    [
      [-8, 9.2],
      [8, 9.2],
      [0, 15],
    ],
    -7.4,
    7.4,
    'thatch',
  );
});

/** The rope through the points, round in a closed loop. */
export const ropeLoop = (points: Vec[]): Mesh => cableLoop(points, 'rope', 0.55);

/*
 * The rope lift's other carriers, each the counterpart of a steel one (liftModel.ts), to its
 * measurements: a swing bench for the chair, a little timber-framed cabin for the gondola, a wooden
 * T-bar on a spool of rope. Their riders are the fantasy skier, hooded, on wooden skis.
 */

/** A swing bench, its grip on the rope at the origin: hung on four ropes from a yoke, a blanket on the seat. */
function drawRopeChair({ ball, box, rod }: Shapes) {
  const seat = SEAT_Y;
  box([-1.1, -1.4, -2.2], [1.1, 1.4, 2.2], 'timber', 0.5);
  rod([0, -1, 0], [0, -3.4, 0], 0.4, 'stoneDark', 0.4, 6); // an iron hook down to the yoke
  box([-6.8, -4.6, -0.8], [6.8, -3.2, 0.8], 'timber', 0.4);
  ball([0, -3.9, 0], 1.1, 'rope', Math.PI, 8);
  for (const side of [-1, 1]) {
    const x = side * 6.3;
    for (const z of [-3, 3]) rod([x, -3.9, 0], [x, seat - 0.8, z], 0.32, 'rope', 0.32, 6);
    ball([x, -3.9, 0], 0.75, 'rope', Math.PI, 8);
    // The backrest's posts, leaning back.
    rod([side * 5.9, seat - 0.8, -3.2], [side * 5.9, seat + 6, -4.3], 0.42, 'timber', 0.42, 6);
  }
  box([-6.6, seat - 1.7, -3.4], [6.6, seat - 0.4, 3.6], 'timber', 0.4);
  box([-5.6, seat - 0.6, -3.1], [5.6, seat, 3.3], 'banner', 0.5);
  box([-6.2, seat + 1.4, -4.2], [6.2, seat + 2.8, -3.3], 'timber', 0.4, 0.12);
  box([-6.2, seat + 3.8, -4.5], [6.2, seat + 5.2, -3.6], 'timber', 0.4, 0.12);
  // The bar across the front, lashed to the front ropes where they pass, with a plank for the skis under it.
  const barY = -13.8,
    barZ = (3 * (-3.9 - barY)) / (-3.9 - seat + 0.8);
  rod([-6.3, barY, barZ], [6.3, barY, barZ], 0.45, 'deadWood', 0.45, 8);
  for (const side of [-1, 1]) {
    ball([side * 6.3, barY, barZ], 0.65, 'rope', Math.PI, 8);
    rod([side * 5.2, barY, barZ], [side * 5.2, -22, 3.2], 0.2, 'rope', 0.2, 5);
  }
  box([-5.6, -22.6, 2.2], [5.6, -21.9, 4.2], 'timber', 0.25);
}

export const ropeChair = build(drawRopeChair);
export const riddenRopeChair = buildRidden(drawRopeChair, 'chair', 'fantasy');

/**
 * A cabin, its grip on the rope at the origin, built like the cottages: plaster walls to the sill in
 * a timber frame, open windows above, a slate roof with its ridge along the rope, a lantern at the
 * front, wooden skis in the rack at the back.
 */
function drawRopeCabin(s: Shapes, emit: Emit, skis: boolean) {
  const { ball, box, prism, rod } = s;
  const { half: w, depth: d, floor, sill } = CABIN;
  const eave = -6.4,
    ridge = -3.2;
  box([-1.1, -1.4, -2.2], [1.1, 1.4, 2.2], 'timber', 0.5);
  rod([0, -1, 0], [0, ridge, 0], 0.5, 'stoneDark', 0.5, 6);
  ball([0, -1.6, 0], 0.8, 'stoneDark', Math.PI, 8);
  // The walls, the frame round them, and a plank ceiling.
  box([-w, floor - 1.4, -d], [w, sill, d], 'plaster', 0.3);
  box([-w - 0.3, floor - 1.9, -d - 0.3], [w + 0.3, floor - 0.8, d + 0.3], 'timber', 0.25);
  box([-w - 0.3, sill - 0.3, -d - 0.3], [w + 0.3, sill + 0.5, d + 0.3], 'timber', 0.25);
  box([-w - 0.3, eave - 0.6, -d - 0.3], [w + 0.3, eave + 0.2, d + 0.3], 'timber', 0.25);
  for (const x of [-w, w]) for (const z of [-d, d]) box([x - 0.55, floor - 1.4, z - 0.55], [x + 0.55, eave, z + 0.55], 'timber', 0.2);
  for (const z of [-d, d]) {
    box([-0.4, sill, z - 0.4], [0.4, eave, z + 0.4], 'timber', 0.15);
    for (const side of [-1, 1])
      rod([side * w, floor - 0.6, z + Math.sign(z) * 0.1], [side * (w - 3), sill, z + Math.sign(z) * 0.1], 0.3, 'timber', 0.3, 6);
    // The gable, in plaster under the slates, with its king post.
    const [z0, z1] = z > 0 ? [d - 0.3, d + 0.1] : [-d - 0.1, -d + 0.3];
    prism(
      [
        [-w, eave],
        [w, eave],
        [0, ridge - 0.5],
      ],
      z0,
      z1,
      'plaster',
    );
    rod([0, eave, z + Math.sign(z) * 0.2], [0, ridge - 0.6, z + Math.sign(z) * 0.2], 0.3, 'timber', 0.3, 6);
  }
  slabRoof(placed(emit, Math.PI / 2), d + 1.1, w + 1.3, eave, ridge, 'slate', 1.2);
  placed(emit, Math.PI / 2).box([-d - 1.1, ridge + 0.2, -0.8], [d + 1.1, ridge + 1.3, 0.8], 'stoneDark', 0.4);
  // The door on the right, hung on iron, and a ring to pull it.
  box([w - 0.1, floor - 0.8, -2.2], [w + 0.35, sill - 0.4, 2.2], 'timber', 0.2);
  for (const y of [floor + 0.4, sill - 1.8]) box([w + 0.2, y, -2], [w + 0.5, y + 0.5, 0.6], 'stoneDark', 0.1);
  ball([w + 0.5, floor + 3, 1.4], 0.35, 'stoneDark', Math.PI, 6);
  // A lantern on a bracket from the front gable.
  rod([0, eave + 0.8, d + 0.2], [0, eave + 0.8, d + 1.8], 0.18, 'stoneDark', 0.18, 4);
  rod([0, eave + 0.8, d + 1.8], [0, eave - 0.6, d + 1.8], 0.08, 'stoneDark', 0.08, 4);
  box([-0.55, eave - 2.2, d + 1.25], [0.55, eave - 0.7, d + 2.35], 'lamp', 0.2);
  box([-0.75, eave - 0.9, d + 1.05], [0.75, eave - 0.5, d + 2.55], 'stoneDark', 0.15);
  // Two benches facing each other, a blanket on yours.
  for (const side of [-1, 1]) {
    const [z0, z1] = side < 0 ? [-d + 0.6, -1.2] : [3.4, d - 0.6];
    box([-w + 0.6, SEAT_Y - 1.6, z0], [w - 0.6, SEAT_Y - 0.5, z1], 'timber', 0.3);
    box([-w + 0.6, SEAT_Y - 0.5, side * (d - 0.6)], [w - 0.6, SEAT_Y + 4.5, side * (d - 1.4)], 'timber', 0.3);
  }
  box([0.4, SEAT_Y - 0.6, -d + 0.8], [w - 0.8, SEAT_Y, -1.3], 'banner', 0.4);
  // The rack at the back: two pegs on a rail, and your wooden skis.
  box([-3.8, sill - 3.4, -d - 1.1], [3.8, sill - 2.8, -d - 0.3], 'timber', 0.2);
  for (const x of [-2.6, 3.4]) rod([x, floor, -d - 0.3], [x, floor, -d - 1.6], 0.35, 'timber', 0.35, 5);
  if (skis) {
    for (const x of [1.2, 2.5]) {
      box([x - 0.42, floor - 0.4, -d - 1.6], [x + 0.42, floor + 10.4, -d - 1.2], 'woodSki', 0.15);
      rod([x, floor + 10.2, -d - 1.4], [x, floor + 11.4, -d - 2.2], 0.36, 'woodSki', 0.2, 6);
    }
  }
}

export const ropeCabin = build((s, emit) => drawRopeCabin(s, emit, false));
export const riddenRopeCabin = buildRidden((s, emit) => drawRopeCabin(s, emit, true), 'cabin', 'fantasy');

/** The T-bar in wood: a spool of rope in iron cheeks, a staff for the stem, a pole wrapped in leather. */
const WOODEN_TBAR: TBarColors = {
  grip: 'timber',
  drum: 'deadWood',
  hub: 'stoneDark',
  strap: 'rope',
  stem: 'staff',
  sleeve: 'rope',
  bar: 'timber',
  pad: 'glove',
};
export const ropeTBar = build((s) => drawTBar(s, TBAR_OUT.empty, WOODEN_TBAR));
export const riddenRopeTBar = buildRidden((s) => drawTBar(s, TBAR_OUT.ridden, WOODEN_TBAR), 'standing', 'fantasy', TBAR_STRETCH_BELOW);

/**
 * The gondola's tower, the steel one's counterpart: a tapering stone pier, banded, mossy on top, with
 * a timber beam across it and two pulleys under each rope, and a lantern on its front.
 */
export const stonePier = build(({ ball, box, lathe, rod, wheel }) => {
  const foot = -cableHeight,
    top = -6.6;
  lathe(
    [0, foot - 1, 0],
    [0, 1, 0],
    [
      [0, 0],
      [5.6, 0],
      [5.6, 2.6],
      [4.2, 3.4],
      [0, 3.4],
    ],
    'stoneDark',
    8,
  );
  lathe(
    [0, foot, 0],
    [0, 1, 0],
    [
      [0, 0],
      [3.8, 0],
      [2.7, top - foot],
      [0, top - foot],
    ],
    'stone',
    8,
  );
  for (const y of [-19, -12]) {
    const r = 3.8 + ((2.7 - 3.8) * (y - foot)) / (top - foot) + 0.25;
    lathe(
      [0, y, 0],
      [0, 1, 0],
      [
        [0, 0],
        [r, 0],
        [r, 0.9],
        [0, 0.9],
      ],
      'stoneDark',
      8,
    );
  }
  lathe(
    [0, top - 0.4, 0],
    [0, 1, 0],
    [
      [0, 0],
      [3.2, 0],
      [3, 1.2],
      [0, 1.4],
    ],
    'moss',
    8,
  );
  box([-cableGap + 1.6, -5.6, -1.4], [cableGap - 1.6, -3.4, 1.4], 'timber', 0.4);
  for (const side of [-1, 1]) {
    const x = side * cableGap;
    rod([side * 2.4, -13, 0], [side * (cableGap - 2.6), -5.4, 0], 0.55, 'timber', 0.5, 6);
    box([side * (cableGap - 1.8), -4.8, -1.2], [x - side * 0.8, -2.4, 1.2], 'timber', 0.3);
    box([x - 1.1, -3.6, -4.2], [x - 0.7, -0.8, 4.2], 'timber', 0.15);
    box([x + 0.7, -3.6, -4.2], [x + 1.1, -0.8, 4.2], 'timber', 0.15);
    for (const z of [-2, 2]) {
      wheel([x, -1.7, z], [1, 0, 0], 1.7, 0.5, 'deadWood');
      ball([x, -1.7, z], 0.45, 'stoneDark');
    }
  }
  rod([0, -10, 2.6], [0, -10, 4.4], 0.16, 'stoneDark', 0.16, 4);
  box([-0.6, -12.2, 3.8], [0.6, -10.6, 5], 'lamp', 0.2);
  box([-0.8, -10.8, 3.6], [0.8, -10.3, 5.2], 'stoneDark', 0.15);
}, -cableHeight + 3.5);

/** The T-bar's tower: one timber post on a stone footing, a braced beam, a pulley under each rope, a little roof on top. */
export const ropePost = build(({ ball, box, lathe, rod, wheel }) => {
  const foot = -cableHeight;
  lathe(
    [0, foot - 1, 0],
    [0, 1, 0],
    [
      [0, 0],
      [3, 0],
      [3, 2.4],
      [2.2, 3.2],
      [0, 3.2],
    ],
    'stone',
    8,
  );
  rod([0, foot, 0], [0, -2.4, 0], 1.2, 'timber', 0.95, 8);
  lathe(
    [0, -2.6, 0],
    [0, 1, 0],
    [
      [0, 0],
      [1.9, 0],
      [0, 2.6],
    ],
    'slate',
    6,
  );
  box([-cableGap + 1.6, -4.4, -1], [cableGap - 1.6, -2.6, 1], 'timber', 0.4);
  ball([0, -3.5, 0], 1.5, 'rope', Math.PI, 8);
  for (const side of [-1, 1]) {
    const x = side * cableGap;
    rod([side * 0.8, -11, 0], [side * (cableGap - 3), -4.4, 0], 0.45, 'timber', 0.4, 6);
    box([side * (cableGap - 1.8), -4, -0.9], [x - side * 0.7, -2.2, 0.9], 'timber', 0.3);
    box([x - 1.05, -3.6, -1], [x - 0.65, -0.8, 1], 'timber', 0.15);
    box([x + 0.65, -3.6, -1], [x + 1.05, -0.8, 1], 'timber', 0.15);
    wheel([x, -1.8, 0], [1, 0, 0], 1.8, 0.55, 'deadWood');
    ball([x, -1.8, 0], 0.5, 'stoneDark');
  }
}, -cableHeight + 3.5);
