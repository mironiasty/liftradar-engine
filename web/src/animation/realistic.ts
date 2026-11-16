// The realistic map (docs/realistic-plan.md), for ski days: winter
// mountains lit as in nature. The terrain and the sky are lit in linear light and tone-mapped in
// their own shaders (terrainLayer.ts); the figures are still the cartoon ones. The numbers are
// look.json's `realistic`; dev/realistic.html moves the tuned ones with sliders. What is worked out
// once from the land (openness to the sky, hollows, the forest) is the core's.

import * as d from 'typegpu/data';
import * as std from 'typegpu/std';
import * as core from '../core/wasm/core.js';
import { LOOK } from './look.ts';

export const RealParams = d.struct({
  invViewProj: d.mat4x4f, // for the sky: the ray through each pixel
  exposure: d.f32,
  tonemap: d.f32, // 0 ACES, 1 AgX
  sunStrength: d.f32,
  skyStrength: d.f32,
  wrap: d.f32, // how far light wraps round the snow, as light scattered under its surface
  aoStrength: d.f32,
  rockFrom: d.f32, // steepness (1 - normal.y) where rock starts to show through
  rockTo: d.f32,
  gullySnow: d.f32, // how much more snow a hollow keeps, and a ridge loses
  northSnow: d.f32, // how much more snow north-facing slopes keep
  forest: d.f32, // how dark the forest makes the ground from afar (density from where the trees stand)
  detail: d.f32, // the noise finer than the grid: rock strata, wind ripples
  haze: d.f32, // aerial perspective: how quickly distant land fades into the sky
  sparkle: d.f32,
  pisteAccent: d.f32, // a thin line of the difficulty colour along a piste's edges
  pisteFill: d.f32, // the whole piste tinted its difficulty colour: 0 on a day (none), a resort on its own sets it; above 1 deeper
  groomed: d.f32, // how much brighter and smoother a piste's snow is
  sunDisc: d.f32,
  vignette: d.f32,
  hour: d.f32, // the sun as at this local hour, or as the day was skied when below 0 (read by the player)
});

type Tuning = Omit<d.Infer<typeof RealParams>, 'invViewProj'>;

/** The numbers being tuned, from look.json's `realistic.tuning`, changed in place by the slider page. */
export const REAL: Tuning = { pisteFill: 0, ...LOOK.realistic.tuning };

/** Slider ranges for dev/realistic.html. */
export const REAL_RANGES: Record<keyof Tuning, [number, number, number]> = {
  exposure: [0.3, 3, 0.05],
  tonemap: [0, 1, 1],
  sunStrength: [0, 8, 0.1],
  skyStrength: [0, 3, 0.05],
  wrap: [0, 1, 0.05],
  aoStrength: [0, 2, 0.05],
  rockFrom: [0.1, 0.9, 0.01],
  rockTo: [0.2, 1, 0.01],
  gullySnow: [0, 3, 0.05],
  northSnow: [0, 2, 0.05],
  forest: [0, 1, 0.05],
  detail: [0, 2, 0.05],
  haze: [0, 3, 0.05],
  sparkle: [0, 3, 0.05],
  pisteAccent: [0, 1, 0.05],
  pisteFill: [0, 3, 0.05],
  groomed: [0, 2, 0.05],
  sunDisc: [0, 3, 0.05],
  vignette: [0, 1, 0.05],
  hour: [-1, 18, 0.25],
};

/** The inverse of a column-major 4x4 matrix. */
export function invert4(m: ArrayLike<number>) {
  const [a00, a01, a02, a03, a10, a11, a12, a13, a20, a21, a22, a23, a30, a31, a32, a33] = Array.from(m) as number[] as [
    number,
    number,
    number,
    number,
    number,
    number,
    number,
    number,
    number,
    number,
    number,
    number,
    number,
    number,
    number,
    number,
  ];
  const b00 = a00 * a11 - a01 * a10;
  const b01 = a00 * a12 - a02 * a10;
  const b02 = a00 * a13 - a03 * a10;
  const b03 = a01 * a12 - a02 * a11;
  const b04 = a01 * a13 - a03 * a11;
  const b05 = a02 * a13 - a03 * a12;
  const b06 = a20 * a31 - a21 * a30;
  const b07 = a20 * a32 - a22 * a30;
  const b08 = a20 * a33 - a23 * a30;
  const b09 = a21 * a32 - a22 * a31;
  const b10 = a21 * a33 - a23 * a31;
  const b11 = a22 * a33 - a23 * a32;
  const det = b00 * b11 - b01 * b10 + b02 * b09 + b03 * b08 - b04 * b07 + b05 * b06;
  const k = det === 0 ? 0 : 1 / det;
  return d.mat4x4f(
    (a11 * b11 - a12 * b10 + a13 * b09) * k,
    (a02 * b10 - a01 * b11 - a03 * b09) * k,
    (a31 * b05 - a32 * b04 + a33 * b03) * k,
    (a22 * b04 - a21 * b05 - a23 * b03) * k,
    (a12 * b08 - a10 * b11 - a13 * b07) * k,
    (a00 * b11 - a02 * b08 + a03 * b07) * k,
    (a32 * b02 - a30 * b05 - a33 * b01) * k,
    (a20 * b05 - a22 * b02 + a23 * b01) * k,
    (a10 * b10 - a11 * b08 + a13 * b06) * k,
    (a01 * b08 - a00 * b10 - a03 * b06) * k,
    (a30 * b04 - a31 * b02 + a33 * b00) * k,
    (a21 * b02 - a20 * b04 - a23 * b00) * k,
    (a11 * b07 - a10 * b09 - a12 * b06) * k,
    (a00 * b09 - a01 * b07 + a02 * b06) * k,
    (a31 * b01 - a30 * b03 - a32 * b00) * k,
    (a20 * b03 - a21 * b01 + a22 * b00) * k,
  );
}

/**
 * The core's texture over the terrain square (core/trailrider-core/src/terrain_look.rs), `n` × `n`
 * RGBA8: r openness to the sky, g and b hollows close by and wider around, a forest density from
 * where `trees` stand (the terrain square `2 * halfM` metres a side, centred on the world origin).
 */
export function terrainLook(
  heights: Float32Array,
  n: number,
  halfM: number,
  trees: readonly { foot: readonly number[]; house?: boolean }[],
) {
  const xz = trees.filter((t) => !t.house).flatMap((t) => [t.foot[0]!, t.foot[2]!]);
  return core.terrainLook(heights, n, 2 * halfM, Float64Array.from(xz));
}

const [DETAIL_SIZE, DETAIL_CELLS, DETAIL_GAIN] = core.detailFrame() as unknown as [number, number, number];
/**
 * The core's detail tile (terrain_look.rs `detail_texture`), repeating: r smooth noise, `cells`
 * coarsest cells across; g and b its slope east and south per cell, `0.5 + slope * gain`; a white
 * noise, one value a texel, `size` texels a side.
 */
export const DETAIL = { size: DETAIL_SIZE, cells: DETAIL_CELLS, gain: DETAIL_GAIN, pixels: () => core.detailTexture() };

/** ACES filmic curve (Narkowicz's fit), then display-encoded. */
export const aces = (x: d.v3f) => {
  'use gpu';
  const a = x.mul(x.mul(2.51).add(0.03));
  const b = x.mul(x.mul(2.43).add(0.59)).add(0.14);
  return std.pow(std.clamp(a.div(b), d.vec3f(0), d.vec3f(1)), d.vec3f(1 / 2.2));
};

/** AgX (the minimal fit), which comes out display-encoded already. */
export const agx = (x: d.v3f) => {
  'use gpu';
  const inset = d.mat3x3f(0.842479, 0.0423282, 0.0423757, 0.0784336, 0.878469, 0.0784336, 0.0792237, 0.0791661, 0.879143);
  const outset = d.mat3x3f(1.196879, -0.0528969, -0.0529716, -0.0980209, 1.151903, -0.0980435, -0.0990297, -0.0989612, 1.151074);
  const v = std.clamp(std.log2(std.max(inset.mul(x), d.vec3f(1e-10))), d.vec3f(-12.47393), d.vec3f(4.026069));
  const t = v.add(12.47393).div(16.5);
  const t2 = t.mul(t);
  const t4 = t2.mul(t2);
  const curve = t4
    .mul(t2)
    .mul(15.5)
    .sub(t4.mul(t).mul(40.14))
    .add(t4.mul(31.96))
    .sub(t2.mul(t).mul(6.868))
    .add(t2.mul(0.4298))
    .add(t.mul(0.1191))
    .sub(0.00232);
  return std.clamp(outset.mul(curve), d.vec3f(0), d.vec3f(1));
};

/**
 * How the solid models and figures are lit: as cartoons (bands of light, an ink outline), or on the
 * realistic map like the land, in linear light under the sun and the blue sky, through the same tone
 * curve, with no outline.
 */
export const ModelLook = d.struct({
  realistic: d.u32,
  exposure: d.f32,
  tonemap: d.f32,
  sunStrength: d.f32,
  skyStrength: d.f32,
});
export type ModelLookValue = d.Infer<typeof ModelLook>;
export const TOON_LOOK: ModelLookValue = { realistic: 0, exposure: 1, tonemap: 0, sunStrength: 0, skyStrength: 0 };
/** The realistic map's model lighting, with the numbers being tuned now. */
export const realLook = (): ModelLookValue => ({
  realistic: 1,
  exposure: REAL.exposure,
  tonemap: REAL.tonemap,
  sunStrength: REAL.sunStrength,
  skyStrength: REAL.skyStrength,
});

const SKY_AMBIENT = d.vec3f(...(LOOK.realistic.skyAmbient as [number, number, number]));

/**
 * A model's color (sRGB, as the palette holds it) lit as on the realistic map, ready for the screen:
 * the sun on the side facing it, the sky's blue on everything, more on what faces up.
 */
export const realModelColor = (
  color: d.v3f,
  normal: d.v3f,
  sunDir: d.v3f,
  sunColor: d.v3f,
  exposure: number,
  tonemap: number,
  sunStrength: number,
  skyStrength: number,
) => {
  'use gpu';
  const albedo = std.pow(color, d.vec3f(2.2));
  const n = std.normalize(normal);
  const sun = std.pow(sunColor, d.vec3f(2.2)).mul(sunStrength * std.max(std.dot(n, sunDir), 0));
  const daylight = 0.35 + 0.65 * std.smoothstep(-0.05, 0.4, sunDir.y);
  const sky = SKY_AMBIENT.mul(skyStrength * daylight * (0.55 + 0.45 * n.y));
  const e = albedo.mul(sun.add(sky)).mul(exposure);
  return std.select(aces(e), agx(e), tonemap > 0.5);
};
