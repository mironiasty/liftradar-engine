package eu.liftradar.trailrider.engine

import eu.liftradar.trailrider.Look
import eu.liftradar.trailrider.Look.Shading
import androidx.compose.ui.graphics.Color

// The engine's shaders in GLSL ES 3.00: the web engine's WGSL (web/src/animation/terrainLayer.ts,
// meshes.ts, rig.ts, scene.ts) written again for OpenGL ES, the same bands, outlines and colors.
// Big data (heights, the runs' samples, bones) is read from float textures with texelFetch, as
// ES 3.0 has no storage buffers in vertex shaders.

private fun Color.glsl() = "vec3(${red}, ${green}, ${blue})"
private fun Double.glsl() = toFloat().toString()
private fun List<Double>.glsl() = "vec3(${joinToString { it.glsl() }})"

/** The land's light in flat bands (look.json `shading.bandsFrom`, `bandsTo`, `bandsWeight`), of `light`. */
private fun bands() = (0..2).joinToString(" + ") {
    "${Shading.bandsWeight[it].glsl()} * smoothstep(${Shading.bandsFrom[it].glsl()}, ${Shading.bandsTo[it].glsl()}, light)"
}

/** How many texels wide the data textures (samples, runs) are; rows follow. */
const val DATA_WIDTH = 1024

const val HEADER = """#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
"""

/** Reads the runs' samples and the runs themselves from their textures. */
private const val RUNS = """
uniform sampler2D u_points; // x, y, z, km/h per sample
uniform sampler2D u_runs;   // offset, count, start per run
vec4 point(int i) { return texelFetch(u_points, ivec2(i % $DATA_WIDTH, i / $DATA_WIDTH), 0); }
vec4 runOf(int r) { return texelFetch(u_runs, ivec2(r % $DATA_WIDTH, r / $DATA_WIDTH), 0); }
vec4 sampleAt(int run, float f) {
  vec4 r = runOf(run);
  int i = int(floor(f));
  int count = int(r.y);
  vec4 s0 = point(int(r.x) + i);
  vec4 s1 = point(int(r.x) + min(i + 1, count - 1));
  return mix(s0, s1, f - floor(f));
}
"""

/** Which corner of a two-triangle quad a vertex is: x and y, -1 or 1. */
private const val CORNER = """
vec2 corner() {
  int v = gl_VertexID;
  return vec2((v == 1 || v == 4 || v == 5) ? 1.0 : -1.0, (v == 2 || v == 3 || v == 5) ? 1.0 : -1.0);
}
"""

/** The land's heights from an R32F texture. */
private const val HEIGHTS = """
uniform sampler2D u_heights;
uniform int u_n;
uniform float u_spacing;
float heightAtCell(int c, int r) { return texelFetch(u_heights, ivec2(clamp(c, 0, u_n - 1), clamp(r, 0, u_n - 1)), 0).r; }
float halfSize() { return float(u_n - 1) * u_spacing * 0.5; }
float heightAtWorld(float x, float z) {
  float fx = (x + halfSize()) / u_spacing;
  float fz = (z + halfSize()) / u_spacing;
  int c = int(floor(fx));
  int r = int(floor(fz));
  float tx = fx - floor(fx);
  float tz = fz - floor(fz);
  float top = mix(heightAtCell(c, r), heightAtCell(c + 1, r), tx);
  float bottom = mix(heightAtCell(c, r + 1), heightAtCell(c + 1, r + 1), tx);
  return mix(top, bottom, tz);
}
"""

private val R = Look.Realistic
private val T = Look.Realistic.Tuning

/**
 * The realistic map's light, shared by the land, the sky and the models: linear light through the
 * tone curve (realistic.ts), the sky's colors, its numbers as look.json's `realistic.tuning`.
 */
private val REAL_LIGHT = """
const vec3 R_SKY_AMBIENT = ${R.skyAmbient.glsl()};
const vec3 R_ZENITH = ${R.zenith.glsl()};
const vec3 R_HORIZON = ${R.horizon.glsl()};
const vec3 R_DUSK = ${R.dusk.glsl()};
const float R_EXPOSURE = ${T.exposure.glsl()};
const float R_SUN = ${T.sunStrength.glsl()};
const float R_SKY = ${T.skyStrength.glsl()};
vec3 aces(vec3 x) {
  vec3 a = x * (x * 2.51 + 0.03);
  vec3 b = x * (x * 2.43 + 0.59) + 0.14;
  return pow(clamp(a / b, 0.0, 1.0), vec3(1.0 / 2.2));
}
vec3 agx(vec3 x) {
  mat3 inset = mat3(0.842479, 0.0423282, 0.0423757, 0.0784336, 0.878469, 0.0784336, 0.0792237, 0.0791661, 0.879143);
  mat3 outset = mat3(1.196879, -0.0528969, -0.0529716, -0.0980209, 1.151903, -0.0980435, -0.0990297, -0.0989612, 1.151074);
  vec3 t = (clamp(log2(max(inset * x, vec3(1e-10))), -12.47393, 4.026069) + 12.47393) / 16.5;
  vec3 t2 = t * t;
  vec3 t4 = t2 * t2;
  vec3 curve = 15.5 * t4 * t2 - 40.14 * t4 * t + 31.96 * t4 - 6.868 * t2 * t + 0.4298 * t2 + 0.1191 * t - 0.00232;
  return clamp(outset * curve, 0.0, 1.0);
}
vec3 toScreen(vec3 x) {
  vec3 e = x * R_EXPOSURE;
  return ${if (T.tonemap > 0.5) "agx(e)" else "aces(e)"};
}
vec3 skyColor(vec3 dir, vec3 sun, vec3 sunColor) {
  float up = max(dir.y, 0.0);
  float cosSun = max(dot(dir, sun), 0.0);
  float low = 1.0 - smoothstep(0.02, 0.35, sun.y);
  vec3 horizon = mix(R_HORIZON, R_HORIZON * R_DUSK * 1.6, low * pow(cosSun, 3.0) * 0.8);
  vec3 base = mix(horizon, R_ZENITH, pow(up, 0.45));
  vec3 sunLin = pow(sunColor, vec3(2.2));
  vec3 glow = sunLin * (pow(cosSun, 8.0) * 0.25 + pow(cosSun, 90.0) * 0.8);
  vec3 disc = sunLin * (smoothstep(0.99975, 0.9999, cosSun) * 30.0 * ${T.sunDisc.glsl()});
  return base + (glow + disc) * smoothstep(-0.05, 0.02, dir.y);
}
/** A model's sRGB color lit on the realistic map, ready for the screen. */
vec3 realModel(vec3 color, vec3 normal, vec3 sunDir, vec3 sunColor) {
  vec3 n = normalize(normal);
  vec3 sun = pow(sunColor, vec3(2.2)) * (R_SUN * max(dot(n, sunDir), 0.0));
  float daylight = 0.35 + 0.65 * smoothstep(-0.05, 0.4, sunDir.y);
  vec3 sky = R_SKY_AMBIENT * (R_SKY * daylight * (0.55 + 0.45 * n.y));
  return toScreen(pow(color, vec3(2.2)) * (sun + sky));
}
"""

object Shaders {
    /* ---------- The light map: each texel marches toward the sun over the heights ---------- */

    const val FULL_SCREEN_VERTEX = HEADER + """
void main() {
  vec2 p = gl_VertexID == 1 ? vec2(3.0, -1.0) : gl_VertexID == 2 ? vec2(-1.0, 3.0) : vec2(-1.0, -1.0);
  gl_Position = vec4(p, 0.0, 1.0);
}
"""

    const val SHADOW_FRAGMENT = HEADER + HEIGHTS + """
uniform float u_lightSize;
uniform vec3 u_sunDir;
out vec4 color;
void main() {
  vec2 uv = gl_FragCoord.xy / u_lightSize;
  float hs = halfSize();
  float x = uv.x * 2.0 * hs - hs;
  float z = uv.y * 2.0 * hs - hs;
  vec3 start = vec3(x, heightAtWorld(x, z) + u_spacing * 0.5, z);
  float light = 1.0;
  float t = u_spacing;
  for (int i = 0; i < 48; i++) {
    vec3 p = start + u_sunDir * t;
    if (abs(p.x) > hs || abs(p.z) > hs) break;
    light = min(light, (10.0 * (p.y - heightAtWorld(p.x, p.z))) / t);
    t = t * 1.1 + u_spacing * 0.5;
  }
  color = vec4(vec3(smoothstep(0.0, 1.0, clamp(light, 0.0, 1.0))), 1.0);
}
"""

    /* ---------- The land ---------- */

    const val TERRAIN_VERTEX = HEADER + HEIGHTS + """
uniform mat4 u_viewProj;
out vec3 v_normal;
out vec3 v_world;
void main() {
  // Drawn indexed, a grid point an index, so each point's heights are read once, not six times.
  int col = gl_VertexID % u_n;
  int row = gl_VertexID / u_n;
  float h = heightAtCell(col, row);
  vec3 world = vec3(float(col) * u_spacing - halfSize(), h, float(row) * u_spacing - halfSize());
  float dx = heightAtCell(col + 1, row) - heightAtCell(col - 1, row);
  float dz = heightAtCell(col, row + 1) - heightAtCell(col, row - 1);
  v_normal = normalize(vec3(-dx, 2.0 * u_spacing, -dz));
  v_world = world;
  gl_Position = u_viewProj * vec4(world, 1.0);
}
"""

    private val F = Look.FantasyMap

    /** One fragment shader for every ground; `#define`s pick which (SNOW or STREET, FANTASY). */
    val TERRAIN_FRAGMENT = HEADER + """
uniform int u_n;
uniform float u_spacing;
uniform sampler2D u_light;
uniform sampler2D u_tracks;
uniform sampler2D u_map;
uniform vec3 u_eye;
uniform vec3 u_sunDir;
uniform vec3 u_sunColor;
uniform float u_fogNear;
uniform float u_fogFar;
uniform float u_trackStep;
uniform float u_time;
uniform sampler2D u_look;   // the realistic map's: openness to the sky, hollows, forest
uniform sampler2D u_detail; // the realistic map's repeating detail tile
uniform float u_detailCells;
uniform float u_detailGain;
uniform float u_pisteFill; // how much of each piste is tinted: none on a day, a resort on its own sets it
uniform float u_detailSide;
uniform sampler2D u_picked; // a picked piste's mask, white on black (Scene.pickedPiste): drawn in its colour in full
in vec3 v_normal;
in vec3 v_world;
out vec4 color;

#ifdef FANTASY
const vec3 SKY = ${F.sky.glsl()};
#else
const vec3 SKY = ${Shading.sky.glsl()};
#endif
const vec3 PAPER = ${F.paper.glsl()};
const vec3 STAIN = ${F.paperStain.glsl()};
const vec3 LOWLAND = ${F.lowland.glsl()};
const vec3 ROCK = ${F.rock.glsl()};
const vec3 INK = ${F.ink.glsl()};
const vec3 FOREST = ${F.forest.glsl()};
const vec3 OLD_WATER = ${F.water.glsl()};
const vec3 OLD_DEEP = ${F.waterDeep.glsl()};
const vec3 TRACK_INK = ${F.trail[2].glsl()};
const vec3 PAPER_SHADE = ${F.shade.glsl()} / ${F.paper.glsl()};
const float CONTOUR_M = ${F.contourM.glsl()};
const float TREELINE_M = ${Look.Pines.treelineM.glsl()};
const vec3 SHALLOWS = ${Shading.Water.shallows.glsl()};
const vec3 WATER = ${Shading.Water.water.glsl()};
const vec3 DEEP = ${Shading.Water.deep.glsl()};
const float SHALLOWS_PX = ${Shading.Water.shallowsPx.glsl()};
const float DEEP_PX = ${Shading.Water.deepPx.glsl()};
const float EDGE_HAZE = ${Shading.edgeHaze.glsl()};
const float GROOVE_STEEP = ${Shading.Groove.steep.glsl()};

float hash2(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float valueNoise(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  vec2 u = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash2(i), hash2(i + vec2(1.0, 0.0)), u.x), mix(hash2(i + vec2(0.0, 1.0)), hash2(i + vec2(1.0, 1.0)), u.x), u.y);
}
float isoLine(float v, float width) {
  float f = fract(v);
  float dist = min(f, 1.0 - f);
  float w = fwidth(v);
  return (1.0 - smoothstep(w * width * 0.5, w * (width * 0.5 + 1.0), dist)) * (1.0 - smoothstep(0.12, 0.3, w));
}
float bands(float light) {
  return ${bands()};
}
vec2 terrainUv(vec3 world) { return world.xz / (float(u_n - 1) * u_spacing) + 0.5; }
#ifdef REALISTIC
${REAL_LIGHT}
const vec3 R_SNOW = ${R.snow.glsl()};
const vec3 R_ROCK = ${R.rock.glsl()};
const vec3 R_ROCK_PALE = ${R.rockPale.glsl()};
const vec3 R_FOREST = ${R.forestFloor.glsl()};
vec3 detailAt(vec2 cells) {
  vec4 t = texture(u_detail, cells / u_detailCells);
  return vec3(t.x, (t.yz - 0.5) / u_detailGain);
}
float whiteAt(vec2 cell) {
  vec2 wrapped = cell - floor(cell / u_detailSide) * u_detailSide;
  return texelFetch(u_detail, ivec2(wrapped), 0).w;
}
float pisteMaskAt(vec2 uv) {
  vec3 c = textureLod(u_map, uv, 0.0).xyz;
  return smoothstep(0.04, 0.15, 1.0 - min(min(c.x, c.y), c.z));
}
/** Inside a piste with land that isn't within `reach` (in uv) of it: its edge, as wide as the reach. */
float pisteEdgeAt(vec2 uv, float reach) {
  float outside = min(min(pisteMaskAt(uv + vec2(reach, 0.0)), pisteMaskAt(uv - vec2(reach, 0.0))),
    min(pisteMaskAt(uv + vec2(0.0, reach)), pisteMaskAt(uv - vec2(0.0, reach))));
  return pisteMaskAt(uv) * (1.0 - outside);
}
#endif
vec3 fogged(vec3 rgb, vec3 world) {
  return mix(rgb, SKY, smoothstep(u_fogNear, u_fogFar, length(world - u_eye)));
}
vec3 hazed(vec3 rgb, vec2 uv) {
  float edge = max(abs(uv.x - 0.5), abs(uv.y - 0.5));
  return mix(rgb, SKY, smoothstep(0.5 - EDGE_HAZE, 0.5 - 0.01, edge));
}
vec3 parchment(vec3 world) {
  vec2 p = world.xz / (u_spacing * 9.0);
  float blot = valueNoise(p) * 0.65 + valueNoise(p * 2.7) * 0.35;
  return mix(PAPER, STAIN, smoothstep(0.35, 0.9, blot) * 0.55);
}
vec3 inked(vec3 rgb, vec3 world, float light, float strength) {
  vec3 shaded = mix(rgb * PAPER_SHADE, rgb, 0.3 + 0.7 * light);
  float hatch = isoLine((world.x - world.z) / (u_spacing * 1.4), 1.1) * (1.0 - smoothstep(0.3, 0.6, light)) * 0.25;
  float contour = max(isoLine(world.y / CONTOUR_M, 1.0) * 0.3, isoLine(world.y / (CONTOUR_M * 5.0), 1.8) * 0.5);
  return mix(shaded, INK, max(hatch, contour) * strength);
}

void main() {
  vec3 n = normalize(v_normal);
  vec3 world = v_world;
  vec2 uv = terrainUv(world);
  float sunlight = texture(u_light, uv).x;
#if defined(REALISTIC)
  // The realistic map (terrainLayer.ts realSnowFragment, the same steps).
  vec4 look = texture(u_look, uv);
  vec4 track = texture(u_tracks, uv);
  float metresPerPx = fwidth(world.x) + fwidth(world.z);
  float fbm = detailAt(world.xz / 7.0).x;
  float big = detailAt(world.xz / 60.0 + vec2(11.0, 5.0)).x;
  float steep = 1.0 - n.y;
  float flat_ = max(length(n.xz), 0.001);
  float north = (-n.z / flat_) * smoothstep(0.03, 0.15, steep);
  float hollow = (look.y - 0.5) * 0.6 + (look.z - 0.5) * 0.4;
  float shift = clamp(hollow * ${T.gullySnow.glsl()} * 0.3 + north * ${T.northSnow.glsl()} * 0.08 + (fbm - 0.5) * 0.16 * ${T.detail.glsl()} + (big - 0.5) * 0.06, -0.14, 0.2);
  float rock = smoothstep(${T.rockFrom.glsl()} + shift, ${T.rockTo.glsl()} + shift, steep);
  vec3 pisteColor = texture(u_map, uv).xyz;
  float piste = smoothstep(0.04, 0.15, 1.0 - min(min(pisteColor.x, pisteColor.y), pisteColor.z));
  // A thin line in the difficulty colour along each piste's edge, about two pixels wide however near
  // (terrainLayer.ts): the edge's reach measured on the ground, a pixel and a half.
  float line = pisteEdgeAt(uv, (metresPerPx * 0.75) / (float(u_n - 1) * u_spacing)) * ${T.pisteAccent.glsl()} * 0.8;
  // Its colour: near the edge the picture's colour can be part white, so the hue is taken back to the
  // pistes' own paleness, then deepened.
  vec3 away = 1.0 - pisteColor;
  vec3 hue = 1.0 - away / max(max(max(away.x, away.y), away.z), 0.0001) * 0.3;
  vec3 accent = pow(hue, vec3(4.0 * 2.2));
  // The whole piste in a paler wash of it, lit as the snow is (u_pisteFill; none on a day): up to 1 how much
  // of it, above 1 the wash deeper too.
  vec3 wash = mix(vec3(1.0), pow(hue, vec3(1.5 * 2.2 * max(u_pisteFill, 1.0))), piste * min(u_pisteFill, 1.0));
  // The picked piste in its colour in full, as its edge is (within the piste's own edges: the picture's are finer).
  wash = mix(wash, accent, texture(u_picked, uv).x * piste);
  float ragged = smoothstep(0.25, 0.6, look.w + (fbm - 0.5) * 0.35);
  float afar = smoothstep(0.5, 3.0, metresPerPx);
  float forest = ragged * afar * (1.0 - smoothstep(0.35, 0.6, steep)) * (1.0 - piste) * ${T.forest.glsl()};
  // Small relief only close up, rock strata only on rock: sampled with derivatives taken outside the
  // branch, so they read the same mip level as everywhere else.
  vec2 q = mix(vec2(world.x / 1.2, world.z / 6.0), world.xz / 3.0, rock) / u_detailCells;
  vec2 qx = dFdx(q), qy = dFdy(q);
  float near = 1.0 - smoothstep(1.5, 6.0, metresPerPx);
  float bump = ${T.detail.glsl()} * near * mix(0.07 * (1.0 - piste * min(${T.groomed.glsl()}, 1.0)), 0.9, rock);
  vec2 slope = vec2(0.0);
  if (bump > 0.0) slope = (textureGrad(u_detail, q, qx, qy).yz - 0.5) / u_detailGain * 0.8;
  vec2 sq = vec2(world.y / 2.5 + fbm * 3.0, world.x / 300.0) / u_detailCells;
  vec2 sx = dFdx(sq), sy = dFdy(sq);
  // The groove's walls only where a track's outline reaches.
  vec2 across = vec2(0.0);
  if (track.y > 0.0) across = vec2(
    textureLod(u_tracks, uv + vec2(u_trackStep, 0.0), 0.0).x - textureLod(u_tracks, uv - vec2(u_trackStep, 0.0), 0.0).x,
    textureLod(u_tracks, uv + vec2(0.0, u_trackStep), 0.0).x - textureLod(u_tracks, uv - vec2(0.0, u_trackStep), 0.0).x);
  vec3 nn = normalize(n + vec3(slope.x, 0.0, slope.y) * bump + vec3(across.x, 0.0, across.y) * GROOVE_STEEP);
  float strata = rock > 0.0 ? textureGrad(u_detail, sq, sx, sy).x : 0.0;
  vec3 rockAlbedo = mix(R_ROCK, R_ROCK_PALE, clamp(strata * fbm * 1.6 * ${T.detail.glsl()}, 0.0, 1.0));
  vec3 snowAlbedo = R_SNOW * (1.0 + piste * 0.04 * ${T.groomed.glsl()} - (1.0 - piste) * (fbm - 0.5) * 0.06);
  vec3 pressedSnow = snowAlbedo * mix(1.0, 0.86, smoothstep(${Shading.Groove.floorFrom.glsl()}, ${Shading.Groove.floorTo.glsl()}, track.x));
  vec3 snowy = mix(pressedSnow * wash, accent, line);
  vec3 ground = mix(mix(snowy, R_FOREST * (0.6 + fbm * 0.8), forest), rockAlbedo, rock);
  vec3 sunLin = pow(u_sunColor, vec3(2.2)) * R_SUN;
  float ndl = dot(nn, u_sunDir);
  float wrapped = clamp((ndl + ${T.wrap.glsl()}) / (1.0 + ${T.wrap.glsl()}), 0.0, 1.0);
  float diffuse = mix(wrapped, max(ndl, 0.0), max(rock, forest));
  float ao = clamp(1.0 - (1.0 - look.x) * 1.8 * ${T.aoStrength.glsl()}, 0.1, 1.0);
  float daylight = 0.35 + 0.65 * smoothstep(-0.05, 0.4, u_sunDir.y);
  vec3 skyLight = R_SKY_AMBIENT * (R_SKY * daylight * (0.55 + 0.45 * nn.y) * ao);
  vec3 rgb = ground * (sunLin * (diffuse * sunlight) + skyLight);
  // Sparkle only close up, where a facet is bigger than a pixel.
  if (metresPerPx < 1.2) {
    vec2 cell = floor(world.xz / 0.6);
    float lucky = step(0.97, whiteAt(cell));
    if (lucky > 0.0) {
      vec3 V = normalize(u_eye - world);
      vec3 facet = normalize(n + vec3(whiteAt(cell + vec2(101.0, 37.0)) - 0.5, 0.3, whiteAt(cell + vec2(53.0, 179.0)) - 0.5) * 0.7);
      float glint = pow(max(dot(reflect(-u_sunDir, facet), V), 0.0), 40.0);
      rgb += sunLin * (glint * sunlight * (1.0 - rock) * (1.0 - forest) * (1.0 - smoothstep(0.3, 1.2, metresPerPx)) * ${T.sparkle.glsl()} * 4.0);
    }
  }
  vec3 toLand = world - u_eye;
  vec3 behind = skyColor(normalize(vec3(toLand.x, max(toLand.y, 0.0), toLand.z)), u_sunDir, u_sunColor);
  float air = 1.0 - exp((-length(toLand) / u_fogFar) * 1.1 * ${T.haze.glsl()});
  float edgeOf = max(abs(uv.x - 0.5), abs(uv.y - 0.5));
  float fade = max(air * 0.9, smoothstep(0.5 - EDGE_HAZE, 0.5 - 0.01, edgeOf));
  color = vec4(toScreen(mix(rgb, behind * 0.95, fade)), 1.0);
#elif defined(SNOW) && !defined(FANTASY)
  vec4 track = texture(u_tracks, uv);
  vec2 across = vec2(
    texture(u_tracks, uv + vec2(u_trackStep, 0.0)).x - texture(u_tracks, uv - vec2(u_trackStep, 0.0)).x,
    texture(u_tracks, uv + vec2(0.0, u_trackStep)).x - texture(u_tracks, uv - vec2(0.0, u_trackStep)).x);
  vec3 pressed = normalize(n + vec3(across.x, 0.0, across.y) * GROOVE_STEEP);
  float wall = (dot(pressed, u_sunDir) - dot(n, u_sunDir)) * mix(${Shading.Groove.wallInShadow.glsl()}, 1.0, sunlight);
  float light = bands(max(dot(n, u_sunDir), 0.0) * sunlight);
  vec3 piste = texture(u_map, uv).xyz;
  vec3 snow = mix(${Shading.snowShade.glsl()}, vec3(1.0) * u_sunColor, light) * piste;
  vec3 rock = mix(${Shading.Rock.shade.glsl()}, ${Shading.Rock.lit.glsl()} * u_sunColor, light);
  float bare = smoothstep(${Shading.Rock.steepFrom.glsl()}, ${Shading.Rock.steepTo.glsl()}, n.y);
  vec3 floorColor = mix(snow, snow * mix(${Shading.Groove.packed.glsl()}, ${Shading.Groove.packedFast.glsl()}, track.w), smoothstep(${Shading.Groove.floorFrom.glsl()}, ${Shading.Groove.floorTo.glsl()}, track.x));
  vec3 shaded = mix(floorColor, floorColor * ${Shading.Groove.wallShade.glsl()}, clamp(-wall * ${Shading.Groove.wallStrength.glsl()}, 0.0, 1.0));
  float facing = dot(n, normalize(u_eye - world));
  float ink = 1.0 - smoothstep(${Shading.RidgeInk.facingFrom.glsl()}, ${Shading.RidgeInk.facingTo.glsl()}, facing);
  color = vec4(fogged(mix(mix(shaded, rock, bare), ${Shading.RidgeInk.color.glsl()}, ink * ${Shading.RidgeInk.strength.glsl()}), world), 1.0);
#elif defined(SNOW)
  vec4 track = texture(u_tracks, uv);
  float light = bands(max(dot(n, u_sunDir), 0.0) * sunlight);
  vec3 paper = parchment(world);
  float below = 1.0 - smoothstep(TREELINE_M - 700.0, TREELINE_M - 100.0, world.y);
  vec3 land = mix(paper, mix(paper, LOWLAND, 0.6), below);
  float bare = smoothstep(${Shading.Rock.steepFrom.glsl()}, ${Shading.Rock.steepTo.glsl()}, n.y);
  vec3 piste = texture(u_map, uv).xyz;
  vec3 washed = land * mix(vec3(1.0), piste, 0.6);
  vec3 drawn = inked(mix(washed, ROCK, bare * 0.85), world, light, 1.0);
  vec3 outlined = mix(drawn, INK, smoothstep(0.35, 0.55, track.y) * 0.9);
  vec3 grooved = mix(outlined, mix(drawn, TRACK_INK, mix(0.55, 0.95, track.w)), smoothstep(0.4, 0.6, track.x));
  float facing = dot(n, normalize(u_eye - world));
  float ink = 1.0 - smoothstep(${Shading.RidgeInk.facingFrom.glsl()}, ${Shading.RidgeInk.facingTo.glsl()}, facing);
  color = vec4(hazed(fogged(mix(grooved, INK, ink * 0.85), world), uv), 1.0);
#elif defined(FANTASY)
  vec4 mapColor = texture(u_map, uv);
  vec3 street = mapColor.xyz;
  float light = bands(max(dot(n, u_sunDir), 0.0) * sunlight);
  float lum = dot(street, vec3(0.3, 0.59, 0.11));
  float woods = smoothstep(0.02, 0.1, street.y - max(street.x, street.z));
  vec3 paper = parchment(world);
  vec3 toned = mix(ROCK, paper, smoothstep(0.1, 0.8, lum));
  vec3 land = inked(mix(toned, FOREST * paper, woods * 0.5), world, mix(0.55, 1.0, light), 0.7);
  float shore = mapColor.w * 255.0;
  float isLake = smoothstep(0.3, 1.3, shore);
  vec3 water = mix(OLD_WATER, OLD_DEEP, smoothstep(SHALLOWS_PX, DEEP_PX, shore));
  vec3 lake = mix(water, INK, isoLine(shore / 6.0, 1.0) * 0.35 * (1.0 - smoothstep(18.0, 30.0, shore)));
  color = vec4(hazed(fogged(mix(land, lake, isLake), world), uv), 1.0);
#else
  vec4 map = texture(u_map, uv);
  float light = max(dot(n, u_sunDir), 0.0) * sunlight;
  vec3 land = map.xyz * mix(${Shading.Street.shade.glsl()}, ${Shading.Street.lit.glsl()}, bands(light));
  float shore = map.w * 255.0;
  float isLake = smoothstep(0.3, 1.3, shore);
  vec3 blue = mix(mix(SHALLOWS, WATER, smoothstep(SHALLOWS_PX - 1.0, SHALLOWS_PX + 1.0, shore)), DEEP,
    smoothstep(DEEP_PX - 1.0, DEEP_PX + 1.0, shore));
  vec2 ripple = world.xz / (u_spacing * 4.0);
  float glint = sin(ripple.x + u_time * 0.8 + sin(ripple.y * 0.7) * 2.0) * sin(ripple.y * 1.7 - u_time * 0.5 + sin(ripple.x * 0.5));
  vec3 lake = mix(blue, ${Shading.Water.glint.glsl()}, smoothstep(0.93, 0.98, glint) * ${Shading.Water.glintStrength.glsl()});
  color = vec4(hazed(fogged(mix(land, lake, isLake), world), uv), 1.0);
#endif
}
"""

    /* ---------- Grooves: every piece of every run skied so far, as a capsule over the land ---------- */

    val GROOVE_VERTEX = HEADER + RUNS + CORNER + """
uniform float u_time;
uniform float u_sampleS;
uniform float u_halfSize;
uniform int u_maxCount;
uniform float u_halfM;
out vec2 v_local;
out float v_length;
out float v_speed;
const float GROOVE_OUTLINE = ${Shading.Groove.outline.glsl()};
const float GROOVE_FAST_KMH = ${Shading.Groove.fastKmh.glsl()};
void main() {
  int run = gl_InstanceID / u_maxCount;
  int i = gl_InstanceID % u_maxCount;
  vec4 r = runOf(run);
  float now = (u_time - r.z) / u_sampleS;
  gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
  v_local = vec2(0.0);
  v_length = 0.0;
  v_speed = 0.0;
  if (i + 1 < int(r.y) && float(i) < now) {
    vec4 a = sampleAt(run, float(i));
    vec4 b = sampleAt(run, min(float(i + 1), now));
    vec2 along = b.xz - a.xz;
    float len = length(along);
    if (len < 0.001) along = vec2(1.0, 0.0);
    along = normalize(along);
    vec2 across = vec2(-along.y, along.x);
    vec2 c = corner();
    float padM = u_halfM * GROOVE_OUTLINE;
    float alongM = c.x > 0.0 ? len + padM : -padM;
    float acrossM = c.y * padM;
    vec2 world = a.xz + along * alongM + across * acrossM;
    vec2 uv = world / (2.0 * u_halfSize) + 0.5;
    // OpenGL's texture rows go up the picture as its clip space does.
    gl_Position = vec4(uv * 2.0 - 1.0, 0.0, 1.0);
    v_local = vec2(alongM, acrossM);
    v_length = len;
    v_speed = clamp(b.w / GROOVE_FAST_KMH, 0.0, 1.0);
  }
}
"""

    val GROOVE_FRAGMENT = HEADER + """
uniform float u_halfM;
in vec2 v_local;
in float v_length;
in float v_speed;
out vec4 color;
const float GROOVE_OUTLINE = ${Shading.Groove.outline.glsl()};
void main() {
  float dist = length(vec2(v_local.x - clamp(v_local.x, 0.0, v_length), v_local.y));
  float groove = smoothstep(u_halfM, u_halfM * 0.7, dist);
  float outline = smoothstep(u_halfM * GROOVE_OUTLINE, u_halfM * (GROOVE_OUTLINE - 0.25), dist);
  color = vec4(groove, outline, 0.0, outline * v_speed);
}
"""

    /* ---------- A ride's trail through its recorded points, outlined, faded with age ---------- */

    const val TRAIL_VERTEX = HEADER + RUNS + CORNER + """
uniform mat4 u_viewProj;
uniform vec2 u_viewPx;
uniform float u_time;
uniform float u_sampleS;
uniform int u_trailCount;
uniform int u_runCount;
uniform float u_fadePower;
uniform float u_minAlpha;
uniform float u_trailWidthPx;
uniform vec4 u_ramp[6]; // r, g, b, km/h
uniform vec3 u_outline;
out vec4 v_color;
out vec2 v_uv;
vec3 speedColor(float kmh) {
  vec3 c = u_ramp[0].xyz;
  for (int i = 1; i < 6; i++) {
    vec4 lo = u_ramp[i - 1];
    vec4 hi = u_ramp[i];
    if (kmh > lo.w) c = mix(lo.xyz, hi.xyz, clamp((kmh - lo.w) / (hi.w - lo.w), 0.0, 1.0));
  }
  return c;
}
vec4 toClip(vec4 p) {
  vec4 c = u_viewProj * vec4(p.xyz, 1.0);
  return vec4(c.xy, c.z - 0.003 * c.w, c.w);
}
void main() {
  int perRun = u_trailCount + 1;
  int allTrails = perRun * u_runCount;
  bool outline = gl_InstanceID < allTrails;
  int piece = gl_InstanceID % allTrails;
  int run = piece / perRun;
  int seg = piece % perRun;
  vec4 r = runOf(run);
  vec2 c = corner();
  gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
  v_color = vec4(0.0);
  v_uv = c;
  float now = (u_time - r.z) / u_sampleS;
  float last = r.y - 1.0;
  if (seg > 0 && now >= 0.0) {
    float fHead = min(now, last);
    int iHead = int(floor(fHead));
    float newerF = fHead;
    int olderIndex = iHead;
    if (seg > 1) {
      newerF = float(iHead - seg + 2);
      olderIndex = iHead - seg + 1;
    }
    if (olderIndex >= 0) {
      vec4 s0 = sampleAt(run, newerF);
      vec4 s1 = sampleAt(run, float(olderIndex));
      vec4 c0 = toClip(s0);
      vec4 c1 = toClip(s1);
      vec2 dir = (c1.xy / c1.w - c0.xy / c0.w) * u_viewPx;
      if (length(dir) < 0.0001) dir = vec2(1.0, 0.0);
      dir = normalize(dir);
      float age = clamp((now - newerF) / float(u_trailCount), 0.0, 1.0);
      float halfWidth = u_trailWidthPx * 0.5 * (1.0 - age * 0.3) + (outline ? 2.2 : 0.5);
      vec4 at = c.y > 0.0 ? c1 : c0;
      vec2 offset = vec2(-dir.y, dir.x) * (halfWidth * c.x * 2.0) / u_viewPx;
      gl_Position = vec4(at.xy + offset * at.w, at.z, at.w);
      float fade = max(pow(1.0 - age, u_fadePower), u_minAlpha) * 0.9;
      v_color = vec4(outline ? u_outline : speedColor(s0.w), fade);
    }
  }
}
"""

    const val TRAIL_FRAGMENT = HEADER + """
in vec4 v_color;
in vec2 v_uv;
out vec4 color;
void main() {
  float alpha = v_color.w * smoothstep(1.0, 0.15, abs(v_uv.x));
  color = vec4(v_color.xyz * alpha, alpha);
}
"""

    /* ---------- Cables: thin lines with true depth ---------- */

    const val CABLE_VERTEX = HEADER + CORNER + """
layout(location = 0) in vec4 a_from;
layout(location = 1) in vec4 a_to;
uniform mat4 u_viewProj;
uniform vec2 u_viewPx;
uniform float u_halfPx; // CSS-like pixels each side of the line's middle
out float v_across;
void main() {
  vec2 c = corner();
  vec4 c0 = u_viewProj * vec4(a_from.xyz, 1.0);
  vec4 c1 = u_viewProj * vec4(a_to.xyz, 1.0);
  vec2 dir = (c1.xy / c1.w - c0.xy / c0.w) * u_viewPx;
  if (length(dir) < 0.0001) dir = vec2(1.0, 0.0);
  dir = normalize(dir);
  vec4 at = c.y > 0.0 ? c1 : c0;
  vec2 offset = vec2(-dir.y, dir.x) * (2.0 * u_halfPx * c.x) / u_viewPx;
  gl_Position = vec4(at.xy + offset * at.w, at.z, at.w);
  v_across = c.x;
}
"""

    const val CABLE_FRAGMENT = HEADER + """
uniform vec4 u_color;
in float v_across;
out vec4 color;
void main() {
  color = vec4(u_color.xyz, u_color.w * smoothstep(1.0, 0.3, abs(v_across)));
}
"""

    /* ---------- Solid models: toon bands, an ink outline and a white halo (meshes.ts) ---------- */

    /** Shading shared by the models and the figures. */
    private val TOON = """
const vec3 SHADE = ${Shading.Models.shade.glsl()};
vec3 toon(vec3 normal, vec3 color, vec3 sunDir, vec3 sunColor) {
  float sun = dot(normalize(normal), sunDir);
  vec3 lit = SHADE + sunColor * ${Shading.Models.sunTint.glsl()};
  float band = smoothstep(${Shading.Models.bandFrom.glsl()}, ${Shading.Models.bandTo.glsl()}, sun);
  float bright = 1.0 + ${Shading.Models.highlight.glsl()} * smoothstep(${Shading.Models.highlightFrom.glsl()}, ${Shading.Models.highlightTo.glsl()}, sun);
  return color * mix(SHADE, lit, band) * bright;
}
"""

    const val MESH_VERTEX = HEADER + """
layout(location = 0) in vec4 a_pos;     // position, stretch
layout(location = 1) in vec4 a_normal;  // normal, bone
layout(location = 2) in vec4 a_color;   // r, g, b, tint
layout(location = 3) in vec4 a_outward; // outline direction
layout(location = 4) in vec4 i_one;     // at, yaw
layout(location = 5) in vec4 i_two;     // pitch, stretch, size
uniform mat4 u_viewProj;
uniform float u_unit;
uniform float u_grow;
out vec3 v_normal;
out vec3 v_color;
vec3 turn(vec3 v, float yaw, float pitch) {
  float y = v.y * cos(pitch) + v.z * sin(pitch);
  float z = v.z * cos(pitch) - v.y * sin(pitch);
  return vec3(v.x * cos(yaw) + z * sin(yaw), y, z * cos(yaw) - v.x * sin(yaw));
}
void main() {
  vec3 local = (vec3(a_pos.x, a_pos.y - a_pos.w * i_two.y, a_pos.z) + a_outward.xyz * u_grow) * i_two.z;
  vec3 world = i_one.xyz + turn(local, i_one.w, i_two.x) * u_unit;
  gl_Position = u_viewProj * vec4(world, 1.0);
  v_normal = turn(a_normal.xyz, i_one.w, i_two.x);
  v_color = a_color.rgb;
}
"""

    val MODEL_FRAGMENT = HEADER + TOON + """
#ifdef REALISTIC
${REAL_LIGHT}
#endif
uniform vec3 u_sunDir;
uniform vec3 u_sunColor;
uniform int u_flat; // 1: the outline or halo, one color
uniform vec3 u_flatColor;
in vec3 v_normal;
in vec3 v_color;
out vec4 color;
void main() {
#ifdef REALISTIC
  color = vec4(realModel(v_color, v_normal, u_sunDir, u_sunColor), 1.0);
#else
  color = vec4(u_flat == 1 ? u_flatColor : toon(v_normal, v_color, u_sunDir, u_sunColor), 1.0);
#endif
}
"""

    /* ---------- Figures: rigid parts on bones, never smaller than a few pixels (rig.ts) ---------- */

    val FIGURE_VERTEX = HEADER + """
layout(location = 0) in vec4 a_pos;
layout(location = 1) in vec4 a_normal;
layout(location = 2) in vec4 a_color;
layout(location = 3) in vec4 a_outward;
layout(location = 4) in vec4 i_one;  // at, yaw
layout(location = 5) in vec4 i_tint; // jacket
uniform sampler2D u_bones; // 4 texels a bone, a row an instance
uniform mat4 u_viewProj;
uniform vec2 u_viewPx;
uniform float u_unit;
uniform float u_height;
uniform float u_ink;
uniform float u_inkPx;
out vec3 v_normal;
out vec3 v_color;
const float SCALE = ${Look.SkierMesh.scale.glsl()};
const float MIN_HEIGHT_PX = ${Look.SkierMesh.minHeightPx.glsl()};
const float PX_PER_UNIT_DEPTH = ${(0.5 / kotlin.math.tan(Math.PI / 8)).glsl()};
vec3 turn(vec3 v, float yaw) { return vec3(v.x * cos(yaw) + v.z * sin(yaw), v.y, v.z * cos(yaw) - v.x * sin(yaw)); }
mat4 bone(int b) {
  int x = b * 4;
  return mat4(texelFetch(u_bones, ivec2(x, gl_InstanceID), 0), texelFetch(u_bones, ivec2(x + 1, gl_InstanceID), 0),
    texelFetch(u_bones, ivec2(x + 2, gl_InstanceID), 0), texelFetch(u_bones, ivec2(x + 3, gl_InstanceID), 0));
}
void main() {
  mat4 m = bone(int(a_normal.w + 0.5));
  vec4 c = u_viewProj * vec4(i_one.xyz, 1.0);
  float pxPerUnit = (u_unit * u_viewPx.y * PX_PER_UNIT_DEPTH) / max(c.w, 0.0001);
  float grow = max(1.0, MIN_HEIGHT_PX / (u_height * pxPerUnit));
  float unitsPerPx = 1.0 / (pxPerUnit * grow);
  vec3 posed = (m * vec4(a_pos.xyz, 1.0)).xyz * SCALE;
  vec3 outward = (m * vec4(a_outward.xyz, 0.0)).xyz;
  vec3 local = posed + outward * max(u_ink, u_inkPx * unitsPerPx);
  vec3 world = i_one.xyz + turn(local, i_one.w) * (u_unit * grow);
  gl_Position = u_viewProj * vec4(world, 1.0);
  v_normal = turn((m * vec4(a_normal.xyz, 0.0)).xyz, i_one.w);
  v_color = a_color.w > 0.5 ? i_tint.rgb : a_color.rgb;
}
"""

    /* ---------- The realistic map's sky, where nothing has been drawn, and its finish ---------- */

    const val SKY_VERTEX = HEADER + """
out vec2 v_ndc;
void main() {
  vec2 p = gl_VertexID == 1 ? vec2(3.0, -1.0) : gl_VertexID == 2 ? vec2(-1.0, 3.0) : vec2(-1.0, -1.0);
  v_ndc = p;
  gl_Position = vec4(p, 1.0, 1.0); // on the far plane: drawn only where the land left the depth clear
}
"""

    val SKY_FRAGMENT = HEADER + REAL_LIGHT + """
uniform mat4 u_invViewProj;
uniform vec3 u_sunDir;
uniform vec3 u_sunColor;
in vec2 v_ndc;
out vec4 color;
void main() {
  vec4 a = u_invViewProj * vec4(v_ndc, -1.0, 1.0);
  vec4 b = u_invViewProj * vec4(v_ndc, 1.0, 1.0);
  vec3 dir = normalize(b.xyz / b.w - a.xyz / a.w);
  color = vec4(toScreen(skyColor(dir, u_sunDir, u_sunColor)), 1.0);
}
"""

    /** Only a soft vignette, as a lens gives: the tone curve is already in the land, sky and models. */
    val REAL_FINISH_FRAGMENT = HEADER + """
uniform sampler2D u_frame;
out vec4 color;
void main() {
  vec2 size = vec2(textureSize(u_frame, 0));
  vec3 c = texelFetch(u_frame, ivec2(gl_FragCoord.xy), 0).rgb;
  vec2 round = (gl_FragCoord.xy / size - 0.5) * 2.0 * size / max(size.x, size.y);
  color = vec4(c * (1.0 - ${T.vignette.glsl()} * smoothstep(0.5, 1.5, dot(round, round))), 1.0);
}
"""

    /* ---------- The fantasy map's finish over the whole frame (createTargets) ---------- */

    const val FINISH_FRAGMENT = HEADER + """
uniform sampler2D u_frame;
out vec4 color;
float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float noise(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  vec2 u = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}
void main() {
  vec2 size = vec2(textureSize(u_frame, 0));
  vec2 pos = vec2(gl_FragCoord.x, size.y - gl_FragCoord.y); // from the top, as the web's
  vec3 c = texelFetch(u_frame, ivec2(gl_FragCoord.xy), 0).rgb;
  float lum = dot(c, vec3(0.299, 0.587, 0.114));
  vec3 sepia = mix(vec3(0.24, 0.15, 0.08), vec3(1.0, 0.94, 0.8), lum);
  vec3 rgb = mix(c, sepia, 0.22) * vec3(1.03, 0.98, 0.9);
  float grain = hash(floor(pos)) * 0.4 + noise(pos / 6.0) * 0.6;
  rgb = rgb * (0.95 + 0.08 * grain);
  vec2 uv = pos / size;
  vec2 round = (uv - 0.5) * 2.0 * size / max(size.x, size.y);
  float burn = smoothstep(0.85, 1.45, length(round) + (noise(uv * 9.0) - 0.5) * 0.18);
  color = vec4(mix(rgb, rgb * vec3(0.58, 0.42, 0.27), burn), 1.0);
}
"""
}
