#version 450
layout(std140, set = 0, binding = 0) uniform Frame {
    vec4 eye;
    vec4 angles;
    vec4 viewport;
    vec4 train;
    vec4 spotlight;
    vec4 station_light;
    vec4 tunnel;
    vec4 lake;
    vec4 weather;
    vec4 light_cycle;
    vec4 texture_origin;
    vec4 graphics;
    vec4 houses[3];
    vec4 ridges[16];
    vec4 journey;
    vec4 sky_weather;
    vec4 optics;     // lake reflections, rays, puddles, vignette
    vec4 weather_fx; // precipitation, glass droplets, lightning, mist
    vec4 grading;    // brightness, contrast, saturation, grain
};

vec3 display_color(vec3 color) {
    float gray=dot(color,vec3(0.2126,0.7152,0.0722));
    color=mix(vec3(gray),color,grading.z);
    color=((color-0.5)*grading.y+0.5)*grading.x;
    // The existing art uses display-encoded colors. An sRGB attachment encodes them on write.
    if (viewport.w > 0.5) {
        color = clamp(color, vec3(0.0), vec3(1.0));
        return mix(color / 12.92, pow((color + 0.055) / 1.055, vec3(2.4)),
                   step(vec3(0.04045), color));
    }
    return color;
}

const vec3 sun = vec3(-0.55, 0.28, 0.786829);

vec3 sun_projection(vec3 point) {
    vec3 right = normalize(cross(vec3(0.0, 1.0, 0.0), sun));
    vec3 up = cross(sun, right);
    float texel = 116.0 / 2048.0;
    vec3 center = vec3(eye.x, 0.0, eye.z);
    vec2 anchor = floor(vec2(dot(center, right), dot(center, up)) / texel) * texel;
    vec2 projected = vec2(dot(point, right), dot(point, up)) - anchor;
    return vec3(projected / 58.0, 0.5 - dot(point - center, sun) / 210.0);
}
