import { wgsl } from "./types.ts";

/**
 * Finds the step that compression left at the nearest line of the 8x8 grid.
 * A step only counts as an artifact when it is small, larger than the texture
 * on both sides and consistent along the line; otherwise it is picture content.
 */
export const BLOCK_STEP_WGSL = wgsl`
struct BlockStep {
  /** Colour difference across the line beyond the natural gradient. */
  excess: vec3f,
  /** 0 for picture content, 1 for a clear block edge. */
  confidence: f32,
  /** Signed distance to the line in pixels, positive after the line. */
  offset: f32,
}

fn blockStep(source: texture_2d<f32>, at: vec2i, axis: vec2i, strength: f32) -> BlockStep {
  let position = dot(at, axis);
  let length = dot(vec2i(textureDimensions(source)), axis);
  let line = ((position + 4) / 8) * 8;
  let offset = f32(position - line) + 0.5;
  if (line == 0 || line >= length) { return BlockStep(vec3f(0), 0, offset); }

  let after = at + axis * (line - position);
  let along = axis.yx;
  var rows: array<vec3f, 3>;
  for (var row = -1; row <= 1; row++) {
    let base = after + along * row;
    rows[row + 1] = 0.5 * (load(source, base) + load(source, base + axis)
      - load(source, base - axis) - load(source, base - 2 * axis));
  }
  let p0 = load(source, after - axis);
  let p1 = load(source, after - 2 * axis);
  let p2 = load(source, after - 3 * axis);
  let p3 = load(source, after - 4 * axis);
  let q0 = load(source, after);
  let q1 = load(source, after + axis);
  let q2 = load(source, after + 2 * axis);
  let q3 = load(source, after + 3 * axis);

  let slope = (p0 - p3 + q3 - q0) / 6.0;
  let excess = (rows[0] + rows[1] + rows[2]) / 3.0 - 2.0 * slope;
  let activity = (abs(luma(p0 - p1)) + abs(luma(p1 - p2)) + abs(luma(p2 - p3))
    + abs(luma(q0 - q1)) + abs(luma(q1 - q2)) + abs(luma(q2 - q3))) / 6.0;

  let size = max(abs(luma(excess)), 0.5 * max(abs(excess.r), abs(excess.b)));
  let limit = mix(8.0, 40.0, strength) / 255.0;
  let small = 1.0 - smoothstep(0.5 * limit, limit, size);
  let contrast = size / (activity + 0.4 / 255.0);
  let needed = mix(2.0, 0.6, strength);
  let isolated = smoothstep(needed * 0.6, needed * 1.4, contrast);
  let steps = vec3f(luma(rows[0]), luma(rows[1]), luma(rows[2]));
  let agreement = abs(steps.x + steps.y + steps.z) / (abs(steps.x) + abs(steps.y) + abs(steps.z) + 1e-4);
  return BlockStep(excess, small * isolated * smoothstep(0.4, 0.9, agreement), offset);
}
`;
