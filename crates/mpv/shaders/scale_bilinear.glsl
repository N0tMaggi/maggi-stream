//!HOOK MAIN
//!BIND HOOKED
//!WIDTH OUTPUT.w ms_scale *
//!HEIGHT OUTPUT.h ms_scale *
//!WHEN OUTPUT.w ms_scale * HOOKED.w 2 + >
//!DESC maggi bilinear
vec4 hook() { return HOOKED_tex(HOOKED_pos); }
