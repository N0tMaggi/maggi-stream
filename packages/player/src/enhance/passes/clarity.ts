import { wgsl, type PassDefinition } from "./types.ts";

/** Quarter size brightness: four bilinear reads cover the 4x4 pixels. */
export const lumaReduce: PassDefinition = {
  inputs: ["image"],
  code: wgsl`
@fragment fn main(in: Fragment) -> @location(0) vec4f {
  let texel = 1.0 / vec2f(textureDimensions(image));
  var sum = vec3f(0);
  for (var i = 0; i < 4; i++) {
    let offset = vec2f(vec2i(i & 1, i >> 1) * 2 - 1) * texel;
    sum += textureSampleLevel(image, linearSampler, in.uv + offset, 0).rgb;
  }
  return vec4f(luma(sum) * 0.25, 0, 0, 1);
}`,
};

/** Local contrast in the midtones. Large differences are compressed to avoid halos. */
export const clarity: PassDefinition = {
  inputs: ["image", "blurred"],
  code: wgsl`
@fragment fn main(in: Fragment) -> @location(0) vec4f {
  let color = load(image, vec2i(in.position.xy));
  let own = luma(color);
  let difference = own - textureSampleLevel(blurred, linearSampler, in.uv, 0).r;
  let compressed = difference / (1.0 + abs(difference) * 9.0);
  let centered = 2.0 * clamp(own, 0.0, 1.0) - 1.0;
  let midtones = 1.0 - centered * centered;
  let gain = 1.0 + 1.6 * params.clarity * midtones * compressed / max(own, 0.04);
  // Scaling instead of adding keeps the colours saturated.
  return vec4f(color * max(gain, 0.0), 1);
}`,
};
