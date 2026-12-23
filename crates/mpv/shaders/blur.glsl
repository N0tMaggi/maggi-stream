// One axis of a gaussian blur. Two neighbours per read: the sampler weights
// them by its position between them.
vec4 hook() {
    float sigma = max(0.3, SIGMA);
    float falloff = 0.5 / (sigma * sigma);
    int radius = int(ceil(sigma * 2.5));
    float sum = BRIGHTNESS(CENTER);
    float total = 1.0;
    for (int i = 1; i <= radius; i += 2) {
        float near_weight = exp(-float(i * i) * falloff);
        float far_weight = exp(-float((i + 1) * (i + 1)) * falloff);
        float weight = near_weight + far_weight;
        vec2 offset = TEXEL * (float(i) + far_weight / max(weight, 1e-9));
        sum += (BRIGHTNESS(CENTER + offset) + BRIGHTNESS(CENTER - offset)) * weight;
        total += 2.0 * weight;
    }
    return vec4(sum / total, 0.0, 0.0, 1.0);
}
