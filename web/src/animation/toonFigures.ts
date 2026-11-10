// The flat figures (trees, houses, the marker over you),
// drawn as signed distance shapes: bold parts with soft shading, a thick ink outline, and a thin
// white halo so they read on snow. Shape helpers return vec4(rgb, distance): the color of the part
// under the point and its signed distance (negative inside); `finish` turns that into a pixel.
// The marker uses quad uv (-1..1, y up), the rest pixels (y up).

import * as d from 'typegpu/data';
import * as std from 'typegpu/std';
import { hexToVec3 } from './common.ts';
import { LOOK } from './look.ts';

const OUTLINE = hexToVec3(LOOK.toon.ink);
const DARK = hexToVec3(LOOK.colors.boots);
const METAL = hexToVec3(LOOK.colors.steel);
const WALL = hexToVec3(LOOK.colors.wall);
const ROOF = hexToVec3(LOOK.colors.roof);
const WINDOW = hexToVec3(LOOK.colors.window);
const WOOD = hexToVec3(LOOK.colors.deck);
const PINE = hexToVec3(LOOK.toon.pine);
const PINE_DARK = hexToVec3(LOOK.toon.pineShade);
const TRUNK = hexToVec3(LOOK.toon.trunk);
const SNOW_CAP = hexToVec3(LOOK.models.snow);
const ROOF_ORANGE = hexToVec3(LOOK.models.roofOrange);
const ROOF_BROWN = hexToVec3(LOOK.models.roofBrown);

/** Distance from p to the segment a-b. */
const segmentDistance = (p: d.v2f, a: d.v2f, b: d.v2f) => {
  'use gpu';
  const ab = b.sub(a);
  const t = std.clamp(std.dot(p.sub(a), ab) / std.max(std.dot(ab, ab), 0.000001), 0, 1);
  return std.length(p.sub(a.add(ab.mul(t))));
};

/** Distance from p to a capsule from a (radius ra) to b (radius rb). */
const taperedDistance = (p: d.v2f, a: d.v2f, b: d.v2f, ra: number, rb: number) => {
  'use gpu';
  const ab = b.sub(a);
  const t = std.clamp(std.dot(p.sub(a), ab) / std.max(std.dot(ab, ab), 0.000001), 0, 1);
  return std.length(p.sub(a.add(ab.mul(t)))) - std.mix(ra, rb, t);
};

/** Distance from p to a box centred at c with half size h and rounded corners r. */
const boxDistance = (p: d.v2f, c: d.v2f, h: d.v2f, corner: number) => {
  'use gpu';
  const r = d.f32(corner);
  const q = std.abs(p.sub(c)).sub(h).add(r);
  return std.length(std.max(q, d.vec2f(0, 0))) + std.min(std.max(q.x, q.y), 0) - r;
};

/** Distance from p to a triangle with its top at `top`, half as wide as `w` at `height` below. */
const triangleDistance = (p: d.v2f, top: d.v2f, w: number, height: number) => {
  'use gpu';
  const q = d.vec2f(std.abs(p.x - top.x), p.y - top.y);
  const n = std.normalize(d.vec2f(height, w));
  return std.max(std.dot(q, n), -q.y - height);
};

/** How much of a pixel a shape at signed distance `dist` covers; `aa` is one pixel in the same units. */
const coverage = (dist: number, aa: number) => {
  'use gpu';
  return 1 - std.smoothstep(-aa * 0.5, aa * 0.5, dist);
};

/** Flat cartoon color: a brighter middle and a touch of shade toward a part's edge. */
const plump = (base: d.v3f, dist: number, thickness: number) => {
  'use gpu';
  const inner = std.clamp(-dist / std.max(thickness, 0.0001), 0, 1);
  return base.mul(std.mix(0.84, 1.06, std.smoothstep(0.1, 0.45, inner)));
};

/** Paint a part over what is there: `under` is vec4(rgb, distance so far). */
const paint = (under: d.v4f, color: d.v3f, dist: number, thickness: number, aa: number) => {
  'use gpu';
  const rgb = std.mix(under.xyz, plump(color, dist, thickness), coverage(dist, aa));
  return d.vec4f(rgb, std.min(under.w, dist));
};

/** Nothing painted yet: the outline color, infinitely far from any part. */
const blank = () => {
  'use gpu';
  return d.vec4f(OUTLINE, 1000);
};

/** The final pixel (straight alpha): parts, then an ink outline `ink` wide, then a white halo. */
const finish = (shape: d.v4f, aa: number, ink: number) => {
  'use gpu';
  const outline = std.max(ink, aa * 0.75);
  const halo = std.max(ink * 0.7, aa * 0.7);
  const rgb = std.mix(d.vec3f(1, 1, 1), shape.xyz, coverage(shape.w - outline, aa));
  return d.vec4f(rgb, coverage(shape.w - outline - halo, aa));
};

/**
 * The bottom of a ski pole pointing down at the bottom of the quad: a steel spike, a round basket
 * seen a little from above, with spokes that turn with `spin`, and the shaft going up.
 */
export const polePointer = (p: d.v2f, spin: number, shaft: d.v3f, aa: number) => {
  'use gpu';
  const basket = d.vec2f(0, -0.34);
  const size = d.vec2f(0.5, 0.17);
  const q = p.sub(basket);
  const ring = (std.length(q.div(size)) - 1) * size.y;
  let s = blank();
  s = paint(s, METAL, taperedDistance(p, d.vec2f(0, -0.34), d.vec2f(0, -0.88), 0.085, 0.015), 0.05, aa);
  s = paint(s, DARK, ring, 0.14, aa);
  let spokes = d.f32(1000);
  for (let k = 0; k < 3; k++) {
    const angle = spin + (k * Math.PI) / 3;
    const spoke = d.vec2f(std.cos(angle) * size.x, std.sin(angle) * size.y).mul(0.82);
    spokes = std.min(spokes, segmentDistance(p, basket.sub(spoke), basket.add(spoke)) - 0.018);
  }
  s = paint(s, METAL, spokes, 0.02, aa);
  s = paint(s, shaft, boxDistance(p, d.vec2f(0, 0.28), d.vec2f(0.1, 0.62), 0.1), 0.1, aa);
  return finish(s, aa, 0.05);
};

/** A little house `size` tall, standing on `g`, its roof one of a few warm colors by `shade`, 0 to 1. */
export const houseFigure = (p: d.v2f, g: d.v2f, size: number, shade: number, aa: number) => {
  'use gpu';
  const q = p.sub(g);
  const w = size * 0.36;
  let s = blank();
  s = paint(s, WALL, boxDistance(q, d.vec2f(0, size * 0.24), d.vec2f(w, size * 0.24), size * 0.03), size * 0.1, aa);
  s = paint(s, WINDOW, boxDistance(q, d.vec2f(-w * 0.35, size * 0.26), d.vec2f(size * 0.08, size * 0.09), 0.1), size * 0.05, aa);
  s = paint(s, WOOD, boxDistance(q, d.vec2f(w * 0.42, size * 0.15), d.vec2f(size * 0.08, size * 0.15), 0.1), size * 0.05, aa);
  const roof = std.mix(std.mix(ROOF, ROOF_ORANGE, std.step(0.4, shade)), ROOF_BROWN, std.step(0.75, shade));
  s = paint(s, roof, triangleDistance(q, d.vec2f(0, size * 0.92), w * 1.4, size * 0.44), size * 0.12, aa);
  return finish(s, aa, std.max(size * 0.025, 0.35));
};

/** A pine `size` tall, standing on `g`, with snow on it if `snowy` is 1. */
export const pineTree = (p: d.v2f, g: d.v2f, size: number, snowy: number, aa: number) => {
  'use gpu';
  const q = p.sub(g);
  const w = size * 0.34;
  let s = blank();
  s = paint(s, TRUNK, boxDistance(q, d.vec2f(0, size * 0.1), d.vec2f(size * 0.05, size * 0.12), 0.3), size * 0.05, aa);
  const low = triangleDistance(q, d.vec2f(0, size * 0.66), w, size * 0.52);
  const mid = triangleDistance(q, d.vec2f(0, size * 0.84), w * 0.78, size * 0.42);
  const top = triangleDistance(q, d.vec2f(0, size), w * 0.56, size * 0.34);
  s = paint(s, PINE_DARK, low, size * 0.2, aa);
  s = paint(s, PINE, mid, size * 0.16, aa);
  s = paint(s, PINE, top, size * 0.12, aa);
  // Snow on the top of each tier.
  if (snowy > 0.5) {
    s = paint(s, SNOW_CAP, std.max(top, size * 0.84 - q.y), size * 0.05, aa);
    s = paint(s, SNOW_CAP, std.max(mid, std.max(size * 0.56 - q.y, q.y - size * 0.62)), size * 0.03, aa);
  }
  return finish(s, aa, std.max(size * 0.025, 0.35));
};
