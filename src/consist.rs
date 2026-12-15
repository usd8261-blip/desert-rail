use super::*;

fn exchange<K: Eq+std::hash::Hash+Copy,V>(map:&mut HashMap<K,V>,a:K,b:K) {
    if a==b {return;}
    let left=map.remove(&a);
    if let Some(v)=map.remove(&b){map.insert(a,v);}
    if let Some(v)=left {map.insert(b,v);}
}

impl Game {
    // Attached cars count up from zero. Reserve slots count down from u32::MAX.
    fn swap_load(&mut self,a:u32,b:u32) {
        exchange(&mut self.road.field.loose,a,b);
        exchange(&mut self.road.field.mods,a,b);
        exchange(&mut self.crops,a,b);
        exchange(&mut self.furniture_on_wagons,a,b);
        exchange(&mut self.closed,a,b);
        exchange(&mut self.doors,a,b);
        for f in Furniture::ALL {
            exchange(&mut self.furniture_poses,(a,f.code()),(b,f.code()));
        }
    }

    pub fn yard_key(&mut self,key:usize) {
        if !self.aboard || self.speed>0.001 || self.dead() {
            self.message("Для сцепки останови поезд и сядь за управление.");
            return;
        }
        let n=self.wagons.len();
        let count=n+self.parked.len();
        let Some(i)=self.yard else {
            if count==0 {self.message("Сначала построй вагон у верстака.");}
            else {self.yard=Some(0); self.notice.clear();}
            return;
        };
        self.notice.clear();
        match key {
            0|19=>self.yard=None,
            22=>self.yard=Some(i.saturating_sub(1)),
            23=>self.yard=Some((i+1).min(count-1)),
            24|25 if i<n=>{
                let j=if key==24 {i.saturating_sub(1)} else {(i+1).min(n-1)};
                self.wagons.swap(i,j);
                self.swap_load(i as u32,j as u32);
                self.yard=Some(j);
            }
            10 if i<n=>{
                let car=self.wagons[i];
                if car==Wagon::Power && self.road.reserve>0.1 {self.message("Сначала отключи генератор и разряди АКБ");return;}
                if car==Wagon::Cargo && self.cargo_wood.max(self.cargo_metal)>self.cargo_capacity().saturating_sub(40) {
                    self.message("Сначала разгрузи склад.");return;
                }
                if car==Wagon::Water && self.reserve_water>6*(self.wagons.iter().filter(|&&w|w==car).count() as u32-1) {
                    self.message("Сначала забери воду из цистерны.");return;
                }
                for j in i..n-1 {self.swap_load(j as u32,j as u32+1);}
                self.swap_load((n-1) as u32,u32::MAX-self.parked.len() as u32);
                self.parked.push(self.wagons.remove(i));
                self.sidings.push(self.coupler());
                self.yard=Some(count-1);
                if !self.wagons.contains(&Wagon::Spotlight){self.spotlight_on=false;}
            }
            10=>{
                let slot=i-n;
                if (self.sidings[slot]-self.coupler()).abs()>0.65 {self.message("Подведи хвост к ближайшему вагону.");return;}
                self.sidings.swap_remove(slot);
                let last=u32::MAX-(self.parked.len()-1) as u32;
                self.swap_load(u32::MAX-slot as u32,last);
                self.swap_load(last,n as u32);
                self.wagons.push(self.parked.swap_remove(slot));
                self.yard=Some(n);
            }
            _=>{}
        }
    }

    pub fn door_near(&self)->Option<u32> {
        if self.aboard || self.mounted.is_some(){return None;}
        self.wagon_centers(self.z,2.7).find_map(|(center,w,i)|{
            let (x,z)=self.carriage_local(self.x,self.z,center);
            (matches!(w,Wagon::Cargo|Wagon::Shelter) && (-0.25..3.2).contains(&x) && z.abs()<1.38).then_some(i)
        })
    }

    pub fn toggle_door(&mut self) {
        let (a,b)=self.carriage_local(self.x,self.z,self.train);
        if self.aboard || (a.abs()<1.7 && (b+3.34).abs()<1.65) {
            if !self.aboard && (b+3.34).abs()<0.33 {self.message("Отойди от двери");return;}
            self.road.shut=!self.road.shut;return;
        }
        if let Some(i)=self.door_near(){
            let shut=self.closed.contains_key(&i);
            if shut {self.closed.remove(&i);} else {self.closed.insert(i,true);}
        }
    }

    pub(super) fn update_cars(&mut self,dt:f32) {
        let snow=self.biome(self.train)==4;
        let dust=if matches!(self.biome(self.train),0|2) {self.speed*0.00023+self.storm()*0.022} else {0.};
        self.grit=(self.grit+dt*(dust-if snow {0.}else{self.rain()*0.029})).clamp(0.,1.);
        for i in 0..self.wagons.len() as u32 {
            if !self.closed.contains_key(&i) && !self.doors.contains_key(&i){continue;}
            let center=self.train-FIRST_WAGON-i as f32*WAGON_SPACING;
            let (x,z)=self.carriage_local(self.x,self.z,center);
            if !self.aboard && (1.10..1.60).contains(&x) && z.abs()<self.wagons[i as usize].entry().1+0.12 {
                self.closed.remove(&i);
            }
            let t=self.doors.entry(i).or_default();
            *t=(*t+if self.closed.contains_key(&i){dt*2.4}else{-dt*2.4}).clamp(0.,1.);
            if *t==0. {self.doors.remove(&i);}
        }
        if let Some((site,age))=&mut self.flock {
            *age+=dt;
            if *age>6. && self.train>*site+115. {self.flock=None;}
        } else if self.speed>1. {
            let z=self.bird_site(self.train);
            if (0.0..34.).contains(&(z-self.train)) {self.flock=Some((z,0.));}
        }
    }
    pub fn bird_site(&self,z:f32)->f32 {
        let n=(self.origin+z.floor() as i64+44).div_euclid(230);
        (n*230+71-self.origin) as f32
    }
}

impl Game {
    pub fn coach_site(&self,z:f32)->bool {
        self.track_x(z).abs()<0.1 && !self.houses_near(z,25.).any(|h|h.x<0.)
            && !self.forks_near(z,25.).any(|f| f.start<z+25. && f.start+crate::route::FORK_LENGTH>z-25.)
    }
    pub(super) fn coach_wall(&self,x:f32,z:f32)->bool {
        if (x+12.).abs()>1.86 {return false;}
        let n=(self.origin+z.floor() as i64).div_euclid(2280);
        n>=0 && [88,1765,2100].into_iter().any(|offset|{
            let center=(n*2280+offset-self.origin) as f32;
            (z-center).abs()<17.85 && self.coach_site(center)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn door_blocks_crossing_and_reopens_for_player() {
        let mut g=Game::with_seed(1);
        g.wagons.push(Wagon::Shelter);
        g.aboard=false;g.x=2.7;g.z=-FIRST_WAGON;
        g.toggle_door();g.update_cars(1.);
        assert!(g.wall(1.3*TRAIN_WIDTH_SCALE,g.z));
        g.toggle_door();g.update_cars(1.);
        assert!(!g.wall(1.3*TRAIN_WIDTH_SCALE,g.z));
        g.x=1.3*TRAIN_WIDTH_SCALE;
        g.toggle_door();g.update_cars(1.);
        assert!(!g.wall(g.x,g.z));
    }
    #[test]
    fn cannot_drop_loaded_last_car_or_change_moving_train() {
        let mut g=Game::with_seed(11);
        g.wagons=vec![Wagon::Water,Wagon::Cargo];
        g.reserve_water=1;g.cargo_metal=1;
        g.speed=1.;g.yard_key(19);assert!(g.yard.is_none());
        g.speed=0.;g.yard_key(19);g.yard_key(10);g.yard_key(23);g.yard_key(10);
        assert!(g.parked.is_empty());
    }
}
