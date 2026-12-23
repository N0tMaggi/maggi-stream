import { wgsl } from "./types.ts";

export const COLOR_WGSL = wgsl`
fn toLinear(color: vec3f) -> vec3f {
  return select(pow((color + 0.055) / 1.055, vec3f(2.4)), color / 12.92, color <= vec3f(0.04045));
}

fn toDisplay(color: vec3f) -> vec3f {
  return select(1.055 * pow(color, vec3f(1.0 / 2.4)) - 0.055, color * 12.92, color <= vec3f(0.0031308));
}

/** White balance in linear light without changing the brightness of white. */
fn balance(color: vec3f) -> vec3f {
  let gains = exp2(vec3f(0.55, 0.05, -0.75) * params.temperature);
  return toDisplay(toLinear(color) * gains / luma(gains));
}

fn grade(input: vec3f) -> vec3f {
  var color = clamp(input, vec3f(0), vec3f(1));
  if (params.temperature != 0.0) { color = balance(color); }
  color = (color - 0.5) * params.contrast + 0.5 + params.brightness;
  color = max(mix(vec3f(luma(color)), color, params.saturation), vec3f(0));
  if (params.inverseGamma != 1.0) { color = pow(color, vec3f(params.inverseGamma)); }
  return color;
}

fn vignette(uv: vec2f) -> f32 {
  let aspect = params.displayWidth / params.displayHeight;
  let centered = (uv - 0.5) * vec2f(aspect, 1) / length(vec2f(aspect, 1) * 0.5);
  let edge = smoothstep(0.35, 1.05, length(centered));
  return 1.0 - params.vignette * 0.85 * edge;
}
`;
