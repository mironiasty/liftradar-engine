// The light map: the mountains' shadows under the sun. Each texel marches toward the sun over the
// heights; a soft edge comes from how narrowly the ray clears the ground (docs/look-spec.md).
//
// The steps grow with the distance but never past 1.5 grid cells, and each texel starts at its own
// fraction of a step: with long steps that are the same for every texel, the sample nearest a sharp
// ridge slides on and off it from texel to texel, and soft edges break into stripes
// (docs/shared-shaders-plan.md, "Skąd ten plan").

struct ShadowParams {
  sunDir: vec3f, // unit, toward the sun
  spacing: f32, // metres between height points
  lightSize: f32, // texels along a side of the light map
  top: f32, // the highest height in the grid
  n: u32, // height points a side
}

@group(0) @binding(0) var<uniform> shadow: ShadowParams;
@group(0) @binding(1) var heights: texture_2d<f32>;

fn gridSpacing() -> f32 {
  return shadow.spacing;
}

fn gridN() -> i32 {
  return i32(shadow.n);
}

// #include heights.wgsl
// #include full_screen.wgsl

const SHADOW_STEPS = 128;
const SHADOW_SOFTNESS = 10.0;

@fragment
fn shadowFragment(@builtin(position) pos: vec4f) -> @location(0) vec4f {
  let hs = halfSize();
  let uv = pos.xy / shadow.lightSize;
  let x = uv.x * 2.0 * hs - hs;
  let z = uv.y * 2.0 * hs - hs;
  let start = vec3f(x, heightAt(x, z) + shadow.spacing * 0.5, z);
  // Interleaved gradient noise: a different first step in each texel.
  let jitter = fract(52.9829189 * fract(dot(floor(pos.xy), vec2f(0.06711056, 0.00583715))));
  var light = 1.0;
  var t = shadow.spacing * (0.5 + jitter);
  for (var i = 0; i < SHADOW_STEPS; i++) {
    let p = start + shadow.sunDir * t;
    if (abs(p.x) > hs || abs(p.z) > hs) {
      break;
    }
    light = min(light, SHADOW_SOFTNESS * (p.y - heightAt(p.x, p.z)) / t);
    // Done early where nothing further on can change it: in full shadow, or above every peak and
    // climbing faster than the light's softness (the clearance over t only nears 10·sun.y from there).
    if (light <= 0.0) {
      break;
    }
    if (SHADOW_SOFTNESS * shadow.sunDir.y >= light && SHADOW_SOFTNESS * (p.y - shadow.top) / t >= light) {
      break;
    }
    t = min(t * 1.1 + shadow.spacing * 0.5, t + shadow.spacing * 1.5);
  }
  return vec4f(vec3f(smoothstep(0.0, 1.0, clamp(light, 0.0, 1.0))), 1.0);
}
