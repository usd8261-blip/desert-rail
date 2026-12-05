#version 120
uniform vec3 eye;
uniform vec4 angles;
uniform vec4 viewport;
uniform int sky;
varying vec3 world;
varying vec3 normal;
varying vec3 pigment;

void main() {
    float sy = angles.x, cy = angles.y, sp = angles.z, cp = angles.w;
    if (sky == 1) {
        vec2 screen = gl_Vertex.xy * viewport.xy / viewport.z;
        float up = screen.y * cp + sp;
        float ahead = cp - screen.y * sp;
        world = vec3(screen.x * cy + ahead * sy, up, ahead * cy - screen.x * sy);
        gl_Position = vec4(gl_Vertex.xy, 0.999, 1.0);
    } else {
        world = gl_Vertex.xyz;
        normal = gl_Normal;
        pigment = gl_Color.rgb;
        vec3 rel = world - eye;
        float side = rel.x * cy - rel.z * sy;
        float ahead = rel.x * sy + rel.z * cy;
        float up = rel.y * cp - ahead * sp;
        float depth = ahead * cp + rel.y * sp;
        gl_Position = vec4(vec2(side, up) * viewport.z / viewport.xy, depth * 1.0004 - 0.32, depth);
    }
}
