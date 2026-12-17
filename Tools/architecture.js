// Bake native UE rail geometry and its matching walk boundaries. Run node Tools/architecture.js.
'use strict'
const fs = require('node:fs'), path = require('node:path')
const root = path.join(__dirname,'..')
const ink=0x202c30,iron=0x39464a, steel=0x687579, sand=0xdab881,
  cream=0xf5dfb1, white=0xeee9da, teal=0x286461, red=0x963c2b, gold=0xf5ab33,
  roof=0x384849, wood=0x714532, oak=0xaa7144, stone=0x928e7d, light=0xffc364
const add=(a,b)=>a.map((x,i)=>x+b[i]), sub=(a,b)=>a.map((x,i)=>x-b[i])
const mul=(a,k)=>a.map(x=>x*k), unit=a=>mul(a,1/Math.hypot(...a))
const cross=([x,y,z],[i,j,k])=>[y*k-z*j,z*i-x*k,x*j-y*i]
const sides=[-1,1]
let data=Buffer.alloc(10000000), offset=0, transform=p=>p, bounds=[], regions=[]
function local(x,y,z,quarter,fn){
  const old=transform
  const c=Math.round(Math.cos(quarter*Math.PI/2)),s=Math.round(Math.sin(quarter*Math.PI/2))
  transform=([a,b,h])=>old([x+a*c-b*s,y+a*s+b*c,z+h])
  fn()
  transform=old
}
function face(color,points,tag=0){
  const p=points.map(transform),n=unit(cross(sub(p[1],p[0]),sub(p[2],p[0])))
  if(!Number.isFinite(n[0])||color===undefined)throw Error(JSON.stringify(p))
  for(const i of p.length===4?[0,1,2,0,2,3]:[0,1,2]){
    for(let j=0;j<3;j++){
      data.writeFloatLE(p[i][j],offset+4*j)
      data.writeInt8(Math.round(n[j]*127),offset+12+j)
    }
    data[offset+15]=tag
    data.writeUInt32BE(color*256+255,offset+16)
    offset+=20
  }
}
function prism(p,a,b,h,c,t){
  const q=add(p,a),r=add(q,b),s=add(p,b)
  for(const [u,v] of [[p,q],[q,r],[r,s],[s,p]]) face(c,[u,v,add(v,h),add(u,h)],t)
  face(c,[s,r,q,p],t)
  face(c,[p,q,r,s].map(v=>add(v,h)),t)
}
function box(x,y,z,w,d,h,c,t){
  prism([x-w/2,y-d/2,z],[w,0,0],[0,d,0],[0,0,h],c,t)
}
function region(x,y,w,d,shelter=false){
  const a=transform([x-w/2,y-d/2,0]),b=transform([x+w/2,y+d/2,0])
  bounds.push([Math.min(a[0],b[0]),Math.min(a[1],b[1]),Math.max(a[0],b[0]),Math.max(a[1],b[1]),+shelter])
}
function solid(x,y,z,w,d,h,c){
  box(x,y,z,w,d,h,c)
  region(x,y,w,d)
}
function beam(a,b,w,c,d=w){
  const h=sub(b,a),u=unit(cross(h,Math.hypot(h[0],h[1])?[0,0,1]:[1,0,0]))
  const v=mul(unit(cross(h,u)),d),r=mul(u,w)
  prism(sub(a,mul(add(v,r),.5)),r,v,h,c)
}
function round(x,y,z,r,h,c,k=12,top=r,t=0){
  const p=(j,a,b)=>[x+a*Math.cos(j*2*Math.PI/k),y+a*Math.sin(j*2*Math.PI/k),z+b]
  for(let i=0;i<k;i++){
    const a=p(i,top,h),b=p(i+1,top,h)
    face(c,[p(i,r,0),p(i+1,r,0),b,a],t)
    face(c,[a,b,[x,y,z+h]],t)
  }
}
function panel(x,y,z,w,h,c,t){
  face(c,[[x-w/2,y,z],[x+w/2,y,z],[x+w/2,y,z+h],[x-w/2,y,z+h]],t)
}
function paint(x,y,z,w,d,c,t){
  face(c,[[x-w/2,y-d/2,z],[x+w/2,y-d/2,z],[x+w/2,y+d/2,z],[x-w/2,y+d/2,z]],t)
}
function save(name,kind){
  console.log(name,offset/20,'vertices',bounds.length,'areas')
  fs.writeFileSync(path.join(root,'Content/RailData',name+'.mesh'),data.subarray(0,offset))
  regions.push([kind,bounds])
  bounds=[];offset=0
}
function finish(){
  let lines=['// Generated alongside Content/RailData by Tools/architecture.js','#pragma once',
    'struct FBuildingArea { float Left, Front, Right, Back; bool Shelter; };',
    'inline TArrayView<const FBuildingArea> BuildingAreas(int Kind)','{','    switch(Kind){']
  for(const [id,list] of regions){
    if(!list.length)continue
    lines.push('    case '+id+': {','        static const FBuildingArea Areas[]={')
    for(const a of list) lines.push('            {'+a.slice(0,4).map(n=>n.toFixed(3)+'f').join(',')+','+!!a[4]+'},')
    lines.push('        };','        return MakeArrayView(Areas);','    }')
  }
  lines.push('    default: return {};','    }','}','')
  fs.writeFileSync(path.join(root,'Source/DesertRail/RailArchitecture.h'),lines.join('\n'))
}
// Track-facing signs read from +X to -X.
const font={Ч:[17,17,17,15,1,1,1],
  А:[14,17,17,31,17,17,17],Б:[31,16,16,30,17,17,30],В:[30,17,17,30,17,17,30],
  Г:[31,16,16,16,16,16,16],Е:[31,16,16,30,16,16,31],З:[30,1,1,14,1,1,30],
  И:[17,17,19,21,25,17,17],К:[17,18,20,24,20,18,17],Л:[15,9,9,9,9,9,17],
  М:[17,27,21,17,17,17,17],Н:[17,17,17,31,17,17,17],О:[14,17,17,17,17,17,14],
  П:[31,17,17,17,17,17,17],Р:[30,17,17,30,16,16,16],С:[15,16,16,16,16,16,15],
  Т:[31,4,4,4,4,4,4],У:[17,17,17,15,1,1,14],Ь:[16,16,16,30,17,17,30],
  0:[14,17,17,17,17,17,14],7:[31,1,2,4,8,8,8]
}
function sign(x,y,z,text,size,c=cream,t=0){
  const u=size/7
  for(let i=0;i<text.length;i++)font[text[i]].forEach((bits,j)=>{
    for(let k=0;k<5;k++)if(bits&(16>>k)){
      let end=k
      while(end<4&&(bits&(16>>(end+1))))end++
      panel(x+((text.length*6-2)/2-i*6-(k+end)/2)*u,y,z+u*(6-j),(end-k+1)*u,u,c,t)
      k=end
    }
  })
}
function crate(x,y,z,r=.92){
  solid(x,y,z,r,r,r,oak)
  for(const s of sides)box(x,y,z+r*(s>0?.83:.09),r*1.04,r*1.04,.08,wood)
  beam([x-r*.45,y-r*.52,z+.1],[x+r*.45,y-r*.52,z+r-.1],.045,sand,.085)
}
function bench(x,y,z){
  for(const s of sides)box(x+s*.88,y,z,.11,.5,.5,iron)
  for(let j=0;j<3;j++)box(x,y-.2+j*.2,z+.5,2.4,.175,.07,oak)
  box(x,y+.26,z+.62,2.4,.08,.36,wood)
}
function windowFrame(x,y,z,w,h,trim,broken=false){
  for(const s of sides){
    box(x+s*w/2,y,z-.05,.105,.27,h+.1,trim)
    box(x,y,z+(s>0?h:0)-.055,w+.24,.32,.11,trim)
  }
  box(x,y,z,.055,.09,h,trim)
  box(x,y,z+h*.66,w,.09,.055,trim)
  if(!broken)panel(x,y,z,w,h,0x699899,6)
  else {
    face(0x7d9795,[[x-w/2,y,z],[x+.2,y,z],[x-w/2,y,z+h*.68]],6)
    beam([x-w*.58,y-.17,z+.24],[x+w*.58,y-.17,z+.72],.06,wood,.16)
  }
}
function gable(w,d,z,h,c,trim,wall){
  for(const s of sides){
    face(wall,[[-w/2,s*d/2,z],[w/2,s*d/2,z],[0,s*d/2,z+h]])
    const e=s*(w/2+.39)
    prism([0,-d/2-.45,z+h],[e,0,-h-.16],[0,d+.9,0],[0,0,.13],c)
    for(const a of sides)beam([0,a*(d/2+.45),z+h+.04],[e,a*(d/2+.45),z-.12],.16,trim,.18)
    for(let j=-Math.floor(d/1.2);j<=d/1.2;j++)beam([0,j*.6,z+h+.13],[e,j*.6,z-.03],.032,iron)
  }
  box(0,0,z+h+.12,.23,d+1,.12,iron)
}
function house(v){
  const wall=[0xbe8256,0x67938a,0xd7b783][v], trim=[cream,0xe9d5a5,0x35565a][v]
  const tile=[0x476965,0x9b4832,0x615551][v], peak=[1.93,1.42,2.38][v]
  region(0,0,6.6,6.6,true)
  box(0,0,-.17,7,7,.21,wood)
  for(let i=-9;i<=9;i++)paint(i*.36,0,.043,.35,6.64,i%3?oak:0x98633f)
  for(let j=0;j<4;j++)local(0,0,0,j,()=>{
    const door=j===0, shift=door?2.08:1.55
    const piece=(x,w)=>solid(x,-3.35,0,w,.22,3.2,wall)
    if(door)for(const s of sides)piece(s*1.15,.66)
    else piece(0,1.9)
    for(const s of sides){
      const x=s*shift
      piece(s*(3.46+shift+.6)/2,3.46-shift-.6)
      solid(x,-3.35,0,1.2,.22,1,wall)
      box(x,-3.35,2.38,1.2,.22,.82,wall)
      windowFrame(x,-3.35,1,1.2,1.38,trim,(s+j+v)%4===0)
      if(!j)box(x+s*.87,-3.5,1,.43,.09,1.38,tile)
    }
    if(door){
      box(0,-3.35,2.47,1.64,.22,.73,wall)
      box(0,-3.44,2.41,1.94,.27,.15,trim)
      for(const s of sides)box(s*.84,-3.44,0,.14,.26,2.47,trim)
      box(.87,-2.62,.06,.085,1.43,2.33,wood)
      box(.81,-2.12,1.1,.12,.1,.1,gold)
    }
    for(const s of sides){
      box(s*3.35,-3.41,0,.2,.24,3.23,trim)
      box(s*2.15,-3.46,.04,2.57,.14,.37,stone)
      for(let i=0;i<5;i++)panel(s*2.16,-3.465,.49+.104*i,2.47,.012,wood)
    }
    box(0,-3.42,2.99,7,.22,.19,trim)
  })
  gable(6.94,6.88,3.2,peak,tile,trim,wall)
  panel(0,-3.46,3.44,.85,.61,iron)
  for(let j=0;j<4;j++)box(0,-3.49,3.45+.16*j,.94,.13,.06,trim)
  box(1.86,1.62,3.25,.62,.65,peak+.46,red)
  box(1.86,1.62,3.52+peak,.76,.76,.13,wood)
  const span=[2.92,1.44,2.52][v]
  box(0,-4.29,-.09,span*2+.6,1.8,.18,oak)
  prism([-span-.33,-5.27,2.66],[span*2+.66,0,0],[0,1.87,.35],[0,0,.13],tile)
  box(0,-5.26,2.56,span*2+.67,.14,.19,trim)
  for(const s of sides){
    solid(s*span,-5,.08,.17,.17,2.58,trim)
    beam([s*span,-5,1.93],[s*(span-.66),-5,2.61],.11,trim)
    if(v!==1){
      box(s*(span+1)/2,-5,.84,span-1,.14,.12,trim)
      for(let j=0;j<6;j++)box(s*(1+j*(span-1)/6),-5,.08,.064,.08,.79,trim)
    }
  }
  box(0,-4.84,2.24,.2,.2,.34,light,2)
  box(0,-4.84,2.51,.34,.34,.1,iron)
  solid(-2.48,1.78,.04,1.26,2.26,.43,wood)
  box(-2.48,1.78,.47,1.23,2.23,.2,cream)
  box(-2.48,1.41,.67,1.25,1.51,.085,tile)
  box(-2.48,2.55,.67,.95,.53,.14,white)
  for(const s of sides)box(2.42+s*.68,2.86,0,.08,.54,2.34,wood)
  region(2.42,2.86,1.4,.54)
  for(let i=0;i<5;i++){
    box(2.42,2.86,.19+i*.5,1.4,.54,.07,oak)
    if(i<4)box(2.23+(i%2)*.44,2.85,.26+i*.5,.34,.32,.31,i%2?teal:red)
  }
  paint(0,.22,.051,3,2,red)
  for(const s of sides)paint(0,.22+s*.86,.055,2.83,.07,sand)
}
for(let v=0;v<3;v++){
  house(v)
  save(['house0','cottage1','cottage2'][v],[0,20,21][v])
}
function tower(){
  for(let i=0;i<4;i++)local(0,0,0,i,()=>{
    solid(1.8,-1.8,0,.38,.38,6.42,wood)
    for(let n=0;n<2;n++){
      box(0,-1.8,n*3+.6,4,.28,.24,wood)
      for(const s of sides)beam([1.8*s,-1.8,n*3+.6],[-1.8*s,-1.8,n*3+3.45],.16,oak)
    }
  })
  box(0,0,6.2,5.25,5.25,.37,wood)
  round(0,0,6.56,2.47,4.35,0x547b76,20)
  for(let i=0;i<5;i++)round(0,0,6.6+i,2.51,.14,iron,20)
  round(0,0,10.88,2.81,1.6,red,20,.17)
  round(0,0,12.4,.32,.38,iron)
  for(const s of sides)box(s*.36,-2.75,0,.09,.09,7,iron)
  for(let i=0;i<19;i++)box(0,-2.75,i*.36,.76,.11,.08,steel)
  round(1.24,-2.34,0,.18,6.44,iron)
  box(1.24,-2.76,1.26,.31,1,.31,iron)
  box(1.24,-3.14,1.07,.34,.32,.22,steel)
  round(1.24,-2.89,1.59,.3,.085,red)
}
tower()
save('house1',1)
function warning(x,y,z,w,h){
  panel(x,y,z,w,h,ink)
  const count=Math.floor(w/(h*1.5))
  for(let i=0;i<count;i++){
    const a=x-w/2+w*i/count,b=w/count
    face(gold,[[a,y-.018,z],[a+b*.51,y-.018,z],[a+b,y-.018,z+h],[a+b*.49,y-.018,z+h]])
  }
}
function bunker(){
  // Terrain opening spans two grid cells across and three down.
  prism([-4,16,-.19],[8,0,0],[0,12,-4],[0,0,.21],stone)
  for(let i=0;i<24;i++)box(0,16.25+i*.5,-.153-i/6,7.99,.5,.13,0x797970)
  for(const s of sides){
    solid(s*4.38,22,-4,.79,12,4.89,stone)
    box(s*4.38,22,.86,.92,12,.2,iron)
    for(const a of [1,3.65])beam([s*a,16,.12],[s*a,28,-3.88],.095,gold,.045)
    beam([s*3.72,16,1.12],[s*3.72,28,-2.88],.09,red)
    for(let i=0;i<=6;i++)box(s*3.72,16+i*2,-i*2/3,.07,.07,1.15,red)
    solid(s*5.64,20,-4,3.34,2,8.35,0x74776e)
    box(s*5.64,18.96,.28,2.71,.19,3.61,iron)
    for(let j=0;j<12;j++)box(s*5.64,18.8,.43+j*.28,2.51,.22,.124,steel)
    box(s*3.81,19.5,-1.35,.35,1.26,5.39,ink)
    box(s*3.78,18.84,.9,.14,.09,2.46,gold)
    box(s*4.51,18.62,2.94,.29,.26,.56,0xff461a,2)
    solid(s*6.37,26,-4,4.77,10.1,7.06,stone)
    for(let j=0;j<4;j++){
      solid(s*(9+j*2.3),22+j*.8,0,2.4,6,3.66-j*.77,0x686b61)
    }
    solid(s*8.46,39,-4,.92,18,6,stone)
    solid(s*5.25,28,-4,5.5,.9,6,iron)
    box(s*3.41,27.43,-4,1.72,.35,3.7,teal)
    warning(s*3.41,27.23,-2.46,1.68,.37)
    for(let j=0;j<4;j++){
      const y=30+j*5
      box(s*7.7,y,-4,.72,.56,3.8,iron)
      box(s*7.93,y,-3.99,.2,4.98,1.28,teal)
      box(s*7.88,y,-2.58,.23,4.98,.11,gold)
      box(s*3.36,y,-.61,2.73,.26,.12,light,2)
    }
    for(let i=0;i<3;i++)box(s*(5.2+.49*i),38,-.88,.27,19,.3,i===0?red:steel)
    for(let i=0;i<5;i++){
      const x=s*2.26
      paint(x,38+i*2-4,-3.962,.085,1.68,gold)
      if(i<3)crate(s*(5.32+i%2),33+i*1.6,-3.98)
    }
    for(let i=0;i<3;i++){
      const x=s*(2.08+i*1.76)
      solid(x,45.62,-4,1.71,1.21,2.66,iron)
      panel(x,44.99,-2.89,1.44,1.31,ink)
      for(let j=0;j<5;j++)panel(x+.42,44.96,-2.72+j*.21,.33,.06,(j+i)%2?light:0x55ffe0,2)
      panel(x-.31,44.96,-2.59,.54,.64,teal)
      box(x,44.76,-3.16,1.71,.63,.24,steel)
    }
  }
  box(0,20,3.71,14.61,2.31,1.27,stone)
  box(0,20,4.9,14.92,2.63,.24,iron)
  box(0,18.77,3.78,8.2,.19,1.06,ink)
  sign(0,18.63,3.91,'БУНКЕР',.76)
  sign(-5.56,18.78,3.92,'07',.76,ink)
  warning(0,18.8,3.39,7.62,.29)
  box(0,24.4,2.03,8.1,7.1,1.07,iron)
  box(0,20.55,3.03,8.1,1.31,.86,iron)
  for(const y of [21.72,24.46,26.86])box(0,y,1.9,3.24,.34,.15,light,2)
  box(0,27.78,-.49,8.1,.46,2.68,iron)
  box(0,38,-4.29,16.12,20,.32,steel)
  solid(0,48,-4,17,.8,6,stone)
  box(0,38,-.45,17.4,20.87,2.7,stone)
  region(0,38,16,20,true)
  for(let i=0;i<6;i++)box(0,29+i*3.5,-.67,16,.25,.23,iron)
  for(const x of [-6,6]){
    round(x,33,2,.81,2.4,steel)
    round(x,33,4,.99,.43,iron)
  }
  for(const s of sides)beam([s*1.7-5,23,3],[-5,23,12],.16,iron)
  for(let j=0;j<8;j++){
    const width=3-j*.35
    box(-5,23,3.3+j,width,.14,.12,j%2?white:red)
    beam([-5-width/2,23,3.3+j],[-5+width/2-.16,23,4.3+j],.08,steel)
  }
  box(-5,23,11,.12,.12,2,red)
  round(-5,23,13,.16,.28,0xff3814,8,.16,2)
}
bunker()
save('site2',12)

// Ground-floor arcade with an open centre bay, return walls and a back room.
function hall(w,d,h,c,trim){
  region(0,0,w,d,true)
  solid(0,d/2,0,w,.34,h,c)
  for(const s of sides){
    solid(s*w/2,0,0,.34,d,h,c)
    solid(s*(w/4+.68),-d/2,0,w/2-1.36,.34,1,c)
    box(s*(w/4+.68),-d/2,h-.83,w/2-1.36,.34,.83,c)
    for(const a of [1.46,w/2-.17])solid(s*a,-d/2,0,.38,.55,h,trim)
    windowFrame(s*(w/4+.68),-d/2,1,w/2-1.86,h-1.83,trim,s===-1)
    box(s*(w/4+.68),-d/2-.22,1,.065,.09,h-1.83,trim)
    bench(s*w*.23,d*.32,.08)
  }
  box(0,-d/2,2.88,2.79,.4,h-2.88,c)
  box(0,0,.034,w,d,.065,0x897566)
  for(const s of sides)box(s*w*.25,0,h-.23,2.7,.32,.13,light,2)
  solid(w*.32,.61,.09,w*.22,1.21,.97,wood)
  box(w*.32,.61,1.06,w*.23,1.28,.13,sand)
  crate(-w*.36,-.4,.1)
}
function aerial(x,y,z){
  box(x,y,z,.1,.1,4.7,steel)
  for(let i=0;i<4;i++)box(x,y,z+2.6+i*.54,2.5-i*.36,.08,.08,iron)
}
function apartment(x,y,floors,v,rotation=0,hospital=false){
  local(x,y,0,rotation,()=>{
    const w=17,d=14,top=4.2+floors*3.2
    const color=[0xbd7457,0xcfb083,0x829895,0xb39373,0xdbd1b3][v]
    const trim=[0x713f30,teal,0x45535c,0x973b28,teal][v]
    hall(w,d,4.2,trim,cream)
    box(0,0,4.2,w,d,top-4.2,color)
    box(0,0,3.98,w+.74,d+.74,.38,stone)
    box(0,0,top-.24,w+.61,d+.61,.36,cream)
    box(0,0,top+.1,w+.8,d+.8,.21,iron)
    box(-3,1,top+.3,6,6,1.92,stone)
    box(-3,1,top+2.21,6.42,6.42,.22,roof)
    aerial(-4,1,top+2.4)
    if(v%2){
      round(4,2,top+.3,1.38,3.2,trim)
      for(const z of [.48,2.99])round(4,2,top+z,1.44,.17,iron)
      round(4,2,top+3.46,1.6,.93,iron,12,.18)
    }
    for(let side=0;side<4;side++)local(0,0,0,side,()=>{
      const front=side%2?-w/2:-d/2, columns=side%2?4:5
      for(const s of sides)box(s*(side%2?6.6:8.1),front,4.24,.61,.37,top-4.4,trim)
      if(side!==0){
        box(0,front-.17,.46,columns*3,.12,.31,stone)
        for(let i=0;i<columns;i++){
          const a=(i-(columns-1)/2)*3.11
          panel(a,front-.21,1.03,2.42,2.46,iron)
          panel(a,front-.24,1.11,2.2,2.25,0x354548)
          for(const j of [-1,0,1])panel(a+.6*j,front-.26,1.11,.064,2.25,stone)
          box(a,front-.24,.97,2.52,.38,.16,cream)
          if((i+v)%2)beam([a-1.17,front-.33,1.45],[a+1.17,front-.33,2.57],.11,wood,.21)
        }
      }
      for(let j=0;j<floors;j++){
        const z=4.2+3.2*j
        panel(0,front-.016,z+.12,columns*3.15,.095,stone)
        for(let i=0;i<columns;i++){
          const a=(i-(columns-1)/2)*3.11,b=front-.04,q=(i*17+j*31+v*5+side)%13
          panel(a,b,z+.71,1.9,1.97,stone)
          panel(a,b-.02,z+.79,1.72,1.78,[ink,0x395059,0x4d666b,0x283940][q%4])
          panel(a-.39,b-.04,z+.87,.76,1.57,q===2?sand:q%2?0x536569:0x344446)
          panel(a,b-.05,z+.8,.08,1.77,cream)
          panel(a,b-.06,z+2.13,1.71,.075,stone)
          panel(a,b-.08,z+.63,2.05,.14,cream)
          if(q===3)beam([a-.93,b-.12,z+.88],[a+.93,b-.12,z+2.21],.12,wood,.21)
          if(q===6){
            box(a+.45,b-.23,z+.13,.91,.46,.5,white)
            panel(a+.49,b-.48,z+.2,.53,.32,iron)
          }
          if(!hospital&&side===0&&(i===1||i===3)&&j%4!==v%4){
            box(a,b-.58,z+.16,2.76,1.16,.22,stone)
            box(a,b-1.08,z+.37,2.61,.14,.76,trim)
            box(a,b-1.08,z+1.24,2.81,.1,.09,iron)
            for(const s of sides)box(a+s*1.27,b-.58,z+.35,.1,1,1,iron)
          }
        }
      }
    })
    box(0,-8,2.88,7,2.62,.26,trim)
    box(0,-9.3,2.86,7,.16,.29,cream)
    if(hospital){
      box(0,-7.72,top+.28,5,.34,4.6,white)
      panel(0,-7.91,top+.65,1.22,3.88,red)
      panel(0,-7.93,top+1.96,3.94,1.22,red)
    }else{
      box(0,-8.96,3.15,6,.22,1.12,trim)
      sign(0,-9.1,3.31,['ПОЧТА','АПТЕКА','ОТЕЛЬ','БАР'][v],.78)
    }
  })
}
function lamp(x,y,side){
  round(x,y,0,.19,.68,iron,6)
  round(x,y,.62,.102,5.48,steel,6,.073)
  beam([x,y,5.55],[x+side*1.25,y,6.58],.11,iron)
  box(x+side*1.72,y,6.4,1.23,.57,.23,ink)
  box(x+side*1.72,y,6.35,1.05,.46,.087,light,2)
}
function city(){
  paint(0,67,.018,14,109,0x474747)
  for(const y of [23,56,89]){
    paint(0,y,.024,146,11,0x515050)
    for(let i=-14;i<=14;i++)if(Math.abs(i)>1)paint(i*5,y,.04,2.42,.12,sand)
    for(let j=-5;j<=5;j++)paint(j*1.13,y+4.18,.047,.55,2.12,0xd3c5a6)
  }
  for(let i=0;i<20;i++)paint(0,17+i*5,.046,.16,2.8,gold)
  for(const s of sides){
    for(let i=0;i<3;i++){
      const y=39+i*33
      box(s*19,y,0,24,21,.08,stone)
      box(s*7.1,y,0,.26,21,.18,cream)
      apartment(s*19,y,[5,8,4,7,3,6][i+(s>0?3:0)],(i+(s>0?2:0))%4)
      apartment(s*46,y,3+(i*3+(s>0?3:0))%5,(i+1+(s>0?1:0))%4,s>0?-1:1)
      lamp(s*7.6,y-9,-s)
      lamp(s*7.6,y+9,-s)
      for(let k=0;k<4;k++)box(s*34,y-6+k*4,0,3.5,.17,.13,cream)
    }
    for(const i of [0,1]){
      const x=s*64,y=37+i*58
      local(x,y,0,0,()=>{
        solid(0,0,0,10,12,16,0xb29876)
        for(let j=0;j<4;j++)local(0,0,0,j,()=>{
          const b=j%2?-5:-6
          for(const a of [-3.44,0,3.44]){
            for(let f=0;f<4;f++){
              const z=1.38+3.68*f
              panel(a,b-.04,z,2.16,2.06,ink)
              panel(a+.48,b-.06,z+.04,.93,1.95,0x51676c)
              panel(a,b-.09,z+.03,.11,2,cream)
              panel(a,b-.09,z+1.49,2.14,.09,cream)
              box(a,b-.07,z-.11,2.42,.34,.14,white)
            }
          }
        })
        box(0,0,16,10.61,12.41,.4,roof)
        box(0,0,16.4,4,4,1.7,stone)
        aerial(0,0,18)
      })
    }
  }
  apartment(0,119,5,2)
  local(-9,18,0,1,()=>{
    for(const s of sides)box(s*2.7,.56,0,.14,.14,3.05,teal)
    box(0,0,3,6,2.59,.23,teal)
    panel(0,.61,.47,5.41,2.48,0x7ea2ae,6)
    bench(0,0,0)
    box(2.42,-.8,0,.1,.1,3,iron)
    panel(2.42,-.91,1.75,.65,.82,red)
  })
}
city()
save('site0',10)
function station(){
  hall(28,14,6,0xc17a54,cream)
  gable(28,14,6,3,teal,cream,0xdeac74)
  for(const s of sides){
    local(s*22,0,0,0,()=>{
      hall(13,12,5,0xd79c65,white)
      gable(13,12,5,2.6,roof,cream,red)
    })
    for(let i=0;i<5;i++){
      const x=s*(4+i*6)
      solid(x,-14,0,.24,.24,4.42,iron)
      for(const a of sides)beam([x,-14,3],[x+a*1.46,-14,4.39],.12,iron)
      bench(x,-12,0)
    }
    box(s*7,-7.3,3.22,.39,1.04,3.23,cream)
  }
  box(0,-11,4.36,62,9,.24,teal)
  box(0,-15.52,4.12,62,.32,.34,red)
  box(0,-7,4.54,8.2,6,8.19,0xc68256)
  for(const s of sides)box(s*7,-7.3,1,.39,.61,2.25,cream)
  box(0,-7,12.58,8.96,6.84,.5,cream)
  round(0,-7,13,5.4,4.04,teal,8,.69)
  round(0,-7,17,.13,2.73,iron)
  box(0,-10.16,5.13,7.85,.32,1.83,teal)
  sign(0,-10.36,5.47,'ВОКЗАЛ',1.14)
  for(let j=0;j<32;j++){
    const p=(a,r)=>[r*Math.cos(a*Math.PI/16),-10.12,9.78+r*Math.sin(a*Math.PI/16)]
    face(cream,[[0,-10.12,9.78],p(j,2.21),p(j+1,2.21)])
    beam(p(j,2.26),p(j+1,2.26),.17,iron)
  }
  for(let j=0;j<12;j++){
    const a=j*Math.PI/6
    box(1.86*Math.cos(a),-10.21,9.64+1.86*Math.sin(a),.14,.12,.3,ink)
  }
  beam([0,-10.31,9.78],[.85,-10.31,10.63],.13,ink)
  beam([0,-10.31,9.78],[-.37,-10.31,11.44],.11,red)
}
local(0,37,0,0,station)
save('site1',11)

function flooded(){
  paint(0,44,.48,64,53,0x497e7f,3)
  for(const s of sides)for(let i=0;i<3;i++){
    const y=26+i*18,x=s*(9+i*2)
    local(x,y,0,s===1?-1:1,()=>{
      hall(9,8,3.37,i%2?0xa47649:0x709189,cream)
      gable(9,8,3.37,2.53,i%2?iron:red,sand,wood)
      box(-3,1,3.4,.66,.68,2.56,red)
      box(0,-5,2.7,5,2.2,.25,wood)
      for(const side of sides)local(0,0,0,side,()=>{
        for(const a of [-1.89,1.89]){
          panel(a,-4.71,1.21,1.58,1.53,ink)
          windowFrame(a,-4.74,1.21,1.58,1.53,cream,a<0)
        }
        box(0,-4.69,.61,7.95,.15,.25,wood)
      })
      for(const a of sides)box(a*2.35,-5.88,0,.13,.13,2.75,wood)
    })
    for(let j=0;j<4;j++)box(s*2,y-6+j*4,0,.22,.22,1.21,wood)
  }
  for(let i=0;i<8;i++)box(3+i*.51,35,0,.47,1.89,.63,oak)
}
flooded()
save('site3',13)
function hospital(){
  apartment(0,35,4,4,0,true)
  for(const s of sides){
    apartment(s*18,41,3,4,0,true)
    box(s*9,41,4,1.5,6,6,white)
    for(let i=0;i<4;i++)bench(s*5,19+2*i,0)
    lamp(s*8,21,-s)
    panel(s*5,27.66,1.3,1.03,1,white)
    panel(s*5,27.62,1.4,.29,.8,red)
    panel(s*5,27.59,1.65,.8,.29,red)
  }
  paint(0,21,.028,5,14,stone)
  warning(0,25.89,2.85,7,.28)
}
hospital()
save('site4',14)
function checkpoint(){
  for(const s of sides){
    local(s*11,26,0,0,()=>{
      hall(10,8,3.56,0x787955,iron)
      box(0,0,3.52,11,9,.48,iron)
      for(const k of sides)for(const a of sides){
        box(k*2,a*2,4,.23,.23,5.63,wood)
        beam([k*2,a*2,4],[-k*2,a*2,9.43],.14,wood)
      }
      box(0,0,9.46,5.3,5.3,.33,iron)
      box(0,0,9.75,4.7,4.7,1.26,0x6d7355)
      box(0,0,11,4.3,4.3,1.06,ink)
      box(0,0,12,5.6,5.6,.38,red)
      aerial(1,1,12.33)
    })
    for(let i=0;i<5;i++){
      const x=s*(6+4.5*i)
      solid(x,17,0,4,.9,1.15,stone)
      warning(x,16.53,.56,4,.44)
      box(x,33,0,.17,.17,3.37,steel)
    }
    for(let j=0;j<6;j++)box(s*15,33,.61+j*.48,18,.05,.05,iron)
    for(let j=0;j<3;j++)crate(s*4,23+j*1.1,0)
  }
  box(-4,18,0,.58,.68,1.3,red)
  for(let i=0;i<12;i++)beam([-4+i*.22,18,1+i*.61],[-3.78+i*.22,18,1.61+i*.61],.24,i%2?red:white)
}
checkpoint()
save('site5',15)
function refinery(){
  for(const s of sides)for(let i=0;i<2;i++){
    const x=s*15,y=27+i*22
    region(x,y,11,11)
    round(x,y,0,6.23,9.72,i?0x959085:0xc2b395,24)
    round(x,y,9.7,6.4,1.42,iron,24,.4)
    for(let j=0;j<5;j++)round(x,y,.76+j*2.16,6.34,j===2?1.13:.17,j===2?red:steel,24)
    for(const a of sides)box(x+a*.54,y-6.46,0,.097,.097,11,iron)
    for(let j=0;j<28;j++)box(x,y-6.48,.36*j,1.19,.12,.08,iron)
    if(i===1){
      round(x,y,11,2,2.34,ink)
      for(let j=0;j<9;j++){
        const f=x+Math.sin(j*8)*1.6,g=y+Math.cos(j*8)*1.6
        round(f,g,12,.99,3+j%3,0xff6216,6,.06,2)
        round(f,g,12,.78,1.92,0xffbe24,6,.14,2)
      }

    }
  }
  for(let j=0;j<3;j++){
    const y=36+j*.93
    box(0,y,5,31,.64,.65,j===1?red:steel)
    for(const s of sides)round(s*14,y,0,.38,5.42,steel)
  }
  for(const s of sides)for(let j=0;j<4;j++)round(s*4,21+j*1.26,.02,.47,1.33,j%2?red:iron)
  local(0,64,0,0,()=>{hall(14,8,4,red,cream);gable(14,8,4,2,roof,iron,red)})
}
refinery()
save('site6',16)
// Check reachability at half-metre intervals using the same body radius as Clear().
function checkPaths(){
  for(const [kind,areas] of regions){
    const small=kind<10||kind>=20, width=small?8:77
    const front=small?-8:8, back=small?8:125
    const stride=width*4+1, mask=new Uint8Array(stride*((back-front)*2+1))
    const id=(x,y)=>Math.round((y-front)*2)*stride+Math.round((x+width)*2)
    for(const [l,f,r,b,shelter] of areas){
      if(shelter)continue
      for(let y=Math.ceil(2*(f-.21));y<=2*(b+.21);y++)
        for(let x=Math.ceil(2*(l-.21));x<=2*(r+.21);x++)mask[id(x/2,y/2)]=1
    }
    const queue=[id(0,front)]
    mask[queue[0]]=2
    for(let i=0;i<queue.length;i++){
      const n=queue[i]
      for(const d of [-1,1,-stride,stride]){
        if((d===1&&(n+1)%stride===0)||(d===-1&&n%stride===0))continue
        if(mask[n+d]===0){mask[n+d]=2;queue.push(n+d)}
      }
    }
    function check(x,y){
      if(mask[id(x,y)]!==2)throw Error('No path at site '+kind+' to '+x+','+y)
    }
    check(0,small?0:kind===12?40:24)
    if(kind===11)check(0,31)
    for(const [l,f,r,b,shelter] of areas)if(shelter)check((l+r)/2,(f+b)/2)
  }
  console.log('Verified rooms and supplies for '+regions.length+' meshes')
}
checkPaths()
finish()
