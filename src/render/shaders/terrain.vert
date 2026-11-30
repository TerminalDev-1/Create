attribute vec3 position;
attribute vec2 texcoord;
attribute vec3 normal;
attribute vec3 base;
attribute vec4 light;

uniform mat4 ViewProj;
uniform vec3 Eye;
uniform vec3 Sun;
uniform float Time;

varying vec3 v_world;
varying vec2 v_uv;
varying vec3 v_normal;
varying vec3 v_base;
varying vec4 v_light;

void main() {
    vec3 p = position;
    if (light.z > 0.0) {
        float phase = Time * 1.7 + p.x * 0.71 + p.z * 0.53 + p.y * 0.37;
        p.x += sin(phase) * 0.055 * light.z;
        p.z += cos(phase * 0.83) * 0.045 * light.z;
        p.y += sin(phase * 1.31) * 0.018 * light.z;
    }
    v_world = p;
    v_uv = texcoord;
    v_normal = normal;
    v_base = base;
    v_light = light;
    gl_Position = ViewProj * vec4(p, 1.0);
}
