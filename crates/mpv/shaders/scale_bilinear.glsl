//!HOOK MAIN
//!BIND HOOKED
//!WIDTH OUTPUT.w @SCALE@ *
//!HEIGHT OUTPUT.h @SCALE@ *
//!WHEN OUTPUT.w @SCALE@ * HOOKED.w 2 + >
//!DESC maggi bilinear
vec4 hook() { return HOOKED_tex(HOOKED_pos); }
