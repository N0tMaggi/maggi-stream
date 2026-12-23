import { PARAMS_WGSL } from "../params.ts";
import { wgsl, type PassDefinition } from "./types.ts";

/** Binding 0 holds the parameters, 1 the sampler, inputs follow in order. */
export const FIRST_INPUT_BINDING = 2;

const SHARED = wgsl`
${PARAMS_WGSL}

struct Fragment {
  @builtin(position) position: vec4f,
  @location(0) uv: vec2f,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var linearSampler: sampler;

@vertex fn fullscreen(@builtin(vertex_index) index: u32) -> Fragment {
  let corner = vec2f(f32((index << 1u) & 2u), f32(index & 2u));
  return Fragment(vec4f(corner * vec2f(2, -2) + vec2f(-1, 1), 0, 1), corner);
}

fn luma(color: vec3f) -> f32 {
  return dot(color, vec3f(0.2126, 0.7152, 0.0722));
}

fn load(source: texture_2d<f32>, at: vec2i) -> vec3f {
  return textureLoad(source, clamp(at, vec2i(0), vec2i(textureDimensions(source)) - 1), 0).rgb;
}

fn pcg3d(seed: vec3u) -> vec3u {
  var v = seed * 1664525u + 1013904223u;
  v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
  v ^= v >> vec3u(16u);
  v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
  return v;
}

/** Three independent values in 0..1. */
fn random3(cell: vec2i, salt: u32) -> vec3f {
  let seed = vec3u(vec2u(cell), u32(params.frame) * 64u + salt);
  return vec3f(pcg3d(seed) >> vec3u(8u)) / 16777216.0;
}
`;

export function shaderSource(pass: PassDefinition): string {
  const inputs = pass.inputs.map((name, index) =>
    `@group(0) @binding(${FIRST_INPUT_BINDING + index}) var ${name}: texture_2d<f32>;`);
  if (pass.external) inputs.push(`@group(0) @binding(${FIRST_INPUT_BINDING}) var frame: texture_external;`);
  return `${SHARED}\n${inputs.join("\n")}\n${pass.code}`;
}
