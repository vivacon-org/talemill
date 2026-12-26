// The lens and the film: what is far away is blurred, bright things glow, colours like in a cinema.
struct Lens { size: vec4u, blur: vec4f, tone: vec4f, grade: vec4f }
@group(0) @binding(0) var<uniform> L: Lens;
@group(0) @binding(1) var seen: texture_2d<f32>;
@group(0) @binding(2) var soft: sampler;
@group(0) @binding(3) var out: texture_storage_2d<rgba16float, write>;
@group(0) @binding(4) var shine0: texture_2d<f32>;
@group(0) @binding(5) var<storage, read_write> film: array<u32>;

// size of the blur in picture points; blur = (distance of the sharp plane, opening, largest, -)
fn blur_of(z: f32) -> f32 {
  let f = L.blur.x;
  let e = z - f;
  // people stand a little before and behind the sharp plane and stay sharp
  let k = select(max(e - 1.3, 0.0), min(e + 3.6, 0.0) * 0.75, e < 0.0);
  return clamp(L.blur.y * k / z, -L.blur.z, L.blur.z);
}

// The largest blur in a tile of 32 x 32 points (x), then in the tiles around it too: the blur of a point
// comes from at most 26 points away, and where all is sharp nobody has to look around.
const TILE = 32;
@compute @workgroup_size(4, 4)
fn reach(@builtin(global_invocation_id) id: vec3u) {
  if any(vec2i(id.xy) * TILE >= vec2i(L.size.xy)) { return; }
  let last = vec2i(L.size.xy) - 1;
  var most = 0.0;
  for (var y = 0; y < TILE; y += 1) {
    for (var x = y & 1; x < TILE; x += 2) {
      most = max(most, abs(blur_of(textureLoad(seen, min(vec2i(id.xy) * TILE + vec2i(x, y), last), 0).w)));
    }
  }
  textureStore(out, id.xy, vec4f(most, 0.0, 0.0, 0.0));
}

@compute @workgroup_size(8, 8)
fn blur(@builtin(global_invocation_id) id: vec3u) {
  if any(id.xy >= L.size.xy) { return; }
  let size = vec2f(L.size.xy);
  let here = vec2f(id.xy) + 0.5;
  let own = textureLoad(seen, vec2i(id.xy), 0);
  let mine = blur_of(own.w);
  var c = own.rgb;
  var n = 1.0;
  let grow = max(L.blur.z / 11.0, 0.7);
  let tile = vec2i(id.xy) / TILE;
  let tiles = vec2i(textureDimensions(shine0)) - 1;
  var most = 0.0;
  for (var y = -1; y <= 1; y++) {
    for (var x = -1; x <= 1; x++) { most = max(most, textureLoad(shine0, clamp(tile + vec2i(x, y), vec2i(0), tiles), 0).x); }
  }
  // further away nothing counts
  let big = min(L.blur.z, most + grow * 0.6);
  if most < 0.05 { textureStore(out, id.xy, own); return; }
  var r = grow;
  var a = 0.0;
  for (var j = 0; j < 160; j++) {
    if r > big { break; }
    let q = here + vec2f(cos(a), sin(a)) * r;
    let s = textureSampleLevel(seen, soft, q / size, 0.0);
    var b = blur_of(s.w);
    // what is behind must not run over what is sharp in front
    if s.w > own.w { b = min(abs(b), abs(mine) * 2.0); }
    let k = smoothstep(r - grow * 0.6, r + grow * 0.6, abs(b));
    c += mix(c / n, min(s.rgb, vec3f(12.0)), k);
    n += 1.0;
    a += 2.39996323;
    r += grow * grow * 0.5 / r;
  }
  textureStore(out, id.xy, vec4f(c / n, own.w));
}

@compute @workgroup_size(8, 8)
fn smaller(@builtin(global_invocation_id) id: vec3u) {
  let d = vec2f(textureDimensions(out));
  if any(vec2f(id.xy) >= d) { return; }
  let t = 1.0 / vec2f(textureDimensions(seen));
  let u = (vec2f(id.xy) + 0.5) / d;
  var c = vec3f(0.0);
  for (var y = -1; y <= 1; y++) {
    for (var x = -1; x <= 1; x++) {
      let w = f32((2 - abs(x)) * (2 - abs(y))) / 16.0;
      c += min(textureSampleLevel(seen, soft, u + vec2f(f32(x), f32(y)) * t * 1.5, 0.0).rgb, vec3f(30.0)) * w;
    }
  }
  if L.tone.w > 0.5 { c *= smoothstep(0.7, 2.6, max(c.r, max(c.g, c.b))); }
  textureStore(out, id.xy, vec4f(c, 1.0));
}
// from small to large again, each time a little softer
@compute @workgroup_size(8, 8)
fn larger(@builtin(global_invocation_id) id: vec3u) {
  let d = vec2f(textureDimensions(out));
  if any(vec2f(id.xy) >= d) { return; }
  let t = 1.0 / vec2f(textureDimensions(seen));
  let u = (vec2f(id.xy) + 0.5) / d;
  var c = vec3f(0.0);
  for (var y = -1; y <= 1; y++) {
    for (var x = -1; x <= 1; x++) {
      c += textureSampleLevel(seen, soft, u + vec2f(f32(x), f32(y)) * t, 0.0).rgb * f32((2 - abs(x)) * (2 - abs(y))) / 16.0;
    }
  }
  textureStore(out, id.xy, vec4f(c * 0.75 + textureSampleLevel(shine0, soft, u, 0.0).rgb * 0.6, 1.0));
}

// The film: AgX by Troy Sobotka, the short form by Benjamin Wrensch (MIT)
fn agx(c0: vec3f) -> vec3f {
  let m = mat3x3f(0.842479062253094, 0.0423282422610123, 0.0423756549057051, 0.0784335999999992, 0.878468636469772, 0.0784336, 0.0792237451477643, 0.0791661274605434, 0.879142973793104);
  let i = mat3x3f(1.19687900512017, -0.0528968517574562, -0.0529716355144438, -0.0980208811401368, 1.15190312990417, -0.0980434501171241, -0.0990297440797205, -0.0989611768448433, 1.15107367264116);
  let v = clamp((log2(max(m * c0, vec3f(1e-9))) + 12.47393) / 16.5, vec3f(0.0), vec3f(1.0));
  let x2 = v * v;
  let x4 = x2 * x2;
  var c = 15.5 * x4 * x2 - 40.14 * x4 * v + 31.96 * x4 - 6.868 * x2 * v + 0.4298 * x2 + 0.1191 * v - 0.00232;
  // a little more contrast and colour, like a print
  c = pow(max(c, vec3f(0.0)), vec3f(L.grade.x));
  let l = dot(c, vec3f(0.2126, 0.7152, 0.0722));
  c = l + (c - l) * L.grade.y;
  return i * c;
}
fn speck(a: u32, b: u32, c: u32) -> f32 {
  var x = a * 0x9E3779B9u ^ b * 0x85EBCA6Bu ^ c * 0xC2B2AE35u;
  x ^= x >> 15u; x *= 0x2c1b3c6du;
  x ^= x >> 12u; x *= 0x297a2d39u;
  x ^= x >> 15u;
  return f32(x & 0xffffu) / 65535.0;
}
@compute @workgroup_size(8, 8)
fn develop(@builtin(global_invocation_id) id: vec3u) {
  if any(id.xy >= L.size.xy) { return; }
  let u = (vec2f(id.xy) + 0.5) / vec2f(L.size.xy);
  var c = textureLoad(seen, vec2i(id.xy), 0).rgb;
  c = mix(c, textureSampleLevel(shine0, soft, u, 0.0).rgb, 0.0) + textureSampleLevel(shine0, soft, u, 0.0).rgb * L.tone.z;
  // corners get darker
  let e = (u - 0.5) * vec2f(1.0, f32(L.size.y) / f32(L.size.x) * 0.0 + 1.0);
  c *= 1.0 - L.tone.y * smoothstep(0.18, 0.86, length(e) * 1.25);
  c = agx(c * L.tone.x);
  let g = speck(id.x / max(L.size.w, 1u), id.y / max(L.size.w, 1u), L.size.z) + speck(id.x / max(L.size.w, 1u) + 991u, id.y / max(L.size.w, 1u), L.size.z) - 1.0;
  let l = dot(c, vec3f(0.3333));
  c += g * L.grade.z * (0.35 + 0.65 * (1.0 - abs(l * 2.0 - 1.0)));
  film[id.y * L.size.x + id.x] = pack4x8unorm(vec4f(clamp(c, vec3f(0.0), vec3f(1.0)), 1.0));
}
