float2 uv=GetViewportUV(Parameters);
float3 col=SceneRGB.rgb;
float2 p=uv-.5;
if(Options.z>.5 && LocalFX.z<.5){
    float2 q=float2(uv.x+.14*uv.y,uv.y-Timers.x*1.5)*float2(200.,6.);
    col+=.21*Climate.x*step(.77,rn.hash(floor(q)))*step(.89,frac(q.x))*step(.6,frac(q.y));
    q=uv*float2(82,49)+float2(sin(Timers.x+uv.y*5.),-Timers.x*6.);
    col+=Climate.y*(1.-smoothstep(.02,.15,length(frac(q)-.5)))*step(.72,rn.hash(floor(q)));
}
col*=1.-Grade.x*dot(p,p)*.55;
col+=Grade.y*(rn.hash(Parameters.SvPosition.xy)-.5)*.018;
if(Grade.z>0.) col=dot(col,float3(.3,.59,.11))*float3(1.5,.4,.29);
col=lerp(dot(col,float3(.213,.715,.072)),col,Grading.z);
return ((col-.5)*Grading.y+.5)*Grading.x;