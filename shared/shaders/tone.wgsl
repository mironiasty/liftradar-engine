// The realistic map's light, from linear to the screen (realistic.ts on the web keeps the numbers being
// tried), and how a model is lit on it.

/// ACES filmic curve (Narkowicz's fit), then display-encoded.
fn aces(x: vec3f) -> vec3f {
  let a = x * (x * 2.51 + 0.03);
  let b = x * (x * 2.43 + 0.59) + 0.14;
  return pow(clamp(a / b, vec3f(0.0), vec3f(1.0)), vec3f(1.0 / 2.2));
}

/// AgX (the minimal fit), which comes out display-encoded already.
fn agx(x: vec3f) -> vec3f {
  let inset = mat3x3f(0.842479, 0.0423282, 0.0423757, 0.0784336, 0.878469, 0.0784336, 0.0792237, 0.0791661, 0.879143);
  let outset = mat3x3f(1.196879, -0.0528969, -0.0529716, -0.0980209, 1.151903, -0.0980435, -0.0990297, -0.0989612, 1.151074);
  let v = clamp(log2(max(inset * x, vec3f(1e-10))), vec3f(-12.47393), vec3f(4.026069));
  let t = (v + 12.47393) / 16.5;
  let t2 = t * t;
  let t4 = t2 * t2;
  let curve = t4 * t2 * 15.5 - t4 * t * 40.14 + t4 * 31.96 - t2 * t * 6.868 + t2 * 0.4298 + t * 0.1191 - 0.00232;
  return clamp(outset * curve, vec3f(0.0), vec3f(1.0));
}

/// Exposed linear light through the chosen curve: 0 ACES, 1 AgX. A branch, not `select`: the same for
/// every pixel, so only one curve is worked out (both cost a phone's GPU a few ms a frame).
fn toneMapped(e: vec3f, tonemap: f32) -> vec3f {
  if (tonemap > 0.5) {
    return agx(e);
  }
  return aces(e);
}

/// A model's color (sRGB, as the palette holds it) lit as on the realistic map, ready for the screen:
/// the sun on the side facing it, the sky's blue on everything, more on what faces up.
fn realModelColor(color: vec3f, normal: vec3f, sunDir: vec3f, sunColor: vec3f, exposure: f32, tonemap: f32, sunStrength: f32, skyStrength: f32) -> vec3f {
  let albedo = pow(color, vec3f(2.2));
  let n = normalize(normal);
  let sun = pow(sunColor, vec3f(2.2)) * (sunStrength * max(dot(n, sunDir), 0.0));
  let daylight = 0.35 + 0.65 * smoothstep(-0.05, 0.4, sunDir.y);
  let sky = REALISTIC_SKY_AMBIENT * (skyStrength * daylight * (0.55 + 0.45 * n.y));
  return toneMapped(albedo * (sun + sky) * exposure, tonemap);
}
