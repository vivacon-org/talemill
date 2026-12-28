// What stands in the room: round shapes, their distance, and what they are made of.
// Every pass uses this file. The Rust side of these structs is in gpu.rs.

struct View {
  eye: vec4f,       // where the camera is; w = seconds of the video
  plane: vec4f,     // the picture on the plane z = 0: x and y of its corner, size of one point; w = height of the horizon
  roll: vec4f,      // cos, sin, and the point it turns around
  lens: vec4f,      // opening, exposure, dark corners, grain
  size: vec4u,      // width, height, samples at edges, steps of a shadow
  count: vec4u,     // shapes, lights, cells of a list, light cones
  low: vec4f,       // corner of the box the scene lives in; w = 1: a sky is behind it
  high: vec4f,      // the opposite corner; w = strength of the haze
  sky_up: vec4f,    // colour of the sky above; w = stars
  sky_low: vec4f,   // and at the horizon; w = clouds
  fill: vec4f,      // light that comes from everywhere; w = how much light is thrown back
  moon: vec4f,      // place in the sky and size; w = how full
  grade: vec4f,     // colour of the lights in the film, w = saturation
  rim: vec4f,       // only for the drawn look: light from behind on the left, w = how strong
  wash: vec4f,      // light from behind on the right; w = the first body that is not the place
  ink: vec4f,       // colour of the lines, w = how strong
}
struct Shape {
  m0: vec4f, m1: vec4f, m2: vec4f, // from the room to the shape
  a: vec4f, b: vec4f,              // sizes
  c: vec4f,                        // blend, scale, layer of the relief, soft edge of paint
  s: vec4f,                        // a ball around it
  i: vec4u,                        // kind, what it does, material, body
}
struct Stuff {
  base: vec4f,      // colour, w = strength of the pattern
  other: vec4f,     // second colour, w = size of the pattern
  p: vec4f,         // roughness, gloss, softness (light goes in), glow
  q: vec4f,         // pattern, bumps, fuzz, metal
}
struct Light {
  at: vec4f,        // place; w = radius
  color: vec4f,     // w = kind: 0 ball, 1 sun, 2 spot
  dir: vec4f,       // direction; w = cos of the opening of a spot
  more: vec4f,      // where its shadow ends (inside its lamp), softness of the spot, window bars, -
}

@group(0) @binding(0) var<uniform> V: View;
@group(0) @binding(1) var<storage, read> shapes: array<Shape>;
@group(0) @binding(2) var<storage, read> stuffs: array<Stuff>;
@group(0) @binding(3) var<storage, read> lights: array<Light>;
@group(0) @binding(4) var<storage, read> cells: array<u32>;
@group(0) @binding(5) var colours: texture_2d_array<f32>;
@group(0) @binding(6) var heights: texture_2d_array<f32>;
@group(0) @binding(7) var clamped: sampler;
@group(0) @binding(8) var dust: texture_3d<f32>;
@group(0) @binding(9) var tiled: sampler;

const CELLS = vec3u(56u, 32u, 44u);
const LIST = 48u;
const FAR = 1e3;

const BALL = 0u; const EGG = 1u; const BOX = 2u; const DROP = 3u; const ROD = 4u; const RING = 5u;
const LIMB = 6u; const RELIEF = 7u; const DRAPE = 8u; const CURTAIN = 9u; const ROOF = 10u; const DOME = 11u; const STAR = 12u; const HILL = 13u;
const ADD = 0u; const CUT = 1u; const KEEP = 2u; const PAINT = 3u;

fn dot2(v: vec3f) -> f32 { return dot(v, v); }
fn smin(a: f32, b: f32, k: f32) -> f32 {
  let h = max(k - abs(a - b), 0.0) / max(k, 1e-5);
  return min(a, b) - h * h * k * 0.25;
}

// a tube along a curve through three points
fn limb(p: vec3f, A: vec3f, B: vec3f, C: vec3f, r: vec2f) -> f32 {
  let a = B - A;
  let b = A - 2.0 * B + C;
  let c = a * 2.0;
  let d = A - p;
  let kk = 1.0 / max(dot(b, b), 1e-6);
  let kx = kk * dot(a, b);
  let ky = kk * (2.0 * dot(a, a) + dot(d, b)) / 3.0;
  let kz = kk * dot(d, a);
  let p1 = ky - kx * kx;
  let q = kx * (2.0 * kx * kx - 3.0 * ky) + kz;
  let h = q * q + 4.0 * p1 * p1 * p1;
  if h >= 0.0 {
    let s = sqrt(h);
    let x = (vec2f(s, -s) - q) * 0.5;
    let uv = sign(x) * pow(abs(x), vec2f(1.0 / 3.0));
    let t = clamp(uv.x + uv.y - kx, 0.0, 1.0);
    return length(d + (c + b * t) * t) - mix(r.x, r.y, t);
  }
  let z = sqrt(-p1);
  let v = acos(clamp(q / (p1 * z * 2.0), -1.0, 1.0)) / 3.0;
  let m = cos(v);
  let n = sin(v) * 1.732050808;
  let t = clamp(vec2f(m + m, -n - m) * z - kx, vec2f(0.0), vec2f(1.0));
  let e = length(d + (c + b * t.x) * t.x) - mix(r.x, r.y, t.x);
  let f = length(d + (c + b * t.y) * t.y) - mix(r.x, r.y, t.y);
  return min(e, f);
}
fn drop(q3: vec3f, r1: f32, r2: f32, h: f32) -> f32 {
  let b = clamp((r1 - r2) / h, -0.999, 0.999);
  let a = sqrt(1.0 - b * b);
  let q = vec2f(length(q3.xz), q3.y);
  let k = dot(q, vec2f(-b, a));
  if k < 0.0 { return length(q) - r1; }
  if k > a * h { return length(q - vec2f(0.0, h)) - r2; }
  return dot(q, vec2f(a, b)) - r1;
}
fn rod(rad: f32, y: f32, h: f32, r1: f32, r2: f32) -> f32 {
  let p = vec2f(rad, y);
  let k1 = vec2f(r2, h);
  let k2 = vec2f(r2 - r1, 2.0 * h);
  let ca = vec2f(p.x - min(p.x, select(r2, r1, p.y < 0.0)), abs(p.y) - h);
  let cb = p - k1 + k2 * clamp(dot(k1 - p, k2) / dot(k2, k2), 0.0, 1.0);
  let s = select(1.0, -1.0, cb.x < 0.0 && ca.y < 0.0);
  return s * sqrt(min(dot(ca, ca), dot(cb, cb)));
}
fn egg(q: vec3f, r: vec3f) -> f32 {
  let k0 = length(q / r);
  let k1 = length(q / (r * r));
  // the short way is too careful beside flat eggs; the ball around it knows better there
  let e = select(k0 * (k0 - 1.0) / max(k1, 1e-5), -min(r.x, min(r.y, r.z)), k0 < 1e-3);
  return max(e, length(q) - max(r.x, max(r.y, r.z)));
}
fn star(p2: vec2f, r: f32, rf: f32) -> f32 {
  let k1 = vec2f(0.809016994375, -0.587785252292);
  let k2 = vec2f(-k1.x, k1.y);
  var p = vec2f(abs(p2.x), p2.y);
  p -= 2.0 * max(dot(k1, p), 0.0) * k1;
  p -= 2.0 * max(dot(k2, p), 0.0) * k2;
  p.x = abs(p.x);
  p.y -= r;
  let ba = rf * vec2f(-k1.y, k1.x) - vec2f(0.0, 1.0);
  let h = clamp(dot(p, ba) / dot(ba, ba), 0.0, r);
  return length(p - ba * h) * sign(p.y * ba.x - p.x * ba.y);
}
fn slab(d: f32, z: f32, half: f32, r: f32) -> f32 {
  let e = vec2f(d + r, abs(z) - half + r);
  return length(max(e, vec2f(0.0))) + min(max(e.x, e.y), 0.0) - r;
}

fn inside(i: u32, p: vec3f) -> vec3f {
  let w = vec4f(p, 1.0);
  return vec3f(dot(shapes[i].m0, w), dot(shapes[i].m1, w), dot(shapes[i].m2, w));
}
fn repeated(q: vec3f, b: vec4f) -> vec3f {
  if b.z <= 0.0 { return q; }
  let o = fract(b.z);
  return vec3f(q.x - b.w * clamp(round(q.x / b.w + o) - o, -b.z, b.z), q.y, q.z);
}
fn relief_at(i: u32, q: vec3f) -> vec2f {
  let a = shapes[i].a;
  return vec2f(q.x / a.x, -q.y / a.y) * 0.5 + 0.5;
}

// how far this point is from one shape
fn near(i: u32, p: vec3f) -> f32 {
  let kind = shapes[i].i.x;
  let a = shapes[i].a;
  let b = shapes[i].b;
  // No shape is nearer than the ball around it. This matters: squashed shapes say a distance that is too short,
  // and then "sort" would take everything, even the shape itself, for too far away and leave a hole in the picture.
  let ball = length(p - shapes[i].s.xyz) - shapes[i].s.w;
  if kind == LIMB {
    return max(limb(p, shapes[i].m0.xyz, shapes[i].m1.xyz, shapes[i].m2.xyz, a.xy), ball);
  }
  let q = repeated(inside(i, p), b);
  var d = FAR;
  switch kind {
    case BALL: { d = length(q) - a.x; }
    case EGG: { d = egg(q, a.xyz); }
    case BOX: {
      let e = abs(q) - a.xyz + b.x;
      d = length(max(e, vec3f(0.0))) + min(max(e.x, max(e.y, e.z)), 0.0) - b.x;
    }
    case DROP: { d = drop(q, a.x, a.z, a.y); }
    case ROD: { d = rod(length(q.xz), q.y, a.y - b.x, a.x - b.x, a.z - b.x) - b.x; }
    case RING: {
      // a.z is half the open part of the ring, as an angle; 0 = closed
      var r = vec2f(q.x, q.y);
      if a.z > 0.0 {
        let sc = vec2f(sin(a.z), cos(a.z));
        r.x = abs(r.x);
        let k = select(length(r), dot(r, sc), sc.y * r.x > sc.x * r.y);
        d = sqrt(max(dot(q, q) + a.x * a.x - 2.0 * a.x * k, 0.0)) - a.y;
      } else {
        d = length(vec2f(length(r) - a.x, q.z)) - a.y;
      }
    }
    case RELIEF: {
      let uv = relief_at(i, q);
      let e = max(abs(q.xy) - a.xy, vec2f(0.0));
      let t = textureSampleLevel(heights, clamped, clamp(uv, vec2f(0.004), vec2f(0.996)), u32(shapes[i].c.z), 0.0).xy;
      d = slab(t.x * a.x + length(e), q.z, a.z + t.y * a.w, b.x) * 0.9;
    }
    case DRAPE: {
      let k = clamp((a.y - q.y) / (2.0 * a.y), 0.0, 1.0);
      let f = cos(atan2(q.x, q.z) * b.y) * a.w * k * k;
      d = (rod(length(q.xz), q.y, a.y - b.x, a.x - b.x + f, a.z - b.x) - b.x) * 0.85;
    }
    case CURTAIN: {
      let z = q.z + sin(q.x * b.y) * a.w + sin(q.x * b.y * 0.37 + 1.0) * a.w * 0.6;
      let e = abs(vec3f(q.x, q.y, z)) - a.xyz + b.x;
      d = (length(max(e, vec3f(0.0))) + min(max(e.x, max(e.y, e.z)), 0.0) - b.x) * 0.72;
    }
    case ROOF: {
      let n = normalize(vec2f(a.y, a.x));
      let e = max(dot(vec2f(abs(q.x), q.y), n) - a.y * n.y + b.x, -q.y + b.x);
      let w = vec2f(e, abs(q.z) - a.z + b.x);
      d = length(max(w, vec2f(0.0))) + min(max(w.x, w.y), 0.0) - b.x;
    }
    case DOME: {
      // an egg cut flat at b.x; b.y = thickness when it is hollow
      var e = egg(q, a.xyz);
      if b.y > 0.0 { e = abs(e) - b.y; }
      d = -smin(-e, -(b.x - q.y), 0.05);
    }
    case STAR: { d = slab(star(q.xy, a.x, a.y), q.z, a.z, b.x); }
    default: {
      // a hill: the ground lifted by two waves
      let h = a.y * (0.62 * sin(q.x * a.x + b.x) + 0.38 * sin(q.x * a.x * 2.3 + b.x * 1.7 + q.z * 0.2));
      d = max(q.y - h, abs(q.z) - a.z) * 0.8;
    }
  }
  return max(d * shapes[i].c.y, ball);
}

fn cell_of(p: vec3f) -> u32 {
  let g = (p - V.low.xyz) / (V.high.xyz - V.low.xyz);
  let c = vec3u(clamp(vec3i(floor(g * vec3f(CELLS))), vec3i(0), vec3i(CELLS) - 1));
  return (c.x + CELLS.x * (c.y + CELLS.y * c.z)) * LIST;
}
