// The finish over the whole frame, figures and all, read from the frame as resolved. The fantasy map's:
// toned warm toward sepia, a paper grain fixed on the page, and the edges darkened and browned, a
// little unevenly, like old paper. The realistic map's: only a soft vignette, as a lens gives (the tone
// curve is already in the land, sky and models).

struct FinishParams {
  vignette: f32, // how dark the realistic map's corners get (look.json realistic.tuning.vignette)
}

@group(0) @binding(0) var<uniform> finish: FinishParams;
@group(0) @binding(1) var frame: texture_2d<f32>;

// #include full_screen.wgsl

fn hash(p: vec2f) -> f32 {
  return fract(sin(dot(p, vec2f(127.1, 311.7))) * 43758.5453);
}

fn noise(p: vec2f) -> f32 {
  let i = floor(p);
  let f = fract(p);
  let u = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash(i), hash(i + vec2f(1.0, 0.0)), u.x), mix(hash(i + vec2f(0.0, 1.0)), hash(i + vec2f(1.0, 1.0)), u.x), u.y);
}

@fragment
fn finishFragment(@builtin(position) pos: vec4f) -> @location(0) vec4f {
  let size = vec2f(textureDimensions(frame));
  let c = textureLoad(frame, vec2i(pos.xy), 0).rgb;
  let lum = dot(c, vec3f(0.299, 0.587, 0.114));
  let sepia = mix(vec3f(0.24, 0.15, 0.08), vec3f(1.0, 0.94, 0.8), lum);
  var rgb = mix(c, sepia, 0.22) * vec3f(1.03, 0.98, 0.9);
  let grain = hash(floor(pos.xy)) * 0.4 + noise(pos.xy / 6.0) * 0.6;
  rgb = rgb * (0.95 + 0.08 * grain);
  let uv = pos.xy / size;
  let round = (uv - 0.5) * 2.0 * size / max(size.x, size.y);
  let burn = smoothstep(0.85, 1.45, length(round) + (noise(uv * 9.0) - 0.5) * 0.18);
  rgb = mix(rgb, rgb * vec3f(0.58, 0.42, 0.27), burn);
  return vec4f(rgb, 1.0);
}

@fragment
fn realFinishFragment(@builtin(position) pos: vec4f) -> @location(0) vec4f {
  let size = vec2f(textureDimensions(frame));
  let c = textureLoad(frame, vec2i(pos.xy), 0).rgb;
  let round = (pos.xy / size - 0.5) * 2.0 * size / max(size.x, size.y);
  let dark = 1.0 - finish.vignette * smoothstep(0.5, 1.5, dot(round, round));
  return vec4f(c * dark, 1.0);
}
