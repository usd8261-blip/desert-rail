layout(location = 0) in vec3 world;
layout(location = 1) in vec3 normal;
layout(location = 2) in vec3 pigment;
layout(location = 3) flat in float sky;
layout(location = 0) out vec4 pixel;

layout(set = 1, binding = 0) uniform texture2D shadow_map;
layout(set = 1, binding = 1) uniform samplerShadow shadow_filter;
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

float sunlight(vec3 p, vec3 n) {
    if (graphics.y < 0.5) { return 1.0; }
    vec3 shadow = sun_projection(p + n * 0.065);
    float edge = max(abs(shadow.x), abs(shadow.y));
    if (edge >= 0.99 || shadow.z <= 0.0 || shadow.z >= 1.0) { return 1.0; }
    vec2 uv = vec2(shadow.x, -shadow.y) * 0.5 + 0.5;
    float total = 0.0;
    for (int i = 0; i < 4; ++i) {
        vec2 shift = vec2((i % 2 == 0 ? -1.0 : 1.0), (i < 2 ? -1.0 : 1.0)) / 2048.0;
        total += texture(sampler2DShadow(shadow_map, shadow_filter), vec3(uv + shift, shadow.z - 0.0004));
    }
    return mix(total * 0.25, 1.0, smoothstep(0.79, 0.99, edge));
}

void main() {
    vec3 color;
    float night = light_cycle.x;
    vec3 fog_color = mix(haze, night_haze, night);
    if (sky > 0.5 && sky < 1.5) {
        vec3 ray = normalize(world);
        float altitude = clamp(ray.y, 0.0, 1.0);
        float glow = max(dot(ray, sun), 0.0);
        color = mix(haze, vec3(0.23, 0.47, 0.59), pow(altitude, 0.44));
        color += vec3(0.27, 0.15, 0.055) * pow(glow, 23.0);
        color += vec3(0.44, 0.27, 0.11) * smoothstep(0.9991, 0.99945, glow);
        vec2 clouds = ray.xz / (altitude + 0.22) * vec2(2.4, 6.4);
        float density = graphics.x > 0.5
            ? noise(clouds) * 0.57 + noise(clouds * 2.3) * 0.28 + noise(clouds * 5.1) * 0.15
            : noise(clouds) * 0.72;
        float wisps = smoothstep(0.51, 0.72, density) * smoothstep(0.02, 0.22, altitude);
        vec3 cloud_tint = mix(vec3(0.69,0.68,0.63), vec3(1.0,0.86,0.66), pow(glow, 6.0));
        color = mix(color, cloud_tint, wisps * 0.54);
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
    } else if (sky > 3.5) {
        vec3 n = normalize(normal);
        vec3 viewer = normalize(eye.xyz - world);
        float vertical = 1.0 - abs(n.y);
        vec2 along_wall = vec2(world.z * 58.0, world.y * 15.0 + light_cycle.w * 3.2);
        float film = noise(along_wall) * vertical;
        float wet = smoothstep(0.32, 0.84, film) * 0.55 + 0.17;
        float mottled = noise(world.xz * 17.0 + world.y * 5.0);
        vec3 blood = mix(vec3(0.18, 0.021, 0.025), vec3(0.38, 0.048, 0.043), mottled);
        float light = 0.58 + 0.42 * max(dot(n, sun), 0.0) * sunlight(world, n);
        float gleam = pow(max(dot(n, normalize(sun + viewer)), 0.0), 37.0) * wet;
        color = blood * light * mix(1.0, 0.39, night) + vec3(0.64, 0.43, 0.37) * gleam * (1.0 - night);
        color *= 0.78 + 0.22 * (1.0 - film);
        color = mix(color, fog_color, 1.0 - exp(-length(world - eye.xyz) * 0.0038));
    } else if (sky > 2.5) {
        vec2 p = world.xz - lake.xy;
        float time = light_cycle.w;
        vec2 a = vec2(1.15, 0.48), b = vec2(-0.54, 1.94), c = vec2(3.21, 1.07);
        float chop = mix(0.75, 1.65, weather.x);
        vec2 slope = a * cos(dot(p, a) - time * 2.0) * 0.064
                   + b * cos(dot(p, b) + time * 2.8) * 0.026
                   + c * cos(dot(p, c) - time * 3.9) * 0.015 * graphics.x;
        vec3 n = normalize(vec3(-slope.x * chop, 1.0, -slope.y * chop));
        vec3 viewer = normalize(eye.xyz - world);
        vec3 reflected = reflect(-viewer, n);
        float fresnel = 0.06 + 0.94 * pow(1.0 - clamp(dot(viewer, n), 0.0, 1.0), 4.5);
        float radial = length(p / lake.zw);
        float shallows = smoothstep(0.46, 1.01, radial);
        float sand_pattern = noise(p * 0.87 + slope * 4.0);
        vec3 bed = mix(vec3(0.055, 0.23, 0.22), vec3(0.51, 0.43, 0.28), shallows);
        bed *= (0.89 + 0.20 * sand_pattern) * mix(1.0, 0.27, night);
        float altitude = clamp(reflected.y, 0.0, 1.0);
        vec3 day_reflection = mix(haze, vec3(0.26, 0.47, 0.56), pow(altitude, 0.40));
        vec3 night_reflection = mix(night_haze, vec3(0.05, 0.08, 0.15), altitude);
        float sparkle = pow(max(dot(reflected, sun), 0.0), 110.0) * sunlight(world, n) * graphics.x;
        float shimmer = pow(max(dot(reflected, sun), 0.0), 24.0);
        vec3 sky_reflection = mix(day_reflection, night_reflection, night);
        color = mix(bed, sky_reflection, fresnel * 0.87);
        color += vec3(1.0, 0.81, 0.51) * (sparkle * 1.02 + shimmer * 0.15) * (1.0 - night);
        float edge = smoothstep(0.92, 1.01, radial + (sand_pattern - 0.5) * 0.07);
        color = mix(color, vec3(0.55, 0.47, 0.33) * mix(1.0, 0.26, night), edge * 0.26);
        color = mix(color, fog_color, 1.0 - exp(-length(world - eye.xyz) * 0.0038));
    } else {
        vec3 n = normalize(normal);
        float distance_to_eye = length(world - eye.xyz);

        vec2 p = world.xz + vec2(0.0, texture_origin.x) + world.y * vec2(0.71, 0.47);
        float grain = graphics.x > 0.5 ? noise(p * 21.0) - 0.5 : 0.0;
        float mottling = noise(p * 1.75) - 0.5;
        float broad = noise(p * 0.12) - 0.5;
        float ripples = sin(dot(p, vec2(6.6, 3.0)) + noise(p * 0.43) * 6.0);
        float sand = smoothstep(0.52, 0.74, pigment.r) * (1.0 - step(pigment.r, pigment.g));
        float close_detail = 1.0 - smoothstep(9.0, 55.0, distance_to_eye);
        float textured = 1.0 + broad * 0.18 + mottling * 0.19
                        + close_detail * (grain * 0.11 + ripples * sand * max(n.y, 0.0) * 0.047);
        vec3 viewer = normalize(eye.xyz - world);
        float steel = smoothstep(0.015, 0.13, pigment.b - pigment.r)
            * smoothstep(0.2, 0.48, pigment.g) * (1.0 - sand);
        float ridge = graphics.x > 0.5 ? cos(dot(p, vec2(6.6, 3.0)) + noise(p * 0.43) * 6.0) : 0.0;
        vec3 surf = normalize(n + vec3(ridge, 0.0, ridge * 0.4) * sand * close_detail * max(n.y, 0.0) * 0.095);
        float direct = max(dot(surf, sun), 0.0);
        float visibility = night < 0.98 ? sunlight(world, n) : 1.0;
        float shine = pow(max(dot(surf, normalize(sun + viewer)), 0.0), mix(19.0, 53.0, steel));
        vec3 ambient = mix(vec3(0.47, 0.40, 0.34), vec3(0.67, 0.74, 0.82), surf.y * 0.5 + 0.5);
        vec3 light = ambient + vec3(0.66, 0.48, 0.30) * direct * visibility;
        vec3 glint = vec3(1.0, 0.89, 0.74) * shine * (0.025 + steel * 0.22) * visibility * (1.0 - night);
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
        float depth = min(world.z - tunnel.x, tunnel.y - world.z);
        float interior = tunnel.w * (1.0 - smoothstep(tunnel.z + 0.02, tunnel.z + 0.55, abs(world.x)))
            * (1.0 - smoothstep(6.48, 7.04, world.y)) * smoothstep(0.0, 20.0, depth);
        float short_beam = lamp * (1.0 - smoothstep(2.0, 18.0, beam_z));
        float searchlight = spotlight.z * step(0.0, beam_offset.z) * (1.0 - smoothstep(12.0, 62.0, beam_z))
            * (1.0 - smoothstep(1.0, 4.1 + beam_z * 0.055, length(beam_offset.xy + vec2(0.0, 1.35))));
        vec3 tunnel_light = vec3(0.036, 0.043, 0.056) + lantern * (short_beam * 1.40 + near_light * 0.80)
            + vec3(0.83, 0.90, 1.0) * (searchlight * 1.68 + flood * 0.36);
        vec3 surface_light = mix(mix(light, night_light, night), tunnel_light, interior);
        color = pigment * (surface_light + lantern * flash * 0.75) * textured + glint * (1.0 - interior);

        if (world.y < 0.11 && n.y > 0.8) {
            vec2 ground = world.xz;
            float shadow = shade_box(ground, train.xy + vec2(2.0, -2.0), vec2(2.5, 5.0));
            for (int i = 0; i < 3; ++i) {
                shadow = max(shadow, shade_box(ground, houses[i].xy, vec2(4.4)));
            }
            color *= 1.0 - shadow * 0.33;
        }
        if (sky > 1.5) { color = max(color, pigment * mix(0.76, 0.98, night) * (1.0 - interior * 0.90)); }
        float low_dust = exp(-max(world.y, 0.0) * 0.16);
        float dust = 1.0 - exp(-distance_to_eye * (0.0038 + low_dust * 0.002 + weather.x * 0.05));
        float horizon_fade = graphics.z < 260.0 ? smoothstep(graphics.z * 0.72, graphics.z, distance_to_eye) : 0.0;
        color = mix(color, mix(fog_color, vec3(0.022, 0.026, 0.031), interior), max(dust * 0.88, horizon_fade));
    }
    vec2 uv = gl_FragCoord.xy / (viewport.xy * 2.0) - 0.5;
    float sheltered_eye = tunnel.w * float(eye.z > tunnel.x && eye.z < tunnel.y && abs(eye.x) < tunnel.z);
    if (weather.x > 0.0 && sheltered_eye < 0.5) {
        vec2 drift = vec2(uv.x * 11.0 + weather.y * 7.0, uv.y * 72.0 - uv.x * 12.0);
        float wind = graphics.x > 0.5 ? smoothstep(0.61, 0.88, noise(drift)) : 0.0;
        color = mix(color, mix(vec3(0.73, 0.52, 0.34), vec3(0.19, 0.16, 0.16), night), weather.x * (0.28 + wind * 0.22));
    }
    color *= 1.0 - dot(uv, uv) * 0.28;
    color += (hash(gl_FragCoord.xy) - 0.5) * 0.012;
    pixel = vec4(display_color(color), 1.0);
}

