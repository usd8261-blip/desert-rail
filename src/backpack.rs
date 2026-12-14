const ITEMS:[&str;7]=["Консервы","Вода","Доски","Металл","Канистры","Патроны","Батарейки"];
pub(crate) fn inspect(s:&mut Scene,g:&Game){
    let r=&g.road;
    s.vertices.truncate(3);s.panes.clear();s.eye=[0.,2.,-2.85];s.angles=[0.,1.,0.,1.];
    let start=s.vertices.len();
    let mut m=Model::new(s,[0.65,2.,0.],r.angle,r.tilt);
    let id=r.order[r.selected];
    match id {
        0|1|6=>{
            let color=match id{1=>[73,154,199],6=>IRON,_=>[187,77,52]};
            let w=match id{6=>0.21,1=>0.32,_=>0.44};
            let ring=|j:i32,h:f32,d:f32|{
                let a=j as f32*std::f32::consts::TAU/32.;
                let (u,v)=r.tilt.sin_cos();let (x,z)=r.angle.sin_cos();
                let p=a.cos()*d;let q=a.sin()*d;
                [0.65+z*p+x*(v*q-u*h),2.+v*h+u*q,-x*p+z*(v*q-u*h)]
            };
            let metal=[169,162,142];
            let top=if id==1{0.37}else{0.54};
            for j in 0..32{
                let tint=(j as f32*0.196).cos()*0.22+0.22;
                let mut strip=|y:f32,h:f32,a:f32,b:f32,c:Color|{
                    m.scene.face(&[ring(j,y,a),ring(j+1,y,a),ring(j+1,h,b),ring(j,h,b)],mix(c,INK,tint));
                };
                strip(-0.56,-0.51,w+0.015,w+0.015,metal);
                strip(-0.51,-0.19,w,w,color);
                strip(-0.19,0.19,w,w,if id==1{[215,231,214]}else{GOLD});
                strip(0.19,top,w,w,color);
                strip(top,top+0.043,w+0.015,w+0.015,metal);
                if id==1{strip(top+0.043,0.54,w,0.12,color);}
                if id!=0{strip(0.54,0.65,0.12,0.12,metal);}
                for (y,d) in [(-0.56,w+0.015),(0.583,w+0.015),(0.65,0.12)]{
                    if (y==0.583 && id==1)||(y==0.65 && id==0){continue;}
                    m.scene.face(&[ring(j,y,d),ring(j+1,y,d),ring(j,y,0.)],metal);
                }
            }
        }
        2|3=>for j in 0..4{m.part([0.,j as f32*0.18-0.26,0.],[1.28-j as f32*0.08,0.16,0.5],if id==2{BROWN}else{IRON});},
        4=>{m.part([0.,-0.5,0.],[0.94,1.,0.49],[149,61,45]);m.part([0.,0.49,0.],[0.54,0.24,0.24],IRON);m.part([0.,0.,0.],[0.98,0.09,0.54],GOLD);}
        _=>{m.part([0.,-0.305,0.],[1.14,0.61,0.59],[85,94,58]);for x in [-0.3,0.3]{m.part([x,-0.315,0.],[0.1,0.63,0.61],IRON);}}
    }
    for v in &mut s.vertices[start..]{v.color[3]=2.;}
}
fn road_hud(dc:Handle,w:i32,h:i32,g:&Game)->bool{
    let r=&g.road;
    if r.panel==1 {
        let counts=[g.food,g.water,g.wood,g.metal,g.cans,g.ammo,r.cells];
        let wide=(w/3).clamp(150,300);
        rect(dc,0,0,wide+32,h,INK);label(dc,19,17,22,GOLD,"Рюкзак");
        for (i,&id) in r.order.iter().enumerate(){
            let (x,y,b,d)=crate::game::Road::cell(w,h,i);
            rect(dc,x,y,b,d,if r.selected==i {[51,88,84]}else{[34,47,51]});
            label(dc,x+10,y+6,15,WHITE,ITEMS[id as usize]);
            label(dc,x+b-47,y+6,15,GOLD,&format!("{}",counts[id as usize]));
        }
        rect(dc,0,h-40,w,40,INK);label(dc,15,h-30,14,WHITE,"ЛКМ  Переместить стопку или вращать модель    ·    I  Закрыть");
        label(dc,wide+57,24,20,WHITE,ITEMS[r.order[r.selected] as usize]);
        label(dc,wide+57,56,15,GOLD,&format!("J  Фонарь {:.0}%    K  Заменить батарейку",r.charge));
        if let Some(i)=r.drag{let(x,y)=r.pointer;rect(dc,x,y,138,29,IRON);label(dc,x+6,y+4,15,GOLD,ITEMS[r.order[i] as usize]);}
        return true;
    }
    if r.panel==2{
        rect(dc,0,0,w,h,INK);
        label(dc,22,18,21,GOLD,"Схема линии    ·    Tab  Закрыть");
        let here=g.origin()+g.train as i64;
        let base=here.div_euclid(4560)*4560;
        let mut stops=vec![(base+144,"Город"),(base+793,"Тоннель"),(base+1040,"Вокзал"),(base+1440,"Бункер"),(base+1696,"Затопленная деревня"),(base+1960,"Больница"),(base+2230,"Мирный · торговля"),(base+2424,"Блокпост"),(base+3320,"Нефтебаза")];
        if (base..base+4560).contains(&g.signal_site){stops.push((g.signal_site,"Северная"));}
        for fork in g.forks_near((base+2280-g.origin()) as f32,2280.){
            if !fork.story{stops.push((g.origin()+fork.start as i64,"Развилка · вода / склад"));}
        }
        stops.extend([(base+1196,"Мост"),(base+3073,"Тоннель"),(base+3476,"Мост"),(here,"Ваш поезд")]);
        stops.sort_by_key(|s|s.0);
        let x=w/2;rect(dc,x,58,4,h-105,[117,144,141]);
        for (k,(d,title)) in stops.iter().enumerate(){
            let y=64+((h-138) as usize*k/stops.len()) as i32;
            let tx=if k%2==0{x+24}else{x-258};
            rect(dc,x-5,y+5,14,14,if *title=="Ваш поезд"{[111,255,170]}else if *d<here{IRON}else{GOLD});
            label(dc,tx,y,15,if *title=="Ваш поезд"{[111,255,170]}else{WHITE},&format!("{:.2}  {}",*d as f32/1000.,title));
        }
        label(dc,18,h-46,17,GOLD,&format!("Поезд {:.2} км   ·   До ближайшей сцепки {}",here as f32/1000.,if g.clearance().is_finite(){format!("{:.0} м",g.clearance())}else{"—".into()}));
        return true;
    }
    if r.dream>0.{
        rect(dc,0,0,w,64,[19,10,14]);rect(dc,0,h-128,w,128,[19,10,14]);
        let line=if r.dream>2.6{"Пап, ты же обещал в пятницу…"}else{"За окном пустая платформа. Кто стучит в стекло?"};
        label(dc,(w-label_width(dc,19,line))/2,h-95,19,[226,171,140],line);
        label(dc,w/2-62,h-56,15,WHITE,"X  Проснуться");return true;
    }
    if r.net==2{rect(dc,12,12,520,36,INK);label(dc,22,18,16,WHITE,"Пассажир · E выйти / сесть / взять · Q осмотр · Esc выйти из сети");}
    if !g.aboard && g.road.net==0 && !g.resting && g.notice_time<=0. && w>850 {
        label(dc,18, h-66,14,GOLD,"I  Рюкзак    Tab  Карта    J  Фонарь    K  Батарейка");
    }
    if r.lamp || r.net!=0{
        rect(dc,w/2-148,h-154,296,26,INK);
        label(dc,w/2-141,h-149,14,GOLD,&format!("Фонарь {:.0}% · АКБ {}   {}",r.charge,r.cells,if r.net==0{String::new()}else{format!("Сеть {}/4",r.peers.len()+1)}));
    }
    if g.aboard && g.cab && w>=800{
        for x in [w/2-w/5-6,w/2+6]{rect(dc,x,84,w/5,3,GOLD);}
    }
    false
}