//!HOOK MAIN
//!BIND HOOKED
//!DESC maggi color
@COMMON@
vec3 to_linear(vec3 color) {
    return mix(pow((color + 0.055) / 1.055, vec3(2.4)), color / 12.92,
               vec3(lessThanEqual(color, vec3(0.04045))));
}

vec3 to_display(vec3 color) {
    return mix(1.055 * pow(color, vec3(1.0 / 2.4)) - 0.055, color * 12.92,
               vec3(lessThanEqual(color, vec3(0.0031308))));
}

vec4 hook() {
    vec3 color = clamp(HOOKED_texOff(vec2(0.0)).rgb, 0.0, 1.0);
    if (ms_temperature != 0.0) {
        // White balance in linear light without changing the brightness of white.
        vec3 gains = exp2(vec3(0.55, 0.05, -0.75) * ms_temperature);
        color = to_display(to_linear(color) * gains / luma(gains));
    }
    color = (color - 0.5) * (1.0 + ms_contrast) + 0.5 + ms_brightness;
    color = max(mix(vec3(luma(color)), color, 1.0 + ms_saturation), vec3(0.0));
    color = pow(color, vec3(1.0 / ms_gamma));

    vec2 shape = vec2(target_size.x / target_size.y, 1.0);
    vec2 centered = (HOOKED_pos - 0.5) * shape / length(shape * 0.5);
    color *= 1.0 - ms_vignette * 0.85 * smoothstep(0.35, 1.05, length(centered));
    return vec4(color, 1.0);
}
