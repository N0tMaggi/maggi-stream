import { wgsl, type PassDefinition } from "./types.ts";

/**
 * Unsharp mask on the brightness. The result may leave the local value range
 * only a little, which gives crisp edges without bright outlines.
 */
export const sharpen: PassDefinition = {
  inputs: ["image", "blurred", "blocks"],
  code: wgsl`
@fragment fn main(in: Fragment) -> @location(0) vec4f {
  let at = vec2i(in.position.xy);
  let color = load(image, at);
  let own = luma(color);
  var low = own;
  var high = own;
  for (var i = 0; i < 9; i++) {
    if (i == 4) { continue; }
    let neighbour = luma(load(image, at + vec2i(i % 3, i / 3) - 1));
    low = min(low, neighbour);
    high = max(high, neighbour);
  }
  let detail = own - load(blurred, at).r;
  // Tiny differences are noise or compression residue rather than detail.
  let relevant = smoothstep(0.3 / 255.0, 2.5 / 255.0, abs(detail));
  let blocks = textureSampleLevel(blocks, linearSampler, in.uv, 0).r;
  let amount = 3.5 * params.sharpen * relevant * (1.0 - blocks);
  let margin = 0.015 + 0.05 * params.sharpen * (1.0 - 0.7 * params.antiRinging);
  let limited = clamp(own + detail * amount, max(0.0, low - margin), high + margin);
  return vec4f(max(color + limited - own, vec3f(0)), 1);
}`,
};
