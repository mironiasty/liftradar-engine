// Your tracks in the snow: every piece of every run skied so far as a capsule in the texture over the
// terrain square (r groove, g its outline, a how fast), max-blended so crossing tracks don't dig
// deeper than one.

// #include look.wgsl

struct GrooveParams {
  time: f32,
  stagger: f32, // 0: every run pushes off at time 0; 1: each run at its own start
  sampleS: f32,
  halfSize: f32, // half the terrain square, metres
  maxCount: u32,
  halfM: f32, // half the width of a track
}

@group(0) @binding(0) var<uniform> groove: GrooveParams;
@group(0) @binding(1) var points: texture_2d<f32>;
@group(0) @binding(2) var runs: texture_2d<f32>;

// #include runs.wgsl

struct GrooveOut {
  @builtin(position) pos: vec4f,
  @location(0) local: vec2f,
  @location(1) length: f32,
  @location(2) speed: f32,
}

@vertex
fn grooveVertex(@builtin(vertex_index) v: u32, @builtin(instance_index) inst: u32) -> GrooveOut {
  let run = inst / groove.maxCount;
  let i = inst % groove.maxCount;
  let r = runAt(run);
  let now = (groove.time - groove.stagger * r.start) / groove.sampleS;
  var out: GrooveOut;
  out.pos = vec4f(2.0, 2.0, 2.0, 1.0);
  out.local = vec2f(0.0, 0.0);
  out.length = 0.0;
  out.speed = 0.0;
  if (i + 1u < r.count && f32(i) < now) {
    let a = sampleAt(run, f32(i));
    let b = sampleAt(run, min(f32(i + 1u), now));
    var along = b.xz - a.xz;
    let len = length(along);
    if (len < 0.001) {
      along = vec2f(1.0, 0.0);
    }
    along = normalize(along);
    let across = vec2f(-along.y, along.x);
    let c = quadCorner(v);
    // A box around the piece, padded by the outline's width on every side; `local` is in metres from
    // the piece's start, along and across it.
    let padM = groove.halfM * SHADING_GROOVE_OUTLINE;
    let alongM = select(-padM, len + padM, c.x > 0.0);
    let acrossM = c.y * padM;
    let world = a.xz + along * alongM + across * acrossM;
    let uv = world / (2.0 * groove.halfSize) + 0.5;
    out.pos = vec4f(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    out.local = vec2f(alongM, acrossM);
    out.length = len;
    out.speed = clamp(b.w / SHADING_GROOVE_FAST_KMH, 0.0, 1.0);
  }
  return out;
}

@fragment
fn grooveFragment(in: GrooveOut) -> @location(0) vec4f {
  let halfM = groove.halfM;
  let dist = length(vec2f(in.local.x - clamp(in.local.x, 0.0, in.length), in.local.y));
  let g = smoothstep(halfM, halfM * 0.7, dist);
  let outline = smoothstep(halfM * SHADING_GROOVE_OUTLINE, halfM * (SHADING_GROOVE_OUTLINE - 0.25), dist);
  // The speed over the outline's whole width, so the groove inside reads it whole.
  return vec4f(g, outline, 0.0, outline * in.speed);
}
