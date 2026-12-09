// The pistes' and lifts' names on the snow (the core's ground_text.rs): a glyph an instance, draped on the land
// as a small grid (GRID_U × GRID_V quads, 6 vertices each), its letter from the atlas's distance field,
// in its fill on its edge (a piste's: white on its colour; a lift's: dark on white), fading into the fog with the land. Each name is there twice,
// reading each way, and at each size: an instance shows as much as the frame's fade for its size (`ems`,
// `fades`: at most two at once, crossfading) and only the way that reads left to right on the picture;
// the rest fold away off the picture.
//
// An instance is 6 vec4 (attributes 0 to 5): its middle on the line and the way along (x, z, tx, tz); its
// box round that, ems (u0, u1 along, v0, v1 up); its cell in the atlas (s0, t0, s1, t1); its edge's colour
// and its em in metres (negative: the way back); the name's ends on the line (ax, az, bx, bz); its fill's
// colour and what it names (0 a piste, 1 a lift: `kinds` says how much of each shows).

struct GroundTextParams {
  viewProj: mat4x4f,
  eye: vec3f,
  spacing: f32, // metres between height points
  fogNear: f32,
  fogFar: f32,
  ems: vec4f, // the sizes, metres an em (the core's ground_text::EMS_M), 0 past them
  fades: vec4f, // how much each shows, 0 to 1
  spreadPx: f32, // atlas pixels from a glyph's edge to the field's 0 or 1
  emPx: f32, // atlas pixels an em
  edgeEm: f32, // how wide the edge round each letter is, ems
  lift: f32, // metres over the snow
  n: u32, // height points a side
  kinds: vec2f, // how much the pistes' names show, and the lifts', 0 to 1
}

@group(0) @binding(0) var<uniform> text: GroundTextParams;
@group(0) @binding(1) var heights: texture_2d<f32>;
@group(0) @binding(2) var atlas: texture_2d<f32>;
@group(0) @binding(3) var linearRepeatMip: sampler;

fn gridSpacing() -> f32 {
  return text.spacing;
}
fn gridN() -> i32 {
  return i32(text.n);
}

// #include heights.wgsl

const GRID_U = 4u;
const GRID_V = 2u;

struct GlyphOut {
  @builtin(position) pos: vec4f,
  @location(0) uv: vec2f,
  @location(1) edge: vec3f,
  @location(2) fade: f32,
  @location(3) fill: vec3f,
}

/// Where a point on the snow is on the picture, left to right (clip x over w); far left behind the camera.
fn acrossPicture(x: f32, z: f32) -> f32 {
  let c = text.viewProj * vec4f(x, heightAt(x, z), z, 1.0);
  return select(-1e6, c.x / c.w, c.w > 0.0001);
}

@vertex
fn glyphVertex(
  @builtin(vertex_index) v: u32,
  @location(0) middle: vec4f,
  @location(1) box: vec4f,
  @location(2) cell: vec4f,
  @location(3) paint: vec4f,
  @location(4) ends: vec4f,
  @location(5) ink: vec4f,
) -> GlyphOut {
  var out: GlyphOut;
  out.pos = vec4f(2.0, 2.0, 2.0, 1.0);
  out.uv = vec2f(0.0);
  out.edge = paint.rgb;
  out.fill = ink.rgb;
  out.fade = 0.0;
  let em = abs(paint.w);
  let back = paint.w < 0.0;
  // As much as its size shows, and only the way that reads left to right: the name's end right of its start.
  let kind = select(text.kinds.x, text.kinds.y, ink.w > 0.5);
  let size = kind * dot(text.fades, select(vec4f(0.0), vec4f(1.0), abs(text.ems - vec4f(em)) < vec4f(0.5)));
  if (size <= 0.001) {
    return out;
  }
  let forward = acrossPicture(ends.z, ends.w) >= acrossPicture(ends.x, ends.y);
  if (forward == back) {
    return out;
  }
  // This vertex's corner of its quad of the grid, 0 to 1 across the glyph's box.
  let quad = v / 6u;
  let k = v % 6u;
  let corner = array<vec2f, 6>(vec2f(0.0, 0.0), vec2f(1.0, 0.0), vec2f(0.0, 1.0), vec2f(0.0, 1.0), vec2f(1.0, 0.0), vec2f(1.0, 1.0))[k];
  let f = vec2f((f32(quad % GRID_U) + corner.x) / f32(GRID_U), (f32(quad / GRID_U) + corner.y) / f32(GRID_V));
  let u = mix(box.x, box.y, f.x);
  let up = mix(box.z, box.w, f.y);
  // Along the way it reads, and up to its left as seen from above (x east, z south: (tz, -tx)).
  let along = middle.zw;
  let left = vec2f(along.y, -along.x);
  let xz = middle.xy + (along * u + left * up) * em;
  let world = vec3f(xz.x, heightAt(xz.x, xz.y) + text.lift, xz.y);
  let c = text.viewProj * vec4f(world, 1.0);
  // Pulled a little toward the camera, to win over the land it lies on.
  out.pos = vec4f(c.xy, c.z - 0.001 * c.w, c.w);
  // The atlas's rows go down: the box's top (f.y 1) is the cell's top (t0).
  out.uv = vec2f(mix(cell.x, cell.z, f.x), mix(cell.w, cell.y, f.y));
  out.fade = size * (1.0 - smoothstep(text.fogNear, text.fogFar, length(world - text.eye)));
  return out;
}

@fragment
fn glyphFragment(in: GlyphOut) -> @location(0) vec4f {
  // Atlas pixels from the letter's edge, positive inside, and how many of them a screen pixel spans.
  let d = (textureSample(atlas, linearRepeatMip, in.uv).r - 0.5) * 2.0 * text.spreadPx;
  let aa = max(fwidth(d), 0.0001) * 0.75;
  let edge = text.edgeEm * text.emPx;
  let inside = smoothstep(-aa, aa, d);
  let outline = smoothstep(-edge - aa, -edge + aa, d);
  let alpha = outline * in.fade;
  if (alpha <= 0.002) {
    discard;
  }
  return vec4f(mix(in.edge, in.fill, inside), alpha);
}
