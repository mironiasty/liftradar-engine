// Lines over the scene a few pixels wide however far: a ride's trails through its recorded points,
// outlined and faded with age, and the lifts' cables, with true depth.

struct TrailParams {
  viewProj: mat4x4f,
  viewPx: vec2f, // the view's size in CSS pixels
  time: f32, // seconds since the replay began
  stagger: f32, // 0: every run pushes off at time 0; 1: each run at its own start
  sampleS: f32,
  trailCount: u32, // pieces a trail
  fadePower: f32,
  minAlpha: f32,
  trailWidthPx: f32,
  outlined: u32, // 1 draws every trail a second time first, wider, in `outline`
  runCount: u32,
  outline: vec3f,
  ramp: array<vec4f, 6>, // r, g, b and the km/h it's reached at
}

struct CableParams {
  viewProj: mat4x4f,
  viewPx: vec2f,
  halfPx: f32, // CSS pixels each side of the middle
  color: vec4f, // and its alpha
}

@group(0) @binding(0) var<uniform> trail: TrailParams;
@group(0) @binding(1) var<uniform> cable: CableParams;
@group(0) @binding(2) var points: texture_2d<f32>;
@group(0) @binding(3) var runs: texture_2d<f32>;
@group(0) @binding(4) var ends: texture_2d<f32>; // a cable's straight pieces: two (x, y, z, 0) each

// #include runs.wgsl

struct LineOut {
  @builtin(position) pos: vec4f,
  @location(0) color: vec4f,
  @location(1) uv: vec2f,
}

fn speedColor(kmh: f32) -> vec3f {
  var color = trail.ramp[0].xyz;
  for (var i = 1u; i < 6u; i++) {
    let lo = trail.ramp[i - 1u];
    let hi = trail.ramp[i];
    if (kmh > lo.w) {
      color = mix(lo.xyz, hi.xyz, clamp((kmh - lo.w) / (hi.w - lo.w), 0.0, 1.0));
    }
  }
  return color;
}

/// Clip position of a world point, pulled slightly toward the camera so it wins against the ground.
fn toClip(p: vec4f) -> vec4f {
  let c = trail.viewProj * vec4f(p.xyz, 1.0);
  return vec4f(c.xy, c.z - 0.0015 * c.w, c.w);
}

@vertex
fn trailVertex(@builtin(vertex_index) v: u32, @builtin(instance_index) inst: u32) -> LineOut {
  let perRun = trail.trailCount + 1u;
  let allTrails = perRun * trail.runCount;
  let outline = trail.outlined == 1u && inst < allTrails;
  let piece = inst % allTrails;
  let run = piece / perRun;
  let seg = piece % perRun;
  let r = runAt(run);
  let c = quadCorner(v);
  var out: LineOut;
  out.pos = vec4f(2.0, 2.0, 2.0, 1.0);
  out.color = vec4f(0.0, 0.0, 0.0, 0.0);
  out.uv = c;
  let now = (trail.time - trail.stagger * r.start) / trail.sampleS; // fractional sample index
  let last = f32(r.count - 1u);
  if (seg > 0u && now >= 0.0) {
    // Newest piece goes from the dot to the last point it passed; the rest connect recorded points.
    let fHead = min(now, last);
    let iHead = i32(floor(fHead));
    var newerF = fHead;
    var olderIndex = iHead;
    if (seg > 1u) {
      newerF = f32(iHead - i32(seg) + 2);
      olderIndex = iHead - i32(seg) + 1;
    }
    if (olderIndex >= 0) {
      let s0 = sampleAt(run, newerF);
      let s1 = sampleAt(run, f32(olderIndex));
      let c0 = toClip(s0);
      let c1 = toClip(s1);
      var dir = (c1.xy / c1.w - c0.xy / c0.w) * trail.viewPx;
      if (length(dir) < 0.0001) {
        dir = vec2f(1.0, 0.0);
      }
      dir = normalize(dir);
      let age = clamp((now - newerF) / f32(trail.trailCount), 0.0, 1.0);
      let halfWidth = trail.trailWidthPx * 0.5 * (1.0 - age * select(0.6, 0.3, trail.outlined == 1u)) + select(0.5, 2.2, outline);
      let at = select(c0, c1, c.y > 0.0);
      let offset = vec2f(-dir.y, dir.x) * (halfWidth * c.x * 2.0) / trail.viewPx;
      out.pos = vec4f(at.xy + offset * at.w, at.z, at.w);
      let fade = max(pow(1.0 - age, trail.fadePower), trail.minAlpha) * 0.9;
      out.color = vec4f(select(speedColor(s0.w), trail.outline, outline), fade);
    }
  }
  return out;
}

@fragment
fn trailFragment(in: LineOut) -> @location(0) vec4f {
  let alpha = in.color.w * smoothstep(1.0, 0.15, abs(in.uv.x));
  return vec4f(in.color.xyz * alpha, alpha);
}

@vertex
fn cableVertex(@builtin(vertex_index) v: u32, @builtin(instance_index) inst: u32) -> LineOut {
  let c = quadCorner(v);
  // True depth, unlike a trail: cables hang clear of the ground, and pass under station roofs.
  let c0 = cable.viewProj * vec4f(dataAt(ends, inst * 2u).xyz, 1.0);
  let c1 = cable.viewProj * vec4f(dataAt(ends, inst * 2u + 1u).xyz, 1.0);
  var dir = (c1.xy / c1.w - c0.xy / c0.w) * cable.viewPx;
  if (length(dir) < 0.0001) {
    dir = vec2f(1.0, 0.0);
  }
  dir = normalize(dir);
  let at = select(c0, c1, c.y > 0.0);
  let offset = vec2f(-dir.y, dir.x) * (2.0 * cable.halfPx * c.x) / cable.viewPx;
  var out: LineOut;
  out.pos = vec4f(at.xy + offset * at.w, at.z, at.w);
  out.color = cable.color;
  out.uv = c;
  return out;
}

@fragment
fn cableFragment(in: LineOut) -> @location(0) vec4f {
  return vec4f(in.color.xyz, in.color.w * smoothstep(1.0, 0.3, abs(in.uv.x)));
}
