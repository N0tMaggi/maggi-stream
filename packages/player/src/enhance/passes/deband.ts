import { wgsl, type PassDefinition } from "./types.ts";

/**
 * Compares each pixel with four random points on a growing ring. Where all of
 * them are nearly equal the area is a flat gradient and takes their average.
 */
export const deband: PassDefinition = {
  inputs: ["image"],
  code: wgsl`
const ROUNDS = 4;

@fragment fn main(in: Fragment) -> @location(0) vec4f {
  let at = vec2i(in.position.xy);
  var color = load(image, at);
  let limit = mix(1.2, 9.0, params.deband) / 255.0;
  let reach = params.sourceHeight / 90.0;
  for (var round = 1; round <= ROUNDS; round++) {
    let random = random3(at, u32(round));
    let angle = random.x * 6.2831853;
    let radius = max(1.0, reach * f32(round) * sqrt(random.y));
    let arm = vec2f(cos(angle), sin(angle)) * radius;
    var average = vec3f(0);
    var spread = vec3f(0);
    for (var i = 0; i < 4; i++) {
      let turned = select(arm, vec2f(-arm.y, arm.x), i >= 2) * select(1.0, -1.0, (i & 1) == 1);
      let tap = load(image, at + vec2i(floor(turned + 0.5)));
      average += tap * 0.25;
      spread = max(spread, abs(tap - color));
    }
    let bound = limit / sqrt(f32(round));
    // One decision for all channels keeps the hue stable.
    let widest = max(spread.r, max(spread.g, spread.b));
    color = mix(average, color, smoothstep(0.7 * bound, 1.3 * bound, widest));
  }
  return vec4f(color, 1);
}`,
};
