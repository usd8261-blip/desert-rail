#if ES3_1_PROFILE || COMPILER_HLSLCC
return normalize(Parameters.TangentToWorld[2].xyz);
#else
float3 N=normalize(Parameters.TangentToWorld[2].xyz);
float3 P=GetWorldPosition(Parameters)*.01;
float dist=length(P-View.WorldCameraOrigin*.01);
float k=-abs(round(Tags.x));
float2 uv=float2((Tags.x-round(Tags.x))*256.,Tags.y);
float2 dx=ddx(uv),dy=ddy(uv);
float3 px=ddx(P), py=ddy(P);
float3 r1=cross(py,N),r2=cross(N,px);
float det=dot(px,r1);
if(Tags.x<0. && k==-1. && Features.y>.001 && N.z>.98 && dist<55.){
    float pool=RAIL_pool(P.yx,Features.y);
    return normalize(N+float3(RAIL_ripple(P.yx,Timers.x,Climate.x).yx,0.)*.065*pool);
}
if(k> -10. || k< -14. || Features.x<.5 || dist>25.)return N;
// Use the projected UV gradient to give grain and woven fibres a physical relief.
float amp=1.-smoothstep(4.,25.,dist);
float2 slope;
if(k==-12.){
    float2 thread=uv*float2(475.,516.);
    slope=.165*sin(thread)*cos(thread.yx*.5)*(1.-smoothstep(.6,3.,dist));
}else if(k==-11.){
    slope=float2(.019,.12)*(RAIL_noise(uv*float2(4.,87.)+RAIL_noise(uv*2.)*4.)-.5);
}else{
    slope=(float2(RAIL_noise(uv*41.),RAIL_noise(uv*55.+2.))-.5)*.11;
}
float3 grad=(dot(dx,slope)*r1+dot(dy,slope)*r2)*sign(det)/max(1.e-7,abs(det));
return normalize(N-amp*clamp(grad,-.22,.22));

#endif
