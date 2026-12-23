float2 xy=GetWorldPosition(Parameters).yx*.01;
bool flood=xy.x>0.;
float2 p=flood?float2(xy.x-45.,frac((xy.y+Geo.x-1696.+1140.)/2280.)*2280.-1140.):xy-Lake.xy;
float2 q=p/(flood?float2(25.,27.):float2(13.,12.));
float theta=atan2(q.y,q.x+.00001);
float radius=length(q)/(1.+.035*sin(5.*theta)+.018*cos(9.*theta));
float depth=flood?clamp(GetWorldPosition(Parameters).z*.01-120.,0.,.48):3.9*saturate(1.-radius*radius);
float t=Timers.x;
float2 bed=p+sin(.95*p.yx+t*.8)*.16;
float pattern=RAIL_noise(bed*1.4+t*.32)+RAIL_noise(bed*2.1-t*.38);
float caustic=pow(saturate(1.-abs(pattern-1.)),13.);
float3 bottom=float3(.43,.29,.12)*(.76+.33*RAIL_noise(bed*9.)+.36*caustic*Features.x);
float3 water=lerp(float3(.006,.084,.085),bottom,exp(-depth*float3(1.4,.74,.6)));
if(flood){
    float silt=RAIL_cloud(bed*.56);
    float2 post=float2(abs(p.y)-2.,frac((xy.x-18.)*.25)*4.-2.);
    float contact=1.-smoothstep(.1,.67,length(post));
    float3 shallow=lerp(float3(.088,.064,.029),float3(.22,.165,.075),silt);
    float3 deep=lerp(float3(.012,.061,.061),float3(.035,.117,.094),silt);
    water=lerp(shallow,deep,smoothstep(.02,.46,depth))*(1.-contact*.48);
    float rim=1.-smoothstep(.01,.085,abs(depth-.1+.045*sin(t*1.27+p.y*2.7)));
    float foam=smoothstep(.54,.79,RAIL_noise(p*5.+t*.21));
    water+=float3(.15,.16,.12)*foam*(rim+contact*.64);
    return float4(water,lerp(.48,.235+.085*Climate.x,Features.z));
}
float surf=1.-smoothstep(0.,.31,depth+.07*sin(t*2.4+theta*14.));
water=lerp(water,float3(.67,.62,.47),surf*RAIL_noise(p*6.+t*.45)*(flood?.1:.58));
return float4(water,lerp(.54,.075+.065*Climate.x,Features.z));
