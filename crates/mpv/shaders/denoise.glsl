//!HOOK MAIN
//!BIND HOOKED
//!DESC maggi denoise
@COMMON@
// Bilateral filter over 5x5 source pixels. Similarity is measured against a
// slightly blurred centre, otherwise single noisy pixels only match themselves.
vec4 hook() {
    vec3 taps[25];
    vec3 smoothed = vec3(0.0);
    for (int i = 0; i < 25; i++) {
        ivec2 offset = ivec2(i % 5, i / 5) - 2;
        taps[i] = HOOKED_tex(HOOKED_pos + vec2(offset) / SOURCE_SIZE).rgb;
        if (max(abs(offset.x), abs(offset.y)) <= 1)
            smoothed += taps[i] * float((2 - abs(offset.x)) * (2 - abs(offset.y))) / 16.0;
    }
    vec3 center = taps[12];
    vec3 guide = mix(center, smoothed, 0.6);
    float range = mix(0.006, 0.09, ms_denoise * ms_denoise);
    float falloff = 0.5 / (range * range);
    vec3 sum = center * 1e-4;
    float total = 1e-4;
    for (int i = 0; i < 25; i++) {
        vec2 offset = vec2(ivec2(i % 5, i / 5) - 2);
        vec3 difference = taps[i] - guide;
        float brightness = luma(difference);
        vec3 tint = difference - brightness;
        // Colour noise is less visible in fine detail, so it may be smoothed further.
        float apart = brightness * brightness + 0.15 * dot(tint, tint);
        float weight = exp(-dot(offset, offset) / 5.0 - apart * falloff);
        sum += taps[i] * weight;
        total += weight;
    }
    return vec4(mix(center, sum / total, min(1.0, ms_denoise * 4.0)), 1.0);
}
