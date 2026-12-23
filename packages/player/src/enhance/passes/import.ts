import { wgsl, type PassDefinition } from "./types.ts";

/**
 * Sampling at texel centres instead of `textureLoad` keeps luma exact and
 * interpolates the subsampled chroma planes.
 */
export const importPass: PassDefinition = {
  inputs: [],
  external: true,
  code: wgsl`
@fragment fn main(in: Fragment) -> @location(0) vec4f {
  return vec4f(textureSampleBaseClampToEdge(frame, linearSampler, in.uv).rgb, 1);
}`,
};
