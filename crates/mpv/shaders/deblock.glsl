//!HOOK MAIN
//!BIND HOOKED
//!DESC maggi deblock horizontal
@COMMON@
@BLOCK_STEP@
// Turns the step into a ramp over the eight pixels around it. The correction is
// added on top, so texture inside the blocks survives.
vec4 hook() {
    BlockStep found = block_step(ivec2(1, 0), ms_deblock);
    float ramp = sign(found.offset) * max(0.5 - abs(found.offset) / 8.0, 0.0);
    float amount = found.confidence * min(1.0, ms_deblock * 2.0);
    return vec4(HOOKED_texOff(vec2(0.0)).rgb - found.excess * ramp * amount, 1.0);
}
//!HOOK MAIN
//!BIND HOOKED
//!DESC maggi deblock vertical
@COMMON@
@BLOCK_STEP@
// Turns the step into a ramp over the eight pixels around it. The correction is
// added on top, so texture inside the blocks survives.
vec4 hook() {
    BlockStep found = block_step(ivec2(0, 1), ms_deblock);
    float ramp = sign(found.offset) * max(0.5 - abs(found.offset) / 8.0, 0.0);
    float amount = found.confidence * min(1.0, ms_deblock * 2.0);
    return vec4(HOOKED_texOff(vec2(0.0)).rgb - found.excess * ramp * amount, 1.0);
}
