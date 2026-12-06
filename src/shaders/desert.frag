layout(location = 0) in vec3 world;
layout(location = 1) in vec3 normal;
layout(location = 2) in vec3 pigment;
layout(location = 3) flat in float sky;
layout(location = 0) out vec4 pixel;

const vec3 sun = vec3(-0.55, 0.28, 0.786829);
const vec3 haze = vec3(0.89, 0.67, 0.46);
const vec3 night_haze = vec3(0.095, 0.127, 0.183);

float hash(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x),
               mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0)), u.x), u.y);
}

float shade_box(vec2 p, vec2 center, vec2 half_size) {
    vec2 d = abs(p - center) - half_size;
    return 1.0 - smoothstep(-0.32, 0.85, max(d.x, d.y));
}

void main() {
    vec3 color;
    float night = light_cycle.x;
    vec3 fog_color = mix(haze, night_haze, night);
    if (sky > 0.5) {
        vec3 ray = normalize(world);
        float altitude = clamp(ray.y, 0.0, 1.0);
        float glow = max(dot(ray, sun), 0.0);
        color = mix(haze, vec3(0.23, 0.47, 0.59), pow(altitude, 0.44));
        color += vec3(0.27, 0.15, 0.055) * pow(glow, 23.0);
        color += vec3(0.44, 0.27, 0.11) * smoothstep(0.9991, 0.99945, glow);
        vec2 clouds = ray.xz / (altitude + 0.23) * vec2(3.2, 9.0);
        float wisps = smoothstep(0.57, 0.83, noise(clouds) * 0.72 + noise(clouds * 2.7) * 0.28);
        color = mix(color, vec3(0.96, 0.78, 0.61), wisps * smoothstep(0.02, 0.2, altitude) * 0.38);
        vec3 night_sky = mix(night_haze, vec3(0.031, 0.05, 0.10), pow(altitude, 0.46));
        vec3 moon = normalize(vec3(0.31, 0.26, 0.91));
        float lunar = max(dot(ray, moon), 0.0);
        night_sky += vec3(0.054, 0.085, 0.13) * pow(lunar, 25.0);
        night_sky += vec3(0.59, 0.69, 0.78) * smoothstep(0.99948, 0.99964, lunar);
        float arc = atan(ray.x, ray.z);
        vec2 stars = vec2(arc, ray.y) * vec2(74.0, 112.0);
        float seed = hash(floor(stars));
        float star = step(0.96, seed) * (1.0 - smoothstep(0.035, 0.15, length(fract(stars) - 0.5)));
        night_sky += vec3(0.46, 0.55, 0.67) * star * smoothstep(0.02, 0.21, altitude);
        color = mix(color, night_sky, night);
    } else {
        vec3 n = normalize(normal);
        float distance_to_eye = length(world - eye.xyz);
        float sunlit = max(dot(n, sun), 0.0);
        vec2 p = world.xz + vec2(0.0, texture_origin.x) + world.y * vec2(0.71, 0.47);
        float grain = noise(p * 21.0) - 0.5;
        float mottling = noise(p * 1.75) - 0.5;
        float broad = noise(p * 0.12) - 0.5;
        float ripples = sin(dot(p, vec2(6.6, 3.0)) + noise(p * 0.43) * 6.0);
        float sand = smoothstep(0.52, 0.74, pigment.r) * (1.0 - step(pigment.r, pigment.g));
        float close_detail = 1.0 - smoothstep(9.0, 55.0, distance_to_eye);
        float textured = 1.0 + broad * 0.18 + mottling * 0.19
                        + close_detail * (grain * 0.11 + ripples * sand * max(n.y, 0.0) * 0.047);
        vec3 ambient = mix(vec3(0.47, 0.51, 0.59), vec3(0.66, 0.68, 0.70), n.y * 0.5 + 0.5);
        vec3 light = ambient + vec3(0.56, 0.43, 0.28) * sunlit;
        vec3 lantern = vec3(1.0, 0.79, 0.50);
        float near_light = (1.0 - smoothstep(1.0, 14.0, distance_to_eye)) * light_cycle.z;
        float flash = light_cycle.y * (1.0 - smoothstep(0.3, 10.0, distance_to_eye));
        vec2 relative_to_train = world.xz - train.xy;
        float heading_sin = sin(train.z);
        float heading_cos = cos(train.z);
        vec2 local_train = vec2(dot(relative_to_train, vec2(heading_cos, -heading_sin)),
            dot(relative_to_train, vec2(heading_sin, heading_cos)));
        vec3 beam_offset = vec3(local_train.x, world.y - 2.68, local_train.y - 4.12);
        float beam_z = max(beam_offset.z, 0.0);
        float lamp = step(0.0, beam_offset.z) * (1.0 - smoothstep(0.3, 1.2,
            length(beam_offset.xy + vec2(0.0, beam_z * 0.09)) / (0.85 + beam_z * 0.16)));
        lamp *= 1.0 - smoothstep(2.0, 65.0, beam_z);
        float room = 0.0;
        for (int i = 0; i < 3; ++i) {
            vec2 center = houses[i].xy - vec2(2.0, -3.0);
            room = max(room, 1.0 - smoothstep(0.25, 4.7, length(world.xz - center)));
        }
        vec3 moonlight = vec3(0.26, 0.39, 0.59) * (0.74 + 0.26 * clamp(n.y, 0.0, 1.0));
        float flood = spotlight.z * (1.0 - smoothstep(3.0, 42.0,
            length(vec3(world.x - spotlight.x, world.y - 2.9, world.z - spotlight.y))));
        vec3 station_delta = world - vec3(station_light.x - 3.5, 3.2, station_light.y);
        float loading_lamp = station_light.z * (1.0 - smoothstep(0.9, 10.1, length(station_delta)));
        vec3 night_light = moonlight + lantern * (near_light * 0.73 + lamp * 0.90 + room * 0.40 + loading_lamp * 1.15)
            + vec3(0.82, 0.93, 1.0) * flood * 1.05;
        color = pigment * (mix(light, night_light, night) + lantern * flash * 0.75) * textured;

        if (world.y < 0.11 && n.y > 0.8) {
            vec2 ground = world.xz;
            float shadow = shade_box(ground, train.xy + vec2(2.0, -2.0), vec2(2.5, 5.0));
            for (int i = 0; i < 3; ++i) {
                shadow = max(shadow, shade_box(ground, houses[i].xy, vec2(4.4)));
            }
            color *= 1.0 - shadow * 0.33;
        }
        float dust = 1.0 - exp(-distance_to_eye * (0.0058 + weather.x * 0.039));
        color = mix(color, fog_color, dust * 0.88);
    }
    vec2 uv = gl_FragCoord.xy / (viewport.xy * 2.0) - 0.5;
    if (weather.x > 0.0) {
        vec2 drift = vec2(uv.x * 11.0 + weather.y * 7.0, uv.y * 72.0 - uv.x * 12.0);
        float wind = smoothstep(0.61, 0.88, noise(drift));
        color = mix(color, mix(vec3(0.73, 0.52, 0.34), vec3(0.19, 0.16, 0.16), night), weather.x * (0.28 + wind * 0.22));
    }
    color *= 1.0 - dot(uv, uv) * 0.28;
    color += (hash(gl_FragCoord.xy) - 0.5) * 0.012;
    pixel = vec4(display_color(color), 1.0);
}

