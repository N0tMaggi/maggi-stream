//!HOOK MAIN
//!BIND HOOKED
//!SAVE MS_BLOCKS
//!COMPONENTS 1
//!DESC maggi find blocks
@COMMON@
@BLOCK_STEP@
// Marks remaining block edges so that sharpening can leave them alone.
float mask(BlockStep found) {
    return found.confidence * (1.0 - smoothstep(1.0, 4.0, abs(found.offset)));
}

vec4 hook() {
    float blocks = max(mask(block_step(ivec2(1, 0), 0.5)), mask(block_step(ivec2(0, 1), 0.5)));
    return vec4(blocks, 0.0, 0.0, 1.0);
}
