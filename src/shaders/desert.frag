layout(location = 0) in vec3 world;
layout(location = 1) in vec3 normal;
layout(location = 2) in vec3 pigment;
layout(location = 3) flat in float sky;
layout(location = 0) out vec4 pixel;

layout(set = 1, binding = 0) uniform texture2D shadow_map;
layout(set = 1, binding = 1) uniform samplerShadow shadow_filter;
layout(set=1,binding=2) uniform texture2D family_photo;
layout(set=1,binding=3) uniform sampler photo_filter;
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

// Single reflection bounce against coarse scene geometry, in world space.
float box_hit(vec3 o, vec3 d, vec3 extent) {
    vec3 inv = mix(vec3(-1.0),vec3(1.0),step(vec3(0.0),d))/max(abs(d),vec3(0.00001));
    vec3 a = (-extent-o)*inv, b = (extent-o)*inv;
    vec3 lo = min(a,b), hi = max(a,b);
    float t = max(lo.x,max(lo.y,lo.z));
    return t>0.0 && t<min(hi.x,min(hi.y,hi.z)) ? t : 1000.0;
}

vec3 lake_ray(vec3 o, vec3 d, vec3 background, float night) {
    float hit = 160.0;
    vec3 surface = background;
    for (int i=0;i<16;++i) {
        vec4 r = ridges[i];
        if (r.y<0.5) { continue; }
        vec3 scale = vec3(16.0,r.y,15.0);
        vec3 p = (o-vec3(r.x,0.0,r.z))/scale, v=d/scale;
        float a=dot(v,v), b=dot(p,v);
        float det=b*b-a*(dot(p,p)-1.0);
        if (det>0.0) {
            float t=(-b-sqrt(det))/a;
            if (t>0.0 && t<hit) {
                hit=t;
                vec3 n=normalize((p+t*v)/scale);
                surface=mix(vec3(0.84,0.61,0.36),vec3(0.66,0.36,0.23),r.w)
                    *(0.56+0.42*max(dot(n,sun),0.0));
            }
        }
    }
    for (int i=0;i<3;++i) {
        if (houses[i].z<0.5) { continue; }
        float t=box_hit(o-vec3(houses[i].x-2.0,1.76,houses[i].y+3.0),d,vec3(3.4,1.76,3.4));
        if (t<hit) {
            hit=t;
            surface=(o.y+t*d.y>2.8) ? vec3(0.41,0.20,0.13) : vec3(0.59,0.43,0.29);
        }
    }
    vec2 axis=vec2(sin(train.z),cos(train.z));
    vec2 side=vec2(axis.y,-axis.x);
    vec2 delta=o.xz-train.xy;
    vec3 local=vec3(dot(delta,side),o.y,dot(delta,axis));
    vec3 dir=vec3(dot(d.xz,side),d.y,dot(d.xz,axis));
    float engine=box_hit(local-vec3(0.0,1.69,1.46),dir,vec3(1.56,1.42,2.4));
    float cab=box_hit(local-vec3(0.0,2.24,-2.0),dir,vec3(1.73,1.93,1.45));
    if (min(engine,cab)<hit) {
        hit=min(engine,cab);
        surface=(o.y+hit*d.y<1.3) ? vec3(0.16,0.14,0.13) : vec3(0.09,0.33,0.30);
    }
    return mix(background,surface*mix(1.0,0.21,night),1.0-smoothstep(35.0,160.0,hit));
}

void main() {
    vec3 color;
    float night = light_cycle.x;
    bool backdrop=sky>0.5 && sky<1.5;
    if(graphics.w>0.5){
        vec2 uv=gl_FragCoord.xy/(viewport.xy*2.0)-vec2(0.65,0.5);
        vec3 studio=mix(vec3(0.055,0.08,0.09),vec3(0.19,0.25,0.26),exp(-5.0*dot(uv,uv)));
        if(!backdrop)studio=pigment*(0.78+0.4*max(0.0,dot(normalize(normal),normalize(vec3(-0.5,0.6,-0.7)))));
        pixel=vec4(display_color(studio),1.0);return;
    }
    float snow_rate=weather.w*(0.39+0.61*sky_weather.x);
    float rain=sky_weather.x*(1.0-weather.w);
    if(sky>8.9){
            if(hash(floor(gl_FragCoord.xy))<0.46) discard;
            pixel=vec4(display_color(pigment*(0.67+0.25*sin(world.y*90.0+journey.w*5.0))),1.0);return;
        }
        if (sky>7.9) {
        vec2 p=vec2((pigment.x-0.5)*0.986*(pigment.z*2.0-1.0),pigment.y*1.14);
        if(weather_fx.y<0.5){discard;}
        float span=weather.w>0.5 ? 1.0 : rain;
        float angle=atan(p.x,max(p.y,0.001));
        float sweep=-0.96+span*(0.96+0.96*sin(journey.w*5.2));
        float clear=(1.0-smoothstep(0.08,0.52,abs(angle-sweep)))*smoothstep(0.14,0.19,length(p))
            *(1.0-smoothstep(0.62,0.66,length(p)));
        vec2 grid=p*vec2(33.0,28.0)+vec2(0.0,journey.w*1.4);
        vec2 centre=0.22+vec2(hash(floor(grid)),hash(floor(grid)+7.0))*0.56;
        float bead=1.0-smoothstep(0.04,0.17,length(fract(grid)-centre));
        pixel=vec4(vec3(0.81,0.88,0.95),span*bead*(1.0-clear)*0.34);
        return;
    }
    if (sky>6.9) {
        vec3 print_color=textureLod(sampler2D(family_photo,photo_filter),pigment.xy,0.0).rgb;
        pixel=vec4(display_color(print_color*(1.0-light_cycle.x*(0.75-0.48*journey.z))),1.0);
        return;
    }
    float mist=weather_fx.w*(1.0-smoothstep(3.0,12.0,sky_weather.y));
    float flash_age=mod(weather.y-31.0,12.0);
    float lightning=weather_fx.z*rain*step(30.9,weather.y)*step(weather.y,45.0)*(exp(-flash_age*13.0)+0.4*exp(-abs(flash_age-0.28)*32.0));
    vec2 pit=vec2(world.x,abs(world.z-texture_origin.y));
    if(sky == -0.75 && ((pit.x>16. && pit.x<32. && pit.y<4.) || (pit.x>=32. && pit.x<48. && pit.y<8.))) discard;
    if (sky == -0.75 && abs(world.z-journey.y)<48.0 && abs(world.x)<86.0) { discard; }
    if (sky>5.9) {
        vec3 view=normalize(eye.xyz-world);
        vec3 n=normalize(normal);
        float edge=pow(1.0-abs(dot(n,view)),4.0);
        vec3 r=reflect(-view,n);
        vec3 tint=mix(vec3(0.52,0.65,0.69),vec3(0.15,0.24,0.29),night);
        tint+=vec3(0.85,0.72,0.48)*pow(max(dot(r,sun),0.0),96.0)*(1.0-night);
        vec2 glassUV=vec2(dot(world.xz-train.xy,abs(n.x)>0.65 ? vec2(0,1) : vec2(1,0)),world.y);
        vec2 cell=glassUV*vec2(23.,12.);
        cell.y+=journey.w*(0.28+hash(vec2(floor(cell.x),2.))*1.6);
        vec2 q=fract(cell)-0.5;
        float bead=(1.-smoothstep(0.08,0.17,length(q)))*step(0.36,hash(floor(cell)))*rain*weather_fx.y;
        tint+=bead*(0.24+2.6*q.y);
        pixel=vec4(display_color(tint),0.085+0.29*edge+0.64*bead);
        return;
    }
    if (sky>4.5) {
        float grain_mask=hash(floor(gl_FragCoord.xy));
        if (grain_mask>0.78*(6.0-sky)) {discard;}
    }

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
        if(sky_weather.w>1.5){night_sky=night_sky*vec3(1.7,0.36,0.21)+vec3(0.58,0.01,0.0)*pow(lunar,155.0);}
        float arc = atan(ray.x, ray.z);
        vec2 stars = vec2(arc, ray.y) * vec2(74.0, 112.0);
        float seed = hash(floor(stars));
        float star = step(0.96, seed) * (1.0 - smoothstep(0.035, 0.15, length(fract(stars) - 0.5)));
        night_sky += vec3(0.46, 0.55, 0.67) * star * smoothstep(0.02, 0.21, altitude);
        color = mix(color, night_sky, night);
    } else if (sky>4.5) {
        color=pigment*mix(1.0,0.27,night);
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
        bool flood=world.x>15.0;
        if(flood) p=vec2(world.x-45.0,mod(world.z+journey.x-1696.0+1140.0,2280.0)-1140.0);
        vec2 q = p/(flood?vec2(25.,27.):lake.zw);
        float theta = atan(q.y,q.x+0.000001);
        float radius = length(q)/(1.0+0.035*sin(5.0*theta)+0.018*cos(9.0*theta));
        float depth = 3.9*max(0.0,1.0-radius*radius);
        if(flood){
            radius=length(q)/(1.0+0.056*sin(5.0*theta)+0.034*cos(9.0*theta)+0.018*sin(17.0*theta));
            depth=0.62*smoothstep(0.0,0.25,1.0-radius);
        }
        vec2 a=vec2(1.7,0.8), b=vec2(-1.3,2.7);
        vec2 slope = a*0.031*cos(dot(p,a)-time*2.3)+b*0.015*cos(dot(p,b)+time*2.9);
        float fine = graphics.x*(1.0-smoothstep(10.0,55.0,length(world-eye.xyz)));
        vec2 flow = p*vec2(2.4,4.7);
        slope += fine*0.11*(vec2(noise(flow+time*0.71),noise(flow.yx*1.7-time*0.83))-0.5);
        slope *= (0.75+0.48*weather.x)*smoothstep(0.0,0.75,depth);
        if(flood) slope*=0.52;
        vec3 n=normalize(vec3(-slope.x,1.0,-slope.y));
        vec3 viewer=normalize(eye.xyz-world);
        vec3 ray=reflect(-viewer,n);
        float fresnel=0.021+0.979*pow(1.0-clamp(dot(viewer,n),0.0,1.0),5.0);
        vec3 bent=refract(-viewer,n,0.7519);
        float path=depth/max(0.25,-bent.y);
        vec2 floor_pos=p+bent.xz*path;
        vec3 transmission=exp(-path*vec3(0.93,0.42,0.34));
        float waves=noise(floor_pos*1.4+time*0.32)+noise(floor_pos*2.1-time*0.38);
        float caustic=pow(max(0.0,1.0-abs(waves-1.0)),13.0);
        float visibility=sunlight(world,n);
        vec3 bottom=vec3(0.72,0.59,0.39)*(0.72+0.33*noise(floor_pos*9.0)+0.38*caustic*fine);
        vec3 bed=mix(vec3(0.025,0.255,0.255),bottom,transmission)
            *mix(1.0,0.24,night)*(0.56+0.44*visibility);
        if(flood) bed=mix(vec3(0.24,0.21,0.12),vec3(0.052,0.138,0.116),depth*1.6)*(0.72+0.35*noise(floor_pos*3.0))*mix(1.0,0.22,night);
        float altitude=max(ray.y,0.0);
        vec3 sky_color=mix(haze,vec3(0.23,0.47,0.59),pow(altitude,0.44));
        float cloud=noise(ray.xz/(altitude+0.22)*vec2(2.4,6.4));
        sky_color=mix(sky_color,vec3(0.89,0.81,0.71),0.4*smoothstep(0.54,0.88,cloud));
        sky_color=mix(sky_color,mix(night_haze,vec3(0.03,0.05,0.10),altitude),night);
        if (!flood && optics.x>0.5) { sky_color=lake_ray(world,ray,sky_color,night); }
        if(flood){
            for(int j=0;j<4;j++){
                vec3 delta=vec3(j<2?-5.:13.,1.16,j%2==0?-12.:12.)-vec3(p.x,world.y,p.y);
                vec3 extent=vec3(6.,1.2,5.);
                vec3 inv=1.0/(ray+vec3(0.00001));
                vec3 t=delta*inv, w=extent*abs(inv);
                vec3 near=t-w, far=t+w;
                float hit=max(near.x,max(near.y,near.z));
                if(hit>0. && hit<min(far.x,min(far.y,far.z))){
                    vec3 local=ray*hit-delta;
                    float pane=step(abs(local.y-0.15),0.7)*step(abs(fract((near.x>near.z?local.z/1.87:local.x/2.35)+0.5)-0.5),0.31);
                    sky_color=mix(vec3(0.26,0.13,0.075),vec3(0.05,0.08,0.09),pane)*mix(1.0,0.2,night);
                    break;
                }
            }
            fresnel=min(fresnel,0.68);
        }
        color=mix(bed,sky_color,fresnel);
        float glint=max(dot(ray,sun),0.0);
        float moon=max(dot(ray,normalize(vec3(0.31,0.26,0.91))),0.0);
        color+=vec3(1.0,0.86,0.65)*(1.4*pow(glint,470.0)+0.21*pow(glint,36.0))*visibility*(1.0-night);
        color+=vec3(0.58,0.73,0.93)*night*pow(moon,235.0);
        float surf=1.0-smoothstep(0.0,0.23,depth+0.06*sin(time*2.4+theta*14.0));
        color=mix(color,vec3(0.88,0.86,0.74)*mix(1.0,0.23,night),surf*noise(p*6.0+time*0.45)*(flood?0.12:0.58));
        color = mix(color, fog_color, 1.0 - exp(-length(world - eye.xyz) * 0.0038));
    } else {
        vec3 n = normalize(normal);
        float distance_to_eye = length(world - eye.xyz);

        bool terrain = sky < -0.5 && sky > -2.5;
        vec3 pos = world + vec3(0.0,0.0,texture_origin.x);
        if (sky < -2.5) {
            vec2 r=world.xz-train.xy;
            pos.xz=vec2(dot(r,vec2(cos(train.z),-sin(train.z))),dot(r,vec2(sin(train.z),cos(train.z))));
        }
        vec2 p=pos.xz+pos.y*vec2(0.71,0.47);
        float close_detail=graphics.x*(1.0-smoothstep(14.0,66.0,distance_to_eye));
        float grain=noise(p*26.0)-0.5;
        float broad=noise(p*0.135)-0.5;
        float sand=terrain ? 1.0-smoothstep(0.2,0.8,-sky-1.0+0.46*(1.0-n.y)) : 0.0;
        float steel=terrain ? 0.0 : 1.0-smoothstep(0.015,0.105,pigment.r-pigment.b);
        float textured=1.0+broad*0.115+grain*close_detail*0.15;
        vec3 base=pigment;
        vec3 surf=n;
        if (terrain) {
            float zone=mod(world.z+journey.x+12.0*broad,2280.0);
            float trees=smoothstep(415.0,493.0,zone)*(1.0-smoothstep(869.0,955.0,zone));
            float canyon=smoothstep(869.0,955.0,zone)*(1.0-smoothstep(1330.0,1406.0,zone));
            float marsh=smoothstep(1330.0,1406.0,zone)*(1.0-smoothstep(1785.0,1860.0,zone));
            float snow=smoothstep(1785.0,1860.0,zone)*(1.0-smoothstep(2220.0,2280.0,zone));
            base=mix(base,vec3(0.31,0.40,0.21)+broad*0.19,trees);
            base=mix(base,vec3(0.68,0.32,0.17),canyon);
            float pool=marsh*smoothstep(0.04,0.21,broad)*step(6.5,abs(world.x))*step(world.y,0.04);
            base=mix(base,vec3(0.31,0.33,0.17),marsh);
            base=mix(base,vec3(0.15,0.29,0.26),pool);
            steel+=pool;
            base=mix(base,mix(vec3(0.28,0.31,0.34),vec3(0.94,0.97,1.0),smoothstep(0.38,0.75,n.y+grain*0.11)),snow);
            sand*=1.0-clamp(trees+canyon+marsh+snow,0.0,1.0);
            float phase=dot(p,vec2(6.7,2.1))+noise(p*0.47)*5.5;
            float layers=sin(world.y*5.2+broad*1.9+noise(p*0.31));
            float gravel=smoothstep(0.26,0.46,grain)*smoothstep(0.0,0.3,broad);
            float stripe=sin(phase)+0.27*sin(2.0*phase);
            textured+=mix(0.089*layers,0.05*stripe*close_detail,sand)
                +0.17*(noise(p*1.62)-0.5)-gravel*0.29*close_detail;
            base=mix(base,vec3(0.86,0.69,0.48),sand*smoothstep(0.0,0.46,broad)*0.43);
            surf=normalize(n+vec3(1.0,0.0,0.31)*close_detail*(cos(phase)*sand*0.12+grain*0.11));
        } else if (close_detail>0.0) {
            vec2 uv=abs(n.y)>0.68 ? pos.xz : vec2(abs(n.z)>abs(n.x) ? pos.x : pos.z,pos.y);
            float fibers=noise(uv*vec2(2.1,43.0)+noise(uv*2.7)*1.8);
            float rings=sin(uv.y*82.0+fibers*3.0+noise(uv*1.9)*5.0);
            float patina=smoothstep(0.53,0.88,noise(uv*3.1)+grain*0.32);
            base=mix(base,vec3(0.41,0.22,0.12),patina*steel*0.43*close_detail);
            textured+=close_detail*mix(0.21*(fibers-0.5)+0.055*rings,0.085*grain-0.10*patina,steel);
            steel*=1.0-patina*0.82;
        }
        vec3 viewer=normalize(eye.xyz-world);
        if (sky< -2.5 && weather.z>0.0) {
            float dust=weather.z*clamp(0.35+0.46*max(n.y,0.0)+0.4*broad+0.25*grain,0.0,0.91);
            base=mix(base,vec3(0.75,0.54,0.33),dust);
            steel*=1.0-dust;
        }
        float wet=rain*max(n.y,0.0)*smoothstep(-0.3,0.22,broad);
        base*=1.0-0.26*wet;
        steel=max(steel,wet);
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
            float flicker=noise(vec2(floor(journey.w*9.0),center.x));
            float bulb=mix(0.09,1.0,smoothstep(0.12,0.31,flicker));
            room = max(room,bulb*houses[i].z*(1.0-smoothstep(0.25,5.5,length(world.xz-center))));
        }
        vec3 moonlight = vec3(0.26, 0.39, 0.59) * (0.74 + 0.26 * clamp(n.y, 0.0, 1.0));
        float flood = spotlight.z * (1.0 - smoothstep(3.0, 42.0,
            length(vec3(world.x - spotlight.x, world.y - 2.9, world.z - spotlight.y))));
        vec3 station_delta = world - vec3(station_light.x - 3.5, 3.2, station_light.y);
        float loading_lamp = station_light.z * (1.0 - smoothstep(0.9, 10.1, length(station_delta)));
        vec3 night_light = moonlight + lantern * (near_light * 0.73 + lamp * 0.90 + room * 0.82 + loading_lamp * 1.15)
            + vec3(0.82, 0.93, 1.0) * flood * 1.05;
        float depth = min(world.z - tunnel.x, tunnel.y - world.z);
        float interior = tunnel.w * (1.0 - smoothstep(tunnel.z + 0.02, tunnel.z + 0.55, abs(world.x)))
            * (1.0 - smoothstep(6.48, 7.04, world.y)) * smoothstep(0.0, 20.0, depth);
        float short_beam = lamp * (1.0 - smoothstep(2.0, 18.0, beam_z));
        float searchlight = spotlight.z * step(0.0, beam_offset.z) * (1.0 - smoothstep(12.0, 62.0, beam_z))
            * (1.0 - smoothstep(1.0, 4.1 + beam_z * 0.055, length(beam_offset.xy + vec2(0.0, 1.35))));
        vec3 tunnel_light = vec3(0.036, 0.043, 0.056) + lantern * (short_beam * 1.40 + near_light * 0.80)
            + vec3(0.83, 0.90, 1.0) * (searchlight * 1.68 + flood * 0.36);
        if (sky< -2.5 && journey.z>0.5) {
            night_light+=vec3(0.83,0.61,0.34)*smoothstep(0.78,1.28,world.y)*0.63;
            tunnel_light+=vec3(0.39,0.29,0.16)*smoothstep(0.78,1.28,world.y);
        }
        if (sky< -2.5) {
            night_light=night_light/(vec3(1.0)+0.58*night_light);
        }
        vec3 surface_light = mix(mix(light, night_light, night), tunnel_light, interior);
        color = base * (surface_light + lantern * flash * 0.75) * textured + glint * (1.0 - interior);

        if (world.y < 0.11 && n.y > 0.8) {
            vec2 ground = world.xz;
            float shadow = shade_box(ground, train.xy + vec2(2.0, -2.0), vec2(2.5, 5.0));
            for (int i = 0; i < 3; ++i) {
                shadow = max(shadow, shade_box(ground, houses[i].xy, vec2(4.4)));
            }
            color *= 1.0 - shadow * 0.33;
        }
        if (pit.x>=31.9 && pit.x<48.1 && pit.y<8.1 && world.y<0.0) {
            color=color*0.12+base*texture_origin.z*vec3(1.0,0.89,0.64)*(1.0-smoothstep(0.0,11.0,length(vec3(pit.x-40.,world.y,pit.y-3.))));
        }
        if(texture_origin.w>0.5){
            vec3 look=vec3(angles.x*angles.w,angles.z,angles.y*angles.w);
            float light=smoothstep(0.898,0.986,dot(normalize(world-eye.xyz),look))*(1.0-smoothstep(2.0,33.0,distance_to_eye));
            color+=base*vec3(1.05,0.92,0.7)*light;
        }
        if (sky > 1.5) { color = max(color, pigment * mix(0.76, 0.98, night) * (1.0 - interior * 0.90)); }
        if(optics.y>0.5 && night<0.92 && distance_to_eye<17.0){
            for(int i=0;i<3;i++){
                vec2 center=houses[i].xy-vec2(2.,-3.);
                if(houses[i].z<0.5 || length(center-eye.xz)>8.)continue;
                float beam=0.;
                for(int j=0;j<12;j++){
                    vec3 v=mix(eye.xyz,world,(float(j)+0.5)/12.)-vec3(center.x,0.,center.y);
                    if(max(abs(v.x),abs(v.z))>3.1 || v.y>3.)continue;
                    float path=(3.15-v.z)/sun.z;
                    vec2 opening=abs(v.xy+sun.xy*path-vec2(0.,1.61));
                    beam+=(1.-smoothstep(0.66,0.83,opening.x))*(1.-smoothstep(0.39,0.53,opening.y))*exp(-0.15*path);
                }
                color+=vec3(1.,0.8,0.51)*beam*distance_to_eye*0.009*(1.-night)*(1.-rain);
            }
        }
        float residual=1.-smoothstep(53.,90.,weather.y);
        if(optics.z>0.5 && terrain && weather.y>24. && residual>0. && weather.w<0.5 && distance_to_eye<80.){
            float pool=smoothstep(0.61,0.73,noise(world.xz*0.43)+0.13*noise(world.xz*2.7))*smoothstep(0.98,1.,n.y)*max(rain,step(48.,weather.y)*residual);
            vec3 reflected=reflect(normalize(world-eye.xyz),normalize(n+0.019*rain*sin(world.zxy*24.+journey.w*5.)));
            float fresnel=pow(1.-abs(reflected.y),3.);
            vec3 surface=mix(color*0.48,fog_color,0.15+0.75*fresnel)+vec3(1.,0.87,0.7)*pow(max(dot(reflected,sun),0.),95.);
            color=mix(color,surface,pool);
        }
        float low_dust = exp(-max(world.y, 0.0) * 0.16);
        float dust = 1.0 - exp(-distance_to_eye * (0.0038 + low_dust * 0.002 + weather.x * 0.05));
        float horizon = terrain && graphics.z<=270.0 ? min(graphics.z,206.0) : graphics.z;
        float horizon_fade = smoothstep(horizon*0.76,horizon,distance_to_eye);
        color = mix(color, mix(fog_color, vec3(0.022, 0.026, 0.031), interior), max(dust * 0.88, horizon_fade));
    }
    vec2 uv = gl_FragCoord.xy / (viewport.xy * 2.0) - 0.5;
    float sheltered_eye = tunnel.w * float(eye.z > tunnel.x && eye.z < tunnel.y && abs(eye.x) < tunnel.z);
    if (sheltered_eye<0.5) {
        float dist=backdrop ? 350.0 : length(eye.xyz-world);
        vec3 fog=mix(vec3(0.72,0.77,0.79),vec3(0.12,0.16,0.21),night);
        color=mix(color,fog,1.0-exp(-dist*(0.034*mist+0.006*rain)));
        color*=mix(vec3(1.0),vec3(0.69,0.76,0.85),rain);
        color+=vec3(0.47,0.57,0.71)*lightning;
        if (weather_fx.x>0.5 && snow_rate>0.0 && (sky_weather.z<0.5 || dist>3.5)) {
            for(int i=0;i<3;i++){
                float level=float(i)+1.0;
                vec2 cell=uv*vec2(57.0,32.0)*level+vec2(sin(journey.w*0.9+level)+journey.w*1.6,journey.w*(4.0+level));
                vec2 id=floor(cell);
                vec2 off=0.16+0.68*vec2(hash(id),hash(id+13.0));
                float flake=1.0-smoothstep(0.01,0.114,length(fract(cell)-off));
                color=mix(color,vec3(0.91,0.95,1.0),flake*step(0.76,hash(id+5.0))*snow_rate*0.79);
            }
        }
        if (rain>0.0 && weather_fx.x>0.5 && (sky_weather.z<0.5 || dist>3.5)) {
            vec2 streak=vec2(uv.x*147.0+uv.y*29.0,uv.y*11.0+journey.w*17.0);
            float drops=step(0.83,hash(floor(streak)))*smoothstep(0.4,0.5,fract(streak.x))
                *(1.0-smoothstep(0.5,0.61,fract(streak.x)))*sin(3.14159*fract(streak.y));
            color+=vec3(0.27,0.32,0.38)*drops*rain;
        }
        if (backdrop && lightning>0.01) {
            vec3 dir=normalize(world);
            float bolt=dir.x-0.34-0.14*dir.y+noise(vec2(dir.y*36.0,1.0))*0.048+noise(vec2(dir.y*116.0,4.0))*0.012;
            color+=lightning*(1.0-smoothstep(0.0,0.006,abs(bolt)))*step(0.0,dir.z)*step(0.0,dir.y);
        }
    }
    if (weather.x > 0.0 && sheltered_eye < 0.5) {
        vec2 drift = vec2(uv.x * 11.0 + weather.y * 7.0, uv.y * 72.0 - uv.x * 12.0);
        float wind = graphics.x > 0.5 ? smoothstep(0.61, 0.88, noise(drift)) : 0.0;
        color = mix(color, mix(vec3(0.73, 0.52, 0.34), vec3(0.19, 0.16, 0.16), night), weather.x * (0.28 + wind * 0.22));
    }
    if(graphics.w<0.){
        float luminance=dot(color,vec3(0.3,0.59,0.11));
        color=vec3(1.7,0.54,0.42)*(luminance+0.08*hash(floor(gl_FragCoord.xy)+graphics.w))*(1.0-smoothstep(0.18,0.57,length(uv)));
    }
    color *= 1.0 - dot(uv, uv) * 0.28 * optics.w;
    color += (hash(gl_FragCoord.xy) - 0.5) * 0.012 * grading.w;
    pixel = vec4(display_color(color), 1.0);
}

