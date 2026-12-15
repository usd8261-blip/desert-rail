const IRON:Color=[58,69,69];
const BROWN:Color=[121,79,49];
fn generator_model(s:&mut Scene){
    for x in [-1.,1.]{
        s.block([x,DECK,0.],[0.69,0.8,4.52],IRON);
        for j in -2..=2{
            let z=j as f32*0.86;
            s.block([x,1.93,z],[0.68,0.64,0.78],[66,108,97]);
            s.block([x,2.57,z],[0.72,0.06,0.8],IRON);
            for a in [-0.2,0.2]{s.cylinder([x+a,2.69,z],0.06,0.15,1,if a>0.{[173,49,37]}else{GOLD});}
            for h in 0..5{s.block([1.356*x,1.22+h as f32*0.12,z],[0.05,0.041,0.64],GOLD);}
        }
    }
}
fn panel_glass(s:&mut Scene,quad:[[f32;3];4]){
    let start=s.vertices.len();s.face(&quad,[132,186,198]);
    let mut p=[s.vertices[start];6];p.copy_from_slice(&s.vertices[start..]);
    for v in &mut p{v.color[3]=6.;}s.panes.push(p);s.vertices.truncate(start);
}
fn cab_changes(s:&mut Scene,g:&Game){
    let r=&g.road;
    let x=1.03*(1.-r.door);
    s.block([x,DECK,-3.22],[1.09,2.35,0.1],[38,82,74]);
    s.block([x-0.42,2.13,-3.13],[0.13,0.05,0.12],GOLD);
    for a in [-1.,1.]{
        let x=1.25*a;let top=3.47-r.window*0.91;
        if top>2.56{panel_glass(s,[[x,2.54,-3.],[x,top,-3.],[x,top,-0.91],[x,2.54,-0.91]]);}
        s.block([x,top,-1.96],[0.075,0.04,2.07],IRON);
        if !r.cracked {let u=0.81*a;panel_glass(s,[[u-0.38,2.54,-0.77],[u+0.38,2.54,-0.77],[u+0.38,3.68,-0.77],[u-0.38,3.68,-0.77]]);}
        if r.cracked {
            for j in 0..9{let u=a*0.81-0.37+j as f32*0.08;
                s.face(&[[u,2.55,-0.8],[u+0.08,2.55,-0.8],[u+0.02,2.58+0.16*(u*27.).sin().abs(),-0.8]],[172,205,203]);}
        }
        for j in 0..((100.-g.condition.clamp(0.,100.))/9.) as usize {
            let z=-2.9+0.19*j as f32;let y=1.54+0.64*(z*18.).sin().abs();
            let x=a*1.35;
            s.face(&[[x,y,z],[x,y+0.16,z-0.09],[x-a*0.02,y+0.25,z+0.16],[x,y+0.02,z+0.3]],[52,42,38]);
        }
    }
}
fn tower(s:&mut Scene,g:&Game,x:f32,z:f32,n:i32,hospital:bool,p:i64,side:f32){
    let wall=if hospital{[197,202,180]}else if x==40.{[166,137,108]}else{[141,138,124]};
    let accent=if hospital{[56,121,117]}else{BROWN};
    let id=g.city_block(x,z).map_or(p*1000+(x>40.) as i64*100+(side>0.) as i64*10,|t|t.id);
    let near=(s.eye[0]-x).hypot(s.eye[2]-z)<24.;
    for i in 0..n{
        let y=3.*i as f32;
        let inside=near && (s.eye[1]-y-1.6).abs()<5.;
        s.block([x-1.21,y-0.14,z-1.24],[9.73,0.17,7.54],accent);
        for b in [-3.1,1.87]{s.block([x+4.91,y-0.14,z+b],[2.46,0.17,if b<0.{3.79}else{1.31}],accent);}
        if g.road.lift.is_none() || (g.x-x-5.).abs()>1.4 || (g.z-z).abs()>1.25{
            s.block([x+4.91,y-0.14,z],[2.46,0.17,2.52],IRON);
        }else if i==0{
            s.block([x+4.91,g.y-0.13,z],[2.46,0.16,2.52],GOLD);
        }
        s.block([x-5.,y-0.14,z+3.75],[2.,0.17,2.48],accent);
        for sign in [-1.,1.]{
            for a in [-4.33,4.33]{s.block([x+a,y,z+sign*5.],[3.36,3.,0.19],wall);}
            s.block([x,y,z+sign*5.],[5.4,0.95,0.2],wall);
            s.block([x,y+2.35,z+sign*5.],[5.4,0.65,0.2],wall);
            if sign>0. || !g.road.broken.contains(&(id+i as i64)){
                let b=z+sign*5.;
                if near {panel_glass(s,[[x-2.7,y+0.95,b],[x+2.7,y+0.95,b],[x+2.7,y+2.35,b],[x-2.7,y+2.35,b]]);}
                else{s.block([x,y+0.95,b],[5.4,1.4,0.1],[53,69,75]);}
                for a in [-1.35,0.,1.35]{s.block([x+a,y+0.95,b],[0.075,1.41,0.15],accent);}
            }
            s.block([x-6.,y,z+sign*3.],[0.2,3.,4.],wall);
            for b in [-3.6,-1.9,1.9,3.6]{s.block([x-6.12,y+0.86,z+b],[0.06,1.46,1.24],[53,69,75]);}
        }
        if hospital && i==1{
            s.block([x-6.2,y+0.27,z],[0.2,2.5,2.48],WHITE);
            for (height,width) in [(0.56,2.),(2.,0.56)]{s.block([x-6.34,y+1.52-height*0.5,z],[0.1,height,width],[185,42,38]);}
        }
        s.block([x+6.,y,z],[0.18,3.,10.],wall);
        if i!=0{s.block([x-6.,y,z],[0.2,3.,2.],wall);}else{s.block([x-6.,y+2.39,z],[0.2,0.61,2.],accent);}
        if !inside{continue;}
        for (a,w) in [(-4.6,2.82),(0.,3.1),(4.6,2.82)]{if w>0.{s.block([x+a,y,z-1.24],[w,3.,0.15],wall);}}
        s.block([x,y,z-3.1],[0.17,3.,3.8],wall);
        s.block([x+1.09,y,z+2.53],[9.78,3.,0.16],wall);
        s.block([x,y+1.1,z+2.43],[7.6,0.11,0.13],accent);
        if i<n-1{
            s.block([x+4.98,y+1.35,z+3.75],[1.98,0.16,2.45],accent);
            for j in 0..20{
                let a=j as f32*0.4-3.8;
                let rise=j as f32*0.075;
                s.block([x+a,y+rise-0.12,z+3.1],[0.41,0.18,1.1],[96,98,93]);
                s.block([x+a,y+2.88-rise,z+4.3],[0.41,0.18,1.1],[112,108,97]);
            }
        }
        for sign in [-1.,1.]{
            let a=x+4.35*sign;
            s.block([a,y,z-3.13],[1.42,0.39,2.19],accent);
            s.block([a,y+0.39,z-3.13],[1.41,0.18,2.15],[215,210,182]);
            s.block([a,y+0.57,z-3.88],[1.1,0.14,0.44],WHITE);
            s.block([a,y+0.58,z-2.77],[1.43,0.08,1.31],if hospital{[96,156,147]}else{[153,79,55]});
            s.block([x+sign*0.55,y,z-3.2],[0.81,1.96,1.35],accent);
            for k in 0..4{s.block([x+sign*0.98,y+0.27+k as f32*0.43,z-3.2],[0.08,0.09,0.29],GOLD);}
            if hospital{
                s.cylinder([a-sign*0.87,y+1.,z-3.82],0.033,1.98,1,IRON);
                s.block([a-sign*0.88,y+1.52,z-3.7],[0.14,0.37,0.15],[134,191,201]);
            }else{
                furniture_table(s,x+sign*2.19,y,z-4.19,0.69,0.38);
                s.block([x+sign*2.19,y+0.89,z-4.19],[0.4,0.05,0.32],WHITE);
            }
            s.block([x+5.,y,z+sign*1.18],[1.84,2.84,0.13],IRON);
        }
        s.block([x+4.03,y+2.18,z],[0.08,0.48,1.98],IRON);
        for mark in 0..=i{s.block([x+3.98,y+2.26,z-0.79+mark as f32*0.19],[0.08,0.24,0.092],GOLD);}
        s.block([x+5.73,y,z],[0.21,2.8,2.38],IRON);
        s.block([x+5.59,y+1.,z],[0.08,0.72,0.32],GOLD);
        s.emissive=true;s.block([x,y+2.72,z+0.54],[3.,0.09,0.28],WHITE);s.emissive=false;
    }
    s.block([x,n as f32*3.,z],[12.38,0.26,10.48],IRON);

}
fn traveler(s:&mut Scene,x:f32,y:f32,z:f32,coat:Color){
    for a in [-1.,1.]{
        s.block([x+a*0.134,y,z],[0.17,0.82,0.23],IRON);
        s.block([x+a*0.31,y+0.87,z],[0.125,0.58,0.24],coat);
    }
    s.block([x,y+0.73,z],[0.5,0.78,0.34],coat);
    s.block([x,y+1.51,z],[0.32,0.35,0.32],[189,134,91]);
    s.block([x,y+1.81,z],[0.4,0.13,0.41],IRON);
}
include!("field_art.rs");
fn road_world(s:&mut Scene,g:&Game){
    field_world(s,g);
    let r=&g.road;
    for (i,&[x,y,z,_]) in r.peers.iter().enumerate(){
        let id=r.field.ids.get(i).copied().unwrap_or(0);
        let coat=[[74,144,157],[169,78,42],[99,135,69],[82,79,132],[181,152,59],[125,57,79],[41,98,143],[139,121,92],[70,77,80]][(id&15).min(8) as usize];
        if down(g,id){s.block([x,y,z],[0.59,0.43,1.66],coat);continue;}
        traveler(s,x,y,z,coat);
        if g.biome(z)==4 || r.field.snow>0.4{s.block([x,y+1.93,z],[0.41,0.07,0.4],[211,226,228]);s.block([x,y+1.46,z],[0.71,0.08,0.34],[220,229,226]);}
        if r.field.mud>0.2 || g.rain()>0.4{for a in [-0.13,0.13]{s.block([x+a,y+0.07,z],[0.19,0.31,0.25],[101,73,53]);}}
    }
    for &[x,y,z,..] in &r.shards{s.face(&[[x,y,z],[x+0.075,y+0.03,z],[x+0.03,y,z+0.11]],[178,226,228]);}
    let (_,i,c)=g.site(s.eye[2]);
    if i==1 && (s.eye[2]-c).abs()<98.{traveler(s,31.,0.,c,[143,95,47]);}
    let h=r.haven;
    if (s.eye[2]-h).abs()<180.{
        for b in [-12.,12.]{
            s.block([31.,0.,h+b],[14.,3.4,6.],BROWN);
            s.block([31.,3.4,h+b],[15.,0.26,7.],IRON);
            for k in 0..5{s.block([24.,1.,h+b+k as f32-2.],[0.12,1.54,0.77],GOLD);}
        }
        for a in [22.,33.] {for b in [-3.,3.]{s.block([a,0.,h+b],[0.16,3.,0.16],BROWN);}}
        s.block([27.5,3.,h],[12.,0.23,7.],[154,89,51]);
        s.block([25.,0.,h],[0.8,0.9,4.],BROWN);
        traveler(s,26.,0.,h,[67,112,92]);traveler(s,31.,0.,h+5.,[156,86,66]);
    }
    if r.ghost>0.{
        let c=g.train+(r.ghost-4.)*24.;
        for j in -31..32{draw_track(s,-7.,-7.,g.train+j as f32*4.,true,0.);}
        let start=s.vertices.len();
        s.on_track(-7.,c,std::f32::consts::PI,TRAIN_WIDTH_SCALE,|s|draw_locomotive(s,g));
        for j in 1..5{s.on_track(-7.,c+j as f32*8.6,0.,TRAIN_WIDTH_SCALE,|s|draw_wagon(s,Wagon::Shelter,true,0));}
        for v in &mut s.vertices[start..]{v.color=[0.35,0.83,0.91,9.];}
    }
    let base=(g.origin()+s.eye[2].floor() as i64).div_euclid(105);
    for k in base-1..=base+1{
        let z=(k*105-g.origin()) as f32;
        if g.biome(z)!=1{continue;}
        for j in 0..3{
            let t=g.motion_time+j as f32;
            let x=10.+j as f32*2.+4.*(t*0.55).sin();
            let z=z+5.*(t*0.4).cos();
            let y=terrain::height(g,x,z);
            let fur=[142,98,60];
            s.block([x,y+0.68,z],[0.46,0.51,1.17],fur);
            s.block([x,y+1.,z+0.5],[0.31,0.61,0.31],fur);
            s.block([x,y+1.4,z+0.69],[0.32,0.32,0.58],fur);
            for a in [-1.,1.]{
                s.block([x+a*0.13,y+1.67,z+0.51],[0.065,0.25,0.09],fur);
                for b in [-1.,1.]{s.block([x+0.17*a,y,z+0.4*b+0.11*(t*5.).sin()*a*b],[0.095,0.75,0.105],fur);}
            }
        }
    }
}
include!("backpack.rs");