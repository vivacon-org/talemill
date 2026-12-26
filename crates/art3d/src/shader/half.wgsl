// Fourth pass: smaller and smaller copies of the rough lattice.
@group(0) @binding(0) var big: texture_3d<f32>;
@group(0) @binding(1) var soft: sampler;
@group(0) @binding(2) var small: texture_storage_3d<rgba16float, write>;
@compute @workgroup_size(4, 4, 4)
fn half_size(@builtin(global_invocation_id) id: vec3u) {
  let d = vec3f(textureDimensions(small));
  textureStore(small, id, textureSampleLevel(big, soft, (vec3f(id) + 0.5) / d, 0.0));
}
