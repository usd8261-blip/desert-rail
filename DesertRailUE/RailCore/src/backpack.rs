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
fn road_hud(dc:Handle,w:i32,h:i32,g:&Game,cfg:&crate::settings::Settings)->bool{
    let r=&g.road;
    if r.panel==1 {
        let counts=[g.food,g.water,g.wood,g.metal,g.cans,g.ammo,r.cells];
        let wide=(w/3).clamp(150,300);
        tile(dc,12,12,wide+12,h-24,16,INK);
        label(dc,30,22,23,WHITE,"Рюкзак");
        let taken=counts.iter().filter(|n|**n>0).count();
        label(dc,wide-37,30,14,COOL,&format!("{taken} / 7"));
        for (i,&id) in r.order.iter().enumerate(){
            let (x,y,b,d)=crate::game::Road::cell(w,h,i);
            let chosen=r.selected==i;
            let hover=(x..x+b).contains(&r.pointer.0) && (y..y+d).contains(&r.pointer.1);
            let c=if chosen{INK}else if counts[id as usize]==0{MUTED}else{WHITE};
            tile(dc,x+6,y,b-8,d-3,9,if chosen{GOLD}else if hover{RULE}else{RAISED});
            let mid=y+(d-3)/2;
            tile(dc,x+15,mid-11,23,22,6,if chosen{[249,198,134]}else{INK});
            centered(dc,x+26,mid-9,13,if chosen{INK}else{MUTED},&format!("{}",i+1));
            fit(dc,x+47,mid-10,b-99,15,c,ITEMS[id as usize]);
            let n=format!("{}",counts[id as usize]);
            label(dc,x+b-label_width(dc,16,&n)-17,mid-11,16,c,&n);
        }
        let sx=wide+54;
        label(dc,sx,27,13,COOL,"ОСМОТР ПРЕДМЕТА");
        label(dc,sx,48,27,WHITE,ITEMS[r.order[r.selected] as usize]);
        if counts[r.order[r.selected] as usize]==0{label(dc,sx,86,14,GOLD,"Образец · в рюкзаке нет");}
        label(dc,30,h-67,14,COOL,&format!("Фонарь   {:.0}%   ·   АКБ   {}",r.charge,r.cells));
        label(dc,30,h-44,13,MUTED,&cfg.hint("I   Закрыть"));
        let info=if r.net==2{"Y   Передать предмет"}else if r.net==1{"N   На пол или в рюкзак     Y   Передать"}else{"N   Положить на пол вагона или подобрать"};
        fit(dc,sx,h-73,w-sx-20,15,WHITE,&cfg.hint(info));
        fit(dc,sx,h-45,w-sx-20,14,MUTED,"ЛКМ   Перетащить стопку или повернуть модель");
        if let Some(i)=r.drag{let(x,y)=r.pointer;rect(dc,x,y,138,29,IRON);label(dc,x+6,y+4,15,GOLD,ITEMS[r.order[i] as usize]);}
        return true;
    }
    if r.panel==2{
        rect(dc,0,0,w,h,[7,14,21]);
        let width=(w-50).min(920);
        let x=(w-width)/2;let y=(h-566).max(28)/2;
        let height=h-2*y;
        tile(dc,x,y,width,height,18,[19,29,39]);
        mark(dc,x+24,y+22);
        label(dc,x+76,y+20,26,WHITE,"Схема линии");
        label(dc,x+width-128,y+29,14,MUTED,&cfg.hint("Tab   Закрыть"));
        let here=g.origin()+g.train as i64;
        let base=here.div_euclid(4560)*4560;
        let mut stops=vec![(base+144,"Город"),(base+793,"Тоннель"),(base+1040,"Вокзал"),(base+1440,"Бункер"),(base+1696,"Затопленная деревня"),(base+1960,"Больница"),(base+2230,"Мирный · торговля"),(base+2424,"Блокпост"),(base+3320,"Нефтебаза")];
        if (base..base+4560).contains(&g.signal_site){stops.push((g.signal_site,"Северная"));}
        for fork in g.forks_near((base+2280-g.origin()) as f32,2280.){
            if !fork.story{stops.push((g.origin()+fork.start as i64,"Развилка · вода / склад"));}
        }
        stops.extend([(base+1196,"Мост"),(base+3073,"Тоннель"),(base+3476,"Мост"),(here,"Ваш поезд")]);
        stops.sort_by_key(|s|s.0);
        let end=base+4560;
        label(dc,x+76,y+53,14,MUTED,&format!("Участок   {:.2}   —   {:.2} км",base as f32/1000.,end as f32/1000.));
        gauge(dc,x+27,y+89,width-54,(here-base) as f32/4560.,COOL);
        let rows=stops.len().div_ceil(2);
        let step=(height-176)/rows as i32;
        let col=(width-64)/2;
        for (k,(d,title)) in stops.iter().enumerate(){
            let a=x+28+(k/rows) as i32*(col+10);
            let b=y+115+(k%rows) as i32*step;
            let current=*title=="Ваш поезд";
            let color=if current{COOL}else if *d<here{MUTED}else{GOLD};
            if current{tile(dc,a,b,col-6,step-3,8,[32,65,68]);}
            if k%rows!=rows-1 && k+1<stops.len(){rect(dc,a+17,b+step/2,2,step,RULE);}
            tile(dc,a+12,b+step/2-6,12,12,6,color);
            tile(dc,a+15,b+step/2-3,6,6,3,if current{COOL}else{INK});
            fit(dc,a+34,b+step/2-10,74,14,color,&format!("{:.2}",*d as f32/1000.));
            fit(dc,a+115,b+step/2-11,col-126,16,if current{COOL}else if *d<here{MUTED}else{WHITE},title);
        }
        rect(dc,x+28,y+height-56,width-56,1,RULE);
        label(dc,x+28,y+height-40,16,COOL,&format!("Поезд   {:.2} км",here as f32/1000.));
        if g.clearance().is_finite(){label(dc,x+width-242,y+height-40,15,GOLD,&format!("До сцепки   {:.0} м",g.clearance()));}
        return true;
    }
    if r.dream>0.{
        rect(dc,0,0,w,64,[19,10,14]);rect(dc,0,h-128,w,128,[19,10,14]);
        let line=if r.dream>2.6{"Пап, ты же обещал в пятницу…"}else{"За окном пустая платформа. Кто стучит в стекло?"};
        label(dc,(w-label_width(dc,19,line))/2,h-95,19,[226,171,140],line);
        label(dc,w/2-62,h-56,15,WHITE,&cfg.hint("X  Проснуться"));return true;
    }
    if r.lamp{
        let text=format!("Фонарь   {:.0}%    /    АКБ   {}",r.charge,r.cells);
        tile(dc,16,if r.net==0{h-94}else{h-151},186,28,8,INK);
        label(dc,27,if r.net==0{h-89}else{h-146},14,COOL,&text);
    }
    if cfg.video.mirrors && g.aboard && g.cab && w>=800{
        for x in [w/2-w/5-6,w/2+6]{rect(dc,x,84,w/5,3,GOLD);}
    }
    false
}