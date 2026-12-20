float2 p=GetWorldPosition(Parameters).yx*.01;
float t=Timers.x;
float2 a=float2(1.7,.8), b=float2(-1.3,2.7);
float2 slope=a*.028*cos(dot(p,a)-t*2.3)+b*.016*cos(dot(p,b)+t*2.9);
float2 flow=p*float2(2.4,4.7);
slope+=Features.x*.12*(float2(RAIL_noise(flow+t*.71),RAIL_noise(flow.yx*1.7-t*.83))-.5);
slope*=.78+.48*Climate.z+.34*Climate.x;
return normalize(float3(-slope.y,-slope.x,1.));