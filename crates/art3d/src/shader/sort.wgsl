// First pass: the box is cut into cells, and every cell gets a list of the shapes that matter there.
@compute @workgroup_size(4, 4, 4)
fn sort(@builtin(global_invocation_id) id: vec3u) {
  let size = (V.high.xyz - V.low.xyz) / vec3f(CELLS);
  let p = V.low.xyz + (vec3f(id) + 0.5) * size;
  let r = length(size) * 0.5;
  let at = (id.x + CELLS.x * (id.y + CELLS.y * id.z)) * LIST;
  var all = FAR;
  var d = FAR;
  var body = 0xffffffffu;
  for (var i = 0u; i < V.count.x; i++) {
    let h = shapes[i].i;
    if h.w != body {
      all = min(all, d);
      d = FAR;
      body = h.w;
    }
    if h.y == PAINT { continue; }
    let ball = length(p - shapes[i].s.xyz) - shapes[i].s.w;
    let k = shapes[i].c.x;
    if h.y == ADD {
      if ball > all { continue; }
      d = smin(d, near(i, p), k);
    } else if d < FAR * 0.5 {
      if h.y == CUT {
        if ball < k + 0.1 { d = -smin(-d, near(i, p), k); }
      } else { d = -smin(-d, -near(i, p), k); }
    }
  }
  all = min(all, d);
  var n = 0u;
  for (var i = 0u; i < V.count.x; i++) {
    let h = shapes[i].i;
    let k = shapes[i].c.x;
    let ball = length(p - shapes[i].s.xyz) - shapes[i].s.w;
    // nothing changes faster than one to one, so what is too far from the middle is too far everywhere in the cell
    var limit = all + 2.0 * r + k;
    if h.y == CUT { limit = r + k; }
    if h.y == PAINT { limit = r + shapes[i].c.w * 2.0 + 0.05; }
    if h.y == KEEP {
      if near(i, p) < -(r + k) { continue; }
    } else if ball > limit || near(i, p) > limit { continue; }
    if n + 1u >= LIST { break; }
    n += 1u;
    cells[at + n] = i;
  }
  cells[at] = n;
}
