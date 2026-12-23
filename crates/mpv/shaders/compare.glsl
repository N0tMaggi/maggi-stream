//!HOOK MAIN
//!BIND HOOKED
//!BIND MS_ORIGINAL
//!DESC maggi compare
vec4 hook() {
    float apart = (HOOKED_pos.x - ms_split) * target_size.x;
    if (abs(apart) < 1.0) return vec4(1.0);
    return apart < 0.0 ? MS_ORIGINAL_tex(HOOKED_pos) : HOOKED_texOff(vec2(0.0));
}
