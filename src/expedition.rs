use super::*;
const NAMES:[&str;7]=["Заброшенный город","Вокзал","Бункер","Затопленная деревня","Больница","Блокпост","Нефтебаза"];
impl Game {
    pub fn coupler(&self)->f64 {self.origin as f64+self.train as f64-FIRST_WAGON as f64-self.wagons.len() as f64*WAGON_SPACING as f64}
    pub fn clearance(&self)->f32 {self.sidings.iter().map(|p|(self.coupler()-p) as f32).fold(f32::INFINITY,f32::min)}
    pub fn blood(&self)->bool {self.day%4==0 && self.is_night()}
    pub fn site(&self,z:f32)->(i64,usize,f32) {
        let d=self.origin+z.floor() as i64;
        [144,1040,1440,1696,1960,2424,3320].into_iter().enumerate().map(|(i,a)|{
            let p=a+4560*((d-a+2280).div_euclid(4560).max(0));(p,i,(p-self.origin) as f32)
        }).min_by_key(|t|(t.0-d).abs()).unwrap()
    }
    pub fn marker(&self)->String {
        if let Some(h)=self.road_hint(){return h;}
        if let Some((name,_))=self.village_clue(){return format!("Q  ·  {name}");}
        if self.aboard && self.reverse && !self.sidings.is_empty(){return format!("До сцепки · {:.1} м",self.clearance());}
        let z=if self.aboard{self.train}else{self.z};
        let (p,i,c)=self.site(z);
        if !self.aboard && self.ladder().is_some(){return "Q  Лестница на крышу".into();}
        if (z-c).abs()>118. {return String::new();}
        if !self.aboard && (self.x-40.).hypot(z-c)<3. {
            if i==2 && !self.powered.contains(&p){return "Q  Включить питание".into();}
            if !self.searched.contains(&p){return "Q  Осмотреть ящик".into();}
        }
        format!("{} · {:.0} м",NAMES[i],((if self.aboard {self.train_x()}else{self.x})-40.).hypot(z-c))
    }
    pub(super) fn site_wall(&self,x:f32,z:f32)->bool{
        if self.city_block(x,z).is_some(){return self.indoor_wall(x,z);}
        if x<14. || x>76. {return false;}
        let (_,i,c)=self.site(z);let a=x-40.;let b=(z-c).abs();
        if b>36. {return false;}
        match i {
            0|4=>self.indoor_wall(x,z),
            3=>[0.,18.].into_iter().any(|u|(a-u).abs()<6.2 && (b-12.).abs()<5.2),
            1=>a>8. && a<19. && b<31.,
            2=> (a< -8. && a> -24. && (3.6..4.5).contains(&b)) || (a.abs()<8.5 && b<8.5 && (a>7.5 || b>7.5 || a< -7.5 && b>3.6)),
            5=>a.abs()<3.2 && (b-8.).abs()<3.2,
            _=>[0.,14.].into_iter().any(|u|(a-u).hypot(b-10.)<5.4)
        }
    }
    fn ladder(&self)->Option<(f32,f32,f32)>{
        if self.mounted.is_some(){return None;}
        self.wagon_centers(self.z,4.).find_map(|(c,w,_)|{
            let h=cover(w)?;
            let (a,b)=self.carriage_local(self.x,self.z,c);
            if b.abs()>1.1 || !(a< -0.75 && a> -2.55 && (self.y>3.3 || a< -1.32)){return None;}
            let dx=if self.y>3.3 {-2.05}else{-1.04}*TRAIN_WIDTH_SCALE;
            let (s,k)=self.track_yaw(c).sin_cos();
            Some((self.track_x(c)+dx*k,c-dx*s,if self.y>3.3 {0.}else{h}))
        })
    }
    pub fn explore(&mut self){
        if self.road_action(){return;}
        if let Some((_,line))=self.village_clue(){self.message(line);self.notice_time=6.;return;}
        if let Some((x,z,y))=self.ladder(){
            (self.x,self.z,self.y)=(x,z,y);self.vertical_speed=0.;self.grounded=true;return;
        }
        let (p,i,c)=self.site(self.z);
        if (self.x-40.).hypot(self.z-c)>3. || self.mounted.is_some(){return;}
        if i==2 && self.powered.insert(p){self.message("Генератор запущен. Электричество восстановлено.");return;}
        if self.searched.insert(p){
            match i {4=>{self.health=(self.health+50.).min(100.);self.message("Аптечка · лечение до 50 ОЗ");},
            6=>{self.fuel+=36.;self.message("Топливо +36 л");},
            3=>{self.water+=6;self.message("Питьевая вода +6");},
            _=>{self.food+=3;self.metal+=5;self.message("Еда +3, металл +5");}}
        }
    }
    pub(super) fn roof(&self,x:f32,z:f32)->Option<f32>{
        self.wagon_centers(z,4.).find_map(|(c,w,i)|{
            let (a,b)=self.carriage_local(x,z,c);
            if a.abs()>1.48 || b.abs()>match w{Wagon::Greenhouse=>2.4,Wagon::Workshop=>2.7,_=>3.06}{return None;}
            if self.road.field.mods.get(&i).is_some_and(|m|m&1!=0){return Some(4.16);}
            Some(cover(w)?-if w==Wagon::Greenhouse{0.36*a.abs()}else{0.14*a*a})
        })
    }
    pub(super) fn climber(&mut self,m:&mut Zombie,dt:f32)->bool{
        let car=self.wagon_centers(m.z,4.).find_map(|(c,w,_)|{
            let (a,b)=self.carriage_local(m.x,m.z,c);
            (a.abs()<1.98 && b.abs()<2.3).then_some((c,cover(w)?))
        });
        let Some((c,h))=car else {if m.y>self.surface(m.x,m.z)+0.4 {m.y=self.surface(m.x,m.z);}return false;};
        if self.speed>0.1 {m.y=self.surface(m.x,m.z);return false;}
        m.attack-=dt;
        if m.y<h-0.38 {m.y+=dt*1.65;return true;}
        let (tx,tz)=if !self.aboard && self.y>3.3 && (self.z-c).abs()<3.2 {(self.x,self.z)}else{(self.track_x(c),c)};
        let d=(tx-m.x).hypot(tz-m.z);
        let t=(dt*2.35/d.max(0.01)).min(1.);
        m.x+=(tx-m.x)*t;m.z+=(tz-m.z)*t;m.y=self.roof(m.x,m.z).unwrap_or(h);
        if !self.aboard && self.y>3.3 && (self.x-m.x).hypot(self.z-m.z)<1.2 && m.attack<=0. {
            self.health=(self.health-12.).max(0.);self.hurt_flash=0.24;m.attack=1.15;
        }
        true
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn reverse_to_car(){
        let mut g=Game::with_seed(8);g.train=140.;g.wagons.push(Wagon::Shelter);
        g.yard_key(19);g.yard_key(10);g.train+=25.;g.yard_key(10);assert!(g.wagons.is_empty());
        g.reverse=true;let fuel=g.fuel;
        for _ in 0..110{g.update(0.05,1.,0.);}
        assert!((g.train-140.).abs()<0.01 && g.speed==0. && g.fuel<fuel);
        g.yard_key(10);assert_eq!(g.wagons,[Wagon::Shelter]);
    }
    #[test] fn ladder_and_horde(){
        let mut g=Game::with_seed(7);g.aboard=false;g.train=120.;g.wagons.push(Wagon::Shelter);
        g.x= -2.55;g.z=g.train-FIRST_WAGON;g.explore();assert!(g.y>4.);
        g.day=4;g.day_clock=110.;
        g.zombies.push(Zombie::new(-2.31,g.z,0.));
        for _ in 0..85{g.update_zombies(0.05);}
        assert!(g.zombies[0].y>3.5 && g.health<100. && g.zombies.len()>7);
        g.explore();assert_eq!(g.y,0.);
    }
    #[test] fn wade_to_supplies_and_back(){
        let mut g=Game::with_seed(11);g.aboard=false;g.x=17.;g.z=1696.;g.y=0.;g.yaw=0.;
        let water=g.water;
        for _ in 0..71 {g.walk(0.05,0.,1.);}
        assert!((g.y+0.62).abs()<0.05);
        g.explore();assert_eq!(g.water,water+6);
        for _ in 0..71 {g.walk(0.05,0.,-1.);}
        assert!(g.x<18. && g.y.abs()<0.05);
    }
    #[test] fn bunker_walk(){
        let mut g=Game::with_seed(12);g.aboard=false;g.x=16.;g.z=1440.;g.y=0.;g.yaw=0.;
        for _ in 0..74{g.walk(0.05,0.,1.);}
        assert!((g.y+4.).abs()<0.1);g.explore();assert!(g.powered.contains(&1440));
        for _ in 0..74{g.walk(0.05,0.,-1.);}
        assert!(g.x<17. && g.y> -0.3);
    }
}
fn cover(w:Wagon)->Option<f32>{Some(match w{Wagon::Cargo=>3.71,Wagon::Shelter=>4.16,Wagon::Workshop=>3.89,Wagon::Greenhouse=>3.95,_=>return None})}