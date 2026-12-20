float2 uv=Tags.x>7.5?Pigment.xy:GetWorldPosition(Parameters).xz*.01;
float2 cell=uv*float2(28,16);
cell.y+=Timers.x*(.45+RAIL_hash(floor(cell.xx)));
float bead=(1.-smoothstep(.06,.17,length(frac(cell)-.5)))*Options.y*max(Climate.x,Climate.y);
return float4(float3(.48,.65,.78)*(1.-Timers.y*.8)+bead*.4,(Tags.x>7.5?0.:.12)+bead*.42);