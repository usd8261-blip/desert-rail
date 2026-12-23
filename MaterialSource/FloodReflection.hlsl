float3 world=GetWorldPosition(Parameters)*.01;
if(world.y<=0. || Features.z<.5)return float3(0.,0.,0.);
float2 p=world.xy;
float t=Timers.x;
float shore=smoothstep(.03,.46,world.z-120.);
float grazing=1.-saturate(abs(Parameters.CameraVector.z));
float fresnel=.043+.64*pow(grazing,4.);
float2 ripple=float2(sin(dot(p,float2(.8,1.7))-t*2.3),cos(dot(p,float2(2.7,-1.3))+t*2.9));
ripple+=1.55*(float2(RAIL_noise(p*float2(1.1,4.2)+t*.51),RAIL_noise(p.yx*float2(4.4,1.7)-t*.63))-.5);
ripple+=Climate.x*2.1*RAIL_ripple(p,t,1.);
float3 sky=lerp(float3(.35,.52,.67),float3(.035,.065,.114),Timers.y);
float3 reflection=sky*(.68+.12*ripple.y);
#if !ES3_1_PROFILE && !COMPILER_HLSLCC
if(Flood.x>.5){
    float3 delta=world-ReflectEye.xyz;
    float forwardZ=dot(delta,ReflectFront.xyz);
    float2 uv=.5+float2(dot(delta,ReflectRight.xyz),-dot(delta,ReflectUp.xyz))*.5/max(.01,forwardZ);
    float fade=smoothstep(.0,.055,min(min(uv.x,1.-uv.x),min(uv.y,1.-uv.y)));
    float2 offset=float2(.0026,.0063)*ripple*(.58+.51*shore+.35*Climate.x);
    float2 tap=saturate(uv+offset);
    float2 blur=float2(.0013,.0021)*(.75+Climate.x);
    float3 rgb=Texture2DSampleLevel(FloodView,FloodViewSampler,tap,0).rgb*.5;
    rgb+=Texture2DSampleLevel(FloodView,FloodViewSampler,saturate(tap+blur),0).rgb*.25;
    rgb+=Texture2DSampleLevel(FloodView,FloodViewSampler,saturate(tap-blur),0).rgb*.25;
    reflection=lerp(reflection,min(rgb,2.)*float3(.84,.94,.98),fade*smoothstep(.02,.42,forwardZ));
}
#endif
return reflection*fresnel*(.07+.93*shore)*(1.-.33*Climate.x);