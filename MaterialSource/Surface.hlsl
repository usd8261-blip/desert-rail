#if ES3_1_PROFILE || COMPILER_HLSLCC
float3 P=GetWorldPosition(Parameters).xyz*.01;
float k=round(Tags.x);
if(k==7.)return float4(Texture2DSampleLevel(Portrait,PortraitSampler,Pigment.rg,0).rgb,.7);
float2 uv=abs(k)>=10.?float2((Tags.x-k)*256.,Tags.y):P.xy+P.z*.7;
float3 color=Pigment.rgb;
float r=.64;
float f=RAIL_noise(uv*1.6);
if(k==-1.||k==-2.){
    float zone=frac((P.x+Geo.x)/2280.)*2280.;
    color=zone<455.?color:zone<885.?float3(.34,.44,.21):zone<1370.?float3(.74,.37,.18):zone<1820.?float3(.33,.37,.19):float3(.89,.93,.97);
    r=lerp(.88,.16,Features.y*f);
}else if(abs(k)==11.)f=.5+.36*sin(uv.y*68.+f*4.);
else if(abs(k)==10.||abs(k)==13.||abs(k)==14.)r=.36;
color*=.87+.22*f;
return float4(color*color,r);
#else
float3 world=GetWorldPosition(Parameters).yzx*.01;
world.y-=120.;
float3 n=normalize(Parameters.TangentToWorld[2].yzx);
float kind=Tags.x;
float3 raw=Pigment.rgb;
if(abs(kind-7.)<.1) return float4(Texture2DSampleLevel(Portrait,PortraitSampler,raw.rg,0).rgb,.66);
float dist=length(GetWorldPosition(Parameters)-View.WorldCameraOrigin)*.01;
bool terrain=kind<-.5 && kind> -2.5;
float materialId=-abs(round(kind));
bool train=kind< -2.5;
bool detailed=materialId<=-10. && materialId>=-14.;
float2 localUV=float2((kind-round(kind))*256.,Tags.y);
float3 pos=world;
pos.z+=Geo.z;
if(train){
    float2 delta=world.xz-Track.xy;
    float2 side=float2(cos(Track.z),-sin(Track.z));
    pos.xz=float2(dot(delta,side),dot(delta,float2(-side.y,side.x)));
}
float2 p=pos.xz+pos.y*float2(.71,.47);
if(detailed)p=localUV;
float fine=Features.x*(1.-smoothstep(15.,70.,dist));
float broad=RAIL_noise(p*.135)-.5;
float grit=fine*(RAIL_noise(p*26.)-.5);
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
    float phase=dot(p,float2(6.7,2.1))+RAIL_noise(p*.47)*5.5;
    float layers=sin(world.y*5.2+broad*1.9+RAIL_noise(p*.31));
    float gravel=smoothstep(.26,.46,grit)*smoothstep(0.,.3,broad);
    float stripe=sin(phase)+.27*sin(2.*phase);
    textureScale+=lerp(.091*layers,.045*stripe*fine,sand)+.16*(RAIL_noise(p*1.62)-.5)-gravel*.27;
    raw=lerp(raw,float3(.9,.71,.44),sand*smoothstep(0.,.46,broad)*.43);
    pool=max(pool,RAIL_pool(world.xz,Features.y)*smoothstep(.98,1.,n.y));
    roughness=lerp(.9,.055,pool);
    raw*=1.-.39*pool;
} else if(detailed && fine>0.) {
    float2 uv=localUV;
    float micro=1.-smoothstep(1.,8.,dist);
    if(materialId==-11.){
        float knot=RAIL_noise(uv*float2(1.7,4.2));
        float w=uv.y+.039*knot+.009*RAIL_noise(uv*6.);
        float vein=RAIL_noise(float2(uv.x*2.,w*93.));
        float pore=RAIL_noise(float2(uv.x*13.,w*326.));
        float band=sin(w*103.+RAIL_noise(uv*float2(.7,4.))*9.+vein);
        textureScale+=fine*(.34*(vein-.5)+.11*band+.27*(pore-.5)*micro+.21*(knot-.5));
        raw*=float3(1.,.96,.89);
        roughness=.66+.15*vein;
    }else if(materialId==-12.){
        float2 thread=uv*float2(475.,516.);
        float weave=dot(sin(thread),cos(thread.yx*.5));
        float fold=RAIL_noise(uv*float2(5.,21.)+RAIL_noise(uv*4.)*2.);
        float2 twill=uv*float2(153.,176.);
        float yarn=sin(twill.x+twill.y)*cos(twill.x-twill.y*.5);
        textureScale+=.17*yarn*(1.-smoothstep(.85,4.,dist));
        textureScale+=fine*(.15*weave*(1.-smoothstep(.6,3.,dist))+.24*(fold-.5)+grit*.15);
        roughness=.94;
    }else{
        float stain=RAIL_cloud(uv*3.);
        float wear=smoothstep(.57,.81,stain+grit*.24);
        float scratch=smoothstep(.76,.92,RAIL_noise(uv*float2(4.,257.)+uv.x*.84))*micro;
        float brushed=RAIL_noise(uv*float2(7.,137.));
        float brass=materialId==-13.?1.:0.;
        raw=lerp(raw,lerp(float3(.43,.218,.088),float3(.12,.32,.28),brass),wear*.51*fine);
        raw=lerp(raw,float3(.75,.72,.67),.39*scratch);
        textureScale+=fine*(.33*(stain-.5)+.23*(brushed-.5)*micro);
        roughness=lerp(.34,.22,brass)+wear*.46+.14*(brushed-.5);
    }
} else if(fine>0.) {
    float2 uv=abs(n.y)>.68 ? pos.xz:float2(abs(n.z)>abs(n.x)?pos.x:pos.z,pos.y);
    float fibers=RAIL_noise(uv*float2(2.1,43.)+RAIL_noise(uv*2.7)*1.8);
    float rings=sin(uv.y*82.+fibers*3.+RAIL_noise(uv*1.9)*5.);
    float patina=smoothstep(.53,.88,RAIL_noise(uv*3.1)+grit*.32);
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
roughness=lerp(roughness,min(roughness,.17),wet);
if(abs(kind-4.)<.1){
    float streak=RAIL_noise(float2(world.z*58.,world.y*15.+Timers.x*3.2))*(1.-abs(n.y));
    raw=lerp(float3(.19,.012,.02),float3(.48,.043,.037),RAIL_noise(world.xz*17.+world.y*5.)-.19*streak);
    roughness=.3-.22*streak;
}
if(abs(kind-15.)<.1) return float4(raw*raw,.87);
if(abs(kind-16.)<.1) return float4(raw*raw*(.46+grit*.28),.38);
return float4(pow(saturate(raw*textureScale),2.15),saturate(roughness));
#endif
