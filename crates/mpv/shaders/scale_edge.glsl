//!HOOK MAIN
//!BIND HOOKED
//!WIDTH OUTPUT.w ms_scale *
//!HEIGHT OUTPUT.h ms_scale *
//!WHEN OUTPUT.w ms_scale * HOOKED.w 2 + >
//!DESC maggi edge adaptive
@COMMON@
// Estimates the local edge from the four surrounding pixels and turns and
// stretches a 12 tap kernel along it.

// Close to Lanczos 2, but only needs the squared distance.
float kernel(float distance2) {
    float window = max(0.0, 1.0 - 0.25 * distance2);
    float window2 = window * window;
    return (1.0 - distance2) * window2 * window2;
}

// Gradient in xy, how clearly it is an edge in z.
vec3 gradient(float left, float right, float up, float down, float center) {
    vec2 slope = vec2(right - left, down - up);
    vec2 peak = vec2(max(abs(right - center), abs(center - left)),
                     max(abs(down - center), abs(center - up)));
    vec2 edge = clamp(abs(slope) / max(peak, vec2(1e-4)), 0.0, 1.0);
    return vec3(slope, 0.5 * dot(edge, edge));
}

vec4 hook() {
    vec2 position = HOOKED_pos * HOOKED_size - 0.5;
    vec2 base = floor(position);
    vec2 part = position - base;
    vec3 colors[16];
    float lumas[16];
    for (int i = 0; i < 16; i++) {
        vec2 cell = base + vec2(ivec2(i % 4, i / 4) - 1);
        colors[i] = HOOKED_tex((cell + 0.5) / HOOKED_size).rgb;
        lumas[i] = luma(colors[i]);
    }

    vec3 edge = vec3(0.0);
    for (int i = 0; i < 4; i++) {
        ivec2 corner = ivec2(i & 1, i >> 1);
        int index = (corner.y + 1) * 4 + corner.x + 1;
        vec2 weight = mix(1.0 - part, part, vec2(corner));
        edge += weight.x * weight.y * gradient(
            lumas[index - 1], lumas[index + 1], lumas[index - 4], lumas[index + 4], lumas[index]);
    }
    float steepness = length(edge.xy);
    vec2 across = steepness > 1.0 / 512.0 ? edge.xy / steepness : vec2(1.0, 0.0);
    float strength = edge.z * edge.z * smoothstep(1.0 / 512.0, 1.0 / 32.0, steepness);
    vec2 squeeze = vec2(mix(1.0, 1.12, strength), mix(1.0, 0.62, strength));

    vec3 sum = vec3(0.0);
    float total = 0.0;
    for (int i = 0; i < 16; i++) {
        ivec2 cell = ivec2(i % 4, i / 4);
        if ((cell.x == 0 || cell.x == 3) && (cell.y == 0 || cell.y == 3)) continue;
        vec2 offset = vec2(cell - 1) - part;
        vec2 turned = vec2(dot(offset, across), dot(offset, vec2(-across.y, across.x))) * squeeze;
        float weight = kernel(dot(turned, turned));
        sum += colors[i] * weight;
        total += weight;
    }
    vec3 color = sum / total;
    vec3 low = min(min(colors[5], colors[6]), min(colors[9], colors[10]));
    vec3 high = max(max(colors[5], colors[6]), max(colors[9], colors[10]));
    return vec4(max(mix(color, clamp(color, low, high), ms_antiring), vec3(0.0)), 1.0);
}
