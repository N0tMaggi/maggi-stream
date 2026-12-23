import { wgsl, type PassDefinition } from "./types.ts";

/*
 * The heaviest upscaler. It contains no neural network and no trained weights:
 *   1. a smoothed structure tensor finds the direction and clarity of edges,
 *   2. a 6x6 kernel is steered along them,
 *   3. back-projection compares the result with the source and adds what was lost,
 *   4. edges are made steeper without leaving the local value range.
 */

export const edgeTensor: PassDefinition = {
  inputs: ["image"],
  code: wgsl`
fn at(position: vec2i) -> f32 { return luma(load(image, position)); }

@fragment fn main(in: Fragment) -> @location(0) vec4f {
  let p = vec2i(in.position.xy);
  let nw = at(p + vec2i(-1, -1)); let n = at(p + vec2i(0, -1)); let ne = at(p + vec2i(1, -1));
  let w = at(p + vec2i(-1, 0)); let e = at(p + vec2i(1, 0));
  let sw = at(p + vec2i(-1, 1)); let s = at(p + vec2i(0, 1)); let se = at(p + vec2i(1, 1));
  let slope = vec2f(
    3.0 * (ne - nw + se - sw) + 10.0 * (e - w),
    3.0 * (sw - nw + se - ne) + 10.0 * (s - n)) / 32.0;
  return vec4f(slope * slope, slope.x * slope.y, 1);
}`,
};

/** xy: doubled angle of the gradient scaled by coherence, so it can be interpolated. */
export const edgeField: PassDefinition = {
  inputs: ["tensor"],
  code: wgsl`
@fragment fn main(in: Fragment) -> @location(0) vec4f {
  let at = vec2i(in.position.xy);
  var sum = vec3f(0);
  for (var y = -2; y <= 2; y++) {
    for (var x = -2; x <= 2; x++) {
      sum += load(tensor, at + vec2i(x, y)) * exp(-f32(x * x + y * y) / 3.0);
    }
  }
  let energy = sum.x + sum.y;
  let visible = smoothstep(1.0, 4.0, sqrt(energy) * 255.0);
  return vec4f(vec2f(sum.x - sum.y, 2.0 * sum.z) / max(energy, 1e-7) * visible, 0, 1);
}`,
};

const FIELD_WGSL = wgsl`
/** Unit vector across the edge in xy, coherence in z. */
fn edgeAt(uv: vec2f) -> vec3f {
  let doubled = textureSampleLevel(field, linearSampler, uv, 0).xy;
  let coherence = min(1.0, length(doubled));
  if (coherence < 0.02) { return vec3f(1, 0, 0); }
  let angle = 0.5 * atan2(doubled.y, doubled.x);
  return vec3f(cos(angle), sin(angle), coherence);
}
`;

export const edgeUpscale: PassDefinition = {
  inputs: ["image", "field"],
  code: wgsl`
${FIELD_WGSL}
fn kernel(distance2: f32) -> f32 {
  let window = max(0.0, 1.0 - 0.25 * distance2);
  let window2 = window * window;
  return (1.0 - distance2) * window2 * window2;
}

@fragment fn main(in: Fragment) -> @location(0) vec4f {
  let position = in.uv * vec2f(textureDimensions(image)) - 0.5;
  let base = vec2i(floor(position));
  let part = fract(position);
  let edge = edgeAt(in.uv);
  let strength = edge.z * edge.z;
  let squeeze = vec2f(mix(1.0, 1.2, strength), mix(1.0, 0.5, strength));
  var sum = vec3f(0);
  var total = 0.0;
  for (var y = -2; y <= 3; y++) {
    for (var x = -2; x <= 3; x++) {
      let offset = vec2f(f32(x), f32(y)) - part;
      let turned = vec2f(dot(offset, edge.xy), dot(offset, vec2f(-edge.y, edge.x))) * squeeze;
      let distance2 = dot(turned, turned);
      if (distance2 >= 4.0) { continue; }
      let weight = kernel(distance2);
      sum += load(image, base + vec2i(x, y)) * weight;
      total += weight;
    }
  }
  return vec4f(sum / total, 1);
}`,
};

export const edgeResidual: PassDefinition = {
  inputs: ["image", "upscaled"],
  code: wgsl`
@fragment fn main(in: Fragment) -> @location(0) vec4f {
  let sourceSize = vec2f(textureDimensions(image));
  let ratio = vec2f(textureDimensions(upscaled)) / sourceSize;
  let count = clamp(vec2i(ceil(ratio * 0.5)), vec2i(1), vec2i(4));
  var sum = vec3f(0);
  for (var y = 0; y < count.y; y++) {
    for (var x = 0; x < count.x; x++) {
      let part = (vec2f(vec2i(x, y)) + 0.5) / vec2f(count) - 0.5;
      sum += textureSampleLevel(upscaled, linearSampler, in.uv + part / sourceSize, 0).rgb;
    }
  }
  return vec4f(load(image, vec2i(in.position.xy)) - sum / f32(count.x * count.y), 1);
}`,
};

export const edgeRefine: PassDefinition = {
  inputs: ["upscaled", "residual", "image"],
  code: wgsl`
@fragment fn main(in: Fragment) -> @location(0) vec4f {
  // Less than the full difference, because its coarse pixels would show as ripples.
  let missing = 0.6 * textureSampleLevel(residual, linearSampler, in.uv, 0).rgb;
  let color = load(upscaled, vec2i(in.position.xy)) + missing;
  let base = vec2i(floor(in.uv * vec2f(textureDimensions(image)) - 0.5));
  let a = load(image, base);
  let b = load(image, base + vec2i(1, 0));
  let c = load(image, base + vec2i(0, 1));
  let d = load(image, base + vec2i(1, 1));
  let limited = clamp(color, min(min(a, b), min(c, d)), max(max(a, b), max(c, d)));
  return vec4f(max(mix(color, limited, params.antiRinging), vec3f(0)), 1);
}`,
};

export const edgeCrispen: PassDefinition = {
  inputs: ["image", "field"],
  code: wgsl`
${FIELD_WGSL}
fn brightness(uv: vec2f) -> f32 {
  return luma(textureSampleLevel(image, linearSampler, uv, 0).rgb);
}

@fragment fn main(in: Fragment) -> @location(0) vec4f {
  let color = load(image, vec2i(in.position.xy));
  let edge = edgeAt(in.uv);
  let sourceSize = vec2f(params.sourceWidth, params.sourceHeight);
  let reach = edge.xy * 0.75 / sourceSize;
  let before = brightness(in.uv - reach);
  let after = brightness(in.uv + reach);
  let low = min(before, after);
  let span = max(before, after) - low;
  let own = luma(color);
  // Thin lines are brighter or darker than both sides and must not be flattened.
  let place = (own - low) / max(span, 1e-4);
  if (place <= 0.0 || place >= 1.0) { return vec4f(color, 1); }
  let steeper = smoothstep(0.0, 1.0, smoothstep(0.0, 1.0, place));
  // A soft edge keeps rising further out. Steepening it would draw extra contours.
  let wider = abs(brightness(in.uv + 2.2 * reach) - brightness(in.uv - 2.2 * reach));
  let hard = smoothstep(0.55, 0.9, span / max(wider, 1e-4));
  let amount = edge.z * hard * smoothstep(2.0 / 255.0, 12.0 / 255.0, span);
  return vec4f(max(color + (steeper - place) * span * amount, vec3f(0)), 1);
}`,
};
