// Light: soft shadows, and light that is thrown back by the things it meets.
@group(1) @binding(0) var room: texture_3d<f32>;

fn far(p: vec3f) -> f32 {
  return textureSampleLevel(room, clamped, (p - V.low.xyz) / (V.high.xyz - V.low.xyz), 0.0).r;
}
fn grid() -> f32 {
  let s = (V.high.xyz - V.low.xyz) / vec3f(textureDimensions(room));
  return max(s.x, max(s.y, s.z));
}
fn within(p: vec3f) -> bool { return all(p > V.low.xyz) && all(p < V.high.xyz); }

// How much of a round lamp can be seen from here. wide = its size divided by its distance.
fn shadow(p: vec3f, l: vec3f, dist: f32, wide: f32) -> f32 {
  var t = 0.1;
  var free = 1.0;
  for (var j = 0u; j < V.size.w; j++) {
    let q = p + l * t;
    if t > dist || !within(q) { break; }
    let h = far(q);
    free = min(free, h / (wide * t));
    if free < -1.0 { break; }
    t += clamp(h * 0.9, 0.05 + t * 0.025, 1.4);
  }
  free = clamp(free, -1.0, 1.0);
  return 0.25 * (1.0 + free) * (1.0 + free) * (2.0 - free);
}

struct Beam { l: vec3f, wide: f32, color: vec3f, dist: f32 }
fn beam(i: u32, p: vec3f) -> Beam {
  let at = lights[i].at;
  let kind = lights[i].color.w;
  if kind > 0.5 && kind < 1.5 {
    return Beam(lights[i].dir.xyz, at.w, lights[i].color.rgb, 60.0);
  }
  let to = at.xyz - p;
  let r = max(length(to), 0.05);
  let l = to / r;
  var c = lights[i].color.rgb / (r * r + at.w * at.w);
  if kind > 1.5 {
    let k = dot(-l, lights[i].dir.xyz);
    c *= smoothstep(lights[i].dir.w - lights[i].more.y, lights[i].dir.w + lights[i].more.y, k);
  }
  return Beam(l, at.w / r, c, r - lights[i].more.x);
}
fn bright(c: vec3f) -> f32 { return dot(c, vec3f(0.2126, 0.7152, 0.0722)); }

fn sky(d: vec3f) -> vec3f {
  let h = clamp(d.y * 2.4 + 0.02, 0.0, 1.0);
  var c = mix(V.sky_low.rgb, V.sky_up.rgb, pow(h, 0.55));
  if V.sky_low.w > 0.0 && d.y > 0.0 {
    let u = d.xz / (d.y + 0.16);
    let n = clouds(vec3f(u.x * 1.1 + V.eye.w * 0.006, 4.0, u.y * 1.7), 0.02);
    c = mix(c, V.sky_low.rgb * 1.25, smoothstep(0.02, 0.6, n) * V.sky_low.w * smoothstep(0.0, 0.14, d.y));
  }
  return c;
}
// only what the camera sees: a sharp moon and stars would make spots in the light
fn sky_seen(d: vec3f) -> vec3f {
  var c = sky(d);
  if V.sky_up.w > 0.0 {
    let u = d.xy / max(-d.z, 0.2) * 34.0;
    let g = floor(u);
    let r1 = chance(i32(g.x), i32(g.y));
    if r1 > 0.62 {
      let o = vec2f(chance(i32(g.x) + 311, i32(g.y)), chance(i32(g.x), i32(g.y) + 77)) * 0.7 + 0.15;
      let r = length(u - g - o);
      let size = 0.035 + 0.07 * pow((r1 - 0.62) / 0.38, 6.0);
      c += vec3f(1.0, 0.95, 0.86) * smoothstep(size * 1.8, size * 0.4, r) * V.sky_up.w * (0.25 + (r1 - 0.62) * 2.6) * smoothstep(0.0, 0.2, d.y + 0.1);
    }
  }
  if V.moon.z > 0.0 {
    let u = (d.xy / max(-d.z, 0.2) - V.moon.xy) / V.moon.z;
    let r = length(u);
    let edge = 1.0 - smoothstep(0.97, 1.02, r);
    let z = sqrt(max(1.0 - r * r, 0.0));
    let lit = smoothstep(-0.12, 0.25, dot(vec3f(u, z), normalize(vec3f(-0.8 * (1.0 - V.moon.w), 0.25, V.moon.w * 1.2 - 0.2))));
    let spots = clouds(vec3f(u * 2.0, z), 0.05);
    c = mix(c, vec3f(1.0, 0.93, 0.78) * (1.25 + spots * 0.5) * (0.06 + lit), edge);
    c += vec3f(1.0, 0.9, 0.7) * 0.10 * exp(-max(r - 1.0, 0.0) * 1.6) * V.moon.w;
  }
  return c;
}
fn around(d: vec3f) -> vec3f {
  if V.low.w > 0.5 { return mix(V.fill.rgb, sky(d), smoothstep(-0.1, 0.15, d.y)); }
  return V.fill.rgb * (0.65 + 0.35 * d.y);
}
