//!HOOK MAIN
//!BIND HOOKED
//!DESC maggi grain
@COMMON@
// Two rotated layers of interpolated noise. The rotation hides the lattice and
// a new seed per frame means that the pattern never repeats.
vec3 bell_curve(ivec2 cell, uint salt) {
    return (random3(cell, salt) + random3(cell, salt + 1u) - 1.0) * 2.449;
}

vec3 grain_layer(vec2 position, uint salt) {
    ivec2 cell = ivec2(floor(position));
    vec2 part = smoothstep(vec2(0.0), vec2(1.0), fract(position));
    vec3 sum = vec3(0.0);
    float power = 0.0;
    for (int i = 0; i < 4; i++) {
        ivec2 corner = ivec2(i & 1, i >> 1);
        vec2 weights = mix(1.0 - part, part, vec2(corner));
        float weight = weights.x * weights.y;
        sum += bell_curve(cell + corner, salt) * weight;
        power += weight * weight;
    }
    // Constant strength no matter where the pixel falls between lattice points.
    return sum / sqrt(power);
}

vec4 hook() {
    vec3 color = HOOKED_texOff(vec2(0.0)).rgb;
    float brightness = luma(color);
    vec2 position = HOOKED_pos * target_size / ms_grain_size;
    vec3 shift = random3(ivec2(17, 91), 40u) * 97.0;
    vec3 noise = 0.8 * grain_layer(mat2(0.829, 0.559, -0.559, 0.829) * position + shift.xy, 10u)
        + 0.6 * grain_layer(mat2(0.485, -0.875, 0.875, 0.485) * position * 1.37 + shift.yz, 20u);
    vec3 colored = mix(vec3(noise.g), noise, ms_grain_color);
    float dark = 1.0 - clamp(brightness, 0.0, 1.0);
    float response = mix(1.0, 1.4 * dark * dark * dark, ms_grain_shadows);
    // Black can only get brighter, so grain fades out there instead of lifting it.
    float floor_fade = smoothstep(0.0, 0.06, brightness) * 0.85 + 0.15;
    return vec4(color + colored * response * floor_fade * ms_grain * 0.11, 1.0);
}
