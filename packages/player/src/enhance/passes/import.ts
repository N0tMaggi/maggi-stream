import { wgsl, type PassDefinition } from "./types.ts";

/**
 * Sampling at texel centres instead of `textureLoad` keeps luma exact and
 * interpolates the subsampled chroma planes. Only the needed part is read.
 */
export const importPass: PassDefinition = {
  inputs: [],
  external: true,
  code: wgsl`
@fragment fn main(in: Fragment) -> @location(0) vec4f {
  let origin = vec2f(params.sourceX, params.sourceY);
  let at = (origin + in.position.xy) / vec2f(params.frameWidth, params.frameHeight);
  return vec4f(textureSampleBaseClampToEdge(frame, linearSampler, at).rgb, 1);
}`,
};
