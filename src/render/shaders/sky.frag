uniform mat4 InvViewProj;

varying vec2 v_ndc;

void main() {
    vec4 near = InvViewProj * vec4(v_ndc, -1.0, 1.0);
    vec4 far = InvViewProj * vec4(v_ndc, 1.0, 1.0);
    vec3 dir = normalize(far.xyz / far.w - near.xyz / near.w);
    vec3 color = sky_color(dir);

    // Sun disc with a soft rim.
    float toward = dot(dir, Sun);
    color = mix(color, vec3(1.0, 0.97, 0.88), smoothstep(0.9990, 0.9994, toward));

    // Drifting clouds on a high plane.
    if (dir.y > 0.0) {
        float t = (150.0 - Eye.y) / dir.y;
        vec2 p = (Eye.xz + dir.xz * t) * 0.006 + vec2(Time * 0.006, Time * 0.0025);
        float shape = fbm(p);
        float cover = smoothstep(0.48, 0.72, shape);
        float shade = fbm(p + Sun.xz * 0.06);
        vec3 cloud = mix(vec3(1.0, 0.98, 0.95), vec3(0.72, 0.77, 0.84), smoothstep(0.45, 0.75, shade));
        cloud += vec3(1.0, 0.85, 0.6) * pow(max(toward, 0.0), 12.0) * 0.25;
        float fade = smoothstep(0.02, 0.22, dir.y);
        color = mix(color, cloud, cover * fade * 0.92);
    }
    gl_FragColor = vec4(color, 1.0);
}
