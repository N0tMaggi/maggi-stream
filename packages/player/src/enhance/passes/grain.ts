import { wgsl } from "./types.ts";

/**
 * Two rotated layers of interpolated noise. The rotation hides the lattice and
 * a new seed per frame means that the pattern never repeats.
 */
export const GRAIN_WGSL = wgsl`
fn bellCurve(cell: vec2i, salt: u32) -> vec3f {
  return (random3(cell, salt) + random3(cell, salt + 1u) - 1.0) * 2.449;
}

fn grainLayer(position: vec2f, salt: u32) -> vec3f {
  let cell = vec2i(floor(position));
  let part = smoothstep(vec2f(0), vec2f(1), fract(position));
  var sum = vec3f(0);
  var power = 0.0;
  for (var i = 0; i < 4; i++) {
    let corner = vec2i(i & 1, i >> 1);
    let weights = select(1.0 - part, part, corner == vec2i(1));
    let weight = weights.x * weights.y;
    sum += bellCurve(cell + corner, salt) * weight;
    power += weight * weight;
  }
  // Constant strength no matter where the pixel falls between lattice points.
  return sum / sqrt(power);
}

fn grain(pixel: vec2f, brightness: f32) -> vec3f {
  let position = pixel / params.grainSize;
  let shift = random3(vec2i(17, 91), 40u) * 97.0;
  let first = grainLayer(mat2x2f(0.829, 0.559, -0.559, 0.829) * position + shift.xy, 10u);
  let second = grainLayer(mat2x2f(0.485, -0.875, 0.875, 0.485) * position * 1.37 + shift.yz, 20u);
  let noise = 0.8 * first + 0.6 * second;
  let colored = mix(vec3f(noise.g), noise, params.grainColor);
  let dark = 1.0 - clamp(brightness, 0.0, 1.0);
  let response = mix(1.0, 1.4 * dark * dark * dark, params.grainShadows);
  // Black can only get brighter, so grain fades out there instead of lifting it.
  let floorFade = smoothstep(0.0, 0.06, brightness) * 0.85 + 0.15;
  return colored * response * floorFade * params.grain * 0.11;
}
`;
