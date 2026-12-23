// mpv hands over only the visible part of the film, cut symmetrically at whole
// pixels. SOURCE_SIZE is its size and SOURCE_START its first pixel in the file.
// Unless RTX has enlarged the picture, the texture gives the exact size.
#define FILE_SIZE vec2(ms_source_w, ms_source_h)
#define VISIBLE_SIZE (FILE_SIZE * vec2(ms_visible_w, ms_visible_h))
#define SOURCE_SIZE (distance(HOOKED_size, VISIBLE_SIZE) < 3.0 ? HOOKED_size : VISIBLE_SIZE)
#define SOURCE_START max(floor((FILE_SIZE - SOURCE_SIZE) * 0.5), vec2(0.0))

float luma(vec3 color) { return dot(color, vec3(0.2126, 0.7152, 0.0722)); }

uvec3 pcg3d(uvec3 v) {
    v = v * 1664525u + 1013904223u;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    v ^= v >> 16u;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    return v;
}

// Three independent values in 0..1, new ones every frame.
vec3 random3(ivec2 cell, uint salt) {
    return vec3(pcg3d(uvec3(uvec2(cell), uint(frame) * 64u + salt)) >> 8u) / 16777216.0;
}
