//!HOOK MAIN
//!BIND HOOKED
//!DESC maggi deband
@COMMON@
// Compares each pixel with four random points on a growing ring. Where all of
// them are nearly equal the area is a flat gradient and takes their average.
vec4 hook() {
    ivec2 at = ivec2(HOOKED_pos * HOOKED_size);
    vec3 color = HOOKED_texOff(vec2(0.0)).rgb;
    float limit = mix(1.2, 6.0, ms_deband) / 255.0;
    float reach = ms_source_h / 90.0;
    for (int ring = 1; ring <= 4; ring++) {
        vec3 random_values = random3(at, uint(ring));
        float angle = random_values.x * 6.2831853;
        float radius = max(1.0, reach * float(ring) * sqrt(random_values.y));
        vec2 arm = vec2(cos(angle), sin(angle)) * radius;
        vec3 average = vec3(0.0);
        vec3 spread = vec3(0.0);
        for (int i = 0; i < 4; i++) {
            vec2 turned = (i >= 2 ? vec2(-arm.y, arm.x) : arm) * ((i & 1) == 1 ? -1.0 : 1.0);
            vec3 tap = HOOKED_tex(HOOKED_pos + floor(turned + 0.5) / SOURCE_SIZE).rgb;
            average += tap * 0.25;
            spread = max(spread, abs(tap - color));
        }
        float bound = limit / sqrt(float(ring));
        // One decision for all channels keeps the hue stable.
        float widest = max(spread.r, max(spread.g, spread.b));
        color = mix(average, color, smoothstep(0.7 * bound, 1.3 * bound, widest));
    }
    return vec4(color, 1.0);
}
