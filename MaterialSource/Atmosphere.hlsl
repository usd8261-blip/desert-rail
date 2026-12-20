float2 uv=GetViewportUV(Parameters);
float3 col=SceneRGB.rgb;
float2 p=uv-.5;
if(Options.z>.5 && LocalFX.z<.5){
    float2 q;
    [unroll]for(int i=0;i<2;i++){
        q=float2(uv.x+.14*uv.y,uv.y-Timers.x*(1.21+.53*i))*float2(112.+i*91.,7.+4.*i);
        q.y+=RAIL_hash(floor(q.xx))*13.;
        float seed=RAIL_hash(floor(q));
        float dx=abs(frac(q.x)-.5);
        float drop=(1.-smoothstep(.008,.102,dx))*smoothstep(.12,.77,frac(q.y))*(1.-smoothstep(.77,.85,frac(q.y)));
        col+=.19*Climate.x*smoothstep(.71,.99,seed)*drop;
    }
    q=uv*float2(82,49)+float2(sin(Timers.x+uv.y*5.),-Timers.x*6.);
    col+=Climate.y*(1.-smoothstep(.02,.15,length(frac(q)-.5)))*step(.72,RAIL_hash(floor(q)));
}
col*=1.-Grade.x*dot(p,p)*.55;
col+=Grade.y*(RAIL_hash(Parameters.SvPosition.xy)-.5)*.018;
if(Grade.z>0.) col=dot(col,float3(.3,.59,.11))*float3(1.5,.4,.29);
col=lerp(dot(col,float3(.213,.715,.072)),col,Grading.z);
return ((col-.5)*Grading.y+.5)*Grading.x;