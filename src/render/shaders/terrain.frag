uniform sampler2D Atlas;

varying vec3 v_world;
varying vec2 v_uv;
varying vec3 v_normal;
varying vec3 v_base;
varying vec4 v_light;

void main() {
    float dist = distance(v_world, Eye);
    vec3 albedo = texture2D(Atlas, v_uv).rgb;
    // Far away, settle texels toward the tile's average to stop shimmering.
    albedo = mix(albedo, v_base, smoothstep(12.0, 52.0, dist) * 0.85);
    albedo = pow(albedo, vec3(2.2)) * v_light.w;

    vec3 n = normalize(v_normal);
    float ao = v_light.x;
    float sun = v_light.y;
    float facing = max(dot(n, Sun), 0.0);

    vec3 sun_light = vec3(1.0, 0.9, 0.74) * 3.1;
    vec3 sky_light = vec3(0.46, 0.6, 0.86) * 1.05;
    vec3 bounce = vec3(0.5, 0.42, 0.3) * 0.42;
    vec3 ambient = mix(bounce, sky_light, n.y * 0.5 + 0.5) * ao;
    vec3 lit = albedo * (sun_light * facing * sun * mix(0.55, 1.0, ao) + ambient);

    vec3 color = tonemap(lit);
    vec3 view = normalize(v_world - Eye);
    float fog = 1.0 - exp(-pow(dist * 0.0125, 2.0));
    gl_FragColor = vec4(mix(color, sky_color(view), clamp(fog, 0.0, 0.94)), 1.0);
}
