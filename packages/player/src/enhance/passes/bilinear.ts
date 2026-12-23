import { wgsl, type PassDefinition } from "./types.ts";

export const bilinear: PassDefinition = {
  inputs: ["image"],
  code: wgsl`
@fragment fn main(in: Fragment) -> @location(0) vec4f {
  return textureSampleLevel(image, linearSampler, in.uv, 0);
}`,
};
