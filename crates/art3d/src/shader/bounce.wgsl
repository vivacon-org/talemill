// Third pass: how bright every place is, on a rough lattice. Cones through it find the light that is thrown back.
@group(1) @binding(1) var glow_out: texture_storage_3d<rgba16float, write>;
@compute @workgroup_size(4, 4, 4)
fn bounce(@builtin(global_invocation_id) id: vec3u) {
  let dims = vec3f(textureDimensions(glow_out));
  let size = (V.high.xyz - V.low.xyz) / dims;
  let p = V.low.xyz + (vec3f(id) + 0.5) * size;
  let big = max(size.x, max(size.y, size.z));
  let d = far(p);
  if d > big { textureStore(glow_out, id, vec4f(0.0)); return; }
  let a = clamp(0.5 - d / big, 0.0, 1.0);
  if d < -big * 1.5 { textureStore(glow_out, id, vec4f(0.0, 0.0, 0.0, 1.0)); return; }
  let e = big * 0.5;
  let g = vec3f(far(p + vec3f(e, 0.0, 0.0)) - far(p - vec3f(e, 0.0, 0.0)), far(p + vec3f(0.0, e, 0.0)) - far(p - vec3f(0.0, e, 0.0)), far(p + vec3f(0.0, 0.0, e)) - far(p - vec3f(0.0, 0.0, e)));
  let n = normalize(g + vec3f(1e-5, 0.0, 0.0));
  let q = p - n * d;
  let s = surface(q, 0.06);
  let base = linear(s.base);
  var c = base * around(n) * 0.5;
  for (var i = 0u; i < V.count.y; i++) {
    let b = beam(i, q);
    let k = max(dot(n, b.l), 0.0);
    if k * bright(b.color) > 0.002 { c += base * b.color * k * shadow(q + n * 0.12, b.l, b.dist, b.wide) / 3.14159; }
  }
  c += base * s.glow;
  textureStore(glow_out, id, vec4f(c * a, a));
}
