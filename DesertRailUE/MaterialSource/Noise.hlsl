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
};
RailNoise rn;
