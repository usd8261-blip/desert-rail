#version 450
layout(std140, set = 0, binding = 0) uniform Frame {
    vec4 eye;
    vec4 angles;
    vec4 viewport;
    vec4 train;
    vec4 spotlight;
    vec4 station_light;
    vec4 weather;
    vec4 light_cycle;
    vec4 texture_origin;
    vec4 houses[3];
};

vec3 display_color(vec3 color) {
    // The existing art uses display-encoded colors. An sRGB attachment encodes them on write.
    if (viewport.w > 0.5) {
        color = clamp(color, vec3(0.0), vec3(1.0));
        return mix(color / 12.92, pow((color + 0.055) / 1.055, vec3(2.4)),
                   step(vec3(0.04045), color));
    }
    return color;
}
