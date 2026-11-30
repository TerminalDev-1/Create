attribute vec2 position;
varying vec2 v_ndc;

void main() {
    v_ndc = position;
    gl_Position = vec4(position, 1.0, 1.0);
}
