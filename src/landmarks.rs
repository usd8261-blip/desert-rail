fn landmarks(s:&mut Scene,g:&Game,distance:f32){
    for (j,&p) in g.sidings.iter().enumerate(){
        let c=(p-g.origin() as f64) as f32;
        if (s.eye[2]-c).abs()>distance{continue;}
        let w=g.parked[j];let id=u32::MAX-j as u32;
        s.on_track(g.track_x(c),c,g.track_yaw(c),TRAIN_WIDTH_SCALE,|s|{
            draw_wagon(s,w,false,g.trim);car_details(s,g,w,id);fittings(s,g,id,w);
            if w==Wagon::Greenhouse{garden_model(s,g.crops.get(&id).copied());}
            for f in Furniture::ALL.into_iter().filter(|&f|g.has_wagon_furniture(id,f)){
                s.with_furniture(g.furniture_pose(id,f),|s|draw_placeable(s,f));
            }
        });
    }
    let mut last=i64::MIN;
    let steps=(distance/170.).ceil() as i32;
    for offset in (-steps..=steps).map(|k|k as f32*170.) {
        let (p,i,z)=g.site(s.eye[2]+offset);
        if p==last || (z-s.eye[2]).abs()>distance{continue;}
        last=p;
        let steel=[60,69,69];let cement=[151,144,125];let glass=[40,58,66];let rust=[151,65,41];
        match i {
            0|3|4=>{
                if i==0{
                    for j in 0..=5{
                        let x=31.+j as f32*18.;
                        s.flat(x,0.023,z,5.,144.,[63,64,61]);
                        for k in -17..18{s.flat(x,0.035,z+k as f32*4.,0.09,1.9,[201,183,120]);}
                    }
                    for j in -3..=3{s.flat(76.,0.027,z+j as f32*24.,96.,6.,[63,64,61]);}
                    for col in 0..5{for row in -3..3{
                        let x=40.+col as f32*18.;let c=z+12.+row as f32*24.;
                        if let Some(t)=g.city_block(x,c){
                            if (s.eye[0]-x).hypot(s.eye[2]-c)<31.{tower(s,g,x,c,t.floors,false,p,1.);}
                            else{
                                s.block([x,0.,c],[12.,t.floors as f32*3.,10.],[144,122,99]);
                                for k in 0..t.floors{
                                    let y=k as f32*3.+1.;
                                    s.block([x,y,c],[12.08,1.12,8.9],glass);
                                    s.block([x,y,c],[10.9,1.12,10.08],glass);
                                }
                            }
                        }
                    }}
                }
                if i==3{
                    let shore=|j:i32,r:f32,y:f32|{
                        let t=j as f32*std::f32::consts::TAU/96.;
                        let d=terrain::flood_radius(t)*r;
                        [45.+25.*t.cos()*d,y,z+27.*t.sin()*d]
                    };
                    for j in 0..96{
                        let start=s.vertices.len();
                        for k in 0..12 {
                            let a=k as f32/12.;let b=(k+1) as f32/12.;
                            let quad=[shore(j,a,0.045),shore(j,b,0.045),shore(j+1,b,0.045),shore(j+1,a,0.045)];
                            s.face(&quad[..if k==0{3}else{4}],[64,100,86]);
                        }
                        for v in &mut s.vertices[start..]{v.color[3]=3.;}
                        s.face(&[shore(j,0.99,0.022),shore(j+1,0.99,0.022),shore(j+1,1.055,0.009),shore(j,1.055,0.009)],[83,73,48]);
                        if (j*17)%23<7 {
                            let [x,_,c]=shore(j,0.975,0.);
                            for l in -4..=4 {
                                let f=l as f32;let h=0.46+0.23*(f*7.+c).sin();
                                let a=x+f*0.12;let b=c+0.4*f.sin();
                                s.face(&[[a-0.055,0.,b],[a+0.055,0.,b+0.035],[a+0.08*f,h,b+0.09]],[108,114,52]);
                            }
                        }
                    }
                }
                for x in [40.,58.] {for side in [-1.,1.]{
                    let c=z+side*12.;
                    let floors=match i{3=>1,4=>3,_=>if x==40.{6}else{9}};
                    if i!=3 {tower(s,g,x,c,floors,i==4,p,side);continue;}
                    let h=floors as f32*3.;
                    let base=if i==3{-0.62}else{0.};
                    s.block([x,base,c],[12.,h,10.],match i{3=>[128,84,53],4=>[200,198,177],_=>cement});
                    s.block([x-6.1,base,c],[0.2,2.4,1.7],steel);
                    let h=h+base;
                    s.block([x,h,c],[12.6,0.28,10.6],steel);
                    if i==3{
                        for n in 0..8{let f=n as f32;s.block([x,h+0.25+f*0.25,c],[12.5-f*1.48,0.28,10.4],rust);}
                    }
                    for j in 0..floors{
                        let y=base+j as f32*3.;
                        s.block([x,y+2.8,c],[12.24,0.18,10.24],steel);
                        for k in -2..=2{
                            let a=k as f32;
                            if k!=0 || j!=0{s.block([x-6.,y+0.85,c+a*1.87],[0.13,1.37,1.17],glass);}
                            s.block([x+a*2.35,y+0.82,c-side*5.],[1.41,1.4,0.14],glass);
                        }
                    }
                    if i==4{
                        s.block([x-6.24,5.,c],[0.24,3.8,4.],WHITE);
                        s.block([x-6.4,6.45,c],[0.14,0.87,3.1],rust);
                        s.block([x-6.4,5.4,c],[0.14,3.,0.87],rust);
                    }
                }}
            }
            1=>{
                s.flat(35.,0.04,z,26.,68.,cement);
                for dx in [18.,19.8,23.]{s.block([dx,0.,z],[0.12,0.12,68.],if dx==23.{GOLD}else{steel});}
                for n in -36..=36{s.block([18.9,0.,z+n as f32*0.92],[3.,0.06,0.23],[97,73,53]);}
                s.block([53.5,0.,z],[11.,12.,62.],cement);
                s.block([37.,8.,z],[25.,0.52,68.],steel);
                for k in -5..=5{
                    let c=z+k as f32*6.;
                    s.block([26.,0.,c],[0.48,8.,0.48],steel);
                    s.block([37.,7.45,c],[23.,0.55,0.31],rust);
                    s.block([48.,0.1,c],[0.23,6.,4.7],glass);
                    s.block([48.,8.7,c],[0.23,2.6,4.7],glass);
                    s.block([31.,0.,c+2.],[0.83,0.53,3.],rust);
                }
                s.block([51.,12.,z],[8.,8.,8.],rust);
                s.cylinder([46.8,16.,z],2.65,0.42,0,WHITE);
                s.block([46.52,16.,z],[0.1,1.94,0.18],steel);
                s.block([46.52,15.92,z+0.63],[0.1,0.18,1.36],steel);
            }
            2=>{
                s.flat(40.,-0.01,z,16.2,16.2,steel);
                s.block([40.,0.,z],[16.4,0.53,16.4],cement);
                s.block([48.,-4.,z],[0.5,4.,16.],steel);
                for a in [-1.,1.]{
                    s.block([40.,-4.,z+a*8.],[16.,4.1,0.55],steel);
                    s.block([32.,-4.,z+a*6.],[0.46,4.,4.],cement);
                    s.block([24.,-4.,z+a*4.],[16.,5.,0.44],cement);
                    s.block([40.,-0.18,z+a*3.],[7.,0.16,0.49],if g.powered.contains(&p){[255,241,175]}else{steel});
                }
                s.block([41.,-4.,z],[0.75,2.,1.4],steel);
                s.emissive=true;s.block([40.55,-2.62,z],[0.24,0.34,0.48],if g.powered.contains(&p){[55,235,112]}else{[244,54,24]});s.emissive=false;
            }
            5=>{
                for a in [-1.,1.]{
                    s.block([40.,0.,z+a*8.],[6.,3.4,6.],[104,110,77]);
                    s.block([37.,1.3,z+a*8.],[0.2,1.24,5.],glass);
                    s.block([40.,3.4,z+a*8.],[6.5,0.33,6.5],steel);
                    for j in 0..5{s.block([34.,0.,z+a*(4.+j as f32*3.)],[1.24,1.12,2.8],cement);}
                }
                s.block([35.,0.,z+3.],[0.32,3.,0.32],steel);
                for j in 0..10{s.block([35.,2.8,z+3.-j as f32*0.65],[0.2,0.27,0.66],if j%2==0{rust}else{WHITE});}
            }
            _=>{
                for x in [40.,54.]{for c in [z-10.,z+10.]{
                    s.cylinder([x,5.,c],5.,10.,1,steel);
                    for y in [1.,7.,9.9]{s.cylinder([x,y,c],5.14,0.38,1,rust);}
                    let t=g.motion_time;
                    for k in 0..12{
                        let f=k as f32;let b=(t*0.48+f*0.17).fract();
                        s.emissive=true;
                        let h=3.1+(t*7.+f).sin()*1.8;
                        for j in 0..4{
                            let a=j as f32*0.25;
                            s.cylinder([x+3.*f.sin()+a*(t*5.+f).sin(),10.+a*h,c+3.*f.cos()],1.25-a,h*0.58,1,[255,165-j*38,19]);
                        }
                        s.emissive=false;
                        s.cylinder([x+b*8.+f.sin(),14.+b*21.,c+f.cos()*2.],2.+3.*b,4.,1,[55,50,48]);
                    }
                }}
            }
        }
        let y=if i==2{-4.}else if i==3{-0.19}else{0.};
        s.block([40.,y,z],[1.35,0.74,0.96],steel);
        s.block([40.,y+0.74,z],[1.4,0.12,1.],if g.searched.contains(&p){steel}else{GOLD});
    }
}