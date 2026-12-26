// The exact distance to everything, using only the shapes that are near.
fn map(p: vec3f) -> f32 {
  let c = cell_of(p);
  let n = cells[c];
  var all = FAR;
  var d = FAR;
  var body = 0xffffffffu;
  for (var j = 1u; j <= n; j++) {
    let i = cells[c + j];
    let h = shapes[i].i;
    if h.w != body {
      all = min(all, d);
      d = FAR;
      body = h.w;
    }
    if h.y == PAINT { continue; }
    let k = shapes[i].c.x;
    // most shapes are far away: the ball around them is enough to know that
    let ball = length(p - shapes[i].s.xyz) - shapes[i].s.w;
    if (h.y == ADD && ball > min(all, d) + k) || (h.y == CUT && ball > k && d > -ball) { continue; }
    let e = near(i, p);
    if h.y == ADD { d = smin(d, e, k); }
    else if h.y == CUT { d = -smin(-d, e, k); }
    else { d = -smin(-d, -e, k); }
  }
  return min(all, d);
}
// Which body is nearest: neighbours in the picture with another body are an edge.
fn body_at(p: vec3f) -> f32 {
  let c = cell_of(p);
  let n = cells[c];
  var best = FAR;
  var at = 0u;
  var d = FAR;
  var body = 0xffffffffu;
  for (var j = 1u; j <= n; j++) {
    let i = cells[c + j];
    let h = shapes[i].i;
    if h.w != body {
      if d < best { best = d; at = body; }
      d = FAR;
      body = h.w;
    }
    if h.y == PAINT { continue; }
    let k = shapes[i].c.x;
    // most shapes are far away: the ball around them is enough to know that
    let ball = length(p - shapes[i].s.xyz) - shapes[i].s.w;
    if (h.y == ADD && ball > min(best, d) + k) || (h.y == CUT && ball > k && d > -ball) { continue; }
    let e = near(i, p);
    if h.y == ADD { d = smin(d, e, k); }
    else if h.y == CUT { d = -smin(-d, e, k); }
    else { d = -smin(-d, -e, k); }
  }
  if d < best { at = body; }
  return f32(at) + 1.0;
}
fn normal_at(p: vec3f, e: f32) -> vec3f {
  let k = vec2f(1.0, -1.0);
  return normalize(k.xyy * map(p + k.xyy * e) + k.yyx * map(p + k.yyx * e) + k.yxy * map(p + k.yxy * e) + k.xxx * map(p + k.xxx * e) + vec3f(0.0, 1e-7, 0.0));
}
