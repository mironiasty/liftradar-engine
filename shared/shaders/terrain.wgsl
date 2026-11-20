// The land: the height grid drawn smooth and lit by the sun, a fragment entry point a style
// (docs/look-spec.md). Snow (ski days) or a street map draped on the land (bike rides), as a cartoon,
// a fantasy map in an old book, or the realistic map in linear light under its own sky. The grid is
// centred on the world origin (x east, y up, z south, metres), drawn indexed, a grid point an index.

// #include look.wgsl
// #include tone.wgsl

struct TerrainParams {
  viewProj: mat4x4f,
  eye: vec3f,
  spacing: f32, // metres between height points
  sunDir: vec3f, // unit, toward the sun
  fogNear: f32, // where the land starts fading into the sky
  sunColor: vec3f, // white at midday, warmer when the sun is low
  fogFar: f32,
  time: f32, // real seconds, for moving water
  trackStep: f32, // how far apart the groove's slope is measured, in uv
  n: u32, // height points a side
}

// The realistic map's numbers (look.json realistic.tuning, moved by dev/realistic.html on the web), and
// its detail tile's frame (the core's terrain_look.rs detail_texture).
struct RealParams {
  invViewProj: mat4x4f, // the sky: the ray through each pixel
  exposure: f32,
  tonemap: f32, // 0 ACES, 1 AgX
  sunStrength: f32,
  skyStrength: f32,
  wrap: f32, // how far light wraps round the snow, as light scattered under its surface
  aoStrength: f32,
  rockFrom: f32, // steepness (1 - normal.y) where rock starts to show through
  rockTo: f32,
  gullySnow: f32, // how much more snow a hollow keeps, and a ridge loses
  northSnow: f32, // how much more snow north-facing slopes keep
  forest: f32, // how dark the forest makes the ground from afar
  detail: f32, // the noise finer than the grid: rock strata, wind ripples
  haze: f32, // aerial perspective: how quickly distant land fades into the sky
  sparkle: f32,
  pisteAccent: f32, // a thin line of the difficulty colour along a piste's edges
  pisteFill: f32, // the whole piste tinted its difficulty colour: 0 on a day; above 1 deeper
  groomed: f32, // how much brighter and smoother a piste's snow is
  sunDisc: f32,
  detailCells: f32, // the detail tile's coarsest cells across
  detailGain: f32, // its slopes' scale
  detailSide: f32, // its texels a side
}

@group(0) @binding(0) var<uniform> land: TerrainParams;
@group(0) @binding(1) var<uniform> real: RealParams;
@group(0) @binding(2) var heights: texture_2d<f32>;
@group(0) @binding(3) var light: texture_2d<f32>; // sunlight per spot, 1 lit, 0 in a mountain's shadow
@group(0) @binding(4) var tracks: texture_2d<f32>; // r groove, g its outline, a how fast you went
@group(0) @binding(5) var map: texture_2d<f32>; // the pistes' colours, or the street map (alpha: water)
@group(0) @binding(6) var look: texture_2d<f32>; // the core's: openness, hollows, forest
@group(0) @binding(7) var detail: texture_2d<f32>; // the core's repeating detail tile, mipmapped
@group(0) @binding(8) var picked: texture_2d<f32>; // the picked piste, white on black
@group(0) @binding(9) var linearClamp: sampler;
@group(0) @binding(10) var linearRepeatMip: sampler;

fn gridSpacing() -> f32 {
  return land.spacing;
}

fn gridN() -> i32 {
  return i32(land.n);
}

// #include heights.wgsl

const SKY = SHADING_SKY;
const FANTASY_SKY = FANTASY_MAP_SKY;
const PAPER_SHADE = FANTASY_MAP_SHADE / FANTASY_MAP_PAPER; // what paper turns to in shadow, as a tint

struct LandOut {
  @builtin(position) pos: vec4f,
  @location(0) normal: vec3f,
  @location(1) world: vec3f,
}

@vertex
fn terrainVertex(@builtin(vertex_index) v: u32) -> LandOut {
  let n = gridN();
  let col = i32(v) % n;
  let row = i32(v) / n;
  let world = vec3f(f32(col) * land.spacing - halfSize(), heightAtCell(col, row), f32(row) * land.spacing - halfSize());
  let dx = heightAtCell(col + 1, row) - heightAtCell(col - 1, row);
  let dz = heightAtCell(col, row + 1) - heightAtCell(col, row - 1);
  var out: LandOut;
  out.pos = land.viewProj * vec4f(world, 1.0);
  out.normal = normalize(vec3f(-dx, 2.0 * land.spacing, -dz));
  out.world = world;
  return out;
}

/// Texture coordinates of a world x, z on the terrain square.
fn terrainUv(world: vec3f) -> vec2f {
  return world.xz / (f32(gridN() - 1) * land.spacing) + 0.5;
}

fn fogged(rgb: vec3f, world: vec3f, sky: vec3f) -> vec3f {
  let fog = smoothstep(land.fogNear, land.fogFar, length(world - land.eye));
  return mix(rgb, sky, fog);
}

/// The land melting into the sky near the edge of the scene, so it doesn't end in a straight line.
fn hazed(rgb: vec3f, uv: vec2f, sky: vec3f) -> vec3f {
  let edge = max(abs(uv.x - 0.5), abs(uv.y - 0.5));
  return mix(rgb, sky, smoothstep(0.5 - SHADING_EDGE_HAZE, 0.5 - 0.01, edge));
}

/// Cel shading: 1 in full light, down in flat steps.
fn bands(l: f32) -> f32 {
  let b = SHADING_BANDS_WEIGHT * smoothstep(SHADING_BANDS_FROM, SHADING_BANDS_TO, vec3f(l));
  return b.x + b.y + b.z;
}

/// An ink line where the land turns away from you: ridges and the edges of the mountain.
fn ridgeInk(n: vec3f, world: vec3f) -> f32 {
  let facing = dot(n, normalize(land.eye - world));
  return 1.0 - smoothstep(SHADING_RIDGE_INK_FACING_FROM, SHADING_RIDGE_INK_FACING_TO, facing);
}

/// Your tracks' groove across the land: how its depth changes east and south, which tilts the normal.
/// Read at level 0 (the tracks have no mipmaps), so it may be read in a branch.
fn grooveAcross(uv: vec2f) -> vec2f {
  let s = land.trackStep;
  return vec2f(
    textureSampleLevel(tracks, linearClamp, uv + vec2f(s, 0.0), 0.0).x - textureSampleLevel(tracks, linearClamp, uv - vec2f(s, 0.0), 0.0).x,
    textureSampleLevel(tracks, linearClamp, uv + vec2f(0.0, s), 0.0).x - textureSampleLevel(tracks, linearClamp, uv - vec2f(0.0, s), 0.0).x,
  );
}

fn hash2(p: vec2f) -> f32 {
  return fract(sin(dot(p, vec2f(127.1, 311.7))) * 43758.5453);
}

/// Smooth value noise, about 0 to 1, varying once per unit.
fn valueNoise(p: vec2f) -> f32 {
  let i = floor(p);
  let f = fract(p);
  let u = f * f * (vec2f(3.0, 3.0) - f * 2.0);
  let top = mix(hash2(i), hash2(i + vec2f(1.0, 0.0)), u.x);
  let bottom = mix(hash2(i + vec2f(0.0, 1.0)), hash2(i + vec2f(1.0, 1.0)), u.x);
  return mix(top, bottom, u.y);
}

/// How much of a pixel an ink line covers where `v` crosses a whole number, the line `width` pixels
/// wide. Lines fade out where they'd crowd closer than a few pixels, so the far land doesn't shimmer.
fn isoLine(v: f32, width: f32) -> f32 {
  let f = fract(v);
  let dist = min(f, 1.0 - f);
  let w = fwidth(v);
  return (1.0 - smoothstep(w * width * 0.5, w * (width * 0.5 + 1.0), dist)) * (1.0 - smoothstep(0.12, 0.3, w));
}

/// Old paper, blotched with age, over the land.
fn parchment(world: vec3f) -> vec3f {
  let p = world.xz / (land.spacing * 9.0);
  let blot = valueNoise(p) * 0.65 + valueNoise(p * 2.7) * 0.35;
  return mix(FANTASY_MAP_PAPER, FANTASY_MAP_PAPER_STAIN, smoothstep(0.35, 0.9, blot) * 0.55);
}

/// Ink over the shaded paper: contour lines, bolder every fifth, and hatching in the shadows.
fn inked(rgb: vec3f, world: vec3f, l: f32, strength: f32) -> vec3f {
  let shaded = mix(rgb * PAPER_SHADE, rgb, 0.3 + 0.7 * l);
  // Hatching only in the deeper shadows, as an engraver would.
  let hatch = isoLine((world.x - world.z) / (land.spacing * 1.4), 1.1) * (1.0 - smoothstep(0.3, 0.6, l)) * 0.25;
  let contour = max(isoLine(world.y / FANTASY_MAP_CONTOUR_M, 1.0) * 0.3, isoLine(world.y / (FANTASY_MAP_CONTOUR_M * 5.0), 1.8) * 0.5);
  return mix(shaded, FANTASY_MAP_INK, max(hatch, contour) * strength);
}

// ---------- The cartoon map ----------

@fragment
fn toonFragment(in: LandOut) -> @location(0) vec4f {
  let n = normalize(in.normal);
  let world = in.world;
  let uv = terrainUv(world);
  let sunlight = textureSample(light, linearClamp, uv).x;
  let track = textureSample(tracks, linearClamp, uv);
  // Your tracks are a groove pressed into the snow: its walls bend the ground's normal, so the
  // wall turned from the sun falls into shade and the one facing it catches the light.
  let across = grooveAcross(uv);
  let pressed = normalize(n + vec3f(across.x, 0.0, across.y) * SHADING_GROOVE_STEEP);
  let wall = (dot(pressed, land.sunDir) - dot(n, land.sunDir)) * mix(SHADING_GROOVE_WALL_IN_SHADOW, 1.0, sunlight);
  let l = bands(max(dot(n, land.sunDir), 0.0) * sunlight);
  // The pistes tint the snow, light and shade and all (pistes.ts; white where there are none).
  let piste = textureSample(map, linearClamp, uv).xyz;
  let snow = mix(SHADING_SNOW_SHADE, vec3f(1.0, 1.0, 1.0) * land.sunColor, l) * piste;
  let rock = mix(SHADING_ROCK_SHADE, SHADING_ROCK_LIT * land.sunColor, l);
  let bare = smoothstep(SHADING_ROCK_STEEP_FROM, SHADING_ROCK_STEEP_TO, n.y);
  // Its floor packed snow, a little greyer the faster you went, and the wall in shade a soft
  // grey-blue, smoothly rather than in the land's bands.
  let floorColor = mix(
    snow,
    snow * mix(SHADING_GROOVE_PACKED, SHADING_GROOVE_PACKED_FAST, track.w),
    smoothstep(SHADING_GROOVE_FLOOR_FROM, SHADING_GROOVE_FLOOR_TO, track.x),
  );
  let shaded = mix(floorColor, floorColor * SHADING_GROOVE_WALL_SHADE, clamp(-wall * SHADING_GROOVE_WALL_STRENGTH, 0.0, 1.0));
  let rgb = mix(mix(shaded, rock, bare), SHADING_RIDGE_INK_COLOR, ridgeInk(n, world) * SHADING_RIDGE_INK_STRENGTH);
  return vec4f(fogged(rgb, world, SKY), 1.0);
}

// The street map, with just enough light and shade on it to feel the land.
@fragment
fn streetFragment(in: LandOut) -> @location(0) vec4f {
  let world = in.world;
  let uv = terrainUv(world);
  let m = textureSample(map, linearClamp, uv);
  let street = m.xyz;
  let sunlight = textureSample(light, linearClamp, uv).x;
  let l = max(dot(normalize(in.normal), land.sunDir), 0.0) * sunlight;
  let ground = street * mix(SHADING_STREET_SHADE, SHADING_STREET_LIT, bands(l));
  let shore = m.w * 255.0; // how far out on the water, in pixels of the map
  let isLake = smoothstep(0.3, 1.3, shore);
  let blue = mix(
    mix(SHADING_WATER_SHALLOWS, SHADING_WATER_WATER, smoothstep(SHADING_WATER_SHALLOWS_PX - 1.0, SHADING_WATER_SHALLOWS_PX + 1.0, shore)),
    SHADING_WATER_DEEP,
    smoothstep(SHADING_WATER_DEEP_PX - 1.0, SHADING_WATER_DEEP_PX + 1.0, shore),
  );
  // Slow glints that drift across the water.
  let ripple = world.xz / (land.spacing * 4.0);
  let t = land.time;
  let glint = sin(ripple.x + t * 0.8 + sin(ripple.y * 0.7) * 2.0) * sin(ripple.y * 1.7 - t * 0.5 + sin(ripple.x * 0.5));
  let lake = mix(blue, SHADING_WATER_GLINT, smoothstep(0.93, 0.98, glint) * SHADING_WATER_GLINT_STRENGTH);
  return vec4f(hazed(fogged(mix(ground, lake, isLake), world, SKY), uv, SKY), 1.0);
}

// ---------- The fantasy map ----------

// On a ski day: the snow is the paper itself, olive below the treeline, brown rock where it's too
// steep for snow, the slopes shaded with ink.
@fragment
fn fantasySnowFragment(in: LandOut) -> @location(0) vec4f {
  let n = normalize(in.normal);
  let world = in.world;
  let uv = terrainUv(world);
  let sunlight = textureSample(light, linearClamp, uv).x;
  let track = textureSample(tracks, linearClamp, uv);
  let l = bands(max(dot(n, land.sunDir), 0.0) * sunlight);
  let paper = parchment(world);
  let below = 1.0 - smoothstep(PINES_TREELINE_M - 700.0, PINES_TREELINE_M - 100.0, world.y);
  let ground = mix(paper, mix(paper, FANTASY_MAP_LOWLAND, 0.6), below);
  let bare = smoothstep(SHADING_ROCK_STEEP_FROM, SHADING_ROCK_STEEP_TO, n.y);
  // The pistes as a wash of colour on the page, paler than on the cartoon map.
  let piste = textureSample(map, linearClamp, uv).xyz;
  let washed = ground * mix(vec3f(1.0, 1.0, 1.0), piste, 0.6);
  let drawn = inked(mix(washed, FANTASY_MAP_ROCK, bare * 0.85), world, l, 1.0);
  // Your tracks drawn on the page in ink and filled in the map's red, deeper the faster you went.
  let outlined = mix(drawn, FANTASY_MAP_INK, smoothstep(0.35, 0.55, track.y) * 0.9);
  let grooved = mix(outlined, mix(drawn, FANTASY_MAP_TRAIL[2], mix(0.55, 0.95, track.w)), smoothstep(0.4, 0.6, track.x));
  let rgb = mix(grooved, FANTASY_MAP_INK, ridgeInk(n, world) * 0.85);
  return vec4f(hazed(fogged(rgb, world, FANTASY_SKY), uv, FANTASY_SKY), 1.0);
}

// On a ride: the street map retold in sepia, its woods in olive, its water a muted green-blue with
// ripple lines along the shore, like an old chart.
@fragment
fn fantasyStreetFragment(in: LandOut) -> @location(0) vec4f {
  let world = in.world;
  let uv = terrainUv(world);
  let m = textureSample(map, linearClamp, uv);
  let street = m.xyz;
  let sunlight = textureSample(light, linearClamp, uv).x;
  let l = bands(max(dot(normalize(in.normal), land.sunDir), 0.0) * sunlight);
  let lum = dot(street, vec3f(0.3, 0.59, 0.11));
  let woods = smoothstep(0.02, 0.1, street.y - max(street.x, street.z));
  let paper = parchment(world);
  let toned = mix(FANTASY_MAP_ROCK, paper, smoothstep(0.1, 0.8, lum));
  let ground = inked(mix(toned, FANTASY_MAP_FOREST * paper, woods * 0.5), world, mix(0.55, 1.0, l), 0.7);
  let shore = m.w * 255.0; // how far out on the water, in pixels of the map
  let isLake = smoothstep(0.3, 1.3, shore);
  let water = mix(FANTASY_MAP_WATER, FANTASY_MAP_WATER_DEEP, smoothstep(SHADING_WATER_SHALLOWS_PX, SHADING_WATER_DEEP_PX, shore));
  let lake = mix(water, FANTASY_MAP_INK, isoLine(shore / 6.0, 1.0) * 0.35 * (1.0 - smoothstep(18.0, 30.0, shore)));
  return vec4f(hazed(fogged(mix(ground, lake, isLake), world, FANTASY_SKY), uv, FANTASY_SKY), 1.0);
}

// ---------- The realistic map ----------

/// The sky seen along `dir`: deep blue overhead, pale at the horizon, warm round a low sun.
fn skyColor(dir: vec3f) -> vec3f {
  let sun = land.sunDir;
  let up = max(dir.y, 0.0);
  let cosSun = max(dot(dir, sun), 0.0);
  let low = 1.0 - smoothstep(0.02, 0.35, sun.y);
  let horizon = mix(REALISTIC_HORIZON, REALISTIC_HORIZON * REALISTIC_DUSK * 1.6, low * pow(cosSun, 3.0) * 0.8);
  let base = mix(horizon, REALISTIC_ZENITH, pow(up, 0.45));
  let sunLin = pow(land.sunColor, vec3f(2.2));
  let glow = sunLin * (pow(cosSun, 8.0) * 0.25 + pow(cosSun, 90.0) * 0.8);
  let disc = sunLin * (smoothstep(0.99975, 0.9999, cosSun) * 30.0 * real.sunDisc);
  return base + (glow + disc) * smoothstep(-0.05, 0.02, dir.y);
}

fn realToScreen(x: vec3f) -> vec4f {
  return vec4f(toneMapped(x * real.exposure, real.tonemap), 1.0);
}

/// The detail tile at a place in its coarsest cells: smooth noise, and its slope per cell.
fn detailAt(cells: vec2f) -> vec3f {
  let t = textureSample(detail, linearRepeatMip, cells / real.detailCells);
  return vec3f(t.x, (t.yz - 0.5) / real.detailGain);
}

/// The tile's white noise for a whole-numbered cell, 0 to 1, the same however near it is.
fn whiteAt(cell: vec2f) -> f32 {
  let wrapped = cell - floor(cell / real.detailSide) * real.detailSide;
  return textureLoad(detail, vec2i(wrapped), 0).w;
}

fn pisteMaskAt(uv: vec2f) -> f32 {
  let c = textureSampleLevel(map, linearClamp, uv, 0.0).xyz;
  return smoothstep(0.04, 0.15, 1.0 - min(min(c.x, c.y), c.z));
}

// On a ski day: snow, rock and forest lit by the sun and the blue sky, in linear light, fading into
// the air with distance.
@fragment
fn realSnowFragment(in: LandOut) -> @location(0) vec4f {
  let n = normalize(in.normal);
  let world = in.world;
  let uv = terrainUv(world);
  let sunlight = textureSample(light, linearClamp, uv).x;
  let lk = textureSample(look, linearClamp, uv);
  let track = textureSample(tracks, linearClamp, uv);
  let metresPerPx = fwidth(world.x) + fwidth(world.z);

  // Noise finer than the grid, in metres on the ground.
  let fbm = detailAt(world.xz / 7.0).x;
  let big = detailAt(world.xz / 60.0 + vec2f(11.0, 5.0)).x;

  // Where snow lies: rock shows through where it is steep, later in hollows and on north slopes,
  // sooner on ridges, with a ragged edge.
  let steep = 1.0 - n.y;
  let flat = max(length(n.xz), 0.001);
  let north = (-n.z / flat) * smoothstep(0.03, 0.15, steep);
  let hollow = (lk.y - 0.5) * 0.6 + (lk.z - 0.5) * 0.4;
  let shift = clamp(
    hollow * real.gullySnow * 0.3 + north * real.northSnow * 0.08 + (fbm - 0.5) * 0.16 * real.detail + (big - 0.5) * 0.06,
    -0.14,
    0.2,
  );
  let rock = smoothstep(real.rockFrom + shift, real.rockTo + shift, steep);

  // The pistes: groomed snow, its edges in the difficulty colour.
  let pisteColor = textureSample(map, linearClamp, uv).xyz;
  let piste = smoothstep(0.04, 0.15, 1.0 - min(min(pisteColor.x, pisteColor.y), pisteColor.z));
  // A thin line in the difficulty colour along each piste's edge, about two pixels wide however near:
  // inside a piste, but with land that isn't within a pixel and a half of it, the reach measured on the
  // ground (the picture's own mask is too coarse to find its edge any finer).
  let reach = (metresPerPx * 0.75) / (f32(gridN() - 1) * land.spacing);
  let outside = min(
    min(pisteMaskAt(uv + vec2f(reach, 0.0)), pisteMaskAt(uv - vec2f(reach, 0.0))),
    min(pisteMaskAt(uv + vec2f(0.0, reach)), pisteMaskAt(uv - vec2f(0.0, reach))),
  );
  let line = piste * (1.0 - outside) * real.pisteAccent * 0.8;
  // Its colour: near the edge the picture's colour can be part white, so the hue is taken back to the
  // pistes' own paleness, then deepened.
  let away = vec3f(1.0) - pisteColor;
  let hue = vec3f(1.0) - away / max(max(max(away.x, away.y), away.z), 0.0001) * 0.3;
  let accent = pow(hue, vec3f(4.0 * 2.2));
  // The whole piste in a paler wash of it, lit as the snow is (pisteFill; none on a day): up to 1 how
  // much of it, above 1 the wash deeper too.
  let paler = mix(vec3f(1.0), pow(hue, vec3f(1.5 * 2.2 * max(real.pisteFill, 1.0))), piste * min(real.pisteFill, 1.0));
  // The picked piste in its colour in full, as its edge is (within the piste's own edges).
  let wash = mix(paler, accent, textureSample(picked, linearClamp, uv).x * piste);

  // Forest below the treeline, in patches, never on a piste or a cliff: from afar only, where the
  // trees themselves are too small to see (close up, the tree models are the forest).
  let ragged = smoothstep(0.25, 0.6, lk.w + (fbm - 0.5) * 0.35);
  let afar = smoothstep(0.5, 3.0, metresPerPx);
  let forest = ragged * afar * (1.0 - smoothstep(0.35, 0.6, steep)) * (1.0 - piste) * real.forest;

  // Small relief: rock strata and ribs, wind ripples on the snow, smoother on a piste. On snow,
  // ripples drawn out across the wind (one fixed wind, from the west), on rock a coarser grain.
  // Only close up, and the strata only on rock: what's left out is multiplied by 0 anyway. Sampled with
  // derivatives taken outside the branches, so they read the mip level they would everywhere.
  let q = mix(vec2f(world.x / 1.2, world.z / 6.0), world.xz / 3.0, rock) / real.detailCells;
  let qx = dpdx(q);
  let qy = dpdy(q);
  let near = 1.0 - smoothstep(1.5, 6.0, metresPerPx);
  let bump = real.detail * near * mix(0.07 * (1.0 - piste * min(real.groomed, 1.0)), 0.9, rock);
  var slope = vec2f(0.0);
  if (bump > 0.0) {
    slope = (textureSampleGrad(detail, linearRepeatMip, q, qx, qy).yz - 0.5) / real.detailGain * 0.8;
  }
  // The groove of your tracks bends the ground's normal too, where a track's outline reaches.
  var across = vec2f(0.0);
  if (track.y > 0.0) {
    across = grooveAcross(uv);
  }
  let nn = normalize(n + vec3f(slope.x, 0.0, slope.y) * bump + vec3f(across.x, 0.0, across.y) * SHADING_GROOVE_STEEP);

  // Albedo.
  let sq = vec2f(world.y / 2.5 + fbm * 3.0, world.x / 300.0) / real.detailCells;
  let sx = dpdx(sq);
  let sy = dpdy(sq);
  var strata = 0.0;
  if (rock > 0.0) {
    strata = textureSampleGrad(detail, linearRepeatMip, sq, sx, sy).x;
  }
  let rockAlbedo = mix(REALISTIC_ROCK, REALISTIC_ROCK_PALE, clamp(strata * fbm * 1.6 * real.detail, 0.0, 1.0));
  let snowAlbedo = REALISTIC_SNOW * (1.0 + piste * 0.04 * real.groomed - (1.0 - piste) * (fbm - 0.5) * 0.06);
  let packed = snowAlbedo * mix(1.0, 0.86, smoothstep(SHADING_GROOVE_FLOOR_FROM, SHADING_GROOVE_FLOOR_TO, track.x));
  let snowy = mix(packed * wash, accent, line);
  let ground = mix(mix(snowy, REALISTIC_FOREST_FLOOR * (0.6 + fbm * 0.8), forest), rockAlbedo, rock);

  // Light: the sun, wrapping round the snow, and the sky, blue, into what AO lets through.
  let sun = land.sunDir;
  let sunLin = pow(land.sunColor, vec3f(2.2)) * real.sunStrength;
  let ndl = dot(nn, sun);
  let wrapped = clamp((ndl + real.wrap) / (1.0 + real.wrap), 0.0, 1.0);
  let diffuse = mix(wrapped, max(ndl, 0.0), max(rock, forest));
  let ao = clamp(1.0 - (1.0 - lk.x) * 1.8 * real.aoStrength, 0.1, 1.0);
  let daylight = 0.35 + 0.65 * smoothstep(-0.05, 0.4, sun.y);
  let skyLight = REALISTIC_SKY_AMBIENT * (real.skyStrength * daylight * (0.55 + 0.45 * nn.y) * ao);
  var rgb = ground * (sunLin * (diffuse * sunlight) + skyLight);

  // Sparkle: tiny facets of snow catching the sun, fixed on the ground so they don't flicker. Only close up,
  // where a facet is bigger than a pixel, and only in the lucky cells.
  if (metresPerPx < 1.2) {
    let cell = floor(world.xz / 0.6);
    let lucky = step(0.97, whiteAt(cell));
    if (lucky > 0.0) {
      let V = normalize(land.eye - world);
      let facet = normalize(n + vec3f(whiteAt(cell + vec2f(101.0, 37.0)) - 0.5, 0.3, whiteAt(cell + vec2f(53.0, 179.0)) - 0.5) * 0.7);
      let glint = pow(max(dot(reflect(sun * -1.0, facet), V), 0.0), 40.0);
      let snowOnly = (1.0 - rock) * (1.0 - forest);
      let sparkle = lucky * glint * sunlight * snowOnly * (1.0 - smoothstep(0.3, 1.2, metresPerPx)) * real.sparkle * 4.0;
      rgb = rgb + sunLin * sparkle;
    }
  }

  // The air: distant land fades into the sky behind it, and so does the edge of the map.
  let toLand = world - land.eye;
  let behind = skyColor(normalize(vec3f(toLand.x, max(toLand.y, 0.0), toLand.z)));
  let air = 1.0 - exp((-length(toLand) / land.fogFar) * 1.1 * real.haze);
  let edgeOf = max(abs(uv.x - 0.5), abs(uv.y - 0.5));
  let fade = max(air * 0.9, smoothstep(0.5 - SHADING_EDGE_HAZE, 0.5 - 0.01, edgeOf));
  return realToScreen(mix(rgb, behind * 0.95, fade));
}

// The sky behind the realistic land, where nothing has been drawn: the ray through each pixel.
struct SkyOut {
  @builtin(position) pos: vec4f,
  @location(0) ndc: vec2f,
}

@vertex
fn skyVertex(@builtin(vertex_index) v: u32) -> SkyOut {
  var ndc = vec2f(-1.0, -1.0);
  if (v == 1u) {
    ndc = vec2f(3.0, -1.0);
  }
  if (v == 2u) {
    ndc = vec2f(-1.0, 3.0);
  }
  var out: SkyOut;
  out.pos = vec4f(ndc, 1.0, 1.0);
  out.ndc = ndc;
  return out;
}

@fragment
fn skyFragment(in: SkyOut) -> @location(0) vec4f {
  let nearPoint = real.invViewProj * vec4f(in.ndc, 0.0, 1.0);
  let farPoint = real.invViewProj * vec4f(in.ndc, 1.0, 1.0);
  let dir = normalize(farPoint.xyz / farPoint.w - nearPoint.xyz / nearPoint.w);
  return realToScreen(skyColor(dir));
}
