import { BLOCK_STEP_WGSL } from "./block-step.ts";
import { wgsl, type PassDefinition } from "./types.ts";

/** Marks remaining block edges so that sharpening can leave them alone. */
export const blockiness: PassDefinition = {
  inputs: ["image"],
  code: wgsl`
${BLOCK_STEP_WGSL}

fn mask(step: BlockStep) -> f32 {
  return step.confidence * (1.0 - smoothstep(1.0, 4.0, abs(step.offset)));
}

@fragment fn main(in: Fragment) -> @location(0) vec4f {
  let at = vec2i(in.position.xy);
  let vertical = blockStep(image, at, vec2i(1, 0), 0.5);
  let horizontal = blockStep(image, at, vec2i(0, 1), 0.5);
  return vec4f(max(mask(vertical), mask(horizontal)), 0, 0, 1);
}`,
};
