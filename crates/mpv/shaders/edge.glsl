// Unit vector across the edge in xy, coherence in z.
vec3 edge_at(vec2 position) {
    vec2 doubled = MS_FIELD_tex(position).xy;
    float coherence = min(1.0, length(doubled));
    if (coherence < 0.02) return vec3(1.0, 0.0, 0.0);
    float angle = 0.5 * atan(doubled.y, doubled.x);
    return vec3(cos(angle), sin(angle), coherence);
}
