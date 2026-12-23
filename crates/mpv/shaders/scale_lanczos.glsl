//!HOOK MAIN
//!BIND HOOKED
//!WIDTH OUTPUT.w @SCALE@ *
//!WHEN HOOKED.w OUTPUT.w @SCALE@ * - HOOKED.w OUTPUT.w @SCALE@ * - * 4 >
//!DESC maggi lanczos horizontal
#define AXIS vec2(1.0, 0.0)
#define ALONG x
#define TARGET_SIZE (target_size.x * @SCALE@)
@LANCZOS@
//!HOOK MAIN
//!BIND HOOKED
//!HEIGHT OUTPUT.h @SCALE@ *
//!WHEN HOOKED.h OUTPUT.h @SCALE@ * - HOOKED.h OUTPUT.h @SCALE@ * - * 4 >
//!DESC maggi lanczos vertical
#define AXIS vec2(0.0, 1.0)
#define ALONG y
#define TARGET_SIZE (target_size.y * @SCALE@)
@LANCZOS@
