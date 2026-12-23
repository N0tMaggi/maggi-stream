import { BLOCK_STEP_WGSL } from "./block-step.ts";
import { wgsl, type PassDefinition } from "./types.ts";

/**
 * Turns the step at a block edge into a ramp over the eight pixels around it.
 * The correction is added on top, so texture inside the blocks survives.
 */
const code = wgsl`
override HORIZONTAL: bool;
${BLOCK_STEP_WGSL}

@fragment fn main(in: Fragment) -> @location(0) vec4f {
  let at = vec2i(in.position.xy);
  let step = blockStep(image, at, select(vec2i(0, 1), vec2i(1, 0), HORIZONTAL), params.deblock);
  let ramp = sign(step.offset) * (0.5 - abs(step.offset) / 8.0);
  let amount = step.confidence * min(1.0, params.deblock * 2.0);
  return vec4f(load(image, at) - step.excess * ramp * amount, 1);
}`;

export const deblockHorizontal: PassDefinition = { inputs: ["image"], code, constants: { HORIZONTAL: 1 } };
export const deblockVertical: PassDefinition = { inputs: ["image"], code, constants: { HORIZONTAL: 0 } };
