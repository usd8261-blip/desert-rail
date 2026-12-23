float3 ray=-Parameters.CameraVector;
float h=saturate(ray.z);
float2 uv=ray.xy/(h+.22);
float clouds=RAIL_cloud(uv*float2(1.7,3.8)+Timers.x*.006);
float3 day=lerp(float3(1.55,1.05,.64),float3(.085,.29,.58),pow(h,.47));
#if ES3_1_PROFILE || COMPILER_HLSLCC
day=lerp(day,float3(1.8,1.7,1.62),smoothstep(.48,.74,clouds)*Features.x);
#else
float opacity=0.;
float3 scatter=0.;
if(Features.x>.5 && h>.018){
    float3 wind=float3(Timers.x*.008,Timers.x*.002,0.);
    float stride=.85/12.;
    [loop] for(int i=0;i<12;i++){
        float z=(float(i)+.5)/12.;
        float3 v=ray*((1.+z*.85)/max(.1,h))+wind;
        float cap=smoothstep(.0,.28,z)*(1.-smoothstep(.54,1.,z));
        float shape=rn.cloud(v.xy*1.35+z*.12);
        float erosion=lerp(rn.noise(v.xy*8.+floor(z*4.)),rn.noise(v.xy*8.+floor(z*4.)+1.),frac(z*4.));
        float rho=saturate((shape+.15*erosion+.19*cap-.75+.16*Climate.x)*6.)*cap;
        float shadow=saturate((rn.noise(v.xy*1.35+SunRay.xy*.23)-.35)*1.6)*(1.-z);
        float a=(1.-opacity)*(1.-exp(-rho*stride*7./max(h,.25)));
        scatter+=a*lerp(float3(1.65,1.57,1.49),float3(.27,.34,.45),saturate(shadow+.46*(1.-z)+.35*Climate.x));
        opacity+=a;
        if(opacity>.99)break;
    }
    day=lerp(day,day*(1.-opacity)+scatter,smoothstep(.02,.17,h));
}
#endif
float s=saturate(dot(ray,SunRay.xyz));
day+=float3(1,.75,.49)*(pow(s,35.)*1.3+smoothstep(.9994,.9997,s)*18.);
float moon=smoothstep(.9993,.9996,dot(ray,normalize(float3(.91,.31,.26))));
float3 night=lerp(float3(.031,.055,.091),float3(.002,.006,.02),sqrt(h));
float2 star=float2(atan2(ray.y,ray.x),h)*90.;
night+=step(.974,RAIL_hash(floor(star)))*(1.-smoothstep(.01,.13,length(frac(star)-.5)))*.46;
night+=moon*lerp(float3(.6,.78,1.),float3(1.,.04,.02),Lamps.z);
#if !ES3_1_PROFILE && !COMPILER_HLSLCC
night=night*(1.-opacity)+scatter*.024;
#endif
return lerp(day,night,Timers.y)*(1.-.6*Climate.x)+LocalFX.x;
