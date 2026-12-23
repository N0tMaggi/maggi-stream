//!HOOK MAIN
//!BIND HOOKED
//!SAVE MS_REDUCED
//!WIDTH HOOKED.w 4 /
//!HEIGHT HOOKED.h 4 /
//!COMPONENTS 1
//!DESC maggi clarity reduce
@COMMON@
// Quarter size brightness: four bilinear reads cover the 4x4 pixels.
vec4 hook() {
    vec3 sum = vec3(0.0);
    for (int i = 0; i < 4; i++)
        sum += HOOKED_tex(HOOKED_pos + vec2(ivec2(i & 1, i >> 1) * 2 - 1) / HOOKED_size).rgb;
    return vec4(luma(sum) * 0.25, 0.0, 0.0, 1.0);
}

//!HOOK MAIN
//!BIND MS_REDUCED
//!SAVE MS_LOCAL_H
//!WIDTH MS_REDUCED.w
//!HEIGHT MS_REDUCED.h
//!COMPONENTS 1
//!DESC maggi clarity blur horizontal
@COMMON@
#define SIGMA (MS_REDUCED_size.y / ms_visible_h * 0.012)
#define TEXEL (vec2(1.0, 0.0) / MS_REDUCED_size)
#define BRIGHTNESS(at) MS_REDUCED_tex(at).r
#define CENTER MS_REDUCED_pos
@BLUR@

//!HOOK MAIN
//!BIND MS_LOCAL_H
//!SAVE MS_LOCAL
//!WIDTH MS_LOCAL_H.w
//!HEIGHT MS_LOCAL_H.h
//!COMPONENTS 1
//!DESC maggi clarity blur vertical
@COMMON@
#define SIGMA (MS_LOCAL_H_size.y / ms_visible_h * 0.012)
#define TEXEL (vec2(0.0, 1.0) / MS_LOCAL_H_size)
#define BRIGHTNESS(at) MS_LOCAL_H_tex(at).r
#define CENTER MS_LOCAL_H_pos
@BLUR@

//!HOOK MAIN
//!BIND HOOKED
//!BIND MS_LOCAL
//!DESC maggi clarity
@COMMON@
// Local contrast in the midtones. Large differences are compressed to avoid halos.
vec4 hook() {
    vec3 color = HOOKED_texOff(vec2(0.0)).rgb;
    float own = luma(color);
    float difference = own - MS_LOCAL_tex(HOOKED_pos).r;
    float compressed = difference / (1.0 + abs(difference) * 9.0);
    float centered = 2.0 * clamp(own, 0.0, 1.0) - 1.0;
    float midtones = 1.0 - centered * centered;
    float gain = 1.0 + 1.6 * ms_clarity * midtones * compressed / max(own, 0.04);
    // Scaling instead of adding keeps the colours saturated.
    return vec4(color * max(gain, 0.0), 1.0);
}
