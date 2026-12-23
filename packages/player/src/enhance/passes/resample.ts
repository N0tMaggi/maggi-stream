import { wgsl, type PassDefinition } from "./types.ts";

/**
 * One axis of a separable resize. When shrinking, the kernel widens with the
 * ratio so that every source pixel contributes and nothing aliases.
 */
const code = wgsl`
override HORIZONTAL: bool;
override LANCZOS: bool;
const PI = 3.14159265;

fn kernel(x: f32) -> f32 {
  let distance = abs(x);
  if (!LANCZOS) { return max(0.0, 1.0 - distance); }
  if (distance < 1e-4) { return 1.0; }
  if (distance >= 3.0) { return 0.0; }
  let angle = PI * distance;
  return 3.0 * sin(angle) * sin(angle / 3.0) / (angle * angle);
}

@fragment fn main(in: Fragment) -> @location(0) vec4f {
  let size = vec2f(textureDimensions(image));
  let axis = select(vec2i(0, 1), vec2i(1, 0), HORIZONTAL);
  let ratio = select(dpdy(in.uv.y) * size.y, dpdx(in.uv.x) * size.x, HORIZONTAL);
  let center = select(in.uv.y * size.y, in.uv.x * size.x, HORIZONTAL) - 0.5;
  let across = vec2i(in.position.xy) * axis.yx;
  let stretch = clamp(ratio, 1.0, 16.0);
  let support = select(1.0, 3.0, LANCZOS) * stretch;

  var sum = vec3f(0);
  var total = 0.0;
  for (var i = i32(ceil(center - support)); i <= i32(floor(center + support)); i++) {
    let weight = kernel((f32(i) - center) / stretch);
    sum += load(image, across + axis * i) * weight;
    total += weight;
  }
  let color = sum / total;
  if (!LANCZOS || ratio >= 1.0) { return vec4f(max(color, vec3f(0)), 1); }

  let nearest = i32(floor(center));
  let a = load(image, across + axis * nearest);
  let b = load(image, across + axis * (nearest + 1));
  let limited = clamp(color, min(a, b), max(a, b));
  return vec4f(max(mix(color, limited, params.antiRinging), vec3f(0)), 1);
}`;

const resample = (HORIZONTAL: 0 | 1, LANCZOS: 0 | 1): PassDefinition =>
  ({ inputs: ["image"], code, constants: { HORIZONTAL, LANCZOS } });

export const triangleHorizontal = resample(1, 0);
export const triangleVertical = resample(0, 0);
export const lanczosHorizontal = resample(1, 1);
export const lanczosVertical = resample(0, 1);
