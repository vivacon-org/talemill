// What things are made of: colour, shine and small bumps.
struct Surf {
  base: vec3f, rough: f32,
  gloss: f32, soft: f32, glow: f32, fuzz: f32,
  metal: f32, shape: u32, bump: f32, body: u32,
}

const WOOD = 1u; const PARQUET = 2u; const PLASTER = 3u; const PLAID = 4u; const WEAVE = 5u; const TILES = 6u; const BRICK = 7u; const STONE = 8u;
const EARTH = 9u; const STRIPES = 10u; const PRINT = 11u; const MANY = 12u; const BRUSHED = 13u; const MARBLE = 14u; const CHECKER = 15u; const RUG = 16u;
const SHADE = 17u; const PANES = 18u; const SPOTS = 19u; const SHINGLES = 20u; const FUR = 21u; const RIBS = 22u; const PLANKS = 23u; const SKIN = 24u; const KNIT = 25u;

fn chance(a: i32, b: i32) -> f32 {
  var x = u32(a) * 0x9E3779B9u ^ u32(b) * 0x85EBCA6Bu ^ 0x5bd1e995u;
  x ^= x >> 15u; x *= 0x2c1b3c6du;
  x ^= x >> 12u; x *= 0x297a2d39u;
  x ^= x >> 15u;
  return f32(x & 0xffffffu) / 16777216.0;
}
// Soft noise, -1..1. px = size of a picture point here; what is finer than that fades away, so nothing flickers.
fn haze(p: vec3f, px: f32) -> f32 {
  let i = floor(p);
  let f = p - i;
  let s = i + f * f * (3.0 - 2.0 * f);
  return textureSampleLevel(dust, tiled, (s + 0.5) / 64.0, max(log2(px * 1.5), 0.0)).r;
}
fn clouds(p: vec3f, px: f32) -> f32 {
  return haze(p, px) * 0.52 + haze(p * 2.03 + 17.1, px * 2.03) * 0.27 + haze(p * 4.11 + 3.7, px * 4.11) * 0.14 + haze(p * 8.3 + 9.1, px * 8.3) * 0.07;
}
// 1 inside a line of this half width around x = 0, soft over one picture point
fn thin(x: f32, half: f32, px: f32) -> f32 {
  return 1.0 - smoothstep(half - px * 0.7, half + px * 0.7, abs(x));
}
// How much closer the lines of a pattern lie on the screen where a surface turns away; set before a point is shaded.
var<private> lean: f32 = 1.0;
// Regular lines fade away before they come near the size of a picture point; else they make rings that crawl when the camera moves.
fn wave(x: f32, px: f32) -> f32 {
  return sin(x) * clamp(1.75 - px * lean * 1.4, 0.0, 1.0);
}
fn cloth(x: f32, px: f32) -> f32 {
  // the bands of a tartan
  let f = fract(x) * 8.0;
  let s = smoothstep(2.0 - px, 2.0 + px, f) - smoothstep(5.0 - px, 5.0 + px, f);
  return s * 0.75 + thin(f - 6.6, 0.22, px) * 0.6 - thin(f - 3.5, 0.2, px) * 0.4;
}

// (how much of the second colour, height of the bumps)
fn pattern(kind: u32, q: vec3f, z: f32, px0: f32) -> vec2f {
  let p = q * z;
  let px = px0 * z;
  switch kind {
    case WOOD: {
      let bend = clouds(vec3f(p.x * 0.7, p.y * 0.22, p.z * 0.7), px);
      let rings = wave((p.x + p.z * 0.6) * 9.0 + bend * 16.0, px * 9.0);
      let fibre = haze(vec3f(p.x * 26.0, p.y * 1.3, p.z * 26.0), px * 26.0);
      return vec2f(0.45 + rings * 0.26 + fibre * 0.32 + bend * 0.4, fibre * 0.7 + rings * 0.25);
    }
    case PARQUET: {
      // fishbone: every plank is 1 wide and 5 long
      let r = vec2f(p.x - p.z, p.x + p.z) * 0.70710678;
      let c = vec2i(floor(r));
      let n = 5;
      let m = ((c.x - c.y) % (2 * n) + 2 * n) % (2 * n);
      var along: f32; var across: f32; var id: vec2i;
      if m < n {
        along = fract(r.x) + f32(m); across = fract(r.y); id = vec2i(c.x - m, c.y);
      } else {
        let y0 = c.y - (2 * n - 1 - m);
        along = fract(r.y) + f32(2 * n - 1 - m); across = fract(r.x); id = vec2i(c.x, y0 - 1000);
      }
      let e = min(min(across, 1.0 - across), min(along, f32(n) - along));
      let own = chance(id.x, id.y);
      let bend = haze(vec3f(along * 0.5, across * 2.0 + own * 40.0, own * 60.0), px);
      let fibre = haze(vec3f(along * 1.6, across * 22.0, own * 60.0), px * 12.0);
      let line = 1.0 - smoothstep(0.02, 0.055 + px, e);
      return vec2f(clamp(own * 0.62 + bend * 0.3 + fibre * 0.22, 0.0, 1.0) + line * 1.4 * clamp(1.2 - px * 3.0, 0.15, 1.0), fibre * 0.12 - line * 2.4 + own * 0.0);
    }
    case PLASTER: {
      let c = clouds(p * 0.6, px);
      return vec2f(0.5 + c * 0.9, haze(p * 7.0, px * 7.0) * 0.6 + haze(p * 2.2, px) * 0.8);
    }
    case PLAID: {
      let m = (cloth(p.x, px * 8.0) + cloth(p.y, px * 8.0) + cloth(p.z + 0.3, px * 8.0)) * 0.42;
      let t = wave((p.x + p.y) * 90.0, px * 90.0) * wave((p.z + p.y) * 90.0, px * 90.0);
      return vec2f(m + haze(p * 30.0, px * 30.0) * 0.12, t * 0.45 + haze(p * 24.0, px * 24.0));
    }
    case WEAVE: {
      // knitted: columns of small slanted stitches
      let u = (p.x + p.z * 0.8) * 13.0;
      let c = abs(fract(u) - 0.5) * 2.0;
      let t = wave((p.y + c * 0.06) * 72.0, px * 72.0) * (1.0 - c * 0.7) - c * c * 1.1 * clamp(1.5 - px * lean * 39.0, 0.0, 1.0);
      return vec2f(0.4 + haze(p * 5.0, px * 5.0) * 0.4 + t * 0.16, t * 0.55 + haze(p * 14.0, px * 14.0) * 0.16);
    }
    case KNIT: {
      // the same around the middle of the shape, 76 columns
      let r = max(length(p.xz), 0.05);
      let u = atan2(p.x, p.z) * 12.0957757;
      let pu = px * 12.0957757 / r;
      let c = abs(fract(u) - 0.5) * 2.0;
      let t = wave((p.y + c * 0.06) * 60.0, px * 60.0) * (1.0 - c * 0.7) - c * c * 1.1 * clamp(1.5 - pu * lean * 3.0, 0.0, 1.0);
      return vec2f(0.4 + haze(p * 5.0, px * 5.0) * 0.4 + t * 0.16, t * 0.55 + haze(p * 14.0, px * 14.0) * 0.16);
    }
    case TILES, CHECKER: {
      let c = vec2i(floor(p.xz));
      let f = fract(p.xz);
      let e = min(min(f.x, 1.0 - f.x), min(f.y, 1.0 - f.y));
      let own = chance(c.x, c.y);
      let n = clouds(vec3f(p.x * 2.2, own * 50.0, p.z * 2.2), px * 2.2);
      let line = 1.0 - smoothstep(0.008, 0.016 + px, e);
      if kind == CHECKER {
        let odd = f32((c.x + c.y) & 1);
        return vec2f(odd * 0.9 + n * 0.14 * (1.0 - odd * 0.4), -line * 2.0);
      }
      return vec2f(0.4 + n * 0.8 + (own - 0.5) * 0.35 - line * 0.9 * clamp(1.2 - px * 6.0, 0.2, 1.0), n * 0.25 - line * 2.0);
    }
    case BRICK: {
      let row = floor(p.y * 2.0);
      let x = p.x + p.z + fract(row * 0.5);
      let f = vec2f(fract(x), fract(p.y * 2.0));
      let e = min(min(f.x, 1.0 - f.x), min(f.y, 1.0 - f.y) * 0.5);
      let own = chance(i32(floor(x)), i32(row));
      let line = 1.0 - smoothstep(0.03, 0.06 + px, e);
      return vec2f(own * 0.75 + haze(p * 6.0, px * 6.0) * 0.3 - line * 0.4, haze(p * 9.0, px * 9.0) * 0.5 - line * 3.0);
    }
    case STONE: {
      let c = clouds(p * 1.4, px * 1.4);
      let s = haze(p * 24.0, px * 24.0);
      return vec2f(0.45 + c * 0.7 + s * 0.35, c * 0.8 + s * 0.35);
    }
    case EARTH: {
      let c = clouds(p * 0.35, px * 0.35);
      let s = haze(vec3f(p.x * 9.0, p.y * 3.0, p.z * 9.0), px * 9.0);
      return vec2f(0.5 + c * 1.1 + s * 0.35, s * 1.1 + haze(p * 2.3, px * 2.3) * 1.2);
    }
    case STRIPES: {
      let f = abs(fract(p.y) - 0.5) - 0.25;
      return vec2f(smoothstep(-px, px, f), haze(p * 20.0, px * 20.0) * 0.4);
    }
    case MANY: {
      let own = chance(i32(floor(p.x + 0.5)), 7);
      return vec2f(own, 0.0);
    }
    case BRUSHED: { return vec2f(0.5 + haze(vec3f(p.x * 3.0, p.y * 60.0, p.z * 3.0), px * 40.0) * 0.6, haze(vec3f(p.x * 3.0, p.y * 60.0, p.z * 3.0), px * 40.0) * 0.3); }
    case MARBLE: {
      let c = clouds(p * 0.8, px);
      let v = abs(clouds(p * 0.6 + 31.0 + c * 0.7, px));
      return vec2f(c * 0.35 + 0.2 + 1.1 * (1.0 - smoothstep(0.0, 0.10 + px, v)), 0.0);
    }
    case RUG: {
      let r = length(p.xz);
      let rings = smoothstep(-px, px, sin(r * 5.2) - 0.1) * 0.7 + thin(r - 2.9, 0.06, px) * 0.6;
      let pile = haze(vec3f(p.x * 16.0, p.y * 6.0, p.z * 16.0), px * 16.0);
      return vec2f(rings + pile * 0.25, pile * 1.6);
    }
    case SHADE: { return vec2f(clamp(abs(p.y), 0.0, 1.0), wave(p.y * 0.0, 1.0) + haze(vec3f(p.x * 20.0, p.y * 2.0, p.z * 20.0), px * 20.0) * 0.5); }
    case PANES: {
      // the windows of a house; some people are still awake
      let u = vec2f(p.x + p.z, p.y);
      let c = vec2i(floor(u));
      let f = fract(u) - 0.5;
      let w = (1.0 - smoothstep(0.2 - px, 0.2 + px, abs(f.x))) * (1.0 - smoothstep(0.28 - px, 0.28 + px, abs(f.y)));
      let bars = max(thin(f.x, 0.018, px), thin(f.y - 0.05, 0.018, px));
      return vec2f(w * (1.0 - bars) * select(0.15, 1.0, chance(c.x, c.y) > 0.45), -w);
    }
    case SPOTS: {
      let c = floor(p);
      let o = vec3f(chance(i32(c.x) + i32(c.z) * 31, i32(c.y)), chance(i32(c.y), i32(c.x) + 57), 0.5) * 0.5 + 0.25;
      let f = (fract(p) - o) * vec3f(1.6, 1.0, 0.6);
      return vec2f(1.0 - smoothstep(0.16 - px, 0.16 + px, length(f)), haze(p * 5.0, px * 5.0) * 1.2);
    }
    case SHINGLES: {
      let row = floor(p.y);
      let x = p.x + p.z + fract(row * 0.5);
      let f = vec2f(fract(x) - 0.5, fract(p.y));
      let edge = f.y - 0.45 + sqrt(max(0.25 - f.x * f.x, 0.0)) * 0.9;
      return vec2f(chance(i32(floor(x)), i32(row)) * 0.6 + (1.0 - smoothstep(0.0, 0.14 + px, edge)) * 0.5, smoothstep(0.0, 0.2, edge) * 1.6);
    }
    case FUR: {
      let w = haze(p * 1.3, px);
      let h = haze(vec3f(p.x * 14.0 + w * 3.0, p.y * 4.0, p.z * 14.0), px * 12.0);
      return vec2f(0.45 + w * 0.5 + h * 0.3, h * 1.3);
    }
    case RIBS: { return vec2f(0.3, wave(p.x * 30.0 + p.z * 30.0, px * 30.0) * 1.2); }
    case PLANKS: {
      let c = floor(p.x);
      let own = chance(i32(c), 3);
      let cut = floor(p.z * 0.16 + own);
      let f = min(fract(p.x), 1.0 - fract(p.x));
      let g = fract(p.z * 0.16 + own);
      let line = 1.0 - smoothstep(0.012, 0.035 + px, min(f, min(g, 1.0 - g) * 6.0));
      let fibre = haze(vec3f(p.x * 14.0, own * 40.0, p.z * 0.8), px * 14.0);
      return vec2f(chance(i32(c), i32(cut) + 9) * 0.55 + fibre * 0.4 + 0.1 + line * 1.2 * clamp(1.2 - px * 3.0, 0.15, 1.0), fibre * 0.3 - line * 2.0);
    }
    case SKIN: { return vec2f(0.3 + clouds(p * 0.8, px) * 0.8, haze(p * 34.0, px * 34.0) * 0.35 + haze(p * 2.6, px * 2.6) * 0.3); }
    default: { return vec2f(0.0); }
  }
}

fn linear(c: vec3f) -> vec3f { return pow(max(c, vec3f(0.0)), vec3f(2.2)); }

// the material of one shape at this point
fn stuff_at(i: u32, p: vec3f, px: f32) -> Surf {
  let m = stuffs[shapes[i].i.z];
  let q = select(inside(i, p), p - shapes[i].m0.xyz, shapes[i].i.x == LIMB);
  let kind = u32(m.q.x);
  var s = Surf(m.base.rgb, m.p.x, m.p.y, m.p.z, m.p.w, m.q.z, m.q.w, i, m.q.y, shapes[i].i.w);
  if kind == PRINT {
    s.base = textureSampleLevel(colours, clamped, clamp(relief_at(i, q), vec2f(0.0), vec2f(1.0)), u32(shapes[i].c.z), clamp(log2(px * 256.0 / shapes[i].a.x), 0.0, 4.0)).rgb;
  } else if kind == SHADE {
    let k = pattern(kind, q, m.other.w, px).x;
    s.glow *= 1.0 - 0.72 * smoothstep(0.0, 1.0, k);
    s.base = mix(m.base.rgb, m.other.rgb, k * m.base.w);
  } else if kind == PANES {
    let k = pattern(kind, q, m.other.w, px).x;
    s.base = mix(m.base.rgb, m.other.rgb, k);
    s.glow *= k * k;
    s.rough = mix(s.rough, 0.2, k);
  } else if kind != 0u {
    let k = pattern(kind, q, m.other.w, px).x;
    s.base = mix(m.base.rgb, m.other.rgb, clamp(k, 0.0, 1.3) * m.base.w);
  }
  return s;
}
fn mixed(a: Surf, b: Surf, k: f32) -> Surf {
  let i = select(a.shape, b.shape, k > 0.5);
  return Surf(mix(a.base, b.base, k), mix(a.rough, b.rough, k), mix(a.gloss, b.gloss, k), mix(a.soft, b.soft, k), mix(a.glow, b.glow, k), mix(a.fuzz, b.fuzz, k), mix(a.metal, b.metal, k), i, mix(a.bump, b.bump, k), b.body);
}

// the material where a ray has met something
fn surface(p: vec3f, px: f32) -> Surf {
  let c = cell_of(p);
  let n = cells[c];
  var best = Surf(vec3f(0.5), 0.6, 0.2, 0.0, 0.0, 0.0, 0.0, 0u, 0.0, 0u);
  var now = best;
  var all = FAR;
  var d = FAR;
  var body = 0xffffffffu;
  for (var j = 1u; j <= n; j++) {
    let i = cells[c + j];
    let h = shapes[i].i;
    if h.w != body {
      if d < all { all = d; best = now; }
      d = FAR;
      body = h.w;
    }
    let e = near(i, p);
    let k = shapes[i].c.x;
    let soft = shapes[i].c.w;
    if h.y == PAINT {
      let w = 1.0 - smoothstep(-px * 0.6 - soft, px * 0.6 + soft, e);
      if w > 0.004 && d < 0.3 { now = mixed(now, stuff_at(i, p, px), w); }
      continue;
    }
    var w = 0.0;
    if h.y == ADD {
      w = select(smoothstep(-px * 0.6 - soft, px * 0.6 + soft, d - e), 1.0, d >= FAR * 0.5);
      d = smin(d, e, k);
    } else if h.y == CUT {
      w = 1.0 - smoothstep(-px * 0.6, px * 0.6 + 0.004, abs(e));
      w = select(w, 1.0, e < 0.0) * select(0.0, 1.0, h.z != 0u);
      d = -smin(-d, e, k);
    } else {
      d = -smin(-d, -e, k);
    }
    // the first shape of a body counts from further away: a wide bend between two shapes lies far from both
    if w > 0.004 && (d < 0.5 || d < 1.6 && w >= 1.0) { now = mixed(now, stuff_at(i, p, px), w); }
  }
  if d < all { best = now; }
  return best;
}
// the small bumps of the material tilt the light a little
fn bumped(s: Surf, p: vec3f, n: vec3f, px: f32) -> vec3f {
  if s.bump <= 0.0 { return n; }
  let i = s.shape;
  let m = stuffs[shapes[i].i.z];
  let kind = u32(m.q.x);
  if kind == 0u || kind == PRINT { return n; }
  let e = max(px * 0.8, 0.004);
  let t = normalize(select(cross(n, vec3f(0.0, 1.0, 0.0)), vec3f(1.0, 0.0, 0.0), abs(n.y) > 0.95));
  let b = cross(n, t);
  let o = p; 
  let q0 = select(inside(i, o), o - shapes[i].m0.xyz, shapes[i].i.x == LIMB);
  let q1 = select(inside(i, o + t * e), o + t * e - shapes[i].m0.xyz, shapes[i].i.x == LIMB);
  let q2 = select(inside(i, o + b * e), o + b * e - shapes[i].m0.xyz, shapes[i].i.x == LIMB);
  let h0 = pattern(kind, q0, m.other.w, px).y;
  let h1 = pattern(kind, q1, m.other.w, px).y;
  let h2 = pattern(kind, q2, m.other.w, px).y;
  let g = clamp(vec2f(h1 - h0, h2 - h0) / e * s.bump * 0.012, vec2f(-0.9), vec2f(0.9));
  return normalize(n - t * g.x - b * g.y);
}
