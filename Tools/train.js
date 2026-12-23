// Bake train parts in local metres. X points to the nose, Y runs across the rails.
'use strict'
const {ink,iron,roof,steel,sand,cream,white,red,wood,oak,light,sides,local,face,box,beam,round,panel,paint,save:writeMesh,sign}=require('./geometry')
const brass=0xcb9952, copper=0xad6030,black=0x171d20, coal=0x272b2c, nickel=0xb6b8ae,
  green=0x185952, dark=0x113a38, wheel=0x882d25, stripe=0xe6bd74, leather=0x56352a
const {cos,sin,PI}=Math
const deck=1.53
function finish(c){
  if([oak,wood,0x986039,0x877557].includes(c))return -11
  if([brass,copper,stripe].includes(c))return -13
  if([coal,steel,iron,black,roof,nickel,ink].includes(c))return -10
  return -14
}
const save=name=>writeMesh(name,undefined,finish)
function tube(axis,x,y,z,len,r,c,n=16,end=r,tag=0){
  const pt=(i,d,h)=>{
    const a=2*PI*i/n
    return axis==='x'?[x+d,y+h*cos(a),z+h*sin(a)]:[x+h*cos(a),y+d,z+h*sin(a)]
  }
  for(let i=0;i<n;i++){
    face(c,[pt(i,0,r),pt(i+1,0,r),pt(i+1,len,end),pt(i,len,end)],tag)
    face(c,[pt(i,0,r),pt(i+1,0,r),pt(i,0,0)],tag)
    face(c,[pt(i,len,end),pt(i+1,len,end),pt(i,len,0)],tag)
  }
}
function hull(x,y,z,w,d,h,c=green){box(x,y,z,w,d,h,c,-3)}
function stairs(x){
  for(const s of sides){
    for(let i=0;i<5;i++){
      const y=s*(3.52-i*.31),z=.246+i*.255
      box(x,y,z,1.66,.35,.08,iron)
      box(x,y+s*.16,z+.06,1.66,.047,.045,i===0||i===4?stripe:steel)
    }
    for(const k of sides){
      const a=x+k*.84
      beam([a,s*3.65,.18],[a,s*2.15,1.39],.105,coal,.14)
      box(a,s*3.52,.23,.065,.065,1.12,steel)
      box(a,s*2.28,1.27,.065,.065,1.24,steel)
      beam([a,s*3.52,1.35],[a,s*2.28,2.51],.077,brass)
      beam([a,s*3.52,.87],[a,s*2.28,2.03],.043,steel)
    }
  }
}
function canopy(x,w,z,c,glass=false){
  const p=(a,i,h=0)=>[x+a*w/2,i*.59,z+.38-.38*(i/4)**2+h]
  for(let i=-4;i<4;i++){
    face(c,[p(-1,i),p(1,i),p(1,i+1),p(-1,i+1)],glass?6:0)
    for(const s of sides)face(iron,[p(s,i),p(s,i+1),p(s,i+1,-.12),p(s,i,-.12)])
  }
  // Recessed end boards close the arch above the end wall.
  for(const s of sides){
    const a=s*(1-.37/w)
    const foot=i=>[x+a*w/2,i*.59,z-.16]
    for(let i=-4;i<4;i++){
      const q=[foot(i),foot(i+1),p(a,i+1),p(a,i)]
      face(iron,s>0?q:q.reverse())
    }
    box(x,s*2.34,z-.12,w,.095,.15,coal)
  }
  for(let j=0;j<=6;j++){
    const a=j/3-1
    for(let i=-4;i<4;i++)beam(p(a,i,.018),p(a,i+1,.018),.048,steel)
  }
}
function plate(x,y,z,text){
  local(x,y,z,y<0?0:2,()=>{
    box(0,0,0,1.22,.048,.53,brass)
    panel(0,-.029,.032,1.15,.46,red)
    sign(0,-.034,.112,text,.29,cream)
  })
}
function couplers(x){
  for(const s of sides)tube('x',x,s*1.35,1.12,.21,.17,iron,10)
  box(x,0,.91,.62,.34,.28,black)
}
function frame(x,w){
  box(x,0,.98,w,3.98,.37,coal)
  box(x,0,1.35,w,4.46,.18,wood)
  for(let i=0;i<16;i++)paint(x,(i-7.5)*.274,deck+.003,w-.06,.267,i%3?oak:0x986039)
  for(const s of sides){
    box(x,s*2.18,1.07,w,.19,.4,iron)
    for(const z of [1.06,1.44])box(x,s*2.19,z,w,.24,.055,black)
    for(let i=0;i<18;i++)box(x+(i-8.5)*w/18,s*2.286,1.22,.055,.04,.055,steel)
  }
}
function lamp(x,y,z,r){
  tube('x',x,y,z,.29,r,black)
  tube('x',x+.27,y,z,.075,r*1.06,brass)
  tube('x',x+.346,y,z,.04,r*.86,light,16,r*.79,2)
}
function gauge(x,y,z,r,a){
  tube('x',x,y,z,.1,r,brass,18)
  tube('x',x-.02,y,z,.025,r*.87,cream,18)
  for(let j=0;j<=8;j++){
    const t=-.66+j*.55
    box(x-.026,y+.7*r*cos(t),z+.7*r*sin(t),.012,.013,.018,black)
  }
  beam([x-.043,y,z],[x-.043,y+.64*r*cos(a),z+.64*r*sin(a)],.015,red)
}
function locomotive(type=0){
  frame(-4.05,3.7)
  box(1.85,0,1.04,8.1,2.4,.51,black)
  box(1.85,0,1.55,8.1,2.25,.25,iron)
  box(-2.906,.723,2.87,.05,.534,.369,brass)
  face(0,[[-2.94,.493,2.9],[-2.94,.953,2.9],[-2.94,.953,3.205],[-2.94,.493,3.205]],7)
  stairs(-4.18)
  couplers(-5.96)
  if(type){
    const livery=type===1?0xae482b:0x235274
    hull(1.63,0,1.78,7.63,2.24,2.32,livery)
    box(1.63,0,4.1,7.71,2.37,.17,iron)
    for(const s of sides){
      box(1.8,s*1.72,1.79,7.91,1.06,.12,iron)
      box(1.59,s*1.14,2.21,7.62,.054,.21,cream)
      for(let i=0;i<5;i++){
        const x=-1.38+1.48*i
        box(x,s*1.15,2.58,1.32,.08,1.22,coal)
        for(let j=0;j<10;j++)box(x,s*1.22,2.61+.118*j,1.26,.096,.043,steel)
        round(x,s*2.08,1.91,.039,1.13,nickel,8)
      }
      tube('x',-2.17,s*2.08,3.04,7.82,.044,nickel,8)
      lamp(5.47,s*.78,3.54,.21)
      bogie(s*3.59)
    }
    box(5.59,0,1.12,.41,4.13,.65,wheel)
    couplers(5.93)
    for(let i=0;i<12;i++)box(5.5,0,2.04+.103*i,.12,1.8,.051,steel)
    if(type===1){
      for(const x of [-.7,1.03,2.76]){
        round(x,0,4.27,.71,.13,black,20)
        for(let i=-5;i<=5;i++)box(x+.115*i,0,4.41,.054,1.3,.04,nickel)
      }
      round(4.28,0,4.26,.29,.51,black,16)
    }else{
      for(const s of sides){
        for(const x of [-1,1,3,4])for(let i=0;i<6;i++)round(x,s*.78,4.28+i*.069,.17-i*.009,.066,copper)
        beam([-.7,s*.52,4.28],[1.3,s*.52,4.96],.12,wheel)
        beam([1.3,s*.52,4.96],[.08,s*.52,5.55],.092,wheel)
        beam([3.81,s*.52,4.28],[1.3,s*.52,4.96],.12,wheel)
      }
      box(.08,0,5.51,.21,3.03,.095,steel)
    }
  }else{
  // Smokebox, tapered brass bands, fluted chimney and domes.
  tube('x',-2.18,0,2.94,6.03,1.175,green,32,1.175,-3)
  tube('x',3.84,0,2.94,1.46,1.19,coal,32)
  for(const x of [-2,-.63,.88,2.39,3.8,5.19]){
    tube('x',x,0,2.94,.104,1.216,black,32)
    tube('x',x+.018,0,2.94,.058,1.229,x<4?brass:steel,32)
  }
  tube('x',5.31,0,2.94,.17,1.036,iron,32,.93)
  tube('x',5.47,0,2.94,.06,.86,black,32)
  for(let i=0;i<16;i++){
    const a=i*PI/8
    tube('x',5.42,.992*cos(a),2.94+.992*sin(a),.084,.055,nickel,6)
    if(i%2===0)beam([5.56,.63*cos(a),2.94+.63*sin(a)],[5.56,.87*cos(a),2.94+.87*sin(a)],.068,steel)
  }
  tube('x',5.53,0,2.94,.13,.31,brass,20)
  tube('x',5.66,0,2.94,.03,.256,red,20)
  for(let i=0;i<5;i++){
    const v=j=>[5.7,.229*sin(j*PI*.4),2.94+.229*cos(j*PI*.4)]
    face(stripe,[v(i),v(i+2),[5.7,0,2.94]])
  }
  lamp(5.11,0,4.25,.285)
  round(4.28,0,3.99,.51,.36,black,20,.36)
  round(4.28,0,4.34,.36,.78,coal,20,.482)
  round(4.28,0,5.07,.52,.11,brass,20)
  round(4.28,0,5.18,.54,.09,black,20)
  for(const x of [-.97,1.71]){
    round(x,0,3.95,.58,.21,brass,20,.48)
    round(x,0,4.16,.47,.42,green,20,.46,-3)
    round(x,0,4.58,.46,.18,green,20,.28,-3)
    round(x,0,4.76,.29,.052,brass)
  }
  round(.28,0,4.07,.13,.71,brass)
  round(.28,0,4.68,.22,.07,copper)
  box(5.79,0,1.09,.43,4.58,.49,wheel)
  for(let i=-9;i<=9;i++)beam([5.95,i*.202,1.15],[6.68-Math.abs(i)*.047,i*.24,.39],.105,wheel,.132)
  for(const s of sides){
    lamp(5.44,s*1.69,1.83,.193)
    beam([6.7,0,.39],[6.24,s*2.2,.39],.146,black)
    tube('x',3.65,s*1.56,1.04,1.38,.42,black,16)
    for(const x of [3.69,4.85])tube('x',x,s*1.56,1.04,.086,.438,steel)
    box(1.54,s*1.61,2.15,7.53,1.09,.12,iron)
    box(1.54,s*2.14,2.18,7.55,.064,.073,stripe)
    for(let i=0;i<7;i++)box(-1.6+i*1.08,s*1.34,2.32,.056,.055,1.03,steel)
    for(const z of [2.41,3.33])tube('x',-2.1,s*1.34,z,7.32,.046,brass,8)
    tube('x',-2.1,s*1.53,2.53,5.4,.098,copper,10)
    beam([3.3,s*1.53,2.53],[4.29,s*1.53,1.42],.18,copper)
    for(let i=0;i<6;i++)tube('x',-1.89+i*.96,s*1.53,2.53,.08,.134,steel,10)
    }
  }
  for(const s of sides){
    // Cab sides and paired open doorways.
    for(const x of [-5.47,-2.8]){
      const w=x<-5?.68:1.04
      hull(x,s*2.12,deck,w,.15,1.35)
      hull(x,s*2.12,4.28,w,.15,.4)
      box(x,s*2.12,2.88,w,.065,1.4,0x597379,6)
      box(x,s*2.22,2.8,w,.13,.074,stripe)
      for(const d of sides)hull(x+d*w*.46,s*2.12,2.82,.095,.18,1.55)
    }
    hull(-4.06,s*2.12,4.14,3.65,.18,.55)
    box(-4.06,s*2.225,4.37,3.65,.05,.052,brass)
    plate(-2.82,s*2.235,2.05,'07')
    for(const k of sides)box(-4.18+k*.92,s*2.24,1.53,.058,.068,2.57,brass)
    hull(-5.77,s*1.56,deck,.16,1.26,3.11)
    hull(-2.19,s*1.11,deck,.22,2.21,1.36)
    for(const y of [.94,2.11])hull(-2.19,s*y,2.82,.2,.11,1.91)
    box(-2.19,s*1.53,2.92,.048,1.03,1.47,0x8eabb0,6)
    box(-2.54,s*1.54,2.37,.64,1.04,.46,wood)
    for(let j=0;j<3;j++)gauge(-2.91,s*(1.21+j*.31),2.65,.14,j*.94+.5)
    beam([-2.77,s*1.12,2.8],[-3.04,s*1.12,3.05],.047,nickel)
    round(-3.04,s*1.12,3.01,.07,.092,wheel)
    box(-5.29,s*1.38,1.53,.68,.83,.62,leather)
    box(-5.57,s*1.38,2.14,.16,.83,.76,leather)
  }
  hull(-2.19,0,2.84,.2,1.86,1.89)
  hull(-2.19,0,4.37,.22,4.32,.38)
  tube('x',-2.73,0,2.69,.55,.919,coal)
  gauge(-2.78,0,3.19,.286,1.02)
  box(-2.77,0,2.03,.12,.87,.61,black)
  for(let i=-3;i<=3;i++)box(-2.84,i*.103,2.12,.035,.038,.39,0xff6826,2)
  hull(-5.77,0,4.05,.16,2.01,.64)
  canopy(-4,4.32,4.63,iron)
  box(-4.15,0,4.95,1.44,1.47,.15,black)
  box(-4.15,0,5.09,1.63,1.59,.096,steel)
  box(-4,0,4.48,.65,.38,.09,light,2)
}
locomotive()
save('engine')
locomotive(1);save('diesel')
locomotive(2);save('electric')

function runningGear(phase){
  for(const s of sides){
    const t=-phase+s*PI/4,dx=.42*cos(t),dz=.42*sin(t)
    for(const x of [-1.17,.77,2.71]){
      const z=1.18
      tube('y',x,s*1.25,z,s*.34,.92,steel,28)
      tube('y',x,s*1.59,z,s*.049,.84,wheel,28)
      tube('y',x,s*1.64,z,s*.016,.748,ink,24)
      for(let j=0;j<12;j++){
        const a=t+j*PI/6
        beam([x,s*1.68,z],[x+.79*cos(a),s*1.68,z+.79*sin(a)],.09,wheel,.097)
      }
      tube('y',x,s*1.67,z,s*.14,.215,wheel,12)
      tube('y',x,s*1.81,z,s*.06,.135,nickel,10)
      tube('y',x+dx,s*1.68,z+dz,s*.28,.14,steel,10)
      tube('y',x+dx,s*1.96,z+dz,s*.043,.073,brass,8)
    }
    beam([-1.17+dx,s*1.9,1.18+dz],[2.71+dx,s*1.9,1.18+dz],.113,nickel,.116)
    const piston=.77+dx+Math.sqrt(3.42**2-dz*dz)
    beam([.77+dx,s*2.013,1.18+dz],[piston,s*2.013,1.18],.099,steel,.134)
    box(piston,s*2,1.07,.35,.19,.24,iron)
    for(const x of [-4.94,-3.56,4.75]){
      tube('y',x,s*1.29,.818,s*.3,.558,steel,16)
      tube('y',x,s*1.59,.818,s*.07,.473,black,16)
      tube('y',x,s*1.66,.818,s*.13,.195,wheel,10)
    }
    box(-4.25,s*1.72,.8,2.14,.19,.19,iron)
  }
}
for(let j=0;j<24;j++){runningGear(2*PI*j/24);save('gear'+j)}
function bogie(x){
  for(const k of sides){
    const a=x+k*.663
    tube('y',a,-1.61,.777,3.22,.103,coal,8)
    for(const s of sides){
      tube('y',a,s*1.28,.777,s*.31,.517,steel,16)
      tube('y',a,s*1.59,.777,s*.068,.446,coal,16)
      tube('y',a,s*1.66,.777,s*.18,.157,steel,10)
      box(a,s*1.85,.629,.34,.15,.3,iron)
      box(a,s*1.93,.715,.15,.07,.131,brass)
    }
  }
  for(const s of sides){
    box(x,s*1.773,.91,2.32,.19,.13,iron)
    for(const k of sides)beam([x,s*1.77,.53],[x+1.02*k,s*1.77,.95],.14,iron,.15)
    for(let i=0;i<4;i++)box(x,s*1.77,.59+i*.087,.53,.27,.05,steel)
  }
}
function wagon(kind,closed){
  frame(0,9.6)
  stairs(0)
  const enclosed=[2,4,5,6,7,8].includes(kind),glass=kind===6
  const body=[green,green,0x356572,green,0x275958,0x315e53,green,0x344e59,0xd7daca][kind]
  for(const s of sides){
    bogie(s*3.12)
    couplers(s*4.86)
    for(const k of sides){
      const x=k*2.795,y=s*2.12
      if(enclosed){
        hull(x,y,deck,3.71,.14,glass?.55:1.04,body)
        hull(x,y,4.08,3.71,.14,.45,body)
        box(x,s*2.214,2.37,3.7,.045,.089,stripe)
        for(let i=0;i<3;i++){
          const a=x+(i-1)*1.17
          if(kind===5){
            hull(a,y,2.57,1.17,.15,1.51,body)
            for(let j=-1;j<=1;j++)box(a+j*.32,s*2.217,2.59,.083,.045,1.47,dark)
          }else{
            const bottom=glass?2.08:2.57
            box(a,y,bottom,.99,.054,4.08-bottom,0x93bdc5,6)
            for(const z of [bottom,4.02])box(a,y,z,1.14,.23,.076,brass)
            box(a,y,3.63,1.11,.12,.051,iron)
          }
          for(const d of sides)hull(a+d*.555,y,glass?2.08:2.57,.14,.17,glass?2:1.51,body)
        }
        for(const a of [.99,4.575]){
          hull(k*a,y,deck,.155,.245,2.97,dark)
          for(let j=0;j<7;j++)box(k*a,s*2.256,1.77+j*.39,.036,.036,.036,nickel)
        }
        if(!glass)plate(k*3.72,s*2.219,1.7,'07')
        hull(s*4.55,k*1.55,deck,.15,1.26,2.99,body)
        box(s*4.65,k*1.55,2.79,.075,.65,.79,ink)
        box(s*4.7,k*1.55,2.87,.044,.54,.595,steel)
        if(closed){
          hull(k*.48,y,deck,.952,.19,2.58,dark)
          for(const h of [1.71,3.89])box(k*.48,s*2.235,h,.85,.065,.09,steel)
          beam([k*.84,s*2.24,1.84],[k*.12,s*2.24,3.82],.08,steel,.09)
          box(k*.12,s*2.31,2.51,.055,.07,.39,brass)
        }
      }else{
        hull(x,y,deck,3.71,.107,.36,body)
        for(const a of [1,2.8,4.58])box(k*a,y,deck,.093,.132,1.04,iron)
        box(x,y,2.56,3.72,.088,.09,brass)
        box(x,y,2.21,3.72,.061,.052,steel)
      }
      // Clear cross aisle at the stairs, and a continuous longitudinal passage.
      const a=k*2.81,b=s*1.47
      if(kind===1){
        tube('x',a-1.54,b,2.43,3.08,.757,steel,18)
        for(const d of sides){
          tube('x',a+d*1.535,b,2.43,d*.18,.757,steel,18,.53)
          tube('x',a+d*.94,b,2.43,.116,.784,black)
          box(a+d*.94,b,deck,.26,1.23,.42,iron)
        }
        round(a,b,3.11,.32,.21,black)
        round(a,b,3.31,.37,.09,red)
        tube('x',a-.153,b,2.43,.29,.765,red,18)
      }
      if(kind===8){
        box(a,s*2.25,1.61,.26,.055,.83,red)
        box(a,s*2.26,1.89,.83,.056,.26,red)
        box(a,b,1.86,2.54,1.14,.24,steel)
        box(a,b,2.1,2.51,1.08,.16,white)
        box(a+.91,b,2.26,.52,.86,.14,cream)
        round(a-1.11,b,1.53,.036,2.01,steel)
        box(a-1.11,b,3.09,.21,.23,.39,0x75b4b1)
      }
      if(kind===4){
        box(a,b,deck,2.93,1.09,.49,wood)
        box(a,b,2.02,2.8,1.045,.21,cream,-12)
        box(a-k*.31,b,2.23,2.22,1.024,.09,s<0?0x486778:0x9a5134,-12)
        for(const h of [.31,.38])box(a-k*1.38+k*h,b,2.321,.037,1.023,.008,cream,-12)
        box(a+k*1.04,b,2.23,.51,.86,.166,white,-12)
      }
      if(kind===5){
        for(let j=0;j<3;j++){
          box(a,b,1.57+j*.8,3.09,.91,.11,oak)
          for(const d of sides){
            box(a+d*1.46,b+d*.43,deck,.084,.085,2.7,iron)
            box(a+d*.71,b,1.68+j*.8,1.27,.8,.58,(j+k+s)%2?wood:0x877557)
            box(a+d*.71,b,1.68+j*.8,.132,.823,.59,coal)
          }
        }
      }
      if(kind===2||kind===7){
        box(a,b,deck,2.72,.92,.9,iron)
        box(a,b,2.43,2.87,1.02,.12,kind===2?oak:steel)
        for(let i=-1;i<=1;i++){
          box(a+i*.76,b-s*.5,1.67,.67,.092,.62,dark)
          box(a+i*.76,b-s*.56,2.15,.42,.052,.054,brass)
          if(kind===7){
            box(a+i*.76,b,2.55,.69,.78,.76,black)
            for(let j=0;j<4;j++)box(a+i*.76,b-s*.41,2.65+.139*j,.55,.038,.058,steel)
          }else round(a+i*.76,b,2.55,.167,.27,brass)
        }
      }
      if(kind===3){
        round(a,b,deck,.39,1.55,iron)
        tube('x',a,b,3.23,k*.866,.365,black,16,.537)
        tube('x',a+k*.867,b,3.23,k*.041,.477,light,16,.46,2)
      }
    }
    if(enclosed){
      hull(0,s*2.12,4.07,2.03,.22,.46,body)
      hull(s*4.55,0,4.04,.17,1.99,.49,body)
      box(0,s*2.23,4.22,9.31,.044,.055,stripe)
      round(s*2.08,0,4.8,.129,.125,brass)
      for(const d of sides)box(d*1.01,s*2.26,1.62,.054,.072,1.87,brass)
    }
  }
  if(enclosed)canopy(0,9.57,4.57,glass?0x799291:roof,glass)
}
// Suspended luminaire, pivot at the ceiling rose.
round(0,0,-.52,.022,.55,coal)
round(0,0,-.56,.09,.1,brass)
round(0,0,-.72,.24,.17,green,16,.077)
round(0,0,-.74,.252,.029,brass)
round(0,0,-.94,.131,.21,0xffcb82,16,.16,17)
round(0,0,-.965,.15,.035,brass)
for(const s of sides)for(const d of sides)beam([s*.102,d*.102,-.96],[s*.128,d*.128,-.72],.015,iron)
save('pendant')
for(let i=0;i<9;i++){
  wagon(i,false);save('car'+i)
  if(i===4||i===5||i===8){wagon(i,true);save('closed'+i)}
}
for(const j of [0,1]){
  box(0,0,1.31,1,1.88,.22,iron)
  for(let i=0;i<8;i++)box((i-3.5)/8,0,deck,.038,1.8,.019,steel)
  for(const s of sides){
    box(0,s*.91,2.54,1,.086,.084,brass)
    for(const k of sides)box(k*.43,s*.91,deck,.072,.076,1.09,iron)
    box(0,s*.91,1.99,1,.056,.064,steel)
  }
  save('gang'+j)
}
for(let j=0;j<5;j++)box(-6.07-j*.29,0,1.196-j*.25, .311,1.84,.086,steel)
save('steps')
