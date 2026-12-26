// Second pass: the distance to everything on a fine lattice, for shadows and long steps.
@group(1) @binding(0) var room_out: texture_storage_3d<r16float, write>;
@compute @workgroup_size(4, 4, 4)
fn fill(@builtin(global_invocation_id) id: vec3u) {
  let p = V.low.xyz + (vec3f(id) + 0.5) / vec3f(textureDimensions(room_out)) * (V.high.xyz - V.low.xyz);
  textureStore(room_out, id, vec4f(map(p), 0.0, 0.0, 0.0));
}
