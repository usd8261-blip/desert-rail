// UE4's mobile HLSL cross-compiler does not accept methods in local structs.
#if ES3_1_PROFILE || COMPILER_HLSLCC
#ifndef RAIL_noise
#define RAIL_hash(P) frac(sin(dot((P),float2(12.9898,78.233)))*4375.15)
#define RAIL_noise(P) (.5+.25*sin(dot((P),float2(1.7,2.4)))+.25*sin(dot((P),float2(-2.2,1.3))+sin((P).x)))
#define RAIL_cloud(P) (.65*RAIL_noise(P)+.35*RAIL_noise((P)*2.18))
#define RAIL_pool(P,W) ((W)*smoothstep(.59,.75,RAIL_noise((P)*.42)))
#define RAIL_ripple(P,T,R) (.13*float2(sin((P).x*9.+(T)),cos((P).y*7.-(T))))
#endif
#else
// Shared by UE4 material custom nodes. All distances in the shader are metres.
struct RailNoise {
    float hash(float2 p) {
        float3 v=frac(p.xyx*float3(.1031,.103,.0973));
        v+=dot(v,v.yzx+33.33);
        return frac((v.x+v.y)*v.z);
    }
    float noise(float2 p) {
        float2 i=floor(p),u=frac(p);
        u=u*u*(3.0-2.0*u);
        return lerp(lerp(hash(i),hash(i+float2(1,0)),u.x),
                    lerp(hash(i+float2(0,1)),hash(i+1.),u.x),u.y);
    }
    float cloud(float2 p) {
        return .53*noise(p)+.27*noise(p*2.15+11.)+.14*noise(p*4.4-3.)+.06*noise(p*9.);
    }
    float pool(float2 p,float wet) {
        float edge=noise(p*.29)+.17*noise(p*1.6)+.047*noise(p*9.);
        return saturate(wet*3.)*smoothstep(.77,.83,edge+wet*.165);
    }
    float2 ripple(float2 p,float t,float rain) {
        float2 id=floor(p*1.42), q=frac(p*1.42)-.5;
        float age=frac(t*1.47+hash(id));
        q+=.14*(float2(hash(id+9.),hash(id-4.))-.5);
        float r=length(q), d=r-age*.41;
        float ring=cos(d*87.)*saturate(1.-abs(d)*9.)*(1.-age);
        return q/(.01+r)*ring*rain+.1*float2(sin(p.x*11.+t),sin(p.y*8.-t*.7));
    }
};
RailNoise rn;

#ifndef RAIL_noise
#define RAIL_noise rn.noise
#define RAIL_cloud rn.cloud
#define RAIL_hash rn.hash
#define RAIL_pool rn.pool
#define RAIL_ripple rn.ripple
#endif
#endif
