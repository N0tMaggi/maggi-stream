import { wgsl, type PassDefinition } from "./types.ts";

/**
 * Bilateral filter over 5x5 pixels. Similarity is measured against a slightly
 * blurred centre, otherwise single noisy pixels would only match themselves.
 */
export const denoise: PassDefinition = {
  inputs: ["image"],
  code: wgsl`
@fragment fn main(in: Fragment) -> @location(0) vec4f {
  let at = vec2i(in.position.xy);
  var taps: array<vec3f, 25>;
  var smoothed = vec3f(0);
  for (var i = 0; i < 25; i++) {
    let offset = vec2i(i % 5, i / 5) - 2;
    taps[i] = load(image, at + offset);
    if (all(abs(offset) <= vec2i(1))) {
      smoothed += taps[i] * f32((2 - abs(offset.x)) * (2 - abs(offset.y))) / 16.0;
    }
  }
  let center = taps[12];
  let guide = mix(center, smoothed, 0.6);
  let range = mix(0.006, 0.09, params.denoise * params.denoise);
  let falloff = 0.5 / (range * range);
  var sum = vec3f(0);
  var total = 0.0;
  for (var i = 0; i < 25; i++) {
    let offset = vec2f(vec2i(i % 5, i / 5) - 2);
    let difference = taps[i] - guide;
    let brightness = luma(difference);
    let tint = difference - brightness;
    // Colour noise is less visible in fine detail, so it may be smoothed further.
    let distance = brightness * brightness + 0.15 * dot(tint, tint);
    let weight = exp(-dot(offset, offset) / 5.0 - distance * falloff);
    sum += taps[i] * weight;
    total += weight;
  }
  // Without any similar neighbour the pixel stays as it is.
  let filtered = (sum + center * 1e-4) / (total + 1e-4);
  return vec4f(mix(center, filtered, min(1.0, params.denoise * 4.0)), 1);
}`,
};
