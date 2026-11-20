// One triangle over the whole target.

@vertex
fn fullScreen(@builtin(vertex_index) v: u32) -> @builtin(position) vec4f {
  var p = vec2f(-1.0, -1.0);
  if (v == 1u) {
    p = vec2f(3.0, -1.0);
  }
  if (v == 2u) {
    p = vec2f(-1.0, 3.0);
  }
  return vec4f(p, 0.0, 1.0);
}
