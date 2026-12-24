//!HOOK MAIN
//!BIND HOOKED
//!SAVE MS_TENSOR
//!WHEN OUTPUT.w ms_scale * HOOKED.w 2 + >
//!DESC maggi edge tensor
@COMMON@
// The strongest upscaler. It contains no neural network and no trained weights:
//   1. a smoothed structure tensor finds the direction and clarity of edges,
//   2. a 6x6 kernel is steered along them,
//   3. back-projection compares the result with the source and adds what was lost,
//   4. edges are made steeper without leaving the local value range.
// Every pass still sees the small picture as HOOKED, only the last one replaces it.
float at(float x, float y) { return luma(HOOKED_texOff(vec2(x, y)).rgb); }

vec4 hook() {
    float nw = at(-1.0, -1.0), n = at(0.0, -1.0), ne = at(1.0, -1.0);
    float w = at(-1.0, 0.0), e = at(1.0, 0.0);
    float sw = at(-1.0, 1.0), s = at(0.0, 1.0), se = at(1.0, 1.0);
    vec2 slope = vec2(3.0 * (ne - nw + se - sw) + 10.0 * (e - w),
                      3.0 * (sw - nw + se - ne) + 10.0 * (s - n)) / 32.0;
    return vec4(slope * slope, slope.x * slope.y, 1.0);
}

//!HOOK MAIN
//!BIND HOOKED
//!BIND MS_TENSOR
//!SAVE MS_FIELD
//!WHEN OUTPUT.w ms_scale * HOOKED.w 2 + >
//!DESC maggi edge field
@COMMON@
// xy: doubled angle of the gradient scaled by coherence, so it can be interpolated.
vec4 hook() {
    vec3 sum = vec3(0.0);
    for (int y = -2; y <= 2; y++)
        for (int x = -2; x <= 2; x++)
            sum += MS_TENSOR_texOff(vec2(x, y)).xyz * exp(-float(x * x + y * y) / 3.0);
    float energy = sum.x + sum.y;
    float visible = smoothstep(1.0, 4.0, sqrt(energy) * 255.0);
    return vec4(vec2(sum.x - sum.y, 2.0 * sum.z) / max(energy, 1e-7) * visible, 0.0, 1.0);
}

//!HOOK MAIN
//!BIND HOOKED
//!BIND MS_FIELD
//!SAVE MS_ENLARGED
//!WIDTH OUTPUT.w ms_scale *
//!HEIGHT OUTPUT.h ms_scale *
//!WHEN OUTPUT.w ms_scale * HOOKED.w 2 + >
//!DESC maggi edge upscale
@COMMON@
@EDGE@
float kernel(float distance2) {
    float window = max(0.0, 1.0 - 0.25 * distance2);
    float window2 = window * window;
    return (1.0 - distance2) * window2 * window2;
}

vec4 hook() {
    vec2 position = HOOKED_pos * HOOKED_size - 0.5;
    vec2 base = floor(position);
    vec2 part = position - base;
    vec3 edge = edge_at(HOOKED_pos);
    float strength = edge.z * edge.z;
    vec2 squeeze = vec2(mix(1.0, 1.2, strength), mix(1.0, 0.5, strength));
    vec3 sum = vec3(0.0);
    float total = 0.0;
    for (int y = -2; y <= 3; y++) {
        for (int x = -2; x <= 3; x++) {
            vec2 offset = vec2(x, y) - part;
            vec2 turned = vec2(dot(offset, edge.xy), dot(offset, vec2(-edge.y, edge.x))) * squeeze;
            float distance2 = dot(turned, turned);
            if (distance2 >= 4.0) continue;
            float weight = kernel(distance2);
            sum += HOOKED_tex((base + vec2(x, y) + 0.5) / HOOKED_size).rgb * weight;
            total += weight;
        }
    }
    return vec4(sum / total, 1.0);
}

//!HOOK MAIN
//!BIND HOOKED
//!BIND MS_ENLARGED
//!SAVE MS_RESIDUAL
//!WHEN OUTPUT.w ms_scale * HOOKED.w 2 + >
//!DESC maggi edge residual
@COMMON@
vec4 hook() {
    ivec2 count = clamp(ivec2(ceil(MS_ENLARGED_size / HOOKED_size * 0.5)), ivec2(1), ivec2(4));
    vec3 sum = vec3(0.0);
    for (int y = 0; y < count.y; y++) {
        for (int x = 0; x < count.x; x++) {
            vec2 part = (vec2(x, y) + 0.5) / vec2(count) - 0.5;
            sum += MS_ENLARGED_tex(HOOKED_pos + part / HOOKED_size).rgb;
        }
    }
    return vec4(HOOKED_texOff(vec2(0.0)).rgb - sum / float(count.x * count.y), 1.0);
}

//!HOOK MAIN
//!BIND HOOKED
//!BIND MS_ENLARGED
//!BIND MS_RESIDUAL
//!SAVE MS_REFINED
//!WIDTH OUTPUT.w ms_scale *
//!HEIGHT OUTPUT.h ms_scale *
//!WHEN OUTPUT.w ms_scale * HOOKED.w 2 + >
//!DESC maggi edge refine
@COMMON@
vec4 hook() {
    vec3 color = MS_ENLARGED_tex(HOOKED_pos).rgb + MS_RESIDUAL_tex(HOOKED_pos).rgb;
    vec2 base = floor(HOOKED_pos * HOOKED_size - 0.5) + 0.5;
    vec3 a = HOOKED_tex(base / HOOKED_size).rgb;
    vec3 b = HOOKED_tex((base + vec2(1.0, 0.0)) / HOOKED_size).rgb;
    vec3 c = HOOKED_tex((base + vec2(0.0, 1.0)) / HOOKED_size).rgb;
    vec3 d = HOOKED_tex((base + vec2(1.0, 1.0)) / HOOKED_size).rgb;
    vec3 limited = clamp(color, min(min(a, b), min(c, d)), max(max(a, b), max(c, d)));
    return vec4(max(mix(color, limited, ms_antiring), vec3(0.0)), 1.0);
}

//!HOOK MAIN
//!BIND HOOKED
//!BIND MS_FIELD
//!BIND MS_REFINED
//!WIDTH OUTPUT.w ms_scale *
//!HEIGHT OUTPUT.h ms_scale *
//!WHEN OUTPUT.w ms_scale * HOOKED.w 2 + >
//!DESC maggi edge crispen
@COMMON@
@EDGE@
vec4 hook() {
    vec3 color = MS_REFINED_tex(HOOKED_pos).rgb;
    vec3 edge = edge_at(HOOKED_pos);
    vec2 reach = edge.xy * 0.75 / SOURCE_SIZE;
    float before = luma(MS_REFINED_tex(HOOKED_pos - reach).rgb);
    float after = luma(MS_REFINED_tex(HOOKED_pos + reach).rgb);
    float low = min(before, after);
    float span = max(before, after) - low;
    // Thin lines are brighter or darker than both sides and must not be flattened.
    float place = (luma(color) - low) / max(span, 1e-4);
    if (place <= 0.0 || place >= 1.0) return vec4(color, 1.0);
    float steeper = smoothstep(0.0, 1.0, smoothstep(0.0, 1.0, place));
    float amount = edge.z * smoothstep(2.0 / 255.0, 12.0 / 255.0, span);
    return vec4(max(color + (steeper - place) * span * amount, vec3(0.0)), 1.0);
}
