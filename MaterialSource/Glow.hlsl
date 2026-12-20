#if ES3_1_PROFILE || COMPILER_HLSLCC
return Pigment.rgb*Pigment.rgb*(.06+(abs(Tags.x-2.)<.1?1.32:abs(Tags.x-17.)<.1?Lamps.x*2.7:0.));
#else
float3 world=GetWorldPosition(Parameters).yzx*.01;
world.y-=120.;
float3 pigment=pow(saturate(Pigment.rgb),2.2);
float depth=min(world.z-Bore.x,Bore.y-world.z);
float tunnel=step(.01,Bore.z)*(1.-smoothstep(Bore.z,Bore.z+.6,abs(world.x)))*smoothstep(0.,16.,depth)*step(world.y,7.);
float glow=abs(Tags.x-2.)<.1?1.32:0.;
if(abs(Tags.x-17.)<.1)glow=3.4*Lamps.x;
if(Tags.x< -2.5)glow+=Lamps.x*smoothstep(.9,1.3,world.y)*.055;
if(abs(Tags.x-7.)<.1) return 0.;
float ambient=lerp(.073,.028,Timers.y)*(1.-.94*tunnel);
float3 result=pigment*(glow+ambient)*(1.+LocalFX.x);
if(abs(Tags.x+1.)<.1 && Features.z>.5 && Features.y>.01 && abs(world.y)<.06){
    float3 delta=GetWorldPosition(Parameters)*.01-ReflectEye.xyz;
    float depthZ=dot(delta,ReflectFront.xyz);
    float2 uv=.5+float2(dot(delta,ReflectRight.xyz),-dot(delta,ReflectUp.xyz))*.5/max(.01,depthZ);
    float mask=RAIL_pool(world.xz,Features.y)*smoothstep(0.,.04,min(min(uv.x,1.-uv.x),min(uv.y,1.-uv.y)));
    mask*=smoothstep(.05,.4,depthZ)*(1.-smoothstep(30.,65.,depthZ));
    if(mask>0.){
        uv+=.013*RAIL_ripple(world.xz,Timers.x,Climate.x);
        float3 rgb=Texture2DSampleLevel(WetView,WetViewSampler,saturate(uv),0).rgb;
        float grazing=1.-saturate(abs(delta.z)/max(length(delta),.01));
        result+=min(rgb,2.)*mask*(.14+.52*grazing*grazing);
    }
}
return result;
#endif
