import type { PassId } from "../plan.ts";
import { bilinear } from "./bilinear.ts";
import { blockiness } from "./blockiness.ts";
import {
  clarityBlurHorizontal, clarityBlurVertical, sharpenBlurHorizontal, sharpenBlurVertical,
} from "./blur.ts";
import { clarity, lumaReduce } from "./clarity.ts";
import { deband } from "./deband.ts";
import { deblockHorizontal, deblockVertical } from "./deblock.ts";
import { denoise } from "./denoise.ts";
import { edgeAdaptive } from "./edge-adaptive.ts";
import {
  edgeCrispen, edgeField, edgeRefine, edgeResidual, edgeTensor, edgeUpscale,
} from "./edge-directed.ts";
import { importPass } from "./import.ts";
import { present } from "./present.ts";
import { lanczosHorizontal, lanczosVertical, triangleHorizontal, triangleVertical } from "./resample.ts";
import { sharpen } from "./sharpen.ts";
import type { PassDefinition } from "./types.ts";

export { FIRST_INPUT_BINDING, shaderSource } from "./common.ts";
export type { PassDefinition } from "./types.ts";

export const PASSES: Readonly<Record<PassId, PassDefinition>> = {
  "import": importPass,
  "deblock-h": deblockHorizontal,
  "deblock-v": deblockVertical,
  "denoise": denoise,
  "deband": deband,
  "bilinear": bilinear,
  "edge-adaptive": edgeAdaptive,
  "triangle-h": triangleHorizontal,
  "triangle-v": triangleVertical,
  "lanczos-h": lanczosHorizontal,
  "lanczos-v": lanczosVertical,
  "edge-tensor": edgeTensor,
  "edge-field": edgeField,
  "edge-upscale": edgeUpscale,
  "edge-residual": edgeResidual,
  "edge-refine": edgeRefine,
  "edge-crispen": edgeCrispen,
  "luma-reduce": lumaReduce,
  "clarity-blur-h": clarityBlurHorizontal,
  "clarity-blur-v": clarityBlurVertical,
  "clarity": clarity,
  "blockiness": blockiness,
  "sharpen-blur-h": sharpenBlurHorizontal,
  "sharpen-blur-v": sharpenBlurVertical,
  "sharpen": sharpen,
  "present": present,
};
