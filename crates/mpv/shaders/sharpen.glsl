//!HOOK MAIN
//!BIND HOOKED
//!SAVE MS_SOFT_H
//!COMPONENTS 1
//!DESC maggi sharpen blur horizontal
@COMMON@
#define SIGMA (ms_radius * HOOKED_size.y / target_size.y)
#define TEXEL (vec2(1.0, 0.0) / HOOKED_size)
#define BRIGHTNESS(at) luma(HOOKED_tex(at).rgb)
#define CENTER HOOKED_pos
@BLUR@

//!HOOK MAIN
//!BIND MS_SOFT_H
//!SAVE MS_SOFT
//!COMPONENTS 1
//!DESC maggi sharpen blur vertical
@COMMON@
#define SIGMA (ms_radius * MS_SOFT_H_size.y / target_size.y)
#define TEXEL (vec2(0.0, 1.0) / MS_SOFT_H_size)
#define BRIGHTNESS(at) MS_SOFT_H_tex(at).r
#define CENTER MS_SOFT_H_pos
@BLUR@

//!HOOK MAIN
//!BIND HOOKED
//!BIND MS_SOFT
//!BIND MS_BLOCKS
//!DESC maggi sharpen
@COMMON@
// Unsharp mask on the brightness. The result may leave the local value range
// only a little, which gives crisp edges without bright outlines.
vec4 hook() {
    vec3 color = HOOKED_texOff(vec2(0.0)).rgb;
    float own = luma(color);
    float low = own;
    float high = own;
    for (int i = 0; i < 9; i++) {
        if (i == 4) continue;
        float neighbour = luma(HOOKED_texOff(vec2(ivec2(i % 3, i / 3) - 1)).rgb);
        low = min(low, neighbour);
        high = max(high, neighbour);
    }
    float detail = own - MS_SOFT_tex(HOOKED_pos).r;
    // Tiny differences are noise or compression residue rather than detail.
    float relevant = smoothstep(0.3 / 255.0, 2.5 / 255.0, abs(detail));
    float amount = 3.5 * ms_sharpen * relevant * (1.0 - MS_BLOCKS_tex(HOOKED_pos).r);
    float margin = 0.015 + 0.05 * ms_sharpen * (1.0 - 0.7 * ms_antiring);
    float wanted = clamp(own + detail * amount, max(0.0, low - margin), high + margin);
    return vec4(max(color + wanted - own, vec3(0.0)), 1.0);
}
