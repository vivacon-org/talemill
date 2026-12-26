// The picture itself. First pass: a ray for every point. Second: shadows and thrown back light, for
// every second point only, because they are soft. Third: everything together. Fourth: smooth edges.
@group(1) @binding(1) var glow: texture_3d<f32>;
@group(1) @binding(2) var hits_out: texture_storage_2d<rgba32float, write>;
@group(1) @binding(3) var hits: texture_2d<f32>;
@group(1) @binding(4) var veil_a_out: texture_storage_2d<rgba8unorm, write>;
@group(1) @binding(5) var veil_b_out: texture_storage_2d<rgba8unorm, write>;
@group(1) @binding(6) var veil_c_out: texture_storage_2d<rgba16float, write>;
@group(1) @binding(7) var veil_a: texture_2d<f32>;
@group(1) @binding(8) var veil_b: texture_2d<f32>;
@group(1) @binding(9) var veil_c: texture_2d<f32>;
@group(1) @binding(10) var seen_out: texture_storage_2d<rgba16float, write>;
@group(1) @binding(11) var<storage, read_write> todo: array<atomic<u32>>;
@group(1) @binding(12) var<storage, read_write> groups: array<atomic<u32>>;
@group(1) @binding(13) var<storage, read> list: array<u32>;
@group(1) @binding(14) var ahead_out: texture_storage_2d<r32float, write>;
@group(1) @binding(15) var ahead_in: texture_2d<f32>;

fn cone(p: vec3f, d: vec3f, wide: f32, from_: f32, reach: f32) -> vec3f {
  let vs = (V.high.xyz - V.low.xyz) / vec3f(textureDimensions(glow));
  let v = max(vs.x, max(vs.y, vs.z));
  var t = from_;
  var c = vec3f(0.0);
  var a = 0.0;
  for (var j = 0; j < 22; j++) {
    let w = max(t * wide, v);
    let q = p + d * t;
    if t > reach || a > 0.96 || !within(q) { break; }
    let s = textureSampleLevel(glow, clamped, (q - V.low.xyz) / (V.high.xyz - V.low.xyz), log2(w / v));
    let k = 1.0 - pow(1.0 - min(s.a, 0.995), 0.7);
    c += (1.0 - a) * s.rgb * k / max(s.a, 1e-3);
    a += (1.0 - a) * k;
    t += w * 0.7;
  }
  return c + (1.0 - a) * around(d);
}

fn march(o: vec3f, d: vec3f, t0: f32, t1: f32, fine: f32) -> f32 {
  let v = grid();
  var t = t0;
  for (var j = 0; j < 110; j++) {
    if t > t1 { return -1.0; }
    let p = o + d * t;
    let f = far(p);
    if f < v * 1.7 {
      let h = map(p);
      if h < fine * t { return t; }
      t += h * 0.92;
    } else {
      t += f - v * 0.9;
    }
  }
  return t;
}
fn box_range(o: vec3f, d: vec3f) -> vec2f {
  let a = (V.low.xyz + 0.01 - o) / d;
  let b = (V.high.xyz - 0.01 - o) / d;
  let lo = min(a, b);
  let hi = max(a, b);
  return vec2f(max(max(lo.x, max(lo.y, lo.z)), 0.0), min(hi.x, min(hi.y, hi.z)));
}

fn shine(n: vec3f, v: vec3f, l: vec3f, rough: f32, wide: f32) -> f32 {
  let h = normalize(l + v);
  let a = rough * rough;
  let b = clamp(a + wide * 0.35, 0.0, 1.0);
  let nh = max(dot(n, h), 0.0);
  let q = nh * nh * (b * b - 1.0) + 1.0;
  let nl = max(dot(n, l), 0.0);
  let nv = max(dot(n, v), 0.05);
  let k = a * 0.5 + 0.02;
  return (a * a) / (3.14159 * q * q) * 0.25 / ((nl * (1.0 - k) + k) * (nv * (1.0 - k) + k)) * nl;
}

// a direction in two numbers
fn packed(n: vec3f) -> vec2f {
  let p = n.xy / (abs(n.x) + abs(n.y) + abs(n.z));
  return select(p, (1.0 - abs(p.yx)) * select(vec2f(-1.0), vec2f(1.0), p >= vec2f(0.0)), n.z < 0.0);
}
fn unpacked(e: vec2f) -> vec3f {
  let v = vec3f(e, 1.0 - abs(e.x) - abs(e.y));
  let t = max(-v.z, 0.0);
  return normalize(vec3f(v.xy - t * select(vec2f(-1.0), vec2f(1.0), v.xy >= vec2f(0.0)), v.z));
}

// from a point of the picture through the plane z = 0, turned with the camera
fn ray(at: vec2f) -> vec3f {
  let r = vec2f(V.plane.x + at.x * V.plane.z, V.plane.y - at.y * V.plane.z) - V.roll.zw;
  let w = V.roll.zw + vec2f(r.x * V.roll.x - r.y * V.roll.y, r.x * V.roll.y + r.y * V.roll.x);
  return normalize(vec3f(w, 0.0) - V.eye.xyz);
}
fn point_size() -> f32 { return V.plane.z / V.eye.z; }

struct Hit { t: f32, n: vec3f, id: f32 }
fn hit(d: vec3f, from_: f32) -> Hit {
  let o = V.eye.xyz;
  let range = box_range(o, d);
  let t = march(o, d, max(range.x, from_), range.y, point_size() * 0.45);
  if t < 0.0 { return Hit(-1.0, vec3f(0.0, 0.0, 1.0), 0.0); }
  let p = o + d * t;
  return Hit(t, normal_at(p, max(point_size() * t * 0.55, 0.0025)), body_at(p));
}

// How much of every lamp is seen, the light from everywhere else, and how closed in the place is.
struct Veil { a: vec4f, b: vec4f, c: vec4f }
fn veil_at(p: vec3f, n: vec3f) -> Veil {
  var free = array<f32, 8>(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
  let start = p + n * 0.05;
  for (var i = 0u; i < V.count.y; i++) {
    let b = beam(i, p);
    if dot(n, b.l) < -0.5 || bright(b.color) < 0.0012 { continue; }
    free[i] = shadow(start, b.l, b.dist, b.wide);
  }
  // corners and places where things touch are darker
  var ao = 0.0;
  var w = 1.0;
  for (var j = 1; j <= 4; j++) {
    let h = 0.05 * f32(j) * f32(j);
    ao += (h - min(far(p + n * h), h)) / h * w;
    w *= 0.62;
  }
  let t = normalize(cross(n, select(vec3f(0.0, 1.0, 0.0), vec3f(1.0, 0.0, 0.0), abs(n.y) > 0.9)));
  let u = cross(n, t);
  let from_ = p + n * 0.16;
  var back = cone(from_, n, 1.15, 0.12, 14.0) * 0.25;
  let cones = V.count.w;
  for (var j = 0u; j < cones; j++) {
    let a = 6.2831853 * (f32(j) + 0.25) / f32(cones);
    back += cone(from_, normalize(n * 0.5 + (t * cos(a) + u * sin(a)) * 0.866), 1.15, 0.12, 14.0) * 0.75 / f32(cones);
  }
  return Veil(vec4f(free[0], free[1], free[2], free[3]), vec4f(free[4], free[5], free[6], free[7]), vec4f(back, clamp(1.0 - ao * 0.42, 0.0, 1.0)));
}
// The veil of a point from the four measured ones around it that lie on the same surface.
fn veil_near(at: vec2f, p: vec3f, n: vec3f, px: f32) -> Veil {
  let g = (at - 0.5) * 0.5;
  let low = floor(g);
  let k = g - low;
  let last = vec2i(textureDimensions(veil_c)) - 1;
  var r = Veil(vec4f(0.0), vec4f(0.0), vec4f(0.0));
  var sum = 0.0;
  for (var j = 0; j < 4; j++) {
    let o = vec2i(j & 1, j >> 1);
    let c = clamp(vec2i(low) + o, vec2i(0), last);
    let h = textureLoad(hits, c * 2, 0);
    if h.x < 0.0 { continue; }
    let q = V.eye.xyz + ray(vec2f(c * 2) + 0.5) * h.x;
    let side = max(dot(unpacked(h.yz), n), 0.0);
    let w = (select(1.0 - k.x, k.x, o.x == 1) * select(1.0 - k.y, k.y, o.y == 1) + 0.02) * pow(side, 6.0) * exp(-abs(dot(q - p, n)) / (px * 3.0 + 0.012));
    r.a += textureLoad(veil_a, c, 0) * w;
    r.b += textureLoad(veil_b, c, 0) * w;
    r.c += textureLoad(veil_c, c, 0) * w;
    sum += w;
  }
  if sum < 0.004 { return veil_at(p, n); }
  return Veil(r.a / sum, r.b / sum, r.c / sum);
}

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

// air that is lit by the lamps
fn air(o: vec3f, d: vec3f, t: f32) -> vec3f {
  var c = vec3f(0.0);
  for (var i = 0u; i < V.count.y; i++) {
    if lights[i].color.w > 0.5 { continue; }
    let q = o - lights[i].at.xyz;
    let b = dot(d, q);
    let s = 1.0 / sqrt(max(dot(q, q) - b * b, 0.12));
    c += lights[i].color.rgb * s * (atan((t + b) * s) - atan(b * s));
  }
  return c * V.high.w * 0.0022;
}

// colour and depth of what a ray has met
fn colour(at: vec2f, d: vec3f, h: Hit) -> vec4f {
  let o = V.eye.xyz;
  if h.t < 0.0 {
    var c = V.fill.rgb * 0.2;
    if V.low.w > 0.5 { c = sky_seen(d); }
    // the sky keeps its stars: the lens would turn them into large spots
    return vec4f(min(c + air(o, d, 60.0), vec3f(60.0)), V.eye.z + 1.6);
  }
  let p = o + d * h.t;
  let px = point_size() * h.t;
  // on a floor that is seen from the side a point of the picture covers more
  lean = 1.0 / sqrt(clamp(-dot(h.n, d), 0.06, 1.0));
  let wide = px * lean;
  let s = surface(p, wide);
  let n = bumped(s, p, h.n, wide);
  var c = light_on(p, h.n, d, s, n, veil_near(at, p, h.n, px));
  if V.low.w > 0.5 {
    let k = 1.0 - exp(-max(h.t - V.eye.z, 0.0) * 0.022 * V.high.w);
    c = mix(c, sky(normalize(vec3f(d.x, 0.03, d.z))), k);
  }
  return vec4f(min(c + air(o, d, h.t), vec3f(60.0)), -d.z * h.t);
}

// One thick ray for 8 x 8 points: how far they can all go before the first of them could meet something.
@compute @workgroup_size(8, 8)
fn ahead(@builtin(global_invocation_id) id: vec3u) {
  if any(id.xy * 8u >= V.size.xy) { return; }
  let d = ray(vec2f(id.xy * 8u) + 4.0);
  let end = box_range(V.eye.xyz, d).y;
  let v = grid();
  let wide = point_size() * 5.8;
  var t = 0.0;
  for (var j = 0; j < 90; j++) {
    let free = far(V.eye.xyz + d * t) - v * 0.9 - wide * t;
    if free < 0.02 || t > end { break; }
    t += free / (1.0 + wide);
  }
  textureStore(ahead_out, id.xy, vec4f(t, 0.0, 0.0, 0.0));
}

@compute @workgroup_size(8, 8)
fn trace(@builtin(global_invocation_id) id: vec3u) {
  if any(id.xy >= V.size.xy) { return; }
  let h = hit(ray(vec2f(id.xy) + 0.5), textureLoad(ahead_in, id.xy / 8u, 0).x);
  textureStore(hits_out, id.xy, vec4f(h.t, packed(h.n), h.id));
}

@compute @workgroup_size(8, 8)
fn veil(@builtin(global_invocation_id) id: vec3u) {
  if any(id.xy * 2u >= V.size.xy) { return; }
  let h = textureLoad(hits, id.xy * 2u, 0);
  var v = Veil(vec4f(1.0), vec4f(1.0), vec4f(0.0, 0.0, 0.0, 1.0));
  if h.x > 0.0 { v = veil_at(V.eye.xyz + ray(vec2f(id.xy * 2u) + 0.5) * h.x, unpacked(h.yz)); }
  textureStore(veil_a_out, id.xy, v.a);
  textureStore(veil_b_out, id.xy, v.b);
  textureStore(veil_c_out, id.xy, v.c);
}

// size of the blur the lens will make here, in points; see lens.wgsl
fn blurred(t: f32) -> f32 {
  let e = t - V.eye.z;
  let k = select(max(e - 1.3, 0.0), min(e + 3.6, 0.0) * 0.75, e < 0.0);
  return V.lens.x * f32(max(V.size.x, V.size.y)) / 1920.0 * abs(k) / t;
}
fn at_edge(here: vec2i, k: vec4f) -> bool {
  let last = vec2i(V.size.xy) - 1;
  let n = unpacked(k.yz);
  for (var j = 0; j < 4; j++) {
    let o = vec2i(select(0, j * 2 - 1, j < 2), select(0, j * 2 - 5, j >= 2));
    let m = textureLoad(hits, clamp(here + o, vec2i(0), last), 0);
    // what the lens blurs needs no smooth edges
    if k.x > 0.0 && m.x > 0.0 && min(blurred(k.x), blurred(m.x)) > 2.2 { continue; }
    if abs(m.w - k.w) > 0.5 || abs(m.x - k.x) > 0.02 * abs(k.x) || dot(unpacked(m.yz), n) < 0.93 { return true; }
  }
  return false;
}

@compute @workgroup_size(8, 8)
fn picture(@builtin(global_invocation_id) id: vec3u) {
  if any(id.xy >= V.size.xy) { return; }
  let h = textureLoad(hits, id.xy, 0);
  // points at an edge are put on a list
  if V.size.z > 1u && at_edge(vec2i(id.xy), h) {
    let i = atomicAdd(&todo[0], 1u);
    atomicStore(&todo[i + 1u], id.x | (id.y << 16u));
    atomicMax(&groups[0], i / 64u + 1u);
    return;
  }
  let at = vec2f(id.xy) + 0.5;
  textureStore(seen_out, id.xy, colour(at, ray(at), Hit(h.x, unpacked(h.yz), h.w)));
}

// Points at an edge are looked at several times, so that edges are smooth.
@compute @workgroup_size(64)
fn edges(@builtin(global_invocation_id) id: vec3u) {
  if id.x >= list[0] { return; }
  let here = vec2u(list[id.x + 1u] & 0xffffu, list[id.x + 1u] >> 16u);
  // nothing here is nearer than the nearest point around
  var from_ = 1e3;
  for (var y = -1; y <= 1; y++) {
    for (var x = -1; x <= 1; x++) {
      let t = textureLoad(hits, clamp(vec2i(here) + vec2i(x, y), vec2i(0), vec2i(V.size.xy) - 1), 0).x;
      if t > 0.0 { from_ = min(from_, t); }
    }
  }
  from_ = select(from_ - 0.15, 0.0, from_ > 900.0);
  var c = vec3f(0.0);
  var z = 0.0;
  let n = V.size.z;
  for (var j = 0u; j < n; j++) {
    // points spread evenly, no two in one row or column
    let at = vec2f(here) + vec2f((f32(j) + 0.5) / f32(n), fract((f32(j) + 0.5) * 0.61803399 + 0.13));
    let d = ray(at);
    let s = colour(at, d, hit(d, from_));
    // a lamp must not outshine the edge in front of it
    c += s.rgb / (1.0 + bright(s.rgb));
    z = max(z, 1.0 / s.w);
  }
  c /= f32(n);
  c = c / max(1.0 - bright(c), 0.02);
  textureStore(seen_out, here, vec4f(min(c, vec3f(60.0)), 1.0 / z));
}
