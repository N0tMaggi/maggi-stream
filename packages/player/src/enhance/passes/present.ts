import { COLOR_WGSL } from "./color.ts";
import { GRAIN_WGSL } from "./grain.ts";
import { wgsl, type PassDefinition } from "./types.ts";

/** Colour, vignette, grain and dithering at display resolution, plus the split view. */
export const present: PassDefinition = {
  inputs: ["image", "original"],
  code: wgsl`
${COLOR_WGSL}
${GRAIN_WGSL}

@fragment fn main(in: Fragment) -> @location(0) vec4f {
  let pixel = vec2i(in.position.xy);
  let inside = in.position.xy - vec2f(params.displayX, params.displayY);
  if (params.split >= 0.0) {
    let distance = inside.x - params.split * params.displayWidth;
    if (abs(distance) < 1.0) { return vec4f(1); }
    if (distance < 0.0) { return vec4f(textureSampleLevel(original, linearSampler, in.uv, 0).rgb, 1); }
  }
  var color = grade(load(image, vec2i(inside))) * vignette(in.uv);
  if (params.grain > 0.0) { color += grain(inside, luma(color)); }
  let dither = random3(pixel, 50u) + random3(pixel, 51u) - 1.0;
  return vec4f(color + dither * params.dither / 255.0, 1);
}`,
};
