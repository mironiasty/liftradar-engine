// Solid models (lifts, trees, houses, chairs) and the figures on their bones, drawn as cartoons: flat
// bands of light and shade, with an ink outline and a thin white halo, both the model's back faces
// pushed out along the normals (the halo first, leaving no depth). On the realistic map, the body
// only, lit as the land is. A pass a draw: `flat` 1 draws the outline or halo in `flatColor`.
//
// A vertex is 4 vec4 (attributes 0 to 3): position + stretch, normal + bone, r g b + tint, outline
// direction. A model's instance (4, 5): position + yaw, pitch + stretch + size + status (a lift station's:
// 0 none, 1 open, 2 closed, 3 in preparation (open's green, pulsing paler by `seconds`), painting its tinted parts,
// the canopy, in the 2D map's colours; 10 more for a station's
// status ball, its size its radius and its stretch how many CSS pixels across it is at least, grown round its
// origin from afar: it has no stretching vertices; its pitch the metres a pixel closer than which it shrinks away,
// gone at STATUS_BALL_GONE of that, where the roofs show the status). A figure's: position
// + yaw, its jacket; its bones in `bones`, a row an instance, 4 texels (columns) a bone.

// #include look.wgsl
// #include tone.wgsl

struct ModelParams {
  viewProj: mat4x4f,
  sunDir: vec3f,
  unit: f32, // world metres per model unit
  sunColor: vec3f,
  grow: f32, // model units the outline is pushed out; a figure's at least `inkPx` too
  flatColor: vec3f,
  flat: u32, // 1: the outline or halo, in flatColor
  realistic: u32, // 1: lit as the realistic map's land, then tone-mapped
  exposure: f32,
  tonemap: f32,
  sunStrength: f32,
  skyStrength: f32,
  viewPxY: f32, // the view's height in CSS pixels (figures)
  height: f32, // a figure's height in scaled model units, for its smallest size on screen
  inkPx: f32, // CSS pixels a figure's outline is at least
  pxPerUnitDepth: f32, // 0.5 / tan(fovy / 2): pixels per unit at clip w 1, over the view's height
  seconds: f32, // a clock, in seconds, for what pulses (a station in preparation); left at 0, it stands still, half paler
}

@group(0) @binding(0) var<uniform> model: ModelParams;
@group(0) @binding(1) var bones: texture_2d<f32>;

struct Vertex {
  @location(0) position: vec4f,
  @location(1) normal: vec4f,
  @location(2) paint: vec4f,
  @location(3) outward: vec4f,
}

struct ModelOut {
  @builtin(position) pos: vec4f,
  @location(0) normal: vec3f,
  @location(1) color: vec3f,
  @location(2) glow: f32, // how much of its colour it keeps in the shade (a status ball: a mark, not a thing)
}

/// Turns a model direction by an instance's pitch, then yaw.
fn turn(v: vec3f, yaw: f32, pitch: f32) -> vec3f {
  let y = v.y * cos(pitch) + v.z * sin(pitch);
  let z = v.z * cos(pitch) - v.y * sin(pitch);
  return vec3f(v.x * cos(yaw) + z * sin(yaw), y, z * cos(yaw) - v.x * sin(yaw));
}

/// Turns a direction by a figure's yaw.
fn turnYaw(v: vec3f, yaw: f32) -> vec3f {
  return vec3f(v.x * cos(yaw) + v.z * sin(yaw), v.y, v.z * cos(yaw) - v.x * sin(yaw));
}

@vertex
fn meshVertex(vertex: Vertex, @location(4) one: vec4f, @location(5) two: vec4f) -> ModelOut {
  let p = vertex.position;
  var size = two.z;
  var status = two.w;
  var pitch = two.x;
  var glow = 0.0;
  if (status > 9.5) {
    glow = STATUS_BALL_GLOW;
    status -= 10.0;
    pitch = 0.0;
    // Pixels a model unit at the instance, as a figure's, and metres a pixel there.
    let c = model.viewProj * vec4f(one.xyz, 1.0);
    let pxPerUnit = (model.unit * model.viewPxY * model.pxPerUnitDepth) / max(c.w, 0.0001);
    let metresPerPx = model.unit / max(pxPerUnit, 0.0001);
    let away = smoothstep(two.x * STATUS_BALL_GONE, two.x, metresPerPx);
    size = two.z * max(1.0, two.y / (2.0 * two.z * pxPerUnit)) * away;
  }
  let local = (vec3f(p.x, p.y - p.w * two.y, p.z) + vertex.outward.xyz * model.grow) * size;
  let world = one.xyz + turn(local, one.w, pitch) * model.unit;
  var out: ModelOut;
  out.pos = model.viewProj * vec4f(world, 1.0);
  out.normal = turn(vertex.normal.xyz, one.w, two.x);
  out.color = stationPaint(vertex.paint, status);
  out.glow = glow;
  return out;
}

/// How much of its colour a station's status ball keeps where it's in the shade, and how far in (as much of its
/// pitch's metres a pixel) it's gone.
const STATUS_BALL_GLOW = 0.85;
const STATUS_BALL_GONE = 0.8;

/// How long a station in preparation takes to go paler and back, in seconds (the site's dot: 1.2 s each way), and
/// how much paler it gets, towards white.
const PREPARATION_PULSE_S = 2.4;
const PREPARATION_PALE = 0.55;

/// A vertex's colour, or on a tinted one (a station's canopy) its lift's status: open, closed, or in preparation.
fn stationPaint(paint: vec4f, status: f32) -> vec3f {
  if (paint.w < 0.5 || status < 0.5) {
    return paint.xyz;
  }
  if (status > 2.5) {
    let pale = 0.5 + 0.5 * sin(model.seconds * 6.2831853 / PREPARATION_PULSE_S);
    return mix(LIFT_STATION_OPEN, vec3f(1.0), PREPARATION_PALE * pale);
  }
  return select(LIFT_STATION_OPEN, LIFT_STATION_CLOSED, status > 1.5);
}

fn bone(instance: u32, b: u32) -> mat4x4f {
  let at = vec2i(i32(b * 4u), i32(instance));
  return mat4x4f(
    textureLoad(bones, at, 0),
    textureLoad(bones, at + vec2i(1, 0), 0),
    textureLoad(bones, at + vec2i(2, 0), 0),
    textureLoad(bones, at + vec2i(3, 0), 0),
  );
}

@vertex
fn figureVertex(vertex: Vertex, @location(4) one: vec4f, @location(5) jacket: vec4f, @builtin(instance_index) inst: u32) -> ModelOut {
  let m = bone(inst, u32(vertex.normal.w + 0.5));
  // Model units per CSS pixel at the figure, and how much it grows to stay readable.
  let c = model.viewProj * vec4f(one.xyz, 1.0);
  let pxPerUnit = (model.unit * model.viewPxY * model.pxPerUnitDepth) / max(c.w, 0.0001);
  let grow = max(1.0, SKIER_MESH_MIN_HEIGHT_PX / (model.height * pxPerUnit));
  let unitsPerPx = 1.0 / (pxPerUnit * grow);
  let posed = (m * vec4f(vertex.position.xyz, 1.0)).xyz * SKIER_MESH_SCALE;
  let outward = (m * vec4f(vertex.outward.xyz, 0.0)).xyz;
  let local = posed + outward * max(model.grow, model.inkPx * unitsPerPx);
  let world = one.xyz + turnYaw(local, one.w) * (model.unit * grow);
  var out: ModelOut;
  out.pos = model.viewProj * vec4f(world, 1.0);
  out.normal = turnYaw((m * vec4f(vertex.normal.xyz, 0.0)).xyz, one.w);
  out.color = select(vertex.paint.xyz, jacket.xyz, vertex.paint.w > 0.5);
  out.glow = 0.0;
  return out;
}

@fragment
fn modelFragment(in: ModelOut) -> @location(0) vec4f {
  if (model.flat == 1u) {
    return vec4f(model.flatColor, 1.0);
  }
  if (model.realistic == 1u) {
    let lit = realModelColor(in.color, in.normal, model.sunDir, model.sunColor, model.exposure, model.tonemap, model.sunStrength, model.skyStrength);
    return vec4f(mix(lit, max(lit, in.color), in.glow), 1.0);
  }
  // Two bands of light and a slight highlight (look.json shading.models).
  let sun = dot(normalize(in.normal), model.sunDir);
  let lit = SHADING_MODELS_SHADE + model.sunColor * SHADING_MODELS_SUN_TINT;
  let band = smoothstep(SHADING_MODELS_BAND_FROM, SHADING_MODELS_BAND_TO, sun);
  let bright = 1.0 + SHADING_MODELS_HIGHLIGHT * smoothstep(SHADING_MODELS_HIGHLIGHT_FROM, SHADING_MODELS_HIGHLIGHT_TO, sun);
  let shaded = in.color * mix(SHADING_MODELS_SHADE, lit, band) * bright;
  return vec4f(mix(shaded, max(shaded, in.color), in.glow), 1.0);
}
