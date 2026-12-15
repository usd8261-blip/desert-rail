const COOL:Color=[113,222,204];
const MUTED:Color=[167,187,201];
const RAISED:Color=[34,48,62];
const RULE:Color=[54,71,84];
#[link(name="gdi32")]
unsafe extern "system"{
    fn SetMapMode(dc:Handle,mode:i32)->i32;
    fn SetWindowExtEx(dc:Handle,w:i32,h:i32,old:*mut Point)->i32;
    fn SetViewportExtEx(dc:Handle,w:i32,h:i32,old:*mut Point)->i32;
    fn RoundRect(dc:Handle,x:i32,y:i32,r:i32,b:i32,rx:i32,ry:i32)->i32;
    fn GetStockObject(index:i32)->Handle;
}
// Measurements and hit tests share the same logical canvas.
pub(crate) fn canvas(w:i32,h:i32)->(i32,i32){
    let scale=(w as f32/1280.).min(h as f32/760.).max(1.)
        .min(w as f32/820.).min(h as f32/530.).max(0.01);
    ((w as f32/scale).round() as i32,(h as f32/scale).round() as i32)
}
pub(crate) fn pointer(w:i32,h:i32,p:&mut Point)->(i32,i32){
    let (a,b)=canvas(w,h);
    p.x=p.x*a/w.max(1);p.y=p.y*b/h.max(1);
    (a,b)
}
pub(crate) fn tile(dc:Handle,x:i32,y:i32,w:i32,h:i32,r:i32,color:Color){
    if w<=0 || h<=0{return;}
    unsafe{
        let brush=CreateSolidBrush(rgb(color));
        let old=SelectObject(dc,brush);
        let pen=SelectObject(dc,GetStockObject(8));
        RoundRect(dc,x,y,x+w+1,y+h+1,r*2,r*2);
        SelectObject(dc,pen);SelectObject(dc,old);DeleteObject(brush);
    }
}
pub(crate) fn fit(dc:Handle,x:i32,y:i32,w:i32,size:i32,c:Color,text:&str){
    if w<=0{return;}
    let mut font=size;
    while font>11 && label_width(dc,font,text)>w{font-=1;}
    if label_width(dc,font,text)<=w{label(dc,x,y+(size-font)/2,font,c,text);}
    else{
        let mut t=text.to_owned();
        while !t.is_empty() && label_width(dc,font,&t)>w-13{t.pop();}
        t.push('…');label(dc,x,y,font,c,&t);
    }
}
fn gauge(dc:Handle,x:i32,y:i32,w:i32,p:f32,c:Color){
    tile(dc,x,y,w,5,3,RULE);
    tile(dc,x,y,(w as f32*p.clamp(0.,1.)) as i32,5,3,c);
}
pub(crate) fn mark(dc:Handle,x:i32,y:i32){
    tile(dc,x,y,36,36,10,GOLD);
    tile(dc,x+8,y+5,20,20,5,INK);
    tile(dc,x+11,y+8,14,7,2,GOLD);
    for a in [11,21]{tile(dc,x+a,y+18,4,4,2,GOLD);}
    for i in 0..5{for a in [x+11-i,x+21+i]{rect(dc,a,y+25+i,4,1,INK);}}
    rect(dc,x+9,y+27,18,1,INK);
}
fn centered(dc:Handle,x:i32,y:i32,size:i32,color:Color,text:&str){
    label(dc,x-label_width(dc,size,text)/2,y,size,color,text);
}
fn wrap(dc:Handle,size:i32,width:i32,text:&str)->Vec<String>{
    let mut lines=vec![];
    let mut line=String::new();
    for word in text.split_whitespace(){
        let next=if line.is_empty(){word.to_owned()}else{format!("{line} {word}")};
        if !line.is_empty() && label_width(dc,size,&next)>width{
            lines.push(line);line=word.to_owned();
        }else{line=next;}
    }
    if !line.is_empty(){lines.push(line);}
    lines
}
fn subtitle(dc:Handle,w:i32,h:i32,speaker:&str,text:&str){
    let width=(w-620).clamp(340,690);
    let lines=wrap(dc,18,width-36,text);
    let height=45+24*lines.len() as i32;
    let y=if w<960{h-190-height}else{h-70-height};
    tile(dc,(w-width)/2,y,width,height,11,INK);
    centered(dc,w/2,y+9,13,COOL,speaker);
    for (i,line) in lines.iter().enumerate(){centered(dc,w/2,y+30+24*i as i32,18,WHITE,line);}
}
fn shortcuts(dc:Handle,w:i32,h:i32,cfg:&crate::settings::Settings){
    let width=(w-32).min(796);
    let x=(w-width)/2;let y=(h-414)/2;
    rect(dc,0,0,w,h,[7,14,21]);
    tile(dc,x,y,width,414,18,[19,29,39]);
    mark(dc,x+24,y+22);
    label(dc,x+76,y+20,26,WHITE,"Управление");
    label(dc,x+76,y+51,13,MUTED,"Отпусти F1, чтобы вернуться   ·   Esc открывает меню");
    let col=(width-64)/2;
    for (i,(key,text)) in [
        ("W / S","Тяга и тормоз"),("C / U","Вид из кабины и окна"),("V / H","Реверс и гудок"),("B / F","Состав и двери"),("L / G","Свет и генератор"),("T / M","Радио и смена канала"),("P / O","Цвет состава"),("I / Tab","Рюкзак и карта"),("J / K","Фонарь и батарейка"),("N","Положить или поднять предмет"),
        ("3 / 4","Костёр и баррикада"),("5 / 6","Верхний ярус и прожектор"),("7 / 8","Двигатель и автомобиль"),("F6 / F9","Сервер LAN или IP"),("F8","Отключиться от сети"),("F2 / F3","Голос и рация · удерживать"),("9","Передать управление"),("0 / Y","Поднять игрока или дать вещь"),("E / Q","Действие и осмотр"),("1 / 2","Еда и вода")
    ].into_iter().enumerate(){
        let a=x+24+(i as i32/10)*(col+16);let b=y+88+i as i32%10*30;
        let key=key.split(" / ").map(|s|cfg.key_text(s)).collect::<Vec<_>>().join(" / ");
        tile(dc,a,b,112,23,6,RAISED);fit(dc,a+9,b+2,96,14,GOLD,&key);
        fit(dc,a+122,b+2,col-124,15,WHITE,text);
    }
}
fn dial(dc:Handle,x:i32,y:i32,kmh:f32){
    for j in 0..37{
        let ang=(145.+j as f32*250./36.).to_radians();
        let c=if j as f32<=kmh*0.32{GOLD}else{RULE};
        let r=if j%6==0{5}else{3};
        tile(dc,x+(ang.cos()*39.) as i32-r/2,y+(ang.sin()*39.) as i32-r/2,r,r,2,c);
    }
    centered(dc,x,y-23,31,WHITE,&format!("{kmh:.0}"));
    centered(dc,x,y+11,12,MUTED,"КМ/Ч");
}