// Works on the pixel grid of the file, which may be coarser than the texture
// when RTX Super Resolution has already enlarged it.
vec3 pixel(ivec2 at) { return HOOKED_tex((vec2(at) + 0.5 - SOURCE_START) / SOURCE_SIZE).rgb; }

struct BlockStep {
    vec3 excess;      // colour difference across the line beyond the natural gradient
    float confidence; // 0 for picture content, 1 for a clear block edge
    float offset;     // distance to the line in source pixels, positive after it
};

// Finds the step that compression left at the nearest line of the 8x8 grid. It
// only counts as an artifact when it is small, larger than the texture on both
// sides and consistent along the line; otherwise it is picture content.
BlockStep block_step(ivec2 axis, float strength) {
    vec2 exact = SOURCE_START + HOOKED_pos * SOURCE_SIZE;
    ivec2 at = ivec2(floor(exact));
    int position = at.x * axis.x + at.y * axis.y;
    int first = int(dot(SOURCE_START, vec2(axis)));
    int end = first + int(dot(SOURCE_SIZE, vec2(axis)));
    int line = ((position + 4) / 8) * 8;
    float offset = dot(exact, vec2(axis)) - float(line);
    if (line <= first || line >= end) return BlockStep(vec3(0.0), 0.0, offset);

    ivec2 after = at + axis * (line - position);
    ivec2 along = axis.yx;
    vec3 rows[3];
    for (int row = -1; row <= 1; row++) {
        ivec2 base = after + along * row;
        rows[row + 1] = 0.5 * (pixel(base) + pixel(base + axis)
            - pixel(base - axis) - pixel(base - 2 * axis));
    }
    vec3 p0 = pixel(after - axis);
    vec3 p1 = pixel(after - 2 * axis);
    vec3 p2 = pixel(after - 3 * axis);
    vec3 p3 = pixel(after - 4 * axis);
    vec3 q0 = pixel(after);
    vec3 q1 = pixel(after + axis);
    vec3 q2 = pixel(after + 2 * axis);
    vec3 q3 = pixel(after + 3 * axis);

    vec3 slope = (p0 - p3 + q3 - q0) / 6.0;
    vec3 excess = (rows[0] + rows[1] + rows[2]) / 3.0 - 2.0 * slope;
    float activity = (abs(luma(p0 - p1)) + abs(luma(p1 - p2)) + abs(luma(p2 - p3))
        + abs(luma(q0 - q1)) + abs(luma(q1 - q2)) + abs(luma(q2 - q3))) / 6.0;

    float magnitude = max(abs(luma(excess)), 0.5 * max(abs(excess.r), abs(excess.b)));
    float limit = mix(8.0, 40.0, strength) / 255.0;
    float small = 1.0 - smoothstep(0.5 * limit, limit, magnitude);
    float contrast = magnitude / (activity + 0.4 / 255.0);
    float needed = mix(2.0, 0.6, strength);
    float isolated = smoothstep(needed * 0.6, needed * 1.4, contrast);
    vec3 steps = vec3(luma(rows[0]), luma(rows[1]), luma(rows[2]));
    float agreement = abs(steps.x + steps.y + steps.z)
        / (abs(steps.x) + abs(steps.y) + abs(steps.z) + 1e-4);
    return BlockStep(excess, small * isolated * smoothstep(0.4, 0.9, agreement), offset);
}
