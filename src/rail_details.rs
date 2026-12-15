fn windscreen(s:&mut Scene,g:&Game) {
    // Paper border and UVs for the photo tucked behind the gauges.
    s.block([0.24,2.71,-1.03],[0.326,0.297,0.044],[230,207,167]);
    let first=s.vertices.len();
    s.face(&[[0.09,2.74,-1.056],[0.39,2.74,-1.056],[0.39,2.99,-1.056],[0.09,2.99,-1.056]],WHITE);
    for (v,uv) in s.vertices[first..].iter_mut().zip([[0.,1.],[1.,1.],[1.,0.],[0.,1.],[1.,0.],[0.,0.]]) {
        v.color=[uv[0],uv[1],0.,7.];
    }
    for side in [-1.,1.] {
        let span=if g.biome(g.train)==4 {1.} else {g.rain()};
        let t=-0.96+span*(0.96+0.96*(g.motion_time*5.2).sin());
        let x=side*0.81;
        if span>0. && g.cab && g.aboard && !g.road.cracked {
            let first=s.vertices.len();
            s.face(&[[x-0.385,2.54,-0.79],[x+0.385,2.54,-0.79],[x+0.385,3.68,-0.79],[x-0.385,3.68,-0.79]],WHITE);
            let mut pane=[s.vertices[first];6];
            pane.copy_from_slice(&s.vertices[first..]);
            for (v,uv) in pane.iter_mut().zip([[0.,0.],[1.,0.],[1.,1.],[0.,0.],[1.,1.],[0.,1.]]) {
                v.color=[uv[0],uv[1],(side+1.)*0.5,8.];
            }
            s.panes.push(pane);
            s.vertices.truncate(first);
        }
        let blade=|r:f32| [x+side*t.sin()*r/1.28,2.54+t.cos()*r,-0.835];
        let mut w=Model::new(s,[0.;3],0.,0.);
        w.limb(blade(0.),blade(0.35),[0.011;2],[0.013;2],[70,76,71]);
        w.limb(blade(0.18),blade(0.64),[0.019;2],[0.019;2],[28,32,31]);
    }
}

fn car_details(s:&mut Scene,g:&Game,w:Wagon,index:u32) {
    if matches!(w,Wagon::Cargo|Wagon::Shelter) {
        let half=w.entry().1;
        let shut=g.doors.get(&index).copied().unwrap_or(0.);
        s.block([1.47,3.051,0.],[0.07,0.092,4.12],[48,55,53]);
        for sign in [-1.,1.] {
            let z=sign*half*(1.5-shut);
            s.block([1.47,DECK,z],[0.075,1.91,half],livery(g.trim,[83,101,92]));
            for y in [1.18,2.81] {
                s.block([1.47,y,z],[0.105,0.078,half],[60,64,61]);
            }
            s.block([1.469,1.89,z-sign*(half*0.5-0.09)],[0.16,0.31,0.046],GOLD);
        }
    }
    if s.eye[2].abs()>32. {return;}
    if matches!(w,Wagon::Cargo|Wagon::Shelter|Wagon::Workshop|Wagon::Greenhouse){
        for z in [-0.38,0.38]{s.block([-1.55,0.22,z],[0.06,3.8,0.06],[50,54,51]);}
        for j in 0..11{s.block([-1.55,0.32+j as f32*0.34,0.],[0.07,0.065,0.82],[195,147,65]);}
    }
    let angle=if index>i32::MAX as u32{0.}else{g.wheel_distance/0.32};
    for side in [-1.,1.] {
        for z in [-2.68,-1.76,1.76,2.68] {
            for k in 0..5 {
                let (u,v)=(angle+k as f32*std::f32::consts::TAU/5.).sin_cos();
                s.block([side*1.24,0.55+u*0.195,z+v*0.195],[0.036,0.056,0.055],[141,119,84]);
            }
        }
    }
}

fn yard_panel(dc:Handle,w:i32,h:i32,g:&Game,i:usize,cfg:&crate::settings::Settings) {
    let width=(w-30).clamp(280,550);
    let x=(w-width)/2;
    let n=g.wagons.len();
    let count=n+g.parked.len();
    let rows=((h-166)/35).clamp(1,8) as usize;
    let first=i.saturating_sub(rows/2).min(count.saturating_sub(rows));
    let height=154+35*rows.min(count) as i32;
    let y=(h-height)/2;
    rect(dc,0,0,w,h,[7,14,21]);
    tile(dc,x,y,width,height,16,[19,29,39]);
    label(dc,x+16,y+12,21,WHITE,"Управление составом");
    label(dc,x+16,y+42,14,GOLD,&format!("В составе {n}   ·   На пути {}   ·   ↑ ↓ выбрать",g.parked.len()));
    for (j,wagon) in g.wagons.iter().chain(&g.parked).enumerate().skip(first).take(rows) {
        let top=y+69+(j-first) as i32*35;
        let pos=if j<n {format!("{:02}",j+1)} else {format!("{:.1} м",(g.coupler()-g.sidings[j-n]).abs())};
        if i==j { tile(dc,x+12,top,width-24,32,8,RAISED);tile(dc,x+12,top+6,4,20,2,GOLD); }
        label(dc,x+23,top+5,16,if i==j {GOLD}else{WHITE},&format!("{pos}    {}",wagon.label()));
    }
    let bottom=y+height;
    label(dc,x+16,bottom-80,14,GOLD,if i<n {"← →  Переставить     Enter  Отцепить"} else {"Enter  Прицепить в хвост"});
    label(dc,x+16,bottom-55,14,WHITE,&cfg.hint("B / Esc  Закрыть и сохранить"));
    fit(dc,x+16,bottom-30,width-32,14,[234,151,121],&g.notice);
}

fn wayside(s:&mut Scene,g:&Game) {
    let (site,age)=g.flock.unwrap_or((g.bird_site(g.train),0.));
    if age<6. && (site-s.eye[2]).abs()<117. && g.tunnel_near(site,8.).is_none() {
        for j in 0..9 {
            let f=j as f32;
            let sign=if j%2==0 {1.} else {-1.};
            let t=(age-f*0.047).max(0.);
            let x=g.track_x(site)+sign*(0.32+0.17*(f*4.).sin()+t*(4.1+f*0.47));
            let y=0.25+(3.+0.34*f)*t;
            let z=site+f*0.51+t*5.;
            let flap=(g.motion_time*24.+f).sin();
            let black=[46,39,35];
            s.block([x,y,z],[0.145,0.11,0.23],black);
            if t>0. {
                for wing in [-1.,1.] {
                    s.face(&[[x,y,z-0.13],[x,y+0.09,z+0.09],[x+wing*0.46,y+0.32*flap,z-0.118]],black);
                }
            }
        }
    }
    let base=(g.origin()+s.eye[2].floor() as i64).div_euclid(2280);
    for n in base-1..=base+1 {
        if n<0 {continue;}
        for offset in [88,1765,2100] {
            let z=(2280*n+offset-g.origin()) as f32;
            if (z-s.eye[2]).abs()>182. || !g.coach_site(z) {continue;}
            for k in -7..7 {draw_track(s,-12.,-12.,z+k as f32*4.,(s.eye[2]-z).abs()<45.,0.);}
            for d in [-12.,0.,12.] {
                let center=z+d;
                let rust=[126,64,44];
                let rail=[49,54,51];
                s.block([-12.,0.79,center],[3.57,0.36,11.38],rail);
                for dx in [-1.46,1.46] {
                    let x=-12.+dx;
                    for p in [-4.6,-3.6,3.6,4.6] {s.cylinder([x,0.59,center+p],0.35,0.42,0,rail);}
                    s.block([x,1.15,center],[0.17,0.94,11.24],rust);
                    s.block([x,2.09,center],[0.2,0.14,11.24],[163,130,86]);
                    s.block([x,3.18,center],[0.18,0.43,11.24],rust);
                    for i in -4..=4 {
                        let p=center+i as f32*1.37;
                        s.block([x,2.22,p],[0.16,0.98,0.22],rail);
                        if i<4 && (i+4)%3!=0 {s.block([x,2.22,p+0.68],[0.056,0.97,1.15],[49,66,65]);}
                    }
                }
                for dz in [-5.54,5.54] {s.block([-12.,1.14,center+dz],[3.,2.46,0.18],rust);}
                s.block([-12.,3.59,center],[3.46,0.18,11.58],rail);
                s.block([-12.,3.76,center],[2.67,0.17,11.49],[72,79,73]);
            }
        }
    }
}
