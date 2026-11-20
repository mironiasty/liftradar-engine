// The land's heights: an n × n grid (row = south, column = east), centred on the world's origin, a
// texel a point in an r32float texture. The program that includes this declares `heights` and
// `gridSpacing()` (metres between points).

fn gridN() -> i32 {
  return i32(textureDimensions(heights).x);
}

fn halfSize() -> f32 {
  return f32(gridN() - 1) * gridSpacing() * 0.5;
}

fn heightAtCell(c: i32, r: i32) -> f32 {
  let n = gridN();
  return textureLoad(heights, vec2i(clamp(c, 0, n - 1), clamp(r, 0, n - 1)), 0).x;
}

/// Bilinear height at a world x, z.
fn heightAt(x: f32, z: f32) -> f32 {
  let f = (vec2f(x, z) + halfSize()) / gridSpacing();
  let i = vec2i(floor(f));
  let t = f - floor(f);
  let top = mix(heightAtCell(i.x, i.y), heightAtCell(i.x + 1, i.y), t.x);
  let bottom = mix(heightAtCell(i.x, i.y + 1), heightAtCell(i.x + 1, i.y + 1), t.x);
  return mix(top, bottom, t.y);
}
