#if ES3_1_PROFILE || COMPILER_HLSLCC
if(Tags.x<19.)return float4(Pigment.rgb*Pigment.rgb,.22);float2 q=Pigment.rg*2.-1.;return float4(float3(.14,.125,.11),saturate(1.-dot(q,q))*.55*(1.-Tags.y));
#else
if(Tags.x<19.)return float4(Pigment.rgb*Pigment.rgb*(1.-Timers.y*.8),Tags.x>8.?.46:.26*saturate(6.-Tags.x));
// Integrate extinction and scattered light through a noisy volume, front to back.
float2 q=Pigment.rg*2.-1.;
float age=Tags.y, seed=Pigment.b*17.;
float chord=sqrt(saturate(1.-dot(q,q)));
if(chord<.02)return 0.;
float T=1.,light=0.;
float2 drift=float2(seed+age*.64,seed*.78-age*1.6);
[unroll]for(int i=0;i<6;i++){
    float z=chord*((i+.5)/3.-1.);
    float3 p=float3(q,z);
    float2 loc=p.xy*2.7+float2(.83,-.59)*z+drift;
    float f=.62*RAIL_noise(loc)+.27*RAIL_noise(loc*2.27-age)+.11*RAIL_noise(loc*5.13);
    float density=saturate((.54-dot(p,p)+.98*(f-.4))*2.2);
    float a=1.-exp(-density*chord*.53);
    light+=T*a*(.42+.4*q.y+.38*f-.16*z);
    T*=1.-a;
}
float3 tint=lerp(float3(.092,.08,.072),float3(.39,.385,.37),age);
return float4(tint*(light/max(.001,1.-T))*(1.-Timers.y*.83),(1.-T)*.78*(1.-smoothstep(.19,1.,age)));

#endif
