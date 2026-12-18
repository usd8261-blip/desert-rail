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
    const rgb=tag===7?[0x00ff00,0xffff00,0xff0000,0][i]:color
    data.writeUInt32BE(rgb*256+255,offset+16)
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
function save(name,kind,finish){
  if(finish)for(let i=0;i<offset;i+=20){
    if(data[i+15]===0)data.writeInt8(finish(data.readUInt32BE(i+16)>>>8),i+15)
  }
  console.log(name,offset/20,'vertices',bounds.length,'areas')
  fs.writeFileSync(path.join(root,'Content/RailData',name+'.mesh'),data.subarray(0,offset))
  regions.push([kind,bounds])
  bounds=[];offset=0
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
module.exports={ink,iron,steel,sand,cream,white,teal,red,gold,roof,wood,oak,stone,light,add,sub,mul,unit,cross,sides,local,face,prism,box,region,solid,beam,round,panel,paint,save,regions,sign}
