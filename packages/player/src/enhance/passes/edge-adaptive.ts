import { wgsl, type PassDefinition } from "./types.ts";

/**
 * Single pass upscaler in the spirit of EASU: it estimates the local edge from
 * the four surrounding pixels and turns and stretches a 12 tap kernel along it.
 */
export const edgeAdaptive: PassDefinition = {
  inputs: ["image"],
  code: wgsl`
/** Close to Lanczos 2, but only needs the squared distance. */
fn kernel(distance2: f32) -> f32 {
  let window = max(0.0, 1.0 - 0.25 * distance2);
  let window2 = window * window;
  return (1.0 - distance2) * window2 * window2;
}

/** Gradient in xy, how clearly it is an edge in z. */
fn gradient(left: f32, right: f32, up: f32, down: f32, center: f32) -> vec3f {
  let slope = vec2f(right - left, down - up);
  let peak = vec2f(max(abs(right - center), abs(center - left)), max(abs(down - center), abs(center - up)));
  let edge = clamp(abs(slope) / max(peak, vec2f(1e-4)), vec2f(0), vec2f(1));
  return vec3f(slope, 0.5 * dot(edge, edge));
}

@fragment fn main(in: Fragment) -> @location(0) vec4f {
  let position = in.uv * vec2f(textureDimensions(image)) - 0.5;
  let base = vec2i(floor(position));
  let part = fract(position);

  // The 4x4 neighbourhood without its corners.
  var colors: array<vec3f, 16>;
  var lumas: array<f32, 16>;
  for (var i = 0; i < 16; i++) {
    let offset = vec2i(i % 4, i / 4) - 1;
    colors[i] = load(image, base + offset);
    lumas[i] = luma(colors[i]);
  }

  var edge = vec3f(0);
  for (var i = 0; i < 4; i++) {
    let corner = vec2i(i & 1, i >> 1);
    let index = (corner.y + 1) * 4 + corner.x + 1;
    let weight = select(1.0 - part, part, corner == vec2i(1));
    edge += weight.x * weight.y
      * gradient(lumas[index - 1], lumas[index + 1], lumas[index - 4], lumas[index + 4], lumas[index]);
  }
  let steepness = length(edge.xy);
  let across = select(vec2f(1, 0), edge.xy / max(steepness, 1e-5), steepness > 1.0 / 512.0);
  let strength = edge.z * edge.z * smoothstep(1.0 / 512.0, 1.0 / 32.0, steepness);
  let squeeze = vec2f(mix(1.0, 1.12, strength), mix(1.0, 0.62, strength));

  var sum = vec3f(0);
  var total = 0.0;
  for (var i = 0; i < 16; i++) {
    let cell = vec2i(i % 4, i / 4);
    if ((cell.x == 0 || cell.x == 3) && (cell.y == 0 || cell.y == 3)) { continue; }
    let offset = vec2f(cell - 1) - part;
    let turned = vec2f(dot(offset, across), dot(offset, vec2f(-across.y, across.x))) * squeeze;
    let weight = kernel(dot(turned, turned));
    sum += colors[i] * weight;
    total += weight;
  }
  let color = sum / total;
  let low = min(min(colors[5], colors[6]), min(colors[9], colors[10]));
  let high = max(max(colors[5], colors[6]), max(colors[9], colors[10]));
  return vec4f(max(mix(color, clamp(color, low, high), params.antiRinging), vec3f(0)), 1);
}`,
};
