float3 world=GetWorldPosition(Parameters).yzx*.01;
world.y-=120.;
float3 n=normalize(Parameters.TangentToWorld[2].yzx);
float kind=Tags.x;
float3 raw=Pigment.rgb;
if(abs(kind-7.)<.1) return float4(Texture2DSampleLevel(Portrait,PortraitSampler,raw.rg,0).rgb,.66);
float dist=length(GetWorldPosition(Parameters)-View.WorldCameraOrigin)*.01;
bool terrain=kind<-.5 && kind> -2.5;
bool train=kind< -2.5;
float3 pos=world;
pos.z+=Geo.z;
if(train){
    float2 delta=world.xz-Track.xy;
    float2 side=float2(cos(Track.z),-sin(Track.z));
    pos.xz=float2(dot(delta,side),dot(delta,float2(-side.y,side.x)));
}
float2 p=pos.xz+pos.y*float2(.71,.47);
float fine=Features.x*(1.-smoothstep(15.,70.,dist));
float broad=rn.noise(p*.135)-.5;
float grit=fine*(rn.noise(p*26.)-.5);
float textureScale=1.+broad*.115+grit*.15;
float steel=1.-smoothstep(.015,.105,raw.r-raw.b);
float roughness=.8-.36*steel;
if(terrain){
    float zone=frac((world.z+Geo.x+12.*broad)/2280.)*2280.;
    float trees=smoothstep(415.,493.,zone)*(1.-smoothstep(869.,955.,zone));
    float canyon=smoothstep(869.,955.,zone)*(1.-smoothstep(1330.,1406.,zone));
    float marsh=smoothstep(1330.,1406.,zone)*(1.-smoothstep(1785.,1860.,zone));
    float snow=smoothstep(1785.,1860.,zone)*(1.-smoothstep(2220.,2280.,zone));
    float sand=(1.-smoothstep(.2,.8,-kind-1.+.46*(1.-n.y)))*saturate(1.-trees-canyon-marsh-snow);
    raw=lerp(raw,float3(.34,.44,.21)+broad*.19,trees);
    raw=lerp(raw,float3(.74,.37,.18),canyon);
    float pool=marsh*smoothstep(.04,.21,broad)*step(6.5,abs(world.x))*step(world.y,.04);
    raw=lerp(raw,float3(.33,.37,.19),marsh);
    raw=lerp(raw,float3(.13,.25,.24),pool);
    raw=lerp(raw,lerp(float3(.29,.32,.35),float3(.91,.94,.98),smoothstep(.39,.75,n.y+grit*.09)),snow);
    float phase=dot(p,float2(6.7,2.1))+rn.noise(p*.47)*5.5;
    float layers=sin(world.y*5.2+broad*1.9+rn.noise(p*.31));
    float gravel=smoothstep(.26,.46,grit)*smoothstep(0.,.3,broad);
    float stripe=sin(phase)+.27*sin(2.*phase);
    textureScale+=lerp(.091*layers,.045*stripe*fine,sand)+.16*(rn.noise(p*1.62)-.5)-gravel*.27;
    raw=lerp(raw,float3(.9,.71,.44),sand*smoothstep(0.,.46,broad)*.43);
    pool=max(pool,Features.y*smoothstep(.61,.73,rn.noise(p*.43)+.13*rn.noise(p*2.7))*smoothstep(.97,1.,n.y));
    roughness=lerp(.9,.055,pool);
    raw*=1.-.39*pool;
} else if(fine>0.) {
    float2 uv=abs(n.y)>.68 ? pos.xz:float2(abs(n.z)>abs(n.x)?pos.x:pos.z,pos.y);
    float fibers=rn.noise(uv*float2(2.1,43.)+rn.noise(uv*2.7)*1.8);
    float rings=sin(uv.y*82.+fibers*3.+rn.noise(uv*1.9)*5.);
    float patina=smoothstep(.53,.88,rn.noise(uv*3.1)+grit*.32);
    raw=lerp(raw,float3(.41,.22,.12),patina*steel*.39*fine);
    textureScale+=fine*lerp(.21*(fibers-.5)+.055*rings,.085*grit-.1*patina,steel);
    roughness+=patina*steel*.36;
}
if(train){
    float dust=Lamps.y*clamp(.35+.46*max(n.y,0.)+.4*broad+.25*grit,0.,.91);
    raw=lerp(raw,float3(.75,.54,.33),dust);
    roughness=lerp(roughness,.9,dust);
}
float wet=Climate.x*saturate(n.y)*smoothstep(-.3,.22,broad);
raw*=1.-.21*wet;
roughness=lerp(roughness,.12,wet);
if(abs(kind-4.)<.1){
    float streak=rn.noise(float2(world.z*58.,world.y*15.+Timers.x*3.2))*(1.-abs(n.y));
    raw=lerp(float3(.19,.012,.02),float3(.48,.043,.037),rn.noise(world.xz*17.+world.y*5.)-.19*streak);
    roughness=.3-.22*streak;
}
return float4(pow(saturate(raw*textureScale),2.15),saturate(roughness));