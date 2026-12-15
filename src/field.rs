#[cfg(test)]
mod field_checks{
    use super::*;
    #[test]fn loose_item_brakes_and_round_trips(){
        let mut g=Game::with_seed(5);g.aboard=false;g.y=DECK;
        g.wagons.push(Wagon::Flatbed);g.z=g.train-FIRST_WAGON;g.x=g.track_x(g.z);
        g.food=1;g.drop_or_take();assert_eq!(g.food,0);
        g.road.field.speed=20.;g.field_tick(0.05);
        let mut v=Game::decode(&g.encode()).unwrap();
        assert!(v.road.field.loose[&0][0].1.0>0.);
        v.drop_or_take();assert_eq!(v.food,1);
    }
    #[test]fn ice_and_camp(){
        let mut g=Game::with_seed(33);g.aboard=false;g.x=Lake::X;g.z=2140.;g.health=100.;
        assert!(!g.wall(g.x,g.z));g.field_tick(1.7);
        assert_eq!(g.health,82.);assert!(g.wall(Lake::X,2140.));
        g.x=10.;g.z=6.;g.y=0.;g.wood=2;g.food=1;g.hunger=10.;
        g.field_key(3);g.field_key(3);g.field_tick(5.1);
        assert_eq!((g.food,g.wood,g.hunger),(0,0,75.));
    }
    #[test]fn upgrades_and_vehicle(){
        let mut g=Game::with_seed(10);g.aboard=false;g.x=22.;g.z=144.;g.y=0.;g.metal=21;
        g.field_key(8);assert!(g.road.field.driving);g.field_key(8);
        g.wagons.push(Wagon::Shelter);g.wood=8;g.z=g.train-FIRST_WAGON;g.x=g.track_x(g.z);g.y=DECK;
        g.field_key(5);g.field_key(6);assert_eq!(g.road.field.mods[&0],3);
        g.wagons.push(Wagon::Workshop);g.z-=WAGON_SPACING;g.x=g.track_x(g.z);g.field_key(7);
        assert_eq!(g.road.field.motor,1);assert_eq!(g.metal,2);
    }
}
#[derive(Default)]
pub struct Field {
    pub loose:HashMap<u32,Vec<(u8,(f32,f32))>>,pub packs:HashMap<u8,Vec<u32>>,pub ids:Vec<u8>,pub me:u8,pub driver:u8,pub down:bool,pub talk:u8,
    pub boards:HashSet<i64>,pub mods:HashMap<u32,u8>,pub motor:u8,
    pub fire:Option<(f32,f64)>,pub cook:f32,pub burn:f32,
    pub ice:f32,pub hole:Option<i64>,pub noise:f32,pub reach:f32,
    pub speed:f32,pub sparks:f32,pub slide:f32,pub velocity:f32,
    pub car:Option<(f32,f64)>,pub driving:bool,pub wildfire:f32,pub grove:i64,
    pub mud:f32,pub snow:f32,
}
impl Game {
    pub fn drop_or_take(&mut self){
        if self.aboard || self.y<DECK-0.1 || self.y>DECK+0.35{return;}
        let car=self.wagon_centers(self.z,3.3).find_map(|(c,w,i)|{
            let (x,z)=self.carriage_local(self.x,self.z,c);
            (matches!(w,Wagon::Flatbed|Wagon::Shelter|Wagon::Cargo) && x.abs()<1.4 && z.abs()<3.).then_some((i,z))
        });
        let Some((i,z))=car else{self.message("Нужна платформа, крытый вагон или склад");return;};
        let items=self.road.field.loose.entry(i).or_default();
        let near=items.iter().position(|(_,p)|(p.0-z).abs()<0.8);
        let id=near.map_or(self.road.order[self.road.selected],|n|items[n].0);
        let count=match id{0=>&mut self.food,1=>&mut self.water,2=>&mut self.wood,3=>&mut self.metal,4=>&mut self.cans,5=>&mut self.ammo,_=>&mut self.road.cells};
        if let Some(n)=near{items.remove(n);*count+=1;self.message("Предмет в рюкзаке");}
        else if *count>0 && items.len()<8{*count-=1;items.push((id,(z,0.)));self.message("Предмет на полу · N подобрать");}
        else{self.message("Нет предмета или места в вагоне");}
        self.road.field.reach=0.46;
    }
    pub fn garage(&self)->(f32,f32){
        self.road.field.car.map(|(x,z)|(x,(z-self.origin as f64) as f32)).unwrap_or((22.,(144-self.origin) as f32))
    }
    pub fn field_key(&mut self,k:usize){
        if self.aboard || self.mounted.is_some(){return;}
        if self.road.field.driving{
            if k==8{self.road.field.driving=false;self.message("Машина оставлена здесь");}
            return;
        }
        let car=self.wagon_centers(self.z,4.).find(|(c,_,_)|{
            let (a,b)=self.carriage_local(self.x,self.z,*c);a.abs()<1.65 && b.abs()<3.35 && self.y>=DECK-0.1
        });
        let result=match k{
            3=>{
                if self.road.field.cook>0.{"Еда ещё готовится"}
                else if self.road.field.fire.is_some_and(|(x,z)|(self.x-x).hypot(self.z-(z-self.origin as f64) as f32)<3.){
                    if self.food==0{"Нужна еда"}
                    else{self.food-=1;self.road.field.cook=5.;"Еда на огне · останься рядом на 5 секунд"}
                }else if self.wood<2 || self.y.abs()>0.2 || self.sheltered() || (self.x-self.track_x(self.z)).abs()<4. || Lake::near(self.origin,self.z,16.).is_some_and(|l|l.depth(self.x,self.z)<1.1){"Нужны 2 доски и открытая площадка вдали от рельсов"}
                else{self.wood-=2;self.road.field.fire=Some((self.x,self.z as f64+self.origin as f64));self.road.field.burn=100.;"Костёр · 3 приготовить порцию еды"}
            }
            4=>{
                let door=self.houses_near(self.z,4.).find(|h|h.kind()==SiteKind::House && (self.x-h.x+h.x.signum()*3.2).hypot(self.z-h.z)<2.6);
                let Some(h)=door else{self.message("Подойди к двери дома");return;};
                if self.road.field.boards.remove(&h.id){self.wood+=1;"Проход открыт · возвращена доска"}
                else if self.wood<3{"Нужны три доски"}else{self.wood-=3;self.road.field.boards.insert(h.id);"Дверь заколочена · 4 разобрать"}
            }
            5|6=>{
                let Some((_,w,i))=car else{self.message("Встань на вагон");return;};
                let flags=self.road.field.mods.entry(i).or_default();
                if k==5 {
                    if w!=Wagon::Shelter{"Нужен крытый вагон"}
                    else if *flags&1!=0{"Поднимись по боковой лестнице на Q"}
                    else if self.wood<8 || self.metal<4{"Нужно 8 досок и 4 металла"}
                    else{self.wood-=8;self.metal-=4;*flags|=1;"Верхняя палуба готова · Q у лестницы"}
                }else if !matches!(w,Wagon::Shelter|Wagon::Cargo|Wagon::Workshop){"Нужна прочная крыша"}
                else if *flags&2==0 && self.metal<5{"На прожектор нужно 5 металла"}
                else{if *flags&2==0{self.metal-=5;*flags|=2;self.spotlight_on=true;}else{self.spotlight_on=!self.spotlight_on;}
                    if self.spotlight_on{"Прожекторы включены"}else{"Прожекторы выключены"}}
            }
            7=>if !matches!(car,Some((_,Wagon::Workshop,_))){"Встань в мастерской"}
                else if self.road.field.motor>=3{"Мотор улучшен полностью"}
                else if self.metal<6{"Нужно 6 металла"}
                else{self.metal-=6;self.road.field.motor+=1;"Улучшены тяга и максимальная скорость"},
            8=>{
                let (x,z)=self.garage();
                if (self.x-x).hypot(self.z-z)>3. || self.y>0.4{"Автомобиль у города на 144 м или на месте парковки"}
                else if self.road.field.car.is_none() && self.metal<4{"Ремонт машины · 4 металла"}
                else if self.fuel<1.{"Нужно топливо"}
                else{if self.road.field.car.is_none(){self.metal-=4;}
                    self.road.field.car=Some((x,z as f64+self.origin as f64));self.road.field.driving=true;"W/S ход · мышь поворот · 8 выйти"}
            }
            _=>return
        };
        self.road.field.reach=0.46;
        self.message(result);
    }
    pub fn acoustics(&self)->usize{
        let z=if self.aboard{self.train}else{self.z};
        if self.tunnel_near(z,0.).is_some(){2}
        else if !self.aboard && (self.tower_at(self.x,z).is_some()||self.houses_near(z,3.).any(|h|h.kind()==SiteKind::House && (h.x-self.x).abs()<3.)){1}else{0}
    }
    fn field_tick(&mut self,dt:f32){
        let z=if self.aboard{self.train}else{self.z};
        let snow=self.biome(z)==4;
        let outside=!self.aboard && !self.sheltered();
        let rain=self.rain();
        let lake=Lake::near(self.origin,z,13.).filter(|l|snow && outside && l.depth(self.x,z)<0.68);
        let f=&mut self.road.field;
        f.reach=(f.reach-dt).max(0.);f.noise=(f.noise-dt).max(0.);
        f.sparks=if f.speed-self.speed>dt*15. && f.speed>4.{0.27}else{(f.sparks-dt).max(0.)};
        for (&idx,items) in &mut f.loose{
            if idx as usize>=self.wagons.len(){continue;}
            for (id,(at,v)) in items{
                *v+=(f.speed-self.speed)*if self.reverse{-0.57}else{0.57};
                *v*=(-dt*(1.4+*id as f32*0.21)).exp();*at+=dt**v;
                if at.abs()>2.68{*at=at.clamp(-2.68,2.68);*v*= -0.29;}
            }
        }
        f.velocity+=(f.speed-self.speed)*0.45*if self.reverse{-1.}else{1.};
        f.speed=self.speed;f.velocity*=(-dt*2.7).exp();f.slide+=dt*f.velocity;
        if f.slide.abs()>2.2{f.slide=f.slide.clamp(-2.2,2.2);f.velocity*= -0.36;}
        f.snow=(f.snow+dt*if snow && outside{0.12}else{-0.05}).clamp(0.,1.);
        f.mud=(f.mud+dt*if outside && !snow && self.y<0.2{rain*0.09}else{-0.008}).clamp(0.,1.);
        if f.driving{
            self.fuel=(self.fuel-0.09*dt).max(0.);
            f.car=Some((self.x,self.origin as f64+self.z as f64));
            if self.fuel==0. || self.aboard{f.driving=false;}
        }
        if let Some(l)=lake{
            f.ice+=dt;
            if f.ice>1.6{
                f.driving=false;
                f.hole=Some(self.origin+l.z.round() as i64);self.x=Lake::X+Lake::WIDTH*1.1;self.z=l.z;
                if f.car.is_some_and(|(_,p)|(p-self.origin as f64-l.z as f64).abs()<13.){f.car=Some((self.x,self.origin as f64+l.z as f64));}
                self.health=(self.health-18.).max(0.);f.ice=0.;self.hurt_flash=0.4;
                self.message("Лёд проломился! Выбрались на берег");return;
            }
        }else{f.ice=0.;}
        if let Some((x,p))=f.fire{
            f.burn-=dt;
            if f.cook>0.{
                f.cook=(f.cook-dt).max(0.);
                if f.cook==0.{
                    if !self.aboard && (self.x-x).hypot(self.z-(p-self.origin as f64) as f32)<4.{
                        self.hunger=(self.hunger+65.).min(100.);self.health=(self.health+20.).min(100.);
                        self.message("Горячий ужин · +65 сытости и +20 здоровья");
                    }else{self.food+=1;}
                    return;
                }
            }else if f.burn<=0.{f.fire=None;}
        }
        let p=self.origin+z.floor() as i64;
        if p.rem_euclid(2280).abs_diff(690)<110 && self.storm_clock>55. && self.storm_clock<58. && f.wildfire==0.{
            f.grove=p.div_euclid(2280)*2280+690;f.wildfire=75.;
        }
        f.wildfire=(f.wildfire-dt*(1.+rain*12.)).max(0.);
        if f.wildfire>0. && outside && (self.x+22.).hypot((self.origin-f.grove) as f32+self.z)<(75.-f.wildfire).min(16.){self.health=(self.health-dt*12.).max(0.);}
    }
}