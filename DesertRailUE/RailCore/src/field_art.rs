fn down(g:&Game,id:u8)->bool{id==128 || g.road.field.packs.get(&id).is_some_and(|v|v[7]==0)}
fn crew_hud(dc:Handle,w:i32,h:i32,g:&Game,cfg:&crate::settings::Settings){
    let mut scene=Scene::new(g,w as u32,h as u32,vec![]);
    scene.focal*=cfg.focal_scale();
    let [a,b,c,d]=scene.angles;
    let f=&g.road.field;
    for (&[x,y,z,_],&id) in g.road.peers.iter().zip(&f.ids){
        let (x,y,z)=(x-scene.eye[0],y+2.25-scene.eye[1],z-scene.eye[2]);
        let ahead=x*a+z*b;
        let depth=ahead*d+y*c;
        if !(0.8..45.).contains(&depth){continue;}
        let u=w/2+((x*b-z*a)*scene.focal/depth) as i32;
        let v=h/2-((y*d-ahead*c)*scene.focal/depth) as i32;
        let name=crate::game::crew::NAMES[(id&15).min(8) as usize];
        let text=if down(g,id){format!("{name} · {} помочь",cfg.binding(44))}else{name.into()};
        let width=label_width(dc,15,&text);
        rect(dc,u-width/2-4,v-2,width+8,22,INK);label(dc,u-width/2,v,15,GOLD,&text);
    }
    let name=crate::game::crew::NAMES[f.me.min(8) as usize];
    tile(dc,16,h-112,300,56,10,INK);
    label(dc,29,h-106,14,WHITE,&format!("{}   ·   в рейсе {} / 4",name,g.road.peers.len()+1));
    let status=if f.down{"Ранен · товарищ может поднять на 0"}else if f.talk==1{"Микрофон · рядом"}else if f.talk==2{"Рация · эфир"}else if f.talk==3{"Микрофон недоступен"}else if f.driver!=0 && f.me==f.driver{"Вы управляете · W / S"}else if f.driver!=0{"Поезд ведёт гость"}else{"F2 голос · F3 рация · Y передать"};
    let text=if f.down{format!("Ранен · товарищ может поднять на {}",cfg.binding(44))}else{cfg.hint(status)};
    fit(dc,29,h-84,274,14,COOL,&text);
}
fn flames(s:&mut Scene,x:f32,y:f32,z:f32,t:f32,k:f32){
    s.emissive=true;
    for i in 0..7{
        let a=i as f32*2.39;
        let h=k*(0.62+0.29*(a+t*8.).sin());
        let u=x+a.cos()*k*0.16;let v=z+a.sin()*k*0.16;
        s.face(&[[u-k*0.12,y,v],[u+k*0.12,y,v],[u+0.14*k*(t*5.+a).sin(),y+h,v+k*0.08]],
            if i%2==0{[255,103,23]}else{[255,199,62]});
    }
    s.emissive=false;
}
fn field_world(s:&mut Scene,g:&Game){
    let f=&g.road.field;let t=g.motion_time;
    if let Some((x,p))=f.fire{
        let z=(p-g.origin() as f64) as f32;
        if (s.eye[2]-z).abs()<130.{
            for j in 0..10{let a=j as f32*0.628;s.block([x+a.sin()*0.54,0.,z+a.cos()*0.54],[0.25,0.17,0.25],IRON);}
            flames(s,x,0.04,z,t,0.93);
            if f.cook>0.{s.cylinder([x,0.61,z],0.27,0.26,1,IRON);}
        }
    }
    for h in g.houses_near(s.eye[2],100.).filter(|h|f.boards.contains(&h.id)){
        for j in 0..5{s.block([h.x-h.x.signum()*3.24,0.18+j as f32*0.4,h.z],[0.18,0.24,2.4],BROWN);}
    }
    if f.wildfire>0. && (s.eye[2]-(f.grove-g.origin()) as f32).abs()<160.{
        for j in 0..50{
            let a=j as f32*2.4;let d=(j as f32).sqrt()*2.2;
            if d>(75.-f.wildfire){break;}
            let x=-22.+a.sin()*d;let z=(f.grove-g.origin()) as f32+a.cos()*d;
            let y=terrain::height(g,x,z);
            s.block([x,y,z],[0.31,3.8,0.31],[52,37,29]);
            flames(s,x,y,z,t+a,4.*(f.wildfire/10.).min(1.));
        }
    }
    let (x,z)=g.garage();
    if (s.eye[2]-z).abs()<140.{
        let y=terrain::height(g,x,z);
        s.on_track(x,z,if f.driving{g.yaw}else{0.},1.,|s|{
            let paint=if f.car.is_some(){[51,112,115]}else{[132,69,39]};
            s.block([0.,y+0.39,0.],[1.84,0.59,3.9],paint);
            for a in [-1.,1.]{
                for b in [-1.,1.]{
                    s.cylinder([a*0.91,y+0.4,b*1.25],0.4,0.25,0,[34,32,31]);
                    s.block([a*0.83,y+0.98,b*0.86],[0.09,0.89,0.1],paint);
                }
                s.block([a*0.62,y+0.67,1.97],[0.32,0.18,0.055],GOLD);
            }
            s.block([0.,y+1.87,0.],[1.86,0.09,1.96],paint);
            panel_glass(s,[[-0.82,y+1.,0.87],[0.82,y+1.,0.87],[0.82,y+1.85,0.87],[-0.82,y+1.85,0.87]]);
        });
    }
    let trail=g.wheel_distance.min(32.);
    for i in 0..(trail/2.) as usize{
        let c=g.train+(i as f32*2.+1.)*if g.reverse{1.}else{-1.};
        for a in [-1.,1.]{
            let edge=a*1.12*TRAIN_WIDTH_SCALE;
            let x=g.track_x(c-1.)+edge;let u=g.track_x(c+1.)+edge;
            s.face(&[[x-0.032,0.264,c-1.],[u-0.032,0.264,c+1.],[u+0.032,0.264,c+1.],[x+0.032,0.264,c-1.]],[201,201,187]);
        }
    }
    if f.sparks>0.{
        s.emissive=true;
        for i in 0..52{
            let j=i as f32;let age=(t*4.+j*0.37).fract();
            let z=g.train+(j*7.).sin()*2.-age*2.;
            s.block([g.track_x(z)+if i%2==0{1.}else{-1.}*(1.43+age*0.44),0.24+age*(1.-age)*1.6,z],[0.025,0.027,0.18],[255,172,51]);
        }
        s.emissive=false;
    }
}
fn fittings(s:&mut Scene,g:&Game,i:u32,w:Wagon){
    let f=&g.road.field;
    let flags=f.mods.get(&i).copied().unwrap_or(0);
    if flags&1!=0{
        s.block([0.,4.09,0.],[2.98,0.07,6.1],BROWN);
        for a in [-1.,1.]{
            for b in [-1.,1.]{
                s.block([a*1.4,4.16,b*2.84],[0.11,1.94,0.11],IRON);
                s.block([a*1.4,4.96,b*1.8],[0.085,0.11,2.1],BROWN);
            }
            s.block([0.,4.16,a*2.89],[2.88,0.94,0.1],BROWN);
        }
        s.block([0.,6.1,0.],[3.02,0.1,6.06],IRON);
    }
    if flags&2!=0{
        let y=if flags&1!=0{6.2}else if w==Wagon::Shelter{4.14}else{3.88};
        s.block([0.,y-0.18,2.],[0.22,0.57,0.22],IRON);
        s.cylinder([0.,y+0.5,2.],0.28,0.51,2,IRON);
        s.emissive=g.spotlight_on && g.battery>0.;
        s.cylinder([0.,y+0.5,2.27],0.23,0.05,2,if s.emissive{[255,231,141]}else{[104,105,89]});
        s.emissive=false;
    }
    if let Some(items)=f.loose.get(&i){
        for (j,&(kind,(z,_))) in items.iter().enumerate(){
            let color=[[168,72,48],[76,154,184],BROWN,IRON,[167,51,34],GOLD,[81,114,64]][kind as usize];
            let x=-0.96+(j%4) as f32*0.38;
            if kind<2{s.cylinder([x,DECK+0.15,z],0.13,0.3,1,color);}
            else{s.block([x,DECK,z],[0.29,0.18,if kind==2{0.71}else{0.27}],color);}
        }
    }
    if w==Wagon::Flatbed{
        for j in 0..3{
            s.block([0.89,DECK,(f.slide+j as f32*0.39).clamp(-2.6,2.8)],[0.32,0.26,0.33],if j==1{IRON}else{BROWN});
        }
    }
}