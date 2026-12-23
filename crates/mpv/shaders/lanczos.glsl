const float PI = 3.14159265;

float kernel(float x) {
    float apart = abs(x);
    if (apart < 1e-4) return 1.0;
    if (apart >= 3.0) return 0.0;
    float angle = PI * apart;
    return 3.0 * sin(angle) * sin(angle / 3.0) / (angle * angle);
}

// One axis of a separable resize. When shrinking, the kernel widens with the
// ratio so that every pixel contributes and nothing aliases.
vec4 hook() {
    float size = HOOKED_size.ALONG;
    float ratio = size / TARGET_SIZE;
    float center = HOOKED_pos.ALONG * size - 0.5;
    float stretch = clamp(ratio, 1.0, 16.0);
    float support = 3.0 * stretch;
    vec3 sum = vec3(0.0);
    float total = 0.0;
    for (int i = int(ceil(center - support)); i <= int(floor(center + support)); i++) {
        float apart = float(i) - center;
        float weight = kernel(apart / stretch);
        sum += HOOKED_tex(HOOKED_pos + AXIS * (apart / size)).rgb * weight;
        total += weight;
    }
    vec3 color = sum / total;
    if (ratio >= 1.0) return vec4(max(color, vec3(0.0)), 1.0);

    float nearest = floor(center) - center;
    vec3 a = HOOKED_tex(HOOKED_pos + AXIS * (nearest / size)).rgb;
    vec3 b = HOOKED_tex(HOOKED_pos + AXIS * ((nearest + 1.0) / size)).rgb;
    vec3 limited = clamp(color, min(a, b), max(a, b));
    return vec4(max(mix(color, limited, ms_antiring), vec3(0.0)), 1.0);
}
