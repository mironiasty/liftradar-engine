// The 3D lift, and solid trees and houses, built from solid shapes in code. Coordinates are model units: one is a pixel of the
// wide view, like every cartoon size, with x to the model's right, y up, z forward (the way it
// travels). Shapes are closed and may overlap.

import { LOOK } from "./look.ts";
import { rgb } from "./common.ts";
import { TORSO, head, hips, torso } from "./parts.ts";

export const MESH_FLOATS = 16; // per vertex: position + stretch, normal, color, outline direction

export type Mesh = { data: Float32Array; count: number }; // `count` vertices, three per triangle

export type Color = keyof typeof PALETTE;
export type Vec = readonly [number, number, number];
export type Corner = readonly [Vec, Vec]; // a position and its normal

const PALETTE = {
  ...LOOK.colors, ...LOOK.skierLook, ...LOOK.sports, ...LOOK.fantasy, snow: "#fafcff", seat: LOOK.chair.seat,
  pine: LOOK.toon.pine, pineShade: LOOK.toon.pineShade, trunk: LOOK.toon.trunk,
  // The houses' other roofs, as the flat houses have them (toonFigures.ts).
  roofOrange: "#e0803f", roofBrown: "#995c47",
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
    const lo = a.map((v, i) => Math.min(v, b[i]));
    const hi = a.map((v, i) => Math.max(v, b[i]));
    const r = Math.max(0.01, Math.min(corner, ...lo.map((v, i) => (hi[i] - v) / 2)));
    const stops = (i: number) => [lo[i], lo[i] + r, hi[i] - r, hi[i]];
    const [c, s] = [Math.cos(tilt), Math.sin(tilt)];
    const mid = lo.map((v, i) => (v + hi[i]) / 2);
    const lean = ([x, y, z]: Vec): Vec => [x, y * c + z * s, z * c - y * s];
    const point = (q: number[]): Corner => {
      const inner = q.map((v, i) => Math.min(hi[i] - r, Math.max(lo[i] + r, v))) as unknown as Vec;
      const n = unit(sub(q as unknown as Vec, inner));
      return [add(mid as unknown as Vec, lean(sub(add(inner, times(n, r)), mid as unknown as Vec))), lean(n)];
    };
    const out: Corner[] = [];
    for (let axis = 0; axis < 3; axis++) {
      const [u, v] = [(axis + 1) % 3, (axis + 2) % 3];
      for (const face of [lo[axis], hi[axis]]) {
        const at = (i: number, j: number) => {
          const q: number[] = [];
          q[axis] = face;
          q[u] = stops(u)[i];
          q[v] = stops(v)[j];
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
    emit(out, color, Math.min(...lo.map((v, i) => (hi[i] - v) / 2)));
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
      const [dr, da] = [r - profile[i][0], a - profile[i][1]];
      const length = Math.hypot(dr, da) || 1;
      return [da / length, -dr / length] as const;
    });
    const out: Corner[] = [];
    for (let i = 0; i < pieces.length; i++) {
      const blended = (k: number) => {
        const near = smooth ? [pieces[Math.max(k - 1, 0)], pieces[Math.min(k, pieces.length - 1)]] : [pieces[i]];
        return [near.reduce((sum, n) => sum + n[0], 0), near.reduce((sum, n) => sum + n[1], 0)] as const;
      };
      const at = (k: number, side: number): Corner => {
        const angle = (2 * Math.PI * side) / sides;
        const round = add(times(u, Math.cos(angle)), times(v, Math.sin(angle)));
        const [nr, na] = blended(k);
        return [add(add(from, times(round, profile[k][0])), times(w, profile[k][1])), unit(add(times(round, nr), times(w, na)))];
      };
      for (let j = 0; j < sides; j++) quad(out, at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j));
    }
    emit(out, color, Math.max(...profile.map(([radius]) => radius)));
  };

  /** A round bar from a to b, thinning from radius ra to rb. */
  const rod = (a: Vec, b: Vec, ra: number, color: Color, rb = ra, sides = 10) => {
    const length = Math.hypot(...sub(b, a));
    lathe(a, sub(b, a), [[0, 0], [ra, 0], [rb, length], [0, length]], color, sides);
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
    points.slice(1).forEach((p, i) => rod(points[i], p, r, color));
    points.slice(1, -1).forEach(p => ball(p, r, color));
  };

  /** A wheel on the axle `axis` through `at`, with a groove in its rim for the cable. */
  const wheel = (at: Vec, axis: Vec, r: number, half: number, color: Color) => {
    lathe(at, axis, [[0, -half], [r, -half], [r * 0.82, 0], [r, half], [0, half]], color, 14);
  };

  /** A convex outline of [x, y] pairs, counter-clockwise, stretched from z0 to z1. */
  const prism = (outline: (readonly [number, number])[], z0: number, z1: number, color: Color) => {
    const out: Corner[] = [];
    const ring = (z: number) => outline.map(([x, y]) => [x, y, z] as Vec);
    const [back, front] = [ring(z0), ring(z1)];
    outline.forEach((_, i) => {
      const j = (i + 1) % outline.length;
      const n = unit(cross(sub(back[j], back[i]), [0, 0, 1]));
      const corner = (p: Vec): Corner => [p, n];
      quad(out, corner(back[i]), corner(back[j]), corner(front[j]), corner(front[i]));
    });
    for (let i = 1; i + 1 < outline.length; i++) {
      out.push([front[0], [0, 0, 1]], [front[i], [0, 0, 1]], [front[i + 1], [0, 0, 1]]);
      out.push([back[0], [0, 0, -1]], [back[i + 1], [0, 0, -1]], [back[i], [0, 0, -1]]);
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
  box([-1.1, -1.4, -2.6], [1.1, 1.5, 2.6], "wheel", 0.6);
  pipe([[0, -1, 0], [0, -4, -1.2], [0, -8, -5], [0, -15.5, -5.4], [0, -19.4, -3.4], [0, -19.4, 0.6]], 0.7, "steel");
  // Bench and backrest, each place its own cushion.
  box([-5.6, SEAT_Y - 1.6, -3.2], [5.6, SEAT_Y - 0.7, 3.2], "steel", 0.4);
  for (const side of [-1, 1]) {
    box([side * 0.2, SEAT_Y - 1, -3.2], [side * 5.4, SEAT_Y, 3.6], "seat", 0.7);
    box([side * 0.2, SEAT_Y, -4.2], [side * 5.4, SEAT_Y + 6, -3], "seat", 0.6, 0.12);
    // The safety bar is down, with the footrest hanging from it.
    pipe([[side * 5.8, SEAT_Y + 2.4, -3.4], [side * 5.8, SEAT_Y + 3.2, 3.4], [0, SEAT_Y + 3.2, 3.4]], 0.42, "steel");
    pipe([[0, SEAT_Y - 4.6, 3.8], [side * 4.6, SEAT_Y - 4.6, 3.8]], 0.42, "steel");
    ball([side * 5.8, SEAT_Y + 2.4, -3.4], 0.7, "wheel");
  }
  rod([0, SEAT_Y + 3.2, 3.4], [0, SEAT_Y - 4.6, 3.8], 0.42, "steel");
}

/**
 * You, sitting on the right of the chair, drawn with `at(offset)`: shapes moved by `offset` and
 * brought down to the rider's scale. The body is the skier's (parts.ts).
 */
function drawRider(at: (offset: Vec) => Shapes) {
  const x = SEAT_X;
  const hip = SEAT_Y + 1.6;
  const { box, ball, pipe, rod } = at([0, 0, 0]);
  for (const side of [-1, 1]) {
    const leg = x + side * 1.6;
    pipe([[leg, hip, -1.4], [leg, hip + 0.2, 3.4], [leg, hip - 6, 4.1]], 1.35, "leg");
    box([leg - 1.3, hip - 8.4, 2.6], [leg + 1.3, hip - 6.2, 6.8], "gear", 0.9);
    box([leg - 0.65, hip - 9, -4], [leg + 0.65, hip - 8.4, 12], "ski", 0.25);
    rod([leg, hip - 8.7, 12], [leg, hip - 7.7, 14], 0.55, "ski", 0.3, 6);
    // A hand on the bar.
    const arm = x + side * 3.2;
    const shoulder = hip + 5;
    pipe([[x + side * 2.7, shoulder, -1.6], [arm, shoulder - 2.6, 0.8], [arm, hip + 3.4, 4.3]], 1, "torso");
    ball([arm, hip + 3.3, 4.6], 1.15, "gear");
  }
  hips(at([x, hip, -1.6]));
  torso(at([x, hip, -1.6]));
  head("helmet")(at([x, hip + TORSO, -1.6]));
}

export const chair = build(drawChair);

/**
 * One mesh with a carrier and you on it, so the rider's outline doesn't cross the seat. A carrier
 * has its grip on the cable at the origin and a seat whose top is SEAT_Y, with room at SEAT_X.
 */
export function buildRidden(drawCarrier: (s: Shapes, emit: Emit) => void): Mesh {
  return build((s, emit) => {
    drawCarrier(s, emit);
    // The rider is drawn at chair scale, and brought down to the size of the skier on the slope.
    const pivot: Vec = [SEAT_X, SEAT_Y, -1.5];
    const small = (p: Vec) => add(pivot, times(sub(p, pivot), RIDER_SCALE));
    drawRider(offset => shapes((corners, color, thickness) =>
      emit(corners.map(([p, n]) => [small(add(p, offset)), n]), color, thickness * RIDER_SCALE)));
  });
}
export { SEAT_X, SEAT_Y };

export const riddenChair = buildRidden(drawChair);

/**
 * A pylon with the middle of its crossarm under the cables at the origin, `cableHeight` above the
 * ground. Its foot stretches down to any height. A beam of wheels carries each cable.
 */
export const pylon = build(({ box, ball, lathe, pipe, rod, wheel }) => {
  const foot = -cableHeight;
  lathe([0, foot - 1, 0], [0, 1, 0], [[0, 0], [5.4, 0], [5.4, 2.2], [3.6, 3.2], [0, 3.2]], "concrete", 14);
  rod([0, foot, 0], [0, -4.4, 0], 2.5, "tower", 1.6, 14);
  lathe([0, -9, 0], [0, 1, 0], [[0, 0], [2.3, 0], [2.3, 0.9], [0, 0.9]], "crossarm", 14);
  box([-cableGap - 2.2, -5.9, -2], [cableGap + 2.2, -3.7, 2], "crossarm", 0.8);
  for (const side of [-1, 1]) {
    const x = side * cableGap;
    pipe([[side * 1.4, -12, 0], [side * cableGap * 0.75, -5.4, 0]], 0.65, "tower");
    box([x - 0.9, -3.9, -1.1], [x + 0.9, -2.4, 1.1], "wheel", 0.4);
    box([x - 1.15, -2.7, -6.8], [x - 0.75, -0.9, 6.8], "steel", 0.15);
    box([x + 0.75, -2.7, -6.8], [x + 1.15, -0.9, 6.8], "steel", 0.15);
    for (const z of [-5, -1.7, 1.7, 5]) {
      wheel([x, -1.7, z], [1, 0, 0], 1.7, 0.6, "wheel");
      ball([x, -1.7, z], 0.5, "steel");
    }
  }
}, -cableHeight + 3.5);

/** A loading deck from z0 to z1, with a rail along each side. */
export function drawDeck({ box, pipe, rod }: Shapes, z0: number, z1: number, base: Color = "concrete", top: Color = "deck", rail: Color = "tower") {
  box([-15.5, -3, z0 - 1], [15.5, 0.2, z1 + 1], base, 1);
  box([-14.8, 0, z0], [14.8, 1.4, z1], top, 0.6);
  const posts = Math.round((z1 - z0 - 4) / 6.5);
  for (const side of [-1, 1]) {
    for (let k = 0; k <= posts; k++) {
      const z = z0 + 2 + ((z1 - z0 - 4) * k) / posts;
      rod([side * 14.2, 1.4, z], [side * 14.2, 5, z], 0.35, rail, 0.35, 6);
    }
    pipe([[side * 14.2, 5, z0 + 2], [side * 14.2, 5, z1 - 2]], 0.4, rail);
  }
}

/** A bullwheel at z, at cable height: a rim the cable runs round, on spokes. */
function drawBullwheel({ lathe, rod }: Shapes, z: number) {
  const y = cableHeight, r = cableGap;
  lathe([0, y, z], [0, 1, 0], [[r - 1.7, -0.9], [r + 0.4, -0.9], [r + 0.1, 0], [r + 0.4, 0.9], [r - 1.7, 0.9], [r - 1.7, -0.9]], "wheel", 28);
  for (let k = 0; k < 6; k++) {
    const a = (k * Math.PI) / 3;
    rod([0, y, z], [(r - 1) * Math.cos(a), y, z + (r - 1) * Math.sin(a)], 0.55, "crossarm");
  }
  lathe([0, y - 1.8, z], [0, 1, 0], [[0, 0], [2.2, 0], [2.2, 1.2], [1.3, 2], [1.3, 5], [0, 5]], "steel", 14);
}

/**
 * A terminal standing on the ground at the origin, with the cables leaving along +z from the
 * bullwheel, whose axle is at the origin too. Chairs swing round under the hood, so everything
 * that holds the wheel up stands behind it, out of their way: a column, and the operator's hut.
 */
export const station = build(shapes => {
  const { box, ball, lathe, rod, prism } = shapes;
  const y = cableHeight, r = cableGap;
  const hoodHalf = r + 2.5, hoodBack = -20, hoodFront = r + 3;
  const column = -17;

  drawDeck(shapes, -10, 20);
  drawBullwheel(shapes, 0);

  // The hood over it, on a column: a red roof, so it stands out from the snow, with snow on the ridge.
  lathe([0, -1, column], [0, 1, 0], [[0, 0], [5, 0], [5, 2.2], [3.6, 3.2], [0, 3.2]], "concrete", 16);
  rod([0, 0, column], [0, y + 4, column], 3, "tower", 2.6, 16);
  box([-hoodHalf + 0.6, y + 2.4, hoodBack + 0.6], [hoodHalf - 0.6, y + 3.8, hoodFront - 0.6], "wall", 0.6);
  box([-hoodHalf, y + 3.2, hoodBack], [hoodHalf, y + 6, hoodFront], "roof", 1.2);
  prism([[-hoodHalf, y + 5.8], [hoodHalf, y + 5.8], [0, y + 9.6]], hoodBack, hoodFront, "roof");
  prism([[-3.4, y + 8.2], [3.4, y + 8.2], [0, y + 10]], hoodBack - 0.2, hoodFront + 0.2, "snow");

  // The hut behind it, under a big snow-capped roof.
  const [hutBack, hutFront] = [-33, -20];
  box([-8, -3, hutBack - 1], [8, 0.2, hutFront + 1], "concrete", 1);
  box([-7, 0, hutBack], [7, 10.5, hutFront], "wall", 0.7);
  box([-2, 0.2, hutBack - 0.3], [2, 7.5, hutBack + 1], "deck", 0.4); // the door
  ball([1.2, 3.9, hutBack - 0.25], 0.35, "wheel");
  for (const side of [-1, 1]) {
    box([side * 6.7, 4.2, hutBack + 2.5], [side * 7.3, 8, hutFront - 2.5], "window", 0.3);
    box([side * 2.8, 4.4, hutFront - 0.4], [side * 5.8, 8, hutFront + 0.25], "window", 0.3);
  }
  prism([[-9.4, 10.2], [9.4, 10.2], [0, 16.6]], hutBack - 1.6, hutFront + 1.6, "roof");
  prism([[-4.4, 13.5], [4.4, 13.5], [0, 17.2]], hutBack - 1.8, hutFront + 1.8, "snow");
});

/**
 * Where two lifts meet: one long roof over a bullwheel for each, with the ground at the origin, the
 * lower lift arriving from -z and the upper leaving along +z. The two columns stand beside the
 * middle, clear of the chairs going round either wheel, and the hut stands to the side.
 */
export const middleStation = build(shapes => {
  const { box, lathe, rod, prism } = shapes;
  const y = cableHeight, half = LOOK.lift3d.middleGap / 2;
  const hoodHalf = cableGap + 2.5, hoodEnd = half + cableGap + 3;

  drawDeck(shapes, -half - 12, half + 12);
  drawBullwheel(shapes, -half);
  drawBullwheel(shapes, half);
  for (const side of [-1, 1]) {
    lathe([side * hoodHalf, -1, 0], [0, 1, 0], [[0, 0], [3.6, 0], [3.6, 2.2], [2.8, 3.2], [0, 3.2]], "concrete", 14);
    rod([side * hoodHalf, 0, 0], [side * hoodHalf, y + 4, 0], 2.4, "tower", 2, 14);
  }
  box([-hoodHalf + 0.6, y + 2.4, -hoodEnd + 0.6], [hoodHalf - 0.6, y + 3.8, hoodEnd - 0.6], "wall", 0.6);
  box([-hoodHalf, y + 3.2, -hoodEnd], [hoodHalf, y + 6, hoodEnd], "roof", 1.2);
  prism([[-hoodHalf, y + 5.8], [hoodHalf, y + 5.8], [0, y + 9.6]], -hoodEnd, hoodEnd, "roof");
  prism([[-3.4, y + 8.2], [3.4, y + 8.2], [0, y + 10]], -hoodEnd - 0.2, hoodEnd + 0.2, "snow");

  // The operator's hut, beside the deck.
  box([15.5, -3, -7.5], [29, 0.2, 7.5], "concrete", 1);
  box([16, 0, -6.5], [28, 10, 6.5], "wall", 0.7);
  box([15.7, 0.2, -2], [17, 7.5, 2], "deck", 0.4);
  box([20, 4.2, 6.2], [25, 8, 6.8], "window", 0.3);
  box([20, 4.2, -6.8], [25, 8, -6.2], "window", 0.3);
  prism([[14.2, 9.8], [29.8, 9.8], [22, 15.6]], -8, 8, "roof");
  prism([[18.6, 12.8], [25.4, 12.8], [22, 16.2]], -8.2, 8.2, "snow");
});

/** A cable through the points, which go round in a closed loop. */
export function cableLoop(points: Vec[], color: Color = "wheel", r = 0.42): Mesh {
  return build(({ rod }) => {
    points.forEach((p, i) => rod(p, points[(i + 1) % points.length], r, color, r, 6));
  }, -Infinity, 0);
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
  const size = PROP_SIZE, w = size * 0.34, sides = 8;
  rod([0, -SINK, 0], [0, size * 0.24, 0], size * 0.05, "trunk", size * 0.05, 6);
  const tiers = [
    { top: 0.66, height: 0.52, half: w, color: "pineShade" },
    { top: 0.84, height: 0.42, half: w * 0.78, color: "pine" },
    { top: 1, height: 0.34, half: w * 0.56, color: "pine" },
  ] as const;
  for (const { top, height, half, color } of tiers) {
    const [bottom, peak] = [(top - height) * size, top * size];
    lathe([0, bottom, 0], [0, 1, 0], [[0, 0], [half, 0], [0, peak - bottom]], color, sides);
  }
  if (!snowy) return;
  // A cap on each of the top two tiers, a little wider than the tier where it sits.
  for (const [{ top, height, half }, from] of [[tiers[2], 0.84], [tiers[1], 0.56]] as const) {
    const [peak, bottom] = [top * size, (top - height) * size];
    const y = from * size, r = (half * (peak - y)) / (peak - bottom) * 1.06;
    lathe([0, y, 0], [0, 1, 0], [[0, 0], [r, 0], [0, peak - y + 0.25]], "snow", sides);
  }
}

/** A house, as toonFigures.ts draws it: white walls, a window and a door at the front, a pitched roof. */
function drawHouse({ box, prism }: Shapes, roof: Color) {
  const size = PROP_SIZE, w = size * 0.36, depth = size * 0.3, wall = size * 0.48;
  box([-w, -SINK, -depth], [w, wall, depth], "wall", size * 0.03);
  box([-w * 0.35 - size * 0.08, size * 0.17, depth - 0.3], [-w * 0.35 + size * 0.08, size * 0.35, depth + 0.3], "window", 0.2);
  box([w * 0.42 - size * 0.08, 0, depth - 0.3], [w * 0.42 + size * 0.08, size * 0.3, depth + 0.3], "deck", 0.2);
  // The roof: its ridge runs front to back, so the front shows the gable, as the flat house does.
  prism([[-w * 1.4, wall - 0.4], [w * 1.4, wall - 0.4], [0, size * 0.92]], -depth - 0.8, depth + 0.8, roof);
}

export const pine = build(s => drawPine(s, false));
export const snowyPine = build(s => drawPine(s, true));
/** The three roof colors of the flat houses, by their `shade`: under 0.4, under 0.75, the rest. */
export const houses = (["roof", "roofOrange", "roofBrown"] as const).map(roof => build(s => drawHouse(s, roof)));
