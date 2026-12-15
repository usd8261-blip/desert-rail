use super::*;

impl Game {
    pub fn bridge(&self,z:f32)->f32 {
        let n=(self.origin+z.floor() as i64-1196+1140).div_euclid(2280).max(0);
        let center=(1196+n*2280-self.origin) as f32;
        if self.fork_at(center).enabled(self.dense_forks_through) {center+380.} else {center}
    }
    pub fn biome(&self,z:f32)->usize {
        (self.origin+z.floor() as i64).div_euclid(456).rem_euclid(5) as usize
    }
    pub fn rain(&self)->f32 {
        ((self.storm_clock-24.)/6.).min((53.-self.storm_clock)/6.).clamp(0.,1.)
    }
    pub fn lit(&self)->bool { self.lights && self.battery>0. }
    pub fn controls(&mut self,code:usize) {
        if !self.aboard {return;}
        match code {
            13=>{self.cab=!self.cab; self.yaw=self.track_yaw(self.train); self.pitch=if self.cab {-0.16} else {-0.24};}
            14=>{self.lights=!self.lights; self.message(if self.lights {"Свет включён"}else{"Свет выключен"});}
            15=>{self.generator=!self.generator; self.message(if self.generator {"Генератор заряжает АКБ на ходу"}else{"Генератор отключён"});}
            16|17=>{
                let color=if code==16 {&mut self.paint} else {&mut self.trim};
                *color=(*color+1)%5;
                let name=["Заводская","Бордо","Индиго","Хвоя","Охра"][*color as usize];
                self.message(format!("{} · {name}",if code==16 {"Локомотив"} else {"Вагоны"}));
            }
            18=>{self.channel=(self.channel+1)%3; self.broadcast=0.;
                self.receive(["Радио выключено","88.4 FM · Западный ветер","107.7 FM · Незнакомый сигнал"][self.channel as usize]);}
            _=>{}
        }
    }
    pub(super) fn garden(&mut self) {
        let id=self.wagon_centers(self.z,1.35).find(|(_,w,_)|*w==Wagon::Greenhouse).map(|a|a.2);
        let Some(id)=id else {return;};
        match self.crops.get(&id).copied() {
            Some(p) if p>=60.=>{ self.crops.remove(&id); self.food=self.food.saturating_add(3); self.message("Собран урожай · +3 еды"); }
            Some(p)=>self.message(format!("Рост {:.0}% · ночью нужен свет",p/0.6)),
            None if self.water>0=>{self.water-=1;self.crops.insert(id,0.);self.message("Посев полит · урожай через 60 секунд роста");}
            None=>self.message("Для посева нужна 1 вода"),
        }
    }
    pub(super) fn journey_tick(&mut self,dt:f32,input:f32) {
        self.motion_time=(self.motion_time+dt)%1200.;
        self.throttle=if self.aboard {input} else {0.};
        let target=if self.fuel>0. {3.+self.speed*0.32+self.throttle.max(0.)} else {0.};
        self.pressure=(self.pressure+(target-self.pressure).clamp(-dt*2.,dt*2.)).clamp(0.,12.);
        let drain=if self.lights {0.08+0.045*self.wagons.len() as f32} else {0.}
            +if self.spotlight_on {0.39} else {0.}+if self.channel>0 {0.09} else {0.};
        let charge=if self.generator {self.speed*0.115} else {0.};
        let active=self.wagons.contains(&Wagon::Power);
        if active && self.generator && self.fuel>0. && self.road.reserve<99.99 {
            let gain=(dt*2.).min(100.-self.road.reserve).min(self.fuel*40.);
            self.fuel-=gain/40.;self.road.reserve+=gain;
        }
        let supply=if active {self.road.reserve.min(dt*3.).min((100.-self.battery).max(0.))}else{0.};
        self.road.reserve-=supply;
        self.battery=(self.battery+(charge-drain)*dt+supply).clamp(0.,100.);
        if !self.is_night() || self.lit() {
            for (&i,p) in &mut self.crops {if (i as usize)<self.wagons.len(){*p=(*p+dt).min(60.);}}
        }
        self.secret_wait=(self.secret_wait-dt).max(0.);
        if self.channel==2 && self.battery>0. && self.aboard {
            self.broadcast+=dt;
            if self.broadcast>14. && self.radio_time<=0. {
                self.radio_roll=self.radio_roll.wrapping_add(1);
                let roll=mix_seed(self.loot_seed.wrapping_add(self.radio_roll)^0x1077);
                if self.secret_wait==0. && roll%50==0 {
                    self.receive(SECRET_FM);
                    self.radio_time=crate::audio::SECRET_SECONDS;
                    self.secret_wait=300.;
                } else {
                let i=((self.motion_time/14.) as usize)%4;
                self.receive(["Вить, приём. Ты ключ от склада куда дел?","У кого там микрофон зажат? Всю линию заняли.",
                    "По мосту кто-то идёт. Фонариком машет.","…я ему два раза гудел. Он даже не обернулся."][i]);
                }
                self.broadcast=if self.radio==SECRET_FM {-crate::audio::SECRET_SECONDS}else{0.};
            }
        }
        let fade=dt*(1.+self.storm()*5.);
        for p in &mut self.prints {p.3-=fade;}
        self.prints.retain(|p|p.3>0.);
        if !self.aboard && self.grounded && self.mounted.is_none() && self.y.abs()<0.01
            && self.biome(self.z)==0 && !self.sheltered() && (self.x-self.track_x(self.z)).abs()>2.5
            && self.prints.last().is_none_or(|p|(self.x-p.0).hypot(self.z-p.1)>0.68) {
            let side=if self.prints.len()%2==0 {0.12} else {-0.12};
            self.prints.push((self.x+side*self.yaw.cos(),self.z-side*self.yaw.sin(),self.yaw,14.));
        }
    }
}
