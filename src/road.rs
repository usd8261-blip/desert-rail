#[derive(Default)]
pub struct Road {
    pub field:Field,
    pub charge:f32,pub cells:u32,pub lamp:bool,pub reserve:f32,pub order:Vec<u8>,pub quest:u8,
    pub broken:HashSet<i64>,pub shards:Vec<[f32;7]>,pub shut:bool,pub opened:bool,pub cracked:bool,
    pub door:f32,pub window:f32,pub board:f32,pub start:[f32;5],pub dream:f32,pub ghost:f32,pub ghost_day:u32,
    pub haven:f32,pub lift:Option<f32>,pub step:f32,pub thud:bool,pub clink:bool,pub whistle:bool,pub panel:u8,pub drag:Option<usize>,
    pub selected:usize,pub pointer:(i32,i32),pub angle:f32,pub tilt:f32,pub peers:Vec<[f32;4]>,pub net:u8,
}
impl Road{
    fn new()->Self{Self{charge:100.,cells:2,order:(0..7).collect(),haven:2230.,..Self::default()}}
    pub fn cell(w:i32,h:i32,i:usize)->(i32,i32,i32,i32){
        let wide=(w/3).clamp(150,300);let high=((h-114)/7).clamp(32,57);
        (16,63+i as i32*high,wide,high-3)
    }
    pub fn bag_input(&mut self,w:i32,h:i32,x:i32,y:i32,down:bool,click:bool){
        let over=(0..7).find(|&i|{let (a,b,c,d)=Self::cell(w,h,i);(a..a+c).contains(&x)&&(b..b+d).contains(&y)});
        if click {self.drag=over;if let Some(i)=over{self.selected=i;}}
        if down && self.drag.is_none() && !click {
            self.angle+=(x-self.pointer.0) as f32*0.016;
            self.tilt=(self.tilt+(y-self.pointer.1) as f32*0.014).clamp(-1.3,1.3);
        }
        if !down && let Some(i)=self.drag.take() && let Some(j)=over{self.order.swap(i,j);self.selected=j;}
        self.pointer=(x,y);
    }
}
#[derive(Clone,Copy)]
pub struct Tower {pub a:f32,pub b:f32,pub floors:i32,pub id:i64,pub x:f32,pub z:f32}
impl Game {
    pub fn city_block(&self,x:f32,z:f32)->Option<Tower>{
        if !(33.5..119.).contains(&x){return None;}
        let (p,i,c)=self.site(z);
        if i!=0{return None;}
        let col=((x-40.)/18.).round() as i64;
        let row=((z-c).abs()/24.).floor() as i64;
        if col>4 || row>2 || (row==0 && col<2){return None;}
        let id=p*1000+200+col*100+row*20+if z>c{10}else{0};
        let seed=mix_seed(self.loot_seed^id as u64);
        if seed%7==0{return None;}
        let cx=40.+col as f32*18.;let cz=c+(z-c).signum()*(12.+row as f32*24.);
        let (a,b)=(x-cx,z-cz);
        (a.abs()<6.32 && b.abs()<5.32).then_some(Tower{a,b,x:cx,z:cz,floors:3+(seed%8) as i32,id})
    }
    pub fn tower_at(&self,x:f32,z:f32)->Option<Tower>{
        if let Some(t)=self.city_block(x,z){return Some(t);}
        if !(33.5..64.5).contains(&x){return None;}
        let (p,i,c)=self.site(z);
        if i!=0 && i!=4{return None;}
        let side=if z>c{1.}else{-1.};
        let cx=if x<49.{40.}else{58.};let cz=c+side*12.;
        let (a,b)=(x-cx,z-cz);
        if a.abs()>6.32 || b.abs()>5.32{return None;}
        Some(Tower{a,b,x:cx,z:cz,floors:if i==4{3}else if cx==40.{6}else{9},id:p*1000+(cx>40.) as i64*100+(side>0.) as i64*10})
    }
    fn indoor_wall(&self,x:f32,z:f32)->bool{
        let Some(t)=self.tower_at(x,z) else{return false;};
        let (a,b)=(t.a,t.b);
        if b>2.53 && a> -3.72 {
            if a<3.8 && ((self.z-t.z)<3.7)!=(b<3.7){return true;}
            if a< -3.2 && ((b<3.7 && self.y>=3.*(t.floors-1) as f32-0.1) || (b>=3.7 && self.y<0.1)){return true;}
        }
        (a.abs()>5.73 && !(a<0. && b.abs()<0.86 && self.y<2.5)) || b.abs()>4.74
          || ((b+1.24).abs()<0.19 && (a.abs()-2.35).abs()>0.86)
          || (a.abs()<0.16 && b< -1.24)
          || ((b-2.53).abs()<0.19 && a> -3.78)
          || (b< -2. && b> -4.18 && (a.abs()-4.35).abs()<0.79)
          || (a>5.42 && b.abs()<1.)
    }
    fn indoor_floor(&self,x:f32,z:f32)->Option<f32>{
        let t=self.tower_at(x,z)?;
        let level=(self.y/3.).round().clamp(0.,(t.floors-1) as f32);
        if t.b>2.53 && t.a>= -4. {
            let d=((t.a+4.)/8.).clamp(0.,1.);

            let mut best=100.;
            for k in 0..t.floors-1{
                let h=3.*k as f32+if t.b<3.7{1.5*d}else{3.-1.5*d};
                if (h-self.y).abs()<(best-self.y).abs(){best=h;}
            }
            if (best-self.y).abs()<1.25{return Some(best);}
            if self.y<0.24 && t.a>0.{return Some(0.);}
        }
        Some(level*3.)
    }
    pub fn in_haven(&self)->bool{
        let (x,z)=if self.aboard{(self.train_x(),self.train)}else{(self.x,self.z)};
        (x-16.).hypot(z-self.road.haven)<29.
    }
    pub fn roof_noise(&self)->bool{
        self.zombies.iter().any(|m|m.y>3.32 && (m.z-if self.aboard{self.train}else{self.z}).abs()<24. && self.roof(m.x,m.z).is_some())
    }
    fn road_tick(&mut self,dt:f32){
        self.field_tick(dt);
        let z=if self.aboard{self.train}else{self.z};
        self.road.haven=(2230+4560*((self.origin+z.floor() as i64+50).div_euclid(4560).max(0))-self.origin) as f32;
        let r=&mut self.road;
        r.board=if self.aboard{(r.board-dt).max(0.)}else{0.};
        r.door+=(r.shut as u8 as f32-r.door).clamp(-dt*2.,dt*2.);
        r.window+=(r.opened as u8 as f32-r.window).clamp(-dt*1.6,dt*1.6);
        if r.lamp {r.charge=(r.charge-dt*0.48).max(0.);if r.charge==0.{r.lamp=false;}}
        if let Some(to)=r.lift {
            self.y+=(to-self.y).clamp(-dt*2.6,dt*2.6);
            self.vertical_speed=0.;self.grounded=true;
            if (self.y-to).abs()<0.01{self.y=to;r.lift=None;}
        }
        if r.dream>0. && !self.resting {r.dream=0.;}
        r.ghost=(r.ghost-dt).max(0.);
        for a in &mut r.shards{
            a[4]-=9.81*dt;
            for k in 0..3{a[k]+=dt*a[k+3];}
            if a[1]<a[6]{a[1]=a[6];a[4]=a[4].abs()*0.32;a[3]*=0.7;a[5]*=0.7;}
        }
        if self.condition<35. && !self.road.cracked{
            self.road.cracked=true;
            let z=self.train-0.8;
            self.shatter(self.train_x()+1.,3.,z,DECK);
        } else if self.condition>=85. {self.road.cracked=false;}
        if self.is_night() && self.aboard && self.speed>3. && self.road.ghost_day!=self.day
            && self.train_x().abs()<1. && self.tunnel_near(self.train,120.).is_none()
            && (self.train-self.bridge(self.train)).abs()>140.{
            self.road.ghost_day=self.day;
            if mix_seed(self.loot_seed^self.day as u64^887)%5==0{
                self.road.ghost=8.;self.road.whistle=true;self.message("Слева… На этом пути уже десять лет никто не ездит.");
            }
        }
        self.road.step-=dt;
        if self.road.step<=0. && self.roof_noise(){self.road.thud=true;self.road.step=0.37;}
    }
    pub fn lamp_key(&mut self,replace:bool){
        if replace || self.road.charge<=0. {
            if self.road.cells==0{self.message("Батарейки закончились");return;}
            if self.road.charge>=99. {return;}
            self.road.cells-=1;self.road.charge=100.;self.road.lamp=true;
        }else{self.road.lamp=!self.road.lamp;}
    }
    fn shatter(&mut self,x:f32,y:f32,z:f32,floor:f32){
        self.road.shards.clear();self.road.clink=true;
        for j in 0..34{let a=j as f32*2.4;self.road.shards.push([x,y,z,1.8*a.sin(),a.cos()+1.,2.*(a*7.).sin(),floor+0.04]);}
    }
    pub fn road_hint(&self)->Option<String>{
        if self.road.net!=2 && !self.aboard{
            let (x,z)=self.garage();
            if self.road.field.driving{return Some("W/S  Ехать · 8  Выйти".into());}
            if (self.x-x).hypot(self.z-z)<3.{return Some(if self.road.field.car.is_some(){"8  Сесть в машину"}else{"8  Ремонт · 4 металла"}.into());}
            if self.road.field.fire.is_some_and(|(x,z)|(self.x-x).hypot(self.z-(z-self.origin as f64) as f32)<3.){
                return Some(if self.road.field.cook>0.{format!("Готовится · {:.0} с",self.road.field.cook.ceil())}else{"3  Приготовить еду".into()});
            }
            if self.houses_near(self.z,4.).any(|h|h.kind()==SiteKind::House && (self.x-h.x+h.x.signum()*3.2).hypot(self.z-h.z)<2.6){return Some("4  Баррикада у двери".into());}
        }
        if !self.aboard {
            if let Some(t)=self.tower_at(self.x,self.z){
                let k=(self.y/3.).round() as i32;
                return Some(if t.a>3.55 && t.b.abs()<1.1 {format!("Лифт · {} этаж · Q ↑  R ↓",k+1)}
                else if t.b< -3.2 && t.a.abs()<3.6 && !self.road.broken.contains(&(t.id+k as i64)){"Q  Разбить стекло".into()}
                else if t.b< -1.4 {"Q  Обыскать комнату".into()}else{format!("Этаж {} из {} · лестница",k+1,t.floors)});
            }
            let d=self.z-self.road.haven;
            if (self.x-25.).hypot(d)<2.5{return Some("Q  Обмен · 2 металла за 3 еды".into());}
            if (self.x-31.).hypot(d-5.)<2.5{return Some("Q  Поговорить с Верой".into());}
            let (_,i,c)=self.site(self.z);
            if i==1 && (self.x-31.).hypot(self.z-c)<2.5{return Some("Q  Поговорить с Семёном".into());}
        }
        if self.aboard && self.wagons.contains(&Wagon::Power) && !self.reverse && (self.site(self.train).2-self.train).abs()>118. && !self.in_haven(){return Some(format!("АКБ вагона {:.0}% · G генератор",self.road.reserve));}
        if self.in_haven(){return Some("Разъезд Мирный · безопасно".into());}
        None
    }
    pub fn elevator(&mut self,dir:f32)->bool{
        if let Some(t)=self.tower_at(self.x,self.z) && t.a>3.55 && t.b.abs()<1.1{
            if self.road.lift.is_none(){self.x=t.x+4.8;self.z=t.z;self.road.lift=Some(((self.y/3.).round()+dir).clamp(0.,(t.floors-1) as f32)*3.);}
            return true;
        }
        false
    }
    fn road_action(&mut self)->bool{
        if self.elevator(1.){return true;}
        if let Some(t)=self.tower_at(self.x,self.z) && t.b< -1.4 {
            let k=(self.y/3.).round() as i64;
            if t.b< -3.2 && t.a.abs()<3.6 && self.road.broken.insert(t.id+k){
                self.shatter(t.x,self.y+1.72,t.z-4.9,k as f32*3.);return true;
            }
            if self.searched.insert(-t.id*10-k*2-(t.a>0.) as i64){
                self.metal+=2;self.road.cells+=1;self.water+=1;
                self.message("Батарейка, вода и 2 металла");
            }else{self.message("Здесь уже искали");}
            return true;
        }
        let d=self.z-self.road.haven;
        if (self.x-25.).hypot(d)<2.5{
            if self.metal>=2{self.metal-=2;self.food+=3;self.message("Получено 3 еды");}else{self.message("Нужно 2 металла");}return true;
        }
        let (_,i,c)=self.site(self.z);
        let vera=(self.x-31.).hypot(d-5.)<2.5;
        if vera || (i==1 && (self.x-31.).hypot(self.z-c)<2.5){
            let bit=if vera{4}else{1};let reward=bit*2;
            if self.road.quest&reward!=0{self.message("Спасибо за помощь, машинист.");}
            else if self.road.quest&bit==0{
                self.road.quest|=bit;
                self.message(if vera{"Вера: я вывезла детей из больницы. Принеси 4 воды для них."}else{"Семён: я тут последний дежурный. Нужны 3 доски для крыши."});
            }else if vera && self.water>=4{self.water-=4;self.road.cells+=4;self.road.quest|=reward;self.message("Вера: вот 4 батарейки из нашего запаса.");}
            else if !vera && self.wood>=3{self.wood-=3;self.cans+=1;self.road.quest|=reward;self.message("Семён: бери канистру. Счастливого пути!");}
            else{self.message(if vera{"Вере нужны 4 воды"}else{"Семёну нужны 3 доски"});}
            self.notice_time=6.;return true;
        }
        false
    }
}