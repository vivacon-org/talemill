// The light on soft toys: round lamps, plastic that lets a little light in, things that mirror the room.
fn light_on(p: vec3f, n0: vec3f, d: vec3f, s: Surf, n: vec3f, veil: Veil) -> vec3f {
  let v = -d;
  let base = linear(s.base);
  let nv = clamp(dot(n, v), 0.0, 1.0);
  let close = veil.c.w;
  // light goes a little way into soft plastic: the edge of the shadow gets warm
  let into = s.soft * (0.18 + 0.5 * base / max(max(base.r, max(base.g, base.b)), 0.02));
  var c = vec3f(0.0);
  var gloss = vec3f(0.0);
  let f0 = mix(vec3f(0.045 * s.gloss), base, s.metal);
  for (var i = 0u; i < V.count.y; i++) {
    let b = beam(i, p);
    let nl = dot(n, b.l);
    let sh = select(veil.b[i & 3u], veil.a[i & 3u], i < 4u);
    if nl < -s.soft * 0.6 - 0.02 || sh < 0.002 { continue; }
    let k = max((vec3f(nl) + into) / ((1.0 + into) * (1.0 + into)), vec3f(0.0));
    c += b.color * k * pow(vec3f(sh), 1.0 / (1.0 + into * 1.4)) / 3.14159;
    let h = normalize(b.l + v);
    let f = f0 + (vec3f(1.0) - f0) * pow(1.0 - max(dot(v, h), 0.0), 5.0) * (1.0 - s.rough * 0.7);
    gloss += b.color * shine(n, v, b.l, s.rough, b.wide) * f * sh;
    // cloth and dust shine at the edge
    gloss += b.color * s.fuzz * pow(1.0 - nv, 3.0) * 0.10 * sh * base * max(nl * 0.5 + 0.5, 0.0);
  }
  c += veil.c.rgb * V.fill.w * (1.0 + into * 0.25) * (1.0 + (n.y - n0.y) * 0.6);
  // what is mirrored
  let r = reflect(d, n);
  let fr = f0 + (max(vec3f(1.0 - s.rough), f0) - f0) * pow(1.0 - nv, 5.0);
  if max(fr.x, max(fr.y, fr.z)) > 0.004 {
    gloss += cone(p + n0 * 0.1, normalize(mix(r, n, s.rough * s.rough * 0.5)), 0.06 + s.rough * 0.9, 0.12, 16.0) * fr * V.fill.w;
  }
  c = c * base * (1.0 - s.metal) * mix(vec3f(close), vec3f(1.0), base * 0.35) + gloss * mix(1.0, close, 0.8);
  return c + base * s.glow;
}
