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
        if(eye.w>0.5) screen.x=-screen.x;
        float up = screen.y * cp + sp;
        float ahead = cp - screen.y * sp;
        world = vec3(screen.x * cy + ahead * sy, up, ahead * cy - screen.x * sy);
        gl_Position = vec4(position.xy, 1.0, 1.0);
    } else {
        world = position;
        if (sky > 2.5 && sky < 3.5) {
            vec2 p = position.xz-lake.xy;
            float t = light_cycle.w;
            bool village=position.x>15.0;
            if(village) p=vec2(position.x-45.0,mod(position.z+journey.x-556.0,2280.0)-1140.0);
            float fade = 1.0-smoothstep(0.58,0.87,length(p/(village?vec2(25.,27.):lake.zw)));
            world.y += fade*(0.031*sin(dot(p,vec2(1.7,0.8))-2.3*t)
                +0.015*sin(dot(p,vec2(-1.3,2.7))+2.9*t))*(0.75+0.48*weather.x);
        }
        vec3 rel = world - eye.xyz;
        float side = rel.x * cy - rel.z * sy;
        if(eye.w>0.5) side=-side;
        float ahead = rel.x * sy + rel.z * cy;
        float up = rel.y * cp - ahead * sp;
        float depth = ahead * cp + rel.y * sp;
        // Vulkan uses a zero-to-one depth range.
        gl_Position = vec4(vec2(side, up) * viewport.z / viewport.xy, depth * 1.0002 - 0.16, depth);
    }
}
