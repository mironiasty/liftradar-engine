// The 3D lift, and solid trees and houses, built from solid shapes in code. Coordinates are model units: one is a pixel of the
// wide view, like every cartoon size, with x to the model's right, y up, z forward (the way it
// travels). Shapes are closed and may overlap.

import { rgb } from './common.ts';
import { LOOK } from './look.ts';
import { DRESS, type Dress, head, hips, TORSO, torso } from './parts.ts';

export const MESH_FLOATS = 16; // per vertex: position + stretch, normal, color, outline direction

export type Mesh = { data: Float32Array; count: number }; // `count` vertices, three per triangle

export type Color = keyof typeof PALETTE;
export type Vec = readonly [number, number, number];
export type Corner = readonly [Vec, Vec]; // a position and its normal

const PALETTE = {
  ...LOOK.colors,
  ...LOOK.skierLook,
  ...LOOK.sports,
  ...LOOK.fantasy,
  ...LOOK.lifts,
  snow: '#fafcff',
  seat: LOOK.chair.seat,
  pine: LOOK.toon.pine,
  pineShade: LOOK.toon.pineShade,
  trunk: LOOK.toon.trunk,
  // The houses' other roofs, as the flat houses have them (toonFigures.ts).
  roofOrange: '#e0803f',
  roofBrown: '#995c47',
};

const add = (a: Vec, b: Vec): Vec => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
const sub = (a: Vec, b: Vec): Vec => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const times = (a: Vec, k: number): Vec => [a[0] * k, a[1] * k, a[2] * k];
const cross = (a: Vec, b: Vec): Vec => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const unit = (a: Vec): Vec => times(a, 1 / (Math.hypot(...a) || 1));

/** Everything a model is drawn with. */
export function shapes(emit: (corners: Corner[], color: Color, thickness: number) => void) {
  const quad = (out: Corner[], a: Corner, b: Corner, c: Corner, d: Corner) => out.push(a, b, c, a, c, d);

  /** A box between two opposite corners, with its edges rounded by `corner`, leaning back by `tilt` radians. */
  const box = (a: Vec, b: Vec, color: Color, corner = 0.7, tilt = 0) => {
    const lo = a.map((v, i) => Math.min(v, b[i]!));
    const hi = a.map((v, i) => Math.max(v, b[i]!));
    const r = Math.max(0.01, Math.min(corner, ...lo.map((v, i) => (hi[i]! - v) / 2)));
    const stops = (i: number) => [lo[i], lo[i]! + r, hi[i]! - r, hi[i]];
    const [c, s] = [Math.cos(tilt), Math.sin(tilt)];
    const mid = lo.map((v, i) => (v + hi[i]!) / 2);
    const lean = ([x, y, z]: Vec): Vec => [x, y * c + z * s, z * c - y * s];
    const point = (q: number[]): Corner => {
      const inner = q.map((v, i) => Math.min(hi[i]! - r, Math.max(lo[i]! + r, v))) as unknown as Vec;
      const n = unit(sub(q as unknown as Vec, inner));
      return [add(mid as unknown as Vec, lean(sub(add(inner, times(n, r)), mid as unknown as Vec))), lean(n)];
    };
    const out: Corner[] = [];
    for (let axis = 0; axis < 3; axis++) {
      const [u, v] = [(axis + 1) % 3, (axis + 2) % 3];
      for (const face of [lo[axis]!, hi[axis]!]) {
        const at = (i: number, j: number) => {
          const q: number[] = [];
          q[axis] = face;
          q[u] = stops(u)[i]!;
          q[v] = stops(v)[j]!;
          return point(q);
        };
        for (let i = 0; i < 3; i++) {
          for (let j = 0; j < 3; j++) {
            if (face === hi[axis]) quad(out, at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
            else quad(out, at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j));
          }
        }
      }
    }
    emit(out, color, Math.min(...lo.map((v, i) => (hi[i]! - v) / 2)));
  };

  /**
   * A shape turned around the line from `from` along `axis`. `profile` is [radius, along] pairs; it
   * goes up the outside, so it starts at the bottom. `smooth` blends the normals between its pieces.
   */
  const lathe = (from: Vec, axis: Vec, profile: (readonly [number, number])[], color: Color, sides = 12, smooth = false) => {
    const w = unit(axis);
    const u = unit(cross(Math.abs(w[1]) < 0.9 ? [0, 1, 0] : [1, 0, 0], w));
    const v = cross(w, u);
    const pieces = profile.slice(1).map(([r, a], i) => {
      const [dr, da] = [r - profile[i]![0], a - profile[i]![1]];
      const length = Math.hypot(dr, da) || 1;
      return [da / length, -dr / length] as const;
    });
    const out: Corner[] = [];
    for (let i = 0; i < pieces.length; i++) {
      const blended = (k: number) => {
        const near = smooth ? [pieces[Math.max(k - 1, 0)]!, pieces[Math.min(k, pieces.length - 1)]!] : [pieces[i]!];
        return [near.reduce((sum, n) => sum + n[0], 0), near.reduce((sum, n) => sum + n[1], 0)] as const;
      };
      const at = (k: number, side: number): Corner => {
        const angle = (2 * Math.PI * side) / sides;
        const round = add(times(u, Math.cos(angle)), times(v, Math.sin(angle)));
        const [nr, na] = blended(k);
        return [add(add(from, times(round, profile[k]![0])), times(w, profile[k]![1])), unit(add(times(round, nr), times(w, na)))];
      };
      for (let j = 0; j < sides; j++) quad(out, at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j));
    }
    emit(out, color, Math.max(...profile.map(([radius]) => radius)));
  };

  /** A round bar from a to b, thinning from radius ra to rb. */
  const rod = (a: Vec, b: Vec, ra: number, color: Color, rb = ra, sides = 10) => {
    const length = Math.hypot(...sub(b, a));
    lathe(
      a,
      sub(b, a),
      [
        [0, 0],
        [ra, 0],
        [rb, length],
        [0, length],
      ],
      color,
      sides,
    );
  };

  const ball = (at: Vec, r: number, color: Color, top = Math.PI, sides = 12) => {
    const steps = 8;
    const profile = Array.from({ length: steps + 1 }, (_, i) => {
      const a = (top * (steps - i)) / steps;
      return [r * Math.sin(a), r * Math.cos(a)] as const;
    });
    lathe(at, [0, 1, 0], profile, color, sides, true);
  };

  /** Round bars through the points, with a joint at each bend. */
  const pipe = (points: Vec[], r: number, color: Color) => {
    points.slice(1).forEach((p, i) => {
      rod(points[i]!, p, r, color);
    });
    points.slice(1, -1).forEach((p) => {
      ball(p, r, color);
    });
  };

  /** A wheel on the axle `axis` through `at`, with a groove in its rim for the cable. */
  const wheel = (at: Vec, axis: Vec, r: number, half: number, color: Color) => {
    lathe(
      at,
      axis,
      [
        [0, -half],
        [r, -half],
        [r * 0.82, 0],
        [r, half],
        [0, half],
      ],
      color,
      14,
    );
  };

  /** A convex outline of [x, y] pairs, counter-clockwise, stretched from z0 to z1. */
  const prism = (outline: (readonly [number, number])[], z0: number, z1: number, color: Color) => {
    const out: Corner[] = [];
    const ring = (z: number) => outline.map(([x, y]) => [x, y, z] as Vec);
    const [back, front] = [ring(z0), ring(z1)];
    outline.forEach((_, i) => {
      const j = (i + 1) % outline.length;
      const n = unit(cross(sub(back[j]!, back[i]!), [0, 0, 1]));
      const corner = (p: Vec): Corner => [p, n];
      quad(out, corner(back[i]!), corner(back[j]!), corner(front[j]!), corner(front[i]!));
    });
    for (let i = 1; i + 1 < outline.length; i++) {
      out.push([front[0]!, [0, 0, 1]], [front[i]!, [0, 0, 1]], [front[i + 1]!, [0, 0, 1]]);
      out.push([back[0]!, [0, 0, -1]], [back[i + 1]!, [0, 0, -1]], [back[i]!, [0, 0, -1]]);
    }
    emit(out, color, 2);
  };

  return { box, lathe, rod, ball, pipe, wheel, prism };
}

export type Shapes = ReturnType<typeof shapes>;
export type Emit = Parameters<typeof shapes>[0];

/**
 * Writes shapes into `floats`. Vertices below `stretchBelow` move down with an instance's stretch.
 * The outline is `ink` times as wide as usual, and thinner on thin parts so it doesn't drown them.
 * `bone` (normal.w) is the rigid part a vertex moves with, and `tint` (color.w) 1 where a figure's
 * own color replaces the palette's.
 */
function emitter(floats: number[], stretchBelow = -Infinity, ink = 1, bone = 0, tint = 0): Emit {
  return (corners, color, thickness) => {
    // The outline pushes a shape out along the normals, averaged where corners meet, so it stays closed.
    const width = ink * Math.min(1, Math.max(0.4, thickness / 1.3));
    const key = ([x, y, z]: Vec) => `${x.toFixed(3)},${y.toFixed(3)},${z.toFixed(3)}`;
    const summed = new Map<string, Vec>();
    for (const [p, n] of corners) summed.set(key(p), add(summed.get(key(p)) ?? [0, 0, 0], n));
    const [r, g, b] = rgb(PALETTE[color]);
    for (const [p, n] of corners) {
      floats.push(...p, p[1] < stretchBelow ? 1 : 0, ...n, bone, r, g, b, tint, ...times(unit(summed.get(key(p))!), width), 0);
    }
  };
}

/** Puts a model's shapes into a mesh. */
export function build(draw: (s: Shapes, emit: Emit) => void, stretchBelow = -Infinity, ink = 1): Mesh {
  const floats: number[] = [];
  const emit = emitter(floats, stretchBelow, ink);
  draw(shapes(emit), emit);
  return { data: new Float32Array(floats), count: floats.length / MESH_FLOATS };
}

/** A posable model: each part is drawn in its bone's own frame, with the joint at the origin. */
export function buildParts(parts: { bone: number; tint?: boolean; draw: (s: Shapes) => void }[]): Mesh {
  const floats: number[] = [];
  for (const { bone, tint, draw } of parts) draw(shapes(emitter(floats, -Infinity, 1, bone, tint ? 1 : 0)));
  return { data: new Float32Array(floats), count: floats.length / MESH_FLOATS };
}

const { cableHeight, cableGap } = LOOK.lift3d;
const SEAT_Y = -17; // the top of the seat, below the cable
const SEAT_X = 2.9; // the middle of a place on the bench
const RIDER_SCALE = LOOK.skierMesh.scale; // the same person as the skier on the slope

/** A chair, with its grip on the cable at the origin: a two-seat bench on a hanger that passes behind it. */
function drawChair({ box, ball, pipe, rod }: Shapes) {
  box([-1.1, -1.4, -2.6], [1.1, 1.5, 2.6], 'wheel', 0.6);
  pipe(
    [
      [0, -1, 0],
      [0, -4, -1.2],
      [0, -8, -5],
      [0, -15.5, -5.4],
      [0, -19.4, -3.4],
      [0, -19.4, 0.6],
    ],
    0.7,
    'steel',
  );
  // Bench and backrest, each place its own cushion.
  box([-5.6, SEAT_Y - 1.6, -3.2], [5.6, SEAT_Y - 0.7, 3.2], 'steel', 0.4);
  for (const side of [-1, 1]) {
    box([side * 0.2, SEAT_Y - 1, -3.2], [side * 5.4, SEAT_Y, 3.6], 'seat', 0.7);
    box([side * 0.2, SEAT_Y, -4.2], [side * 5.4, SEAT_Y + 6, -3], 'seat', 0.6, 0.12);
    // The safety bar is down, with the footrest hanging from it.
    pipe(
      [
        [side * 5.8, SEAT_Y + 2.4, -3.4],
        [side * 5.8, SEAT_Y + 3.2, 3.4],
        [0, SEAT_Y + 3.2, 3.4],
      ],
      0.42,
      'steel',
    );
    pipe(
      [
        [0, SEAT_Y - 4.6, 3.8],
        [side * 4.6, SEAT_Y - 4.6, 3.8],
      ],
      0.42,
      'steel',
    );
    ball([side * 5.8, SEAT_Y + 2.4, -3.4], 0.7, 'wheel');
  }
  rod([0, SEAT_Y + 3.2, 3.4], [0, SEAT_Y - 4.6, 3.8], 0.42, 'steel');
}

/**
 * You, sitting on the right of the seat, drawn with `at(offset)`: shapes moved by `offset` and
 * brought down to the rider's scale. The body is the skier's (parts.ts), in `dress`. On a chair the
 * skis are on and the hands on the bar; in a cabin the skis are in the rack and the hands on the knees.
 */
function drawRider(at: (offset: Vec) => Shapes, seat: 'chair' | 'cabin', dress: Dress) {
  const c = DRESS[dress];
  const x = SEAT_X;
  const hip = SEAT_Y + 1.6;
  const { box, ball, pipe, rod } = at([0, 0, 0]);
  for (const side of [-1, 1]) {
    const leg = x + side * 1.6;
    pipe(
      [
        [leg, hip, -1.4],
        [leg, hip + 0.2, 3.4],
        [leg, hip - 6, 4.1],
      ],
      1.35,
      c.leg,
    );
    box([leg - 1.3, hip - 8.4, 2.6], [leg + 1.3, hip - 6.2, 6.8], c.boot, 0.9);
    const shoulder: Vec = [x + side * 2.7, hip + 5, -1.6];
    if (seat === 'chair') {
      box([leg - 0.65, hip - 9, -4], [leg + 0.65, hip - 8.4, 12], c.ski, 0.25);
      rod([leg, hip - 8.7, 12], [leg, hip - 7.7, 14], 0.55, c.ski, 0.3, 6);
      // A hand on the bar.
      const arm = x + side * 3.2;
      pipe([shoulder, [arm, shoulder[1] - 2.6, 0.8], [arm, hip + 3.4, 4.3]], 1, 'torso');
      ball([arm, hip + 3.3, 4.6], 1.15, c.glove);
    } else {
      // A hand on each knee.
      const hand: Vec = [x + side * 1.8, hip + 1.7, 2.8];
      pipe([shoulder, [x + side * 3.4, hip + 2.4, 0], hand], 1, 'torso');
      ball(hand, 1.15, c.glove);
    }
  }
  hips(at([x, hip, -1.6]), c.leg);
  torso(at([x, hip, -1.6]));
  head(dress === 'fantasy' ? 'hood' : 'helmet')(at([x, hip + TORSO, -1.6]));
}

/*
 * The T-bar: a spring box on the grip, a strap that it pays out, and a stem down to a crossbar, which
 * two skiers lean on from either side, standing on the snow. Pulled out it reaches the ground,
 * `cableHeight` below the cable; going back up empty it is wound in, high off the ground.
 */
const TBAR = { z: -0.6, half: 6.2, stem: 8.4, drumY: -4.4 };
const TBAR_X = 3.6; // the middle of the skier on the right of the bar
const TBAR_OUT = { ridden: 4.6, empty: 0.6 }; // how much strap is paid out
/** Vertices below this move down with an instance's stretch: the strap pays out to where the snow is. */
export const TBAR_STRETCH_BELOW = TBAR.drumY - 3.6;
export type TBarColors = Record<'grip' | 'drum' | 'hub' | 'strap' | 'stem' | 'sleeve' | 'bar' | 'pad', Color>;

/** A T-bar with `out` of its strap paid out, in the colors `c`. */
export function drawTBar({ ball, box, lathe, rod }: Shapes, out: number, c: TBarColors) {
  const { z, half, stem, drumY: y } = TBAR;
  box([-1.1, -1.4, -2.2], [1.1, 1.4, 2.2], c.grip, 0.6);
  // The spring box: a spool on an axle across the cable, the strap wound on it, held in two cheeks.
  rod([0, -1, 0], [0, -2.6, 0], 0.5, c.hub);
  box([-2.3, -3, -0.7], [2.3, -2.2, 0.7], c.hub, 0.3);
  for (const side of [-1, 1]) {
    box([side * 1.85 - 0.25, y - 0.7, -0.7], [side * 1.85 + 0.25, -2.4, 0.7], c.hub, 0.15);
    ball([side * 2.15, y, 0], 0.55, c.hub);
  }
  lathe(
    [-1.6, y, 0],
    [1, 0, 0],
    [
      [0, 0],
      [2.1, 0],
      [2.1, 0.5],
      [1.5, 0.5],
      [1.5, 2.7],
      [2.1, 2.7],
      [2.1, 3.2],
      [0, 3.2],
    ],
    c.drum,
    14,
  );
  lathe(
    [-1.1, y, 0],
    [1, 0, 0],
    [
      [0, 0],
      [1.85, 0],
      [1.85, 2.2],
      [0, 2.2],
    ],
    c.strap,
    14,
  );
  // The strap off the bottom of the spool, a shackle, then the stem with a grip on it.
  const end = y - 2.2 - out,
    bar = end - stem;
  rod([0, y - 1.85, 0], [0, end, z], 0.24, c.strap, 0.24, 6);
  ball([0, end, z], 0.65, c.hub);
  rod([0, end, z], [0, bar, z], 0.5, c.stem, 0.5, 8);
  rod([0, end - 2.2, z], [0, end - 5.6, z], 0.68, c.sleeve, 0.68, 8);
  // The crossbar, padded where the skiers lean on it.
  rod([-half, bar, z], [half, bar, z], 0.55, c.bar, 0.55, 10);
  ball([0, bar, z], 0.85, c.bar);
  for (const side of [-1, 1]) {
    rod([side * 1.3, bar, z], [side * (half - 0.4), bar, z], 0.9, c.pad, 0.9, 10);
    ball([side * half, bar, z], 0.75, c.pad);
  }
}

/**
 * You, standing on the snow on the right of the T-bar, the bar behind your seat, the inner hand on
 * the stem and the outer holding both poles off the snow behind. Drawn like the sitting rider.
 */
function drawStandingRider(at: (offset: Vec) => Shapes, dress: Dress) {
  const c = DRESS[dress];
  const x = TBAR_X,
    g = -cableHeight,
    z = 3,
    hip = g + 12;
  const { box, ball, pipe, rod } = at([0, 0, 0]);
  for (const side of [-1, 1]) {
    const leg = x + side * 1.7;
    pipe(
      [
        [leg, hip, z - 0.3],
        [leg, g + 6.9, z + 1.5],
        [leg, g + 1.6, z + 0.3],
      ],
      1.4,
      c.leg,
    );
    box([leg - 1.3, g + 0.6, z - 2], [leg + 1.3, g + 3, z + 2.3], c.boot, 0.9);
    box([leg - 0.65, g, z - 8.5], [leg + 0.65, g + 0.6, z + 9.5], c.ski, 0.25);
    rod([leg, g + 0.3, z + 9.4], [leg, g + 1.7, z + 11.2], 0.55, c.ski, 0.3, 6);
  }
  hips(at([x, hip, z]), c.leg);
  torso(at([x, hip, z]));
  head(dress === 'fantasy' ? 'hood' : 'helmet')(at([x, hip + TORSO, z]));
  // Where the stem is (x 0, TBAR.z) before the rider is brought down to scale about [x, g, 0].
  const onStem: Vec = [x - x / RIDER_SCALE, hip + 3.5, TBAR.z / RIDER_SCALE];
  pipe([[x - 2.7, hip + 5, z], [x - 3.6, hip + 2.8, z - 1.4], onStem], 1, 'torso');
  ball(onStem, 1.15, c.glove);
  const hand: Vec = [x + 3.8, hip - 0.8, z + 1.4];
  pipe([[x + 2.7, hip + 5, z], [x + 3.7, hip + 1.8, z - 0.2], hand], 1, 'torso');
  ball(hand, 1.15, c.glove);
  const back = unit([0.15, -0.6, -0.78]);
  for (const dx of [-0.35, 0.35]) {
    const grip = add(hand, [dx, 1.2, 0]);
    const tip = add(grip, times(back, LOOK.skierMesh.poleLength));
    rod(grip, tip, 0.42, c.pole);
    rod(add(tip, times(back, -1.6)), add(tip, times(back, -1.3)), 1, c.basket, 1, 8);
  }
}

export const chair = build(drawChair);

/**
 * One mesh with a carrier and you on it, so the rider's outline doesn't cross the seat. A carrier
 * has its grip on the cable at the origin and a seat whose top is SEAT_Y, with room at SEAT_X; a
 * T-bar (`standing`) has its bar where TBAR puts it, with the snow `cableHeight` below the cable.
 */
export function buildRidden(
  drawCarrier: (s: Shapes, emit: Emit) => void,
  pose: 'chair' | 'cabin' | 'standing' = 'chair',
  dress: Dress = 'modern',
  stretchBelow = -Infinity,
): Mesh {
  return build((s, emit) => {
    drawCarrier(s, emit);
    // The rider is drawn at chair scale, and brought down to the size of the skier on the slope.
    const pivot: Vec = pose === 'standing' ? [TBAR_X, -cableHeight, 0] : [SEAT_X, SEAT_Y, -1.5];
    const small = (p: Vec) => add(pivot, times(sub(p, pivot), RIDER_SCALE));
    const at = (offset: Vec) =>
      shapes((corners, color, thickness) =>
        emit(
          corners.map(([p, n]) => [small(add(p, offset)), n]),
          color,
          thickness * RIDER_SCALE,
        ),
      );
    if (pose === 'standing') drawStandingRider(at, dress);
    else drawRider(at, pose, dress);
  }, stretchBelow);
}
export { SEAT_X, SEAT_Y, TBAR_OUT };

export const riddenChair = buildRidden(drawChair);

/*
 * The gondola: a cabin for the ride up sitting down, skis in the rack outside. Its grip is on the
 * cable at the origin, like the chair's, and its bench top at SEAT_Y. Low walls with open windows
 * at the sides, so you show inside, and glass at the front and back.
 */
const CABIN = { half: 5.8, depth: 6, floor: -21.4, sill: -15.6, roof: -6.6 };

export { CABIN };

function drawGondola({ ball, box, rod }: Shapes, skis: boolean) {
  const { half: w, depth: d, floor, sill, roof } = CABIN;
  box([-1.1, -1.4, -2.6], [1.1, 1.5, 2.6], 'wheel', 0.6);
  // The hanger: a bar down from the grip onto a yoke along the roof.
  rod([0, -1, 0], [0, roof + 2, 0], 0.75, 'steel');
  ball([0, roof + 2, 0], 0.9, 'steel');
  box([-1.4, roof + 1.1, -3.6], [1.4, roof + 1.9, 3.6], 'steel', 0.35);
  // The roof, round-edged, and the body under the windows, with a cream band and a dark skirt.
  box([-w - 0.3, roof - 0.5, -d - 0.3], [w + 0.3, roof + 1.2, d + 0.3], 'cabin', 1.2);
  box([-w, floor - 1.6, -d], [w, sill, d], 'cabin', 1.4);
  box([-w - 0.15, sill - 2.4, -d - 0.15], [w + 0.15, sill - 1.4, d + 0.15], 'wall', 0.4);
  box([-w + 0.8, floor - 2.4, -d + 0.8], [w - 0.8, floor - 1.2, d - 0.8], 'wheel', 0.5);
  // Pillars at the corners and down the middle of the front and back, with glass either side.
  for (const x of [-w + 0.6, w - 0.6])
    for (const z of [-d + 0.6, d - 0.6]) box([x - 0.6, sill - 0.5, z - 0.6], [x + 0.6, roof, z + 0.6], 'cabin', 0.4);
  for (const z of [-d + 0.4, d - 0.4]) {
    box([-0.5, sill - 0.5, z - 0.4], [0.5, roof, z + 0.4], 'cabin', 0.3);
    box([-w + 1.2, sill, z - 0.15], [w - 1.2, roof - 0.2, z + 0.15], 'glass', 0.1);
    for (const side of [-1, 1]) box([side * 2.2 - 0.25, sill + 3.4, z - 0.3], [side * 2.2 + 0.25, roof - 1.2, z + 0.3], 'snow', 0.15); // a gleam
  }
  // The doors on the right, sliding apart, and a handle.
  for (const z of [-2.6, 0, 2.6]) box([w - 0.1, floor - 1, z - 0.12], [w + 0.2, sill - 2.6, z + 0.12], 'wheel', 0.08);
  ball([w + 0.2, floor + 3.2, -0.8], 0.35, 'wheel');
  // Two benches, facing each other.
  for (const side of [-1, 1]) {
    const [z0, z1] = side < 0 ? [-d + 0.6, -1.2] : [3.4, d - 0.6];
    box([-w + 0.6, SEAT_Y - 1.6, z0], [w - 0.6, SEAT_Y, z1], 'seat', 0.6);
    box([-w + 0.6, SEAT_Y, side * (d - 0.6)], [w - 0.6, SEAT_Y + 5, side * (d - 1.6)], 'seat', 0.6);
  }
  // The ski rack on the back, and your skis in it, standing on their tails.
  for (const y of [floor + 0.6, sill - 3.2]) box([-3.8, y, -d - 1.2], [3.8, y + 0.6, -d - 0.4], 'steel', 0.2);
  if (skis) {
    for (const x of [1.2, 2.5]) {
      box([x - 0.42, floor - 0.6, -d - 1.6], [x + 0.42, floor + 10.4, -d - 1.2], 'ski', 0.15);
      rod([x, floor + 10.2, -d - 1.4], [x, floor + 11.4, -d - 2.2], 0.36, 'ski', 0.2, 6);
    }
  }
}

export const gondola = build((s) => drawGondola(s, false));
/** A cabin with you sitting in it, as the ridden chair. */
export const riddenGondola = buildRidden((s) => drawGondola(s, true), 'cabin');

const STEEL_TBAR: TBarColors = {
  grip: 'wheel',
  drum: 'tbar',
  hub: 'steel',
  strap: 'wheel',
  stem: 'tbar',
  sleeve: 'gear',
  bar: 'tbar',
  pad: 'gear',
};
/** An empty T-bar, wound in. */
export const tBar = build((s) => drawTBar(s, TBAR_OUT.empty, STEEL_TBAR));
/** A T-bar pulled out to the snow, with you leaning on it. An instance's stretch pays out more strap. */
export const riddenTBar = buildRidden((s) => drawTBar(s, TBAR_OUT.ridden, STEEL_TBAR), 'standing', 'modern', TBAR_STRETCH_BELOW);

/**
 * A gondola's pylon, like the chair's but heavier: a thick column, and a long train of six wheels
 * under each cable, held from inside so the hangers pass, with a beacon on top.
 */
export const gondolaPylon = build(({ box, ball, lathe, rod, wheel }) => {
  const foot = -cableHeight;
  lathe(
    [0, foot - 1, 0],
    [0, 1, 0],
    [
      [0, 0],
      [6.4, 0],
      [6.4, 2.4],
      [4.4, 3.4],
      [0, 3.4],
    ],
    'concrete',
    16,
  );
  rod([0, foot, 0], [0, -6.4, 0], 3.2, 'tower', 2.3, 16);
  lathe(
    [0, -8.4, 0],
    [0, 1, 0],
    [
      [0, 0],
      [3, 0],
      [3, 1.2],
      [0, 1.2],
    ],
    'crossarm',
    16,
  );
  box([-cableGap + 1.6, -6.8, -2.4], [cableGap - 1.6, -3.6, 2.4], 'crossarm', 1);
  rod([0, -3.8, 0], [0, 3.4, 0], 0.35, 'steel', 0.35, 6);
  ball([0, 3.8, 0], 0.9, 'crossarm');
  for (const side of [-1, 1]) {
    const x = side * cableGap;
    rod([side * 1.8, -15, 0], [side * (cableGap - 2.4), -6.4, 0], 0.8, 'tower', 0.7, 10);
    box([side * (cableGap - 2.2), -5.6, -1.4], [x - side * 0.8, -2.2, 1.4], 'crossarm', 0.5);
    box([x - 1.2, -3, -9.8], [x - 0.8, -0.9, 9.8], 'steel', 0.15);
    box([x + 0.8, -3, -9.8], [x + 1.2, -0.9, 9.8], 'steel', 0.15);
    for (let k = 0; k < 6; k++) {
      const z = -8 + k * 3.2;
      wheel([x, -1.45, z], [1, 0, 0], 1.45, 0.6, 'wheel');
      ball([x, -1.45, z], 0.45, 'steel');
    }
  }
}, -cableHeight + 3.5);

/** A T-bar's pylon: a slim pole under a crossarm, braced, with two wheels under each cable. */
export const tBarPylon = build(({ box, ball, lathe, rod, wheel }) => {
  const foot = -cableHeight;
  lathe(
    [0, foot - 1, 0],
    [0, 1, 0],
    [
      [0, 0],
      [3.6, 0],
      [3.6, 2],
      [2.4, 3],
      [0, 3],
    ],
    'concrete',
    12,
  );
  rod([0, foot, 0], [0, -2.8, 0], 1.25, 'tower', 0.95, 12);
  ball([0, -2.8, 0], 1.05, 'tower');
  box([-cableGap + 1.6, -4.6, -1.1], [cableGap - 1.6, -2.8, 1.1], 'tbar', 0.6);
  for (const side of [-1, 1]) {
    const x = side * cableGap;
    rod([side * 0.9, -11.5, 0], [side * (cableGap - 3), -4.4, 0], 0.45, 'tower', 0.45, 8);
    box([side * (cableGap - 1.8), -4.2, -0.9], [x - side * 0.75, -2.2, 0.9], 'tbar', 0.3);
    box([x - 1.1, -2.8, -3.8], [x - 0.75, -0.9, 3.8], 'steel', 0.15);
    box([x + 0.75, -2.8, -3.8], [x + 1.1, -0.9, 3.8], 'steel', 0.15);
    for (const z of [-1.8, 1.8]) {
      wheel([x, -1.5, z], [1, 0, 0], 1.5, 0.55, 'wheel');
      ball([x, -1.5, z], 0.45, 'steel');
    }
  }
}, -cableHeight + 3.5);

/**
 * A pylon with the middle of its crossarm under the cables at the origin, `cableHeight` above the
 * ground. Its foot stretches down to any height. A beam of wheels carries each cable.
 */
export const pylon = build(({ box, ball, lathe, pipe, rod, wheel }) => {
  const foot = -cableHeight;
  lathe(
    [0, foot - 1, 0],
    [0, 1, 0],
    [
      [0, 0],
      [5.4, 0],
      [5.4, 2.2],
      [3.6, 3.2],
      [0, 3.2],
    ],
    'concrete',
    14,
  );
  rod([0, foot, 0], [0, -4.4, 0], 2.5, 'tower', 1.6, 14);
  lathe(
    [0, -9, 0],
    [0, 1, 0],
    [
      [0, 0],
      [2.3, 0],
      [2.3, 0.9],
      [0, 0.9],
    ],
    'crossarm',
    14,
  );
  box([-cableGap - 2.2, -5.9, -2], [cableGap + 2.2, -3.7, 2], 'crossarm', 0.8);
  for (const side of [-1, 1]) {
    const x = side * cableGap;
    pipe(
      [
        [side * 1.4, -12, 0],
        [side * cableGap * 0.75, -5.4, 0],
      ],
      0.65,
      'tower',
    );
    box([x - 0.9, -3.9, -1.1], [x + 0.9, -2.4, 1.1], 'wheel', 0.4);
    box([x - 1.15, -2.7, -6.8], [x - 0.75, -0.9, 6.8], 'steel', 0.15);
    box([x + 0.75, -2.7, -6.8], [x + 1.15, -0.9, 6.8], 'steel', 0.15);
    for (const z of [-5, -1.7, 1.7, 5]) {
      wheel([x, -1.7, z], [1, 0, 0], 1.7, 0.6, 'wheel');
      ball([x, -1.7, z], 0.5, 'steel');
    }
  }
}, -cableHeight + 3.5);

/** A loading deck from z0 to z1, with a rail along each side. */
export function drawDeck(
  { box, pipe, rod }: Shapes,
  z0: number,
  z1: number,
  base: Color = 'concrete',
  top: Color = 'deck',
  rail: Color = 'tower',
) {
  box([-15.5, -3, z0 - 1], [15.5, 0.2, z1 + 1], base, 1);
  box([-14.8, 0, z0], [14.8, 1.4, z1], top, 0.6);
  const posts = Math.round((z1 - z0 - 4) / 6.5);
  for (const side of [-1, 1]) {
    for (let k = 0; k <= posts; k++) {
      const z = z0 + 2 + ((z1 - z0 - 4) * k) / posts;
      rod([side * 14.2, 1.4, z], [side * 14.2, 5, z], 0.35, rail, 0.35, 6);
    }
    pipe(
      [
        [side * 14.2, 5, z0 + 2],
        [side * 14.2, 5, z1 - 2],
      ],
      0.4,
      rail,
    );
  }
}

/** A bullwheel at z, at cable height: a rim the cable runs round, on spokes. */
function drawBullwheel({ lathe, rod }: Shapes, z: number) {
  const y = cableHeight,
    r = cableGap;
  lathe(
    [0, y, z],
    [0, 1, 0],
    [
      [r - 1.7, -0.9],
      [r + 0.4, -0.9],
      [r + 0.1, 0],
      [r + 0.4, 0.9],
      [r - 1.7, 0.9],
      [r - 1.7, -0.9],
    ],
    'wheel',
    28,
  );
  for (let k = 0; k < 6; k++) {
    const a = (k * Math.PI) / 3;
    rod([0, y, z], [(r - 1) * Math.cos(a), y, z + (r - 1) * Math.sin(a)], 0.55, 'crossarm');
  }
  lathe(
    [0, y - 1.8, z],
    [0, 1, 0],
    [
      [0, 0],
      [2.2, 0],
      [2.2, 1.2],
      [1.3, 2],
      [1.3, 5],
      [0, 5],
    ],
    'steel',
    14,
  );
}

/**
 * A terminal standing on the ground at the origin, with the cables leaving along +z from the
 * bullwheel, whose axle is at the origin too. Chairs swing round under the hood, so everything
 * that holds the wheel up stands behind it, out of their way: a column, and the operator's hut.
 */
export const station = build((shapes) => {
  const { box, ball, lathe, rod, prism } = shapes;
  const y = cableHeight,
    r = cableGap;
  const hoodHalf = r + 2.5,
    hoodBack = -20,
    hoodFront = r + 3;
  const column = -17;

  drawDeck(shapes, -10, 20);
  drawBullwheel(shapes, 0);

  // The hood over it, on a column: a red roof, so it stands out from the snow, with snow on the ridge.
  lathe(
    [0, -1, column],
    [0, 1, 0],
    [
      [0, 0],
      [5, 0],
      [5, 2.2],
      [3.6, 3.2],
      [0, 3.2],
    ],
    'concrete',
    16,
  );
  rod([0, 0, column], [0, y + 4, column], 3, 'tower', 2.6, 16);
  box([-hoodHalf + 0.6, y + 2.4, hoodBack + 0.6], [hoodHalf - 0.6, y + 3.8, hoodFront - 0.6], 'wall', 0.6);
  box([-hoodHalf, y + 3.2, hoodBack], [hoodHalf, y + 6, hoodFront], 'roof', 1.2);
  prism(
    [
      [-hoodHalf, y + 5.8],
      [hoodHalf, y + 5.8],
      [0, y + 9.6],
    ],
    hoodBack,
    hoodFront,
    'roof',
  );
  prism(
    [
      [-3.4, y + 8.2],
      [3.4, y + 8.2],
      [0, y + 10],
    ],
    hoodBack - 0.2,
    hoodFront + 0.2,
    'snow',
  );

  // The hut behind it, under a big snow-capped roof.
  const [hutBack, hutFront] = [-33, -20];
  box([-8, -3, hutBack - 1], [8, 0.2, hutFront + 1], 'concrete', 1);
  box([-7, 0, hutBack], [7, 10.5, hutFront], 'wall', 0.7);
  box([-2, 0.2, hutBack - 0.3], [2, 7.5, hutBack + 1], 'deck', 0.4); // the door
  ball([1.2, 3.9, hutBack - 0.25], 0.35, 'wheel');
  for (const side of [-1, 1]) {
    box([side * 6.7, 4.2, hutBack + 2.5], [side * 7.3, 8, hutFront - 2.5], 'window', 0.3);
    box([side * 2.8, 4.4, hutFront - 0.4], [side * 5.8, 8, hutFront + 0.25], 'window', 0.3);
  }
  prism(
    [
      [-9.4, 10.2],
      [9.4, 10.2],
      [0, 16.6],
    ],
    hutBack - 1.6,
    hutFront + 1.6,
    'roof',
  );
  prism(
    [
      [-4.4, 13.5],
      [4.4, 13.5],
      [0, 17.2],
    ],
    hutBack - 1.8,
    hutFront + 1.8,
    'snow',
  );
});

/**
 * Where two lifts meet: one long roof over a bullwheel for each, with the ground at the origin, the
 * lower lift arriving from -z and the upper leaving along +z. The two columns stand beside the
 * middle, clear of the chairs going round either wheel, and the hut stands to the side.
 */
export const middleStation = build((shapes) => {
  const { box, lathe, rod, prism } = shapes;
  const y = cableHeight,
    half = LOOK.lift3d.middleGap / 2;
  const hoodHalf = cableGap + 2.5,
    hoodEnd = half + cableGap + 3;

  drawDeck(shapes, -half - 12, half + 12);
  drawBullwheel(shapes, -half);
  drawBullwheel(shapes, half);
  for (const side of [-1, 1]) {
    lathe(
      [side * hoodHalf, -1, 0],
      [0, 1, 0],
      [
        [0, 0],
        [3.6, 0],
        [3.6, 2.2],
        [2.8, 3.2],
        [0, 3.2],
      ],
      'concrete',
      14,
    );
    rod([side * hoodHalf, 0, 0], [side * hoodHalf, y + 4, 0], 2.4, 'tower', 2, 14);
  }
  box([-hoodHalf + 0.6, y + 2.4, -hoodEnd + 0.6], [hoodHalf - 0.6, y + 3.8, hoodEnd - 0.6], 'wall', 0.6);
  box([-hoodHalf, y + 3.2, -hoodEnd], [hoodHalf, y + 6, hoodEnd], 'roof', 1.2);
  prism(
    [
      [-hoodHalf, y + 5.8],
      [hoodHalf, y + 5.8],
      [0, y + 9.6],
    ],
    -hoodEnd,
    hoodEnd,
    'roof',
  );
  prism(
    [
      [-3.4, y + 8.2],
      [3.4, y + 8.2],
      [0, y + 10],
    ],
    -hoodEnd - 0.2,
    hoodEnd + 0.2,
    'snow',
  );

  // The operator's hut, beside the deck.
  box([15.5, -3, -7.5], [29, 0.2, 7.5], 'concrete', 1);
  box([16, 0, -6.5], [28, 10, 6.5], 'wall', 0.7);
  box([15.7, 0.2, -2], [17, 7.5, 2], 'deck', 0.4);
  box([20, 4.2, 6.2], [25, 8, 6.8], 'window', 0.3);
  box([20, 4.2, -6.8], [25, 8, -6.2], 'window', 0.3);
  prism(
    [
      [14.2, 9.8],
      [29.8, 9.8],
      [22, 15.6],
    ],
    -8,
    8,
    'roof',
  );
  prism(
    [
      [18.6, 12.8],
      [25.4, 12.8],
      [22, 16.2],
    ],
    -8.2,
    8.2,
    'snow',
  );
});

/** A cable through the points, which go round in a closed loop. */
export function cableLoop(points: Vec[], color: Color = 'wheel', r = 0.42): Mesh {
  return build(
    ({ rod }) => {
      points.forEach((p, i) => {
        rod(p, points[(i + 1) % points.length]!, r, color, r, 6);
      });
    },
    -Infinity,
    0,
  );
}

/*
 * Trees and houses, solid, in place of the flat ones (sprites.ts): the same shapes, so the two can be
 * compared. Each is PROP_SIZE units tall with its foot at the origin; an instance's size scales it.
 * The foot goes a little into the ground, so a prop on a slope doesn't float on its low side.
 */
export const PROP_SIZE = 12;
const SINK = 2.5;

/** A pine, as toonFigures.ts draws it: a trunk under three tiers, snow on the top two if `snowy`. */
function drawPine({ lathe, rod }: Shapes, snowy: boolean) {
  const size = PROP_SIZE,
    w = size * 0.34,
    sides = 8;
  rod([0, -SINK, 0], [0, size * 0.24, 0], size * 0.05, 'trunk', size * 0.05, 6);
  const tiers = [
    { top: 0.66, height: 0.52, half: w, color: 'pineShade' },
    { top: 0.84, height: 0.42, half: w * 0.78, color: 'pine' },
    { top: 1, height: 0.34, half: w * 0.56, color: 'pine' },
  ] as const;
  for (const { top, height, half, color } of tiers) {
    const [bottom, peak] = [(top - height) * size, top * size];
    lathe(
      [0, bottom, 0],
      [0, 1, 0],
      [
        [0, 0],
        [half, 0],
        [0, peak - bottom],
      ],
      color,
      sides,
    );
  }
  if (!snowy) return;
  // A cap on each of the top two tiers, a little wider than the tier where it sits.
  for (const [{ top, height, half }, from] of [
    [tiers[2], 0.84],
    [tiers[1], 0.56],
  ] as const) {
    const [peak, bottom] = [top * size, (top - height) * size];
    const y = from * size,
      r = ((half * (peak - y)) / (peak - bottom)) * 1.06;
    lathe(
      [0, y, 0],
      [0, 1, 0],
      [
        [0, 0],
        [r, 0],
        [0, peak - y + 0.25],
      ],
      'snow',
      sides,
    );
  }
}

/** A house, as toonFigures.ts draws it: white walls, a window and a door at the front, a pitched roof. */
function drawHouse({ box, prism }: Shapes, roof: Color) {
  const size = PROP_SIZE,
    w = size * 0.36,
    depth = size * 0.3,
    wall = size * 0.48;
  box([-w, -SINK, -depth], [w, wall, depth], 'wall', size * 0.03);
  box([-w * 0.35 - size * 0.08, size * 0.17, depth - 0.3], [-w * 0.35 + size * 0.08, size * 0.35, depth + 0.3], 'window', 0.2);
  box([w * 0.42 - size * 0.08, 0, depth - 0.3], [w * 0.42 + size * 0.08, size * 0.3, depth + 0.3], 'deck', 0.2);
  // The roof: its ridge runs front to back, so the front shows the gable, as the flat house does.
  prism(
    [
      [-w * 1.4, wall - 0.4],
      [w * 1.4, wall - 0.4],
      [0, size * 0.92],
    ],
    -depth - 0.8,
    depth + 0.8,
    roof,
  );
}

export const pine = build((s) => drawPine(s, false));
export const snowyPine = build((s) => drawPine(s, true));
/** The three roof colors of the flat houses, by their `shade`: under 0.4, under 0.75, the rest. */
export const houses = (['roof', 'roofOrange', 'roofBrown'] as const).map((roof) => build((s) => drawHouse(s, roof)));
