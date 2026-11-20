// The runs' recorded points, from data textures (rgba32float, read texel by texel, rows of the
// texture's width: GLES 3.0 has no storage buffers in vertex shaders). The program that includes this
// declares `points` (world x, y, z, km/h a sample) and `runs` (first sample, count, start s, 0 a run).

fn dataAt(data: texture_2d<f32>, i: u32) -> vec4f {
  let w = textureDimensions(data).x;
  return textureLoad(data, vec2i(i32(i % w), i32(i / w)), 0);
}

struct Run {
  offset: u32,
  count: u32,
  start: f32, // seconds after the first run
}

fn runAt(r: u32) -> Run {
  let v = dataAt(runs, r);
  return Run(u32(v.x), u32(v.y), v.z);
}

/// Interpolated (x, y, z, km/h) at a fractional sample index of a run.
fn sampleAt(run: u32, f: f32) -> vec4f {
  let r = runAt(run);
  let i = u32(floor(f));
  let s0 = dataAt(points, r.offset + i);
  let s1 = dataAt(points, r.offset + min(i + 1u, r.count - 1u));
  return mix(s0, s1, f - floor(f));
}

/// Which corner of a two-triangle quad a vertex is: x and y, -1 or 1.
fn quadCorner(v: u32) -> vec2f {
  var c = vec2f(-1.0, -1.0);
  if (v == 1u || v == 4u || v == 5u) {
    c.x = 1.0;
  }
  if (v == 2u || v == 3u || v == 5u) {
    c.y = 1.0;
  }
  return c;
}
