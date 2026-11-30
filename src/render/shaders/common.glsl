// Shared by the sky and terrain fragment shaders so fog always matches the sky.
uniform vec3 Eye;
uniform vec3 Sun;
uniform float Time;

vec3 sky_color(vec3 dir) {
    vec3 zenith = vec3(0.20, 0.42, 0.80);
    vec3 horizon = vec3(0.72, 0.84, 0.93);
    vec3 below = vec3(0.56, 0.64, 0.68);
    float h = dir.y;
    vec3 color = h > 0.0
        ? mix(horizon, zenith, pow(clamp(h, 0.0, 1.0), 0.6))
        : mix(horizon, below, clamp(-h * 3.0, 0.0, 1.0));
    float toward = max(dot(dir, Sun), 0.0);
    color += vec3(1.0, 0.82, 0.58) * (pow(toward, 6.0) * 0.22 + pow(toward, 48.0) * 0.3);
    return color;
}

float hash12(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

float value_noise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 s = f * f * (3.0 - 2.0 * f);
    float a = hash12(i);
    float b = hash12(i + vec2(1.0, 0.0));
    float c = hash12(i + vec2(0.0, 1.0));
    float d = hash12(i + vec2(1.0, 1.0));
    return mix(mix(a, b, s.x), mix(c, d, s.x), s.y);
}

float fbm(vec2 p) {
    float sum = 0.0;
    float amp = 0.5;
    for (int i = 0; i < 5; i++) {
        sum += value_noise(p) * amp;
        p = p * 2.03 + vec2(17.1, 9.4);
        amp *= 0.5;
    }
    return sum;
}

// Filmic curve (Narkowicz ACES fit), linear in, display out.
vec3 tonemap(vec3 c) {
    c *= 0.58;
    c = clamp((c * (2.51 * c + 0.03)) / (c * (2.43 * c + 0.59) + 0.14), 0.0, 1.0);
    return pow(c, vec3(1.0 / 2.2));
}
