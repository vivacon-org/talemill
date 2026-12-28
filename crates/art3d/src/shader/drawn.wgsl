// The light of a drawn film: one hard edge between light and shadow, coloured light from behind, lines of ink.
// V.rim = the light from behind on the left; V.wash = the one on the right, w = the first body that is a
// person, an animal or a thing they use. Everything before it is the place.
fn band(x: f32, at: f32, wide: f32) -> f32 { return smoothstep(at - wide, at + wide, x); }
fn vivid(c: vec3f, k: f32) -> vec3f { let l = bright(c); return max(vec3f(l) + (c - l) * k, vec3f(0.0)); }
// Bodies with this bit have no lines: snow, sparks, petals.
const BARE = 32768u;
fn on_stage(body: u32) -> bool { return (body & (BARE - 1u)) >= u32(V.wash.w); }

fn light_on(p: vec3f, n0: vec3f, d: vec3f, s: Surf, n: vec3f, veil: Veil) -> vec3f {
  let v = -d;
  let base = linear(s.base);
  let actor = on_stage(s.body);
  // bodies are smooth, walls keep a little of their bumps
  // a face is lit like a ball, or every bend of it throws a shadow
  let m = select(normalize(n0 * 1.6 + n), normalize(n0 + (v + vec3f(-0.25, 0.35, 0.0)) * s.soft), actor);
  let nv = clamp(dot(m, v), 0.0, 1.0);
  let close = veil.c.w;
  let soft = veil.c.rgb * V.fill.w;
  var lit = vec3f(0.0);
  var could = vec3f(1e-4);
  for (var i = 0u; i < V.count.y; i++) {
    let b = beam(i, p);
    let sh = select(veil.b[i & 3u], veil.a[i & 3u], i < 4u);
    let nl = dot(m, b.l);
    if actor {
      let k = band(nl, 0.18, 0.03) * band(sh, 0.45, 0.14);
      lit += b.color * k;
      could += b.color * smoothstep(-0.7, 0.3, nl);
    } else {
      // on walls and floors the light still runs out softly, only shadows have an edge
      lit += b.color * band(nl, 0.05, 0.12) * (0.4 + 0.6 * max(nl, 0.0)) * band(sh, 0.45, 0.3);
    }
  }
  lit /= 3.14159;
  could /= 3.14159;
  if actor {
    let part = clamp(bright(lit) / bright(could), 0.0, 1.0);
    let all = soft * 0.7 + could * 0.8;
    // everybody can be seen, in the cellar and in the sun
    let gain = pow(0.62 / max(bright(all), 0.04), 0.72);
    let tone = mix(vec3f(1.0), all / max(bright(all), 1e-4), 0.34) * bright(all) * gain;
    // the shadow is not darker paint but another colour
    let shade = vec3f(0.50, 0.41, 0.66);
    var c = vivid(base, 1.12) * tone * mix(shade, vec3f(1.0), part);
    // eyes and what is drawn on a face: no light, no shadow
    let flat_ = clamp(s.metal - 1.0, 0.0, 1.0);
    c *= mix(0.72, 1.0, close);
    if s.gloss > 2.5 {
      // the ring of light on hair
      let up = dot(m, normalize(vec3f(-0.22, 0.74, 0.64)));
      let ring = band(up, 0.905, 0.012) - band(up, 0.962, 0.012);
      c += (base * 1.5 + 0.05) * ring * (0.25 + 0.75 * part) * 0.8;
    } else if s.gloss > 0.95 {
      let h = normalize(normalize(vec3f(-0.5, 0.8, 0.7)) + v);
      c += (base * 0.8 + 0.25) * band(dot(m, h), 0.93, 0.012) * (0.3 + 0.7 * part);
    }
    // the light from behind
    let edge = 1.0 - clamp(dot(n0, v), 0.0, 1.0);
    let left = band(edge, 0.60, 0.05) * band(dot(n0, normalize(vec3f(-0.86, 0.36, -0.2))), 0.42, 0.06);
    let right = band(edge, 0.66, 0.05) * band(dot(n0, normalize(vec3f(0.92, 0.12, -0.2))), 0.46, 0.06);
    c += (V.rim.rgb * left * V.rim.w + V.wash.rgb * right * V.rim.w * 0.8) * (0.28 + base * 0.9);
    return mix(c, base * bright(all) * gain * 1.12, flat_) + base * s.glow;
  }
  var c = vivid(base, 1.1) * (soft * 1.05 + lit * 0.95) * (1.0 - s.metal * 0.7) * mix(vec3f(0.35, 0.3, 0.45), vec3f(1.0), close);
  c += base * (V.rim.rgb * max(dot(m, vec3f(0.8, 0.2, 0.4)), 0.0) + V.wash.rgb * max(dot(m, vec3f(-0.8, 0.2, 0.4)), 0.0)) * V.rim.w * 0.07;
  // floors that mirror the windows
  let f0 = mix(vec3f(0.05 * s.gloss), base, s.metal);
  let fr = f0 + (max(vec3f(1.0 - s.rough), f0) - f0) * pow(1.0 - nv, 5.0);
  if max(fr.x, max(fr.y, fr.z)) > 0.004 {
    c += cone(p + n0 * 0.1, reflect(d, m), 0.05 + s.rough * 0.7, 0.12, 16.0) * fr * V.fill.w * mix(1.0, close, 0.8);
  }
  return c + base * s.glow;
}

// ---- lines ----
@group(1) @binding(16) var painted: texture_2d<f32>;
struct Seen { t: f32, n: vec3f, body: u32 }
fn seen_at(c: vec2i) -> Seen {
  let h = textureLoad(hits, clamp(c, vec2i(0), vec2i(V.size.xy) - 1), 0);
  return Seen(select(h.x, 900.0, h.x < 0.0), unpacked(h.yz), u32(max(h.w, 1.0)) - 1u);
}
// The line belongs to what is nearer. (how strong, how wide it may be)
fn line_between(a: Seen, b: Seen, da: vec3f, db: vec3f) -> vec2f {
  let first = select(b.body, a.body, a.t <= b.t);
  let bare = (first & BARE) != 0u;
  let near_ = min(a.t, b.t);
  if bare || near_ > 800.0 { return vec2f(0.0); }
  let wide = select(0.55, 1.0, on_stage(first)) * clamp(V.eye.z / near_, 0.35, 1.25);
  if a.body != b.body {
    // where two things only touch, a thin line is enough
    let gap = abs(a.t - b.t);
    return vec2f(select(0.55, 1.0, gap > 0.14), wide);
  }
  // an arm in front of its own body
  let step_ = abs(dot(da * a.t - db * b.t, a.n));
  if step_ > 0.16 && abs(a.t - b.t) > 0.16 { return vec2f(1.0, wide); }
  if !on_stage(first) && dot(a.n, b.n) < 0.55 { return vec2f(0.4, wide * 0.8); }
  return vec2f(0.0);
}
@compute @workgroup_size(8, 8)
fn ink(@builtin(global_invocation_id) id: vec3u) {
  if any(id.xy >= V.size.xy) { return; }
  let here = vec2i(id.xy);
  let c = textureLoad(painted, here, 0);
  let unit = f32(max(V.size.x, V.size.y)) / 1920.0;
  let a = seen_at(here);
  let da = ray(vec2f(here) + 0.5);
  var sum = 0.0;
  var strong = 0.0;
  for (var j = 0; j < 16; j++) {
    let w = f32(j) * 0.392699 + 0.2;
    let r = select(1.45, 2.9, (j & 1) == 0) * unit;
    let o = vec2f(cos(w), sin(w)) * max(r, 0.75);
    let q = here + vec2i(round(o));
    let b = seen_at(q);
    let k = line_between(a, b, da, ray(vec2f(q) + 0.5));
    let on = select(0.0, 1.0, max(r, 0.75) <= 2.95 * unit * k.y + 0.8);
    sum += on * k.x;
    strong = max(strong, k.x * on);
  }
  let cover = smoothstep(0.06, 0.36, sum / 16.0) * strong * clamp(unit * 1.6, 0.35, 1.0);
  let dark = min(c.rgb, vec3f(1.0)) * 0.10 + V.ink.rgb;
  textureStore(seen_out, here, vec4f(mix(c.rgb, dark, cover * V.ink.w), c.w));
}
