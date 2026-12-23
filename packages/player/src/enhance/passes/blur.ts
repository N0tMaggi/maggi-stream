import { wgsl, type PassDefinition } from "./types.ts";

/** One axis of a gaussian blur of the brightness. */
const code = wgsl`
override HORIZONTAL: bool;
override FOR_CLARITY: bool;
override FROM_COLOR: bool;

fn brightness(uv: vec2f) -> f32 {
  let tap = textureSampleLevel(image, linearSampler, uv, 0);
  return select(tap.r, luma(tap.rgb), FROM_COLOR);
}

@fragment fn main(in: Fragment) -> @location(0) vec4f {
  let sigma = max(0.3, select(params.sharpenSigma, params.claritySigma, FOR_CLARITY));
  let texel = select(vec2f(0, 1), vec2f(1, 0), HORIZONTAL) / vec2f(textureDimensions(image));
  let falloff = 0.5 / (sigma * sigma);
  let radius = i32(ceil(sigma * 2.5));
  var sum = brightness(in.uv);
  var total = 1.0;
  // Two neighbours per read: the sampler weights them by its position between them.
  for (var i = 1; i <= radius; i += 2) {
    let near = exp(-f32(i * i) * falloff);
    let far = exp(-f32((i + 1) * (i + 1)) * falloff);
    let weight = near + far;
    let offset = texel * (f32(i) + far / max(weight, 1e-9));
    sum += (brightness(in.uv + offset) + brightness(in.uv - offset)) * weight;
    total += 2.0 * weight;
  }
  return vec4f(sum / total, 0, 0, 1);
}`;

const blur = (HORIZONTAL: 0 | 1, FOR_CLARITY: 0 | 1, FROM_COLOR: 0 | 1): PassDefinition =>
  ({ inputs: ["image"], code, constants: { HORIZONTAL, FOR_CLARITY, FROM_COLOR } });

export const sharpenBlurHorizontal = blur(1, 0, 1);
export const sharpenBlurVertical = blur(0, 0, 0);
export const clarityBlurHorizontal = blur(1, 1, 0);
export const clarityBlurVertical = blur(0, 1, 0);
