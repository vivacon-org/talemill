// The film of the drawn look: clear colours, no grain, bright things glow, shadows run into violet.
@compute @workgroup_size(8, 8)
fn print(@builtin(global_invocation_id) id: vec3u) {
  if any(id.xy >= L.size.xy) { return; }
  let u = (vec2f(id.xy) + 0.5) / vec2f(L.size.xy);
  var c = textureLoad(seen, vec2i(id.xy), 0).rgb + textureSampleLevel(shine0, soft, u, 0.0).rgb * L.tone.z * 1.7;
  c *= 1.0 - L.tone.y * 0.7 * smoothstep(0.3, 0.9, length(u - 0.5) * 1.25);
  c *= L.tone.x * 1.15;
  let l = max(dot(c, vec3f(0.2126, 0.7152, 0.0722)), 1e-5);
  // half of the way the colour stays exactly what it is, the other half bright light gets white
  let whole = c * (1.0 - exp(-l * 1.25)) / l;
  let each = 1.0 - exp(-c * 1.25);
  c = pow(clamp(mix(whole, each, 0.55), vec3f(0.0), vec3f(1.0)), vec3f(1.0 / 2.2));
  c = mix(c, c * c * (3.0 - 2.0 * c), 0.35);
  let g = dot(c, vec3f(0.2126, 0.7152, 0.0722));
  c = g + (c - g) * L.grade.y * 0.98;
  c += (1.0 - g) * (1.0 - g) * vec3f(0.010, 0.0, 0.034);
  c *= mix(vec3f(0.965, 0.985, 1.05), vec3f(1.035, 1.0, 0.965), u.y);
  // a little noise, or a clear sky gets stripes
  c += (speck(id.x, id.y, 7u) - 0.5) / 255.0;
  film[id.y * L.size.x + id.x] = pack4x8unorm(vec4f(clamp(c, vec3f(0.0), vec3f(1.0)), 1.0));
}
