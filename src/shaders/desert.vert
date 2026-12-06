layout(location = 0) in vec3 position;
layout(location = 1) in vec3 vertex_normal;
layout(location = 2) in vec4 vertex_color;

layout(location = 0) out vec3 world;
layout(location = 1) out vec3 normal;
layout(location = 2) out vec3 pigment;
layout(location = 3) flat out float sky;

void main() {
    float sy = angles.x, cy = angles.y, sp = angles.z, cp = angles.w;
    sky = vertex_color.w;
    normal = vertex_normal;
    pigment = vertex_color.rgb;
    if (sky > 0.5 && sky < 1.5) {
        vec2 screen = position.xy * viewport.xy / viewport.z;
        float up = screen.y * cp + sp;
        float ahead = cp - screen.y * sp;
        world = vec3(screen.x * cy + ahead * sy, up, ahead * cy - screen.x * sy);
        gl_Position = vec4(position.xy, 1.0, 1.0);
    } else {
        world = position;
        vec3 rel = world - eye.xyz;
        float side = rel.x * cy - rel.z * sy;
        float ahead = rel.x * sy + rel.z * cy;
        float up = rel.y * cp - ahead * sp;
        float depth = ahead * cp + rel.y * sp;
        // Vulkan uses a zero-to-one depth range.
        gl_Position = vec4(vec2(side, up) * viewport.z / viewport.xy, depth * 1.0002 - 0.16, depth);
    }
}
