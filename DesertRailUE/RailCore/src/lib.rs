//! Simulation and controls shared by the Windows UE4 game and its test runner.
//! The player controller supplies per-viewport input. No game window or event loop is
//! created here. Only the game thread owns a Session.
mod audio;
mod game;
mod render;
mod route;
mod settings;
mod story;
mod terrain;
mod ui;
mod view;
mod bridge;

use game::{Action,Game,save::Slot};
use ui::{Page,Ui};
use route::Wagon;

type Handle = *mut core::ffi::c_void;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Point { x: i32, y: i32 }

#[repr(C)]
#[derive(Default)]
struct Rect { left: i32, top: i32, right: i32, bottom: i32 }


#[link(name = "user32")]
unsafe extern "system" {
    fn FillRect(dc: Handle, rect: *const Rect, brush: Handle) -> i32;
}
#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(dc: Handle) -> Handle;
    fn SelectObject(dc: Handle, object: Handle) -> Handle;
    fn DeleteObject(object: Handle) -> i32;
    fn DeleteDC(dc: Handle) -> i32;
}


fn wide(text:&str)->Vec<u16>{text.encode_utf16().chain([0]).collect()}

#[repr(C)]
pub struct Input {
    width:i32, height:i32,
    x:i32,y:i32,
    dx:f32,dy:f32, dt:f32,
    focused:u32,
    down:[u8;256],
    // Press events, kept in order even when released before the next tick.
    events:[u8;64],
}

impl Input {
    fn pointer(&self)->Point { Point{x:self.x,y:self.y} }
}

struct Session {
    game:Game, ui:Ui, audio:audio::Audio, slot:Slot,
    crew:Option<game::crew::Crew>,
    narrating:Option<bool>,
    previous_keys:[bool;52],
    previous_left:bool, space_down:bool, suppress_fire:bool,
    autosave_elapsed:f32, tunnel_signal:f32,
    view:view::Prepared,
}

impl Session {
    fn new(slot:Slot, mute:bool)->Self {
        let ui=Ui::new(&slot);
        Self {game:Game::new(), ui, slot, audio:audio::Audio::open(mute),
            crew:None,narrating:None,previous_keys:[false;52],previous_left:false,
            space_down:false,suppress_fire:false,autosave_elapsed:0.,tunnel_signal:0.,
            view:Default::default()}
    }

    fn wants_cursor(&self)->bool {
        self.ui.direct.is_some() || !matches!(self.ui.page,Page::Playing|Page::Intro)
            || self.game.road.panel!=0 || self.game.yard.is_some()
    }

    fn look(game:&mut Game, s:&settings::Settings, input:&Input){
        if input.dx==0. && input.dy==0. {return;}
        let k=s.sensitivity as f32 * 0.1;
        game.look(input.dx*k,input.dy*if s.invert{-k}else{k});
    }

    fn text_key(&mut self,code:u8){
        if let Some(input)=self.ui.direct.as_mut(){
            let ch=match code{
                48..=57=>Some(code as char),
                96..=105=>Some((code-96+b'0') as char),
                190|110|191|188=>Some('.'),
                32|9 if !input.contains(' ')=>Some(' '),
                8=>{input.pop();None},
                46=>{input.clear();None},
                _=>None,
            };
            if let Some(c)=ch{
                if let Some((_,pin))=input.split_once(' '){
                    if c.is_ascii_digit() && pin.len()<6{input.push(c);}
                }else if c==' ' || input.len()<15{input.push(c);}
            }
            if code!=13{self.ui.vpn_error.clear();}
        }

    }

    fn step(&mut self,input:&Input)->bool{
        let focused=input.focused!=0;
        let dt=input.dt.clamp(0.,0.05);
        let rect=Rect{right:input.width,bottom:input.height,..Default::default()};
        let mut down=input.down;
        let mut captured=None;
        if focused {
            for code in input.events.iter().copied().take_while(|&k|k!=0){
                captured.get_or_insert(code);
                down[code as usize]=1;
                self.text_key(code);
            }
        }
        let key=|k:i32| focused && down[k as usize]!=0;
        let keys=self.ui.settings.keys.map(|vk|key(vk as i32));
        let direction=|positive:usize,negative:usize| i32::from(keys[positive]) as f32-i32::from(keys[negative]) as f32;
        let previous_space=self.space_down;self.space_down=key(32);
        let left=key(1);
        let click=left && !self.previous_left;
        self.previous_left=left;
        if self.ui.binding.is_some(){
            if focused && let Some(vk)=captured{self.ui.bind_input(vk,&self.slot);}
            self.previous_keys=self.ui.settings.keys.map(|vk|key(vk as i32));
            return true;
        }
        let old_keys=self.previous_keys;
        let pressed = |index: usize| keys[index] && !old_keys[index];
        if pressed(46) && self.ui.page==Page::Title && self.crew.is_none(){self.ui.profile=(self.ui.profile+1)%9;}
        let item=10+[2,3,0,1,4,5,6][self.game.road.order[self.game.road.selected] as usize];
        if self.ui.page==Page::Title && focused && self.ui.settings.title_motion{self.ui.title_time+=dt;}
        self.ui.help=keys[47] && self.ui.page==Page::Playing && self.ui.direct.is_none();
        let cutscene = self.ui.village_scene.is_some();
        if pressed(36) && !cutscene && matches!(self.ui.page,Page::Title|Page::Playing){
            if let Some(c)=&self.crew{
                if !c.guest{
                    if self.ui.room.is_empty(){self.ui.room=c.room();}else{self.ui.room.clear();}
                }
            }else if self.ui.direct.is_none(){
                self.ui.direct=Some(String::new());
                self.ui.vpn_error.clear();
            }
        }
        if pressed(47) && self.ui.direct.is_some() && self.ui.page==Page::Playing{self.ui.seats=if self.ui.seats==4{2}else{self.ui.seats+1};}
        if let Some(input)=&self.ui.direct{
            
            if pressed(0){self.ui.direct=None;}
            else if pressed(10){
                let guest=self.ui.page==Page::Title;
                match game::crew::Crew::direct(guest,input){
                    Ok(mut c)=>{
                        c.preferred=self.ui.profile;
                        if guest{
                            self.game=Game::new();
                            self.ui.status="Подключение по IP… Esc — отмена".into();
                        }else{self.ui.room=c.room();c.limit=self.ui.seats-1;}
                        self.crew=Some(c);
                        self.ui.direct=None;
                    }
                    Err(e)=>self.ui.vpn_error=e.into()
                }
            }
            self.previous_keys=keys;
            return true;
        }
        if pressed(34) && self.ui.page==Page::Title && self.crew.is_none(){
            match game::crew::Crew::new(true){
                Ok(mut c)=>{c.preferred=self.ui.profile;self.crew=Some(c);self.game=Game::new();self.ui.status="Поиск рейса в локальной сети… Esc — отмена".into();}
                Err(_)=>self.ui.status="Сеть недоступна".into()
            }
        }
        let mode=if !self.ui.settings.mic || !focused || self.ui.page!=Page::Playing || pressed(35) || self.game.road.panel!=0{0}else if keys[51]{2}else if keys[50]{1}else{0};
        self.audio.chat(self.crew.as_mut(),&mut self.game,mode);
        if self.crew.as_ref().is_some_and(|c|c.guest){
            let c=self.crew.as_mut().unwrap();

            let panel=self.game.road.panel;
            if c.connected() && (pressed(28)||pressed(29)||(pressed(0)&&panel!=0)){
                let next=if pressed(28){1}else if pressed(29){2}else{0};
                self.game.road.panel=if panel==next{0}else{next};self.game.road.drag=None;
            }
            let browse=self.game.road.panel!=0 || panel!=0;
            if self.game.road.panel==1{
                self.ui.mouse=input.pointer();
                let (cw,ch)=render::pointer(rect.right,rect.bottom,&mut self.ui.mouse);
                self.game.road.bag_input(cw,ch,self.ui.mouse.x,self.ui.mouse.y,left,click);
            }
            if pressed(30) && self.game.road.charge>0.{self.game.lamp_key(false);}
            if focused && c.connected() && !browse { Self::look(&mut self.game,&self.ui.settings,input); }
            let event=if pressed(45){item}else if pressed(44){8}else if browse{0}
                else if (pressed(31) && self.game.road.charge<99.) || (pressed(30) && self.game.road.charge<=0.){17}
                else if pressed(4){18}else if pressed(5){19}else if pressed(2) && (self.game.aboard || ((self.game.z-self.game.train).abs()<6. && (self.game.x-self.game.train_x()).abs()<6.)){5}
                else if pressed(2){1}else if pressed(27){2}else if pressed(1){3}else if pressed(20){4}else if pressed(3){6}else if pressed(12){7}else{0};
            let active=c.client(&mut self.game,dt,direction(11,49),direction(7,6),event);
            if !active || (!browse && pressed(0))||pressed(35){
                self.crew=None;self.game=Game::new();self.ui.open(Page::Title,&self.game);self.ui.status=if !active{"Проверьте IP, код и свободный позывной".into()}else{"Сеанс завершён".into()};
            }else if c.connected(){self.ui.page=Page::Playing;}
            self.previous_keys=keys;
            self.audio.rail_state(self.game.speed,self.game.storm(),0.);
            self.audio.room=self.game.acoustics();self.audio.pump(self.ui.settings,0,self.game.rain(),self.game.storm_clock);
            return true;
        }
        if pressed(33) && self.ui.page==Page::Playing && self.crew.is_none(){
            match game::crew::Crew::new(false){
                Ok(c)=>{self.crew=Some(c);self.game.message("Рейс открыт в локальной сети · F8 закрыть");}
                Err(_)=>self.game.message("Порт 38572 занят")
            }
        }
        if pressed(35)||self.ui.page==Page::Title {self.ui.room.clear();self.crew=None;self.game.road.net=0;self.game.road.field.driver=0;self.game.road.field.down=false;self.game.road.peers.clear();}
        if let Some(c)=&mut self.crew{
            c.host(&mut self.game,dt);
            if self.game.road.peers.is_empty(){self.game.road.field.down=false;}
            if self.game.road.field.down && self.game.road.field.ids.iter().all(|id|self.game.road.field.packs[id][7]==0){
                self.game.road.field.down=false;self.game.health=0.;
            }
            if self.ui.page==Page::Playing && !self.game.road.field.down{
                if pressed(43){c.command(&mut self.game,9);}
                if pressed(44){c.command(&mut self.game,8);}
                if pressed(45){c.command(&mut self.game,item as usize);}
            }
        }
        if let Some(time) = self.ui.village_scene.as_mut() {
            *time += dt;
            if *time >= story::ARRIVAL_LENGTH || pressed(0) || pressed(10) {
                self.ui.village_scene = None;
                self.game.message("Диктофон на ящике справа. Q — осмотреть вещи.");
                self.suppress_fire = true;
            }
        }
        let panel=self.game.road.panel;
        if focused && self.ui.page==Page::Playing && !cutscene && self.game.yard.is_none() && self.game.furniture_edit.is_none(){
            if pressed(28) || pressed(29) || (pressed(0) && panel!=0) {
                let next=if pressed(28){1}else if pressed(29){2}else{0};
                self.game.road.panel=if panel==next {0}else{next};self.game.road.drag=None;self.suppress_fire=true;
            }
            if self.game.road.panel==1 {
                if pressed(48) && !self.game.road.field.down{self.game.drop_or_take();}

                self.ui.mouse=input.pointer();
                let (cw,ch)=render::pointer(rect.right,rect.bottom,&mut self.ui.mouse);
                self.game.road.bag_input(cw,ch,self.ui.mouse.x,self.ui.mouse.y,left,click);
            }
        }
        let browsing=panel!=0 || self.game.road.panel!=0;
        let managing=self.game.yard.is_some();
        if !browsing && focused && self.ui.page==Page::Playing && !cutscene && self.game.furniture_edit.is_none() {
            if managing {
                for k in [0,19,10,22,23,24,25] {
                    if pressed(k) {self.game.yard_key(k);break;}
                }
                if self.game.yard.is_none() {self.ui.save(&self.game,&self.slot,false);}
            } else if pressed(19) { self.game.yard_key(19); }
        }
        let was_playing = !browsing && self.ui.page == Page::Playing && !cutscene && !managing && self.game.yard.is_none();
        if focused && self.ui.page == Page::Intro {
            if key(32) && !previous_space {
                self.ui.intro_elapsed=ui::next_cue(self.ui.intro_elapsed);
                self.narrating=None;
                self.audio.stop_recording();
            } else {self.ui.intro_elapsed += dt;}
            if self.ui.intro_elapsed >= ui::INTRO_LENGTH || pressed(10) || pressed(0) {
                self.ui.apply(ui::Choice::StartJourney, &mut self.game, &self.slot);
                self.autosave_elapsed = 0.0;
                self.suppress_fire = true;
            }
        }
        let editing = self.game.furniture_edit.is_some();
        if !cutscene && pressed(0) && (was_playing || self.ui.page != Page::Playing) {
            if editing { self.game.furniture_edit = None; }
            else { self.ui.escape(&self.game); }
        }


        if !self.game.road.field.down && !self.game.road.field.driving && !editing && self.ui.page == Page::Playing && focused && was_playing && (pressed(2) || pressed(8)) {
            let action = self.game.action();
            match action {
                _ if pressed(8) && self.game.can_bunk() => self.game.toggle_rest(),
                Some(Action::Craft) => self.ui.open(Page::Craft, &self.game),
                Some(Action::PlaceFurniture(index)) if pressed(2) => self.ui.open(Page::Furnish(index), &self.game),
                Some(Action::WagonService(Wagon::Cargo)) if pressed(2) => self.ui.open(Page::Cargo, &self.game),
                _ if pressed(2) => self.game.interact(),
                _ => {}
            }
        }
         if !browsing && focused && self.ui.page == Page::Playing && !cutscene && self.game.yard.is_none() { Self::look(&mut self.game,&self.ui.settings,input); }
        if focused && editing && self.game.furniture_edit.is_some() {
            self.game.notice_time -= dt;
            let aiming = self.game.aim_furniture(pressed(12));
            if aiming && (pressed(1) || pressed(2)) {
                self.game.finish_furniture_edit();
                self.suppress_fire = true;
            }
        }
        if focused && self.ui.page != Page::Playing {
            self.ui.mouse=input.pointer();
            let (cw,ch)=render::pointer(rect.right,rect.bottom,&mut self.ui.mouse);
            if !was_playing && !pressed(0) {
                let choice = if click { self.ui.hovered(cw,ch,&self.game) }
                    else if pressed(10) && self.ui.page == Page::Title {
                        self.ui.default_title_choice()
                    } else { None };
                if let Some(choice) = choice {
                    if !self.ui.apply(choice, &mut self.game, &self.slot) { return false; }
                    if self.ui.page == Page::Playing {
                        self.suppress_fire = true;
                        if matches!(choice, ui::Choice::Continue | ui::Choice::New | ui::Choice::ConfirmNew) {
                            self.autosave_elapsed = 0.0;
                        }
                    }
                }
            }
        } else if focused && was_playing && !self.game.road.field.down && !editing && self.game.furniture_edit.is_none() {
            let previous_radio_time = self.game.radio_time;
            let previous_stage = self.game.signal_stage;
            for i in 37..43{if pressed(i){self.game.field_key(i-34);}}
            if pressed(48){self.game.drop_or_take();}
            if pressed(3) && !self.game.road.field.driving { self.game.jump(); }
            if pressed(4) { self.game.eat(false); }
            if pressed(5) { self.game.eat(true); }
            if pressed(6) { self.game.select_route(route::Route::Water); }
            if pressed(7) { self.game.select_route(route::Route::Depot); }
            if pressed(11) { self.game.select_route(route::Route::Straight); }
            if pressed(9) { self.game.listen(); }
            if pressed(26) && self.game.aboard {if self.game.speed==0. {self.game.reverse=!self.game.reverse;if !self.game.cab {self.game.yaw=self.game.track_yaw(self.game.train)+if self.game.reverse{std::f32::consts::PI}else{0.};}}else{self.game.message("Сначала останови поезд");}}
            if pressed(27) && !self.game.aboard {
                if self.game.village_clue().is_some_and(|(_,line)|line==story::JACKET_LINE)
                    && self.ui.recording_time<=0. && self.game.school_caption<=0. && !self.game.recording_started {
                    self.audio.inspect_jacket();
                }
                self.game.explore();
            }
            if pressed(30)||pressed(31){self.game.lamp_key(pressed(31));}
            if pressed(32) && self.game.aboard {self.game.road.opened=!self.game.road.opened;}
            if pressed(12) && !self.game.aboard {self.game.elevator(-1.);}
            if pressed(20) { self.game.toggle_door(); }
            if pressed(21) && self.game.aboard {
                self.game.road.field.noise=10.;self.audio.horn(self.game.tunnel_near(self.game.train,0.).is_some());
            }
            for i in 13..19 { if pressed(i) { self.game.controls(i); } }
            let forward = self.crew.as_ref().and_then(|c|c.remote).unwrap_or_else(||direction(11,49));
            let strafe = direction(7,6);
            if self.game.resting && (forward != 0.0 || strafe != 0.0 || keys[1] || keys[3]) {
                self.game.toggle_rest();
            }
            if self.game.road.dream>0. {self.game.road.dream=(self.game.road.dream-dt).max(0.);}else{self.game.update(dt, forward, strafe);}
            for _ in 0..7 {
                if !self.game.resting || self.game.road.dream>0. { break; }
                self.game.update(dt, 0.0, 0.0);
            }
            self.game.work(dt, keys[2]);
            if !keys[1] { self.suppress_fire = false; }
            if keys[1] && !self.suppress_fire {
                let ammo = self.game.ammo;
                self.game.fire();
                if self.game.ammo < ammo { self.audio.play(audio::Sound::Shot); }
            }
            if previous_stage == 0 && self.game.signal_stage >= 1 && self.game.radio == story::SIGNAL {
                self.audio.start_signal();
            } else if self.game.radio_time > previous_radio_time {
                if self.game.radio==game::SECRET_FM {self.audio.start_secret();}
                self.audio.play(audio::Sound::Radio);
            }
            if let Some(interval) = self.game.tunnel_warning_interval() {
                self.tunnel_signal = (self.tunnel_signal - dt).min(interval);
                if self.tunnel_signal <= 0.0 {
                    self.tunnel_signal = interval;
                    self.audio.play(audio::Sound::Tunnel);
                }
            } else {
                self.tunnel_signal = 0.0;
            }
            self.autosave_elapsed += dt;
            if self.game.dead() && self.game.road.net==1 && self.game.road.field.ids.iter().any(|id|self.game.road.field.packs[id][7]>0){self.game.health=1.;self.game.road.field.down=true;}
            if self.game.dead() {
                self.ui.open(Page::Title, &self.game);
                self.ui.status = "Рейс окончен. Можно продолжить с последнего сохранения.".into();
            } else if self.autosave_elapsed >= 20.0 {
                self.autosave_elapsed = 0.0;
                if !self.ui.save(&self.game, &self.slot, false) {
                    self.game.message("Не удалось выполнить автосохранение.");
                }
            }
        }
        self.previous_keys = keys;
        if self.game.village_arrival {
            self.game.village_arrival = false;
            self.ui.village_scene = Some(0.0);
            self.ui.save(&self.game, &self.slot, false);
        }
        self.game.school_caption=(self.game.school_caption-dt).max(0.);
        if focused && was_playing && self.ui.page==Page::Playing && self.ui.village_scene.is_none()
            && self.ui.recording_time<=0. && !self.game.recording_started && self.game.furniture_edit.is_none()
            && self.game.sees_school_window() {
            self.game.school_seen=true;
            self.game.school_caption=audio::SCHOOL_SECONDS;
            self.audio.start_school();
            self.ui.save(&self.game,&self.slot,false);
        }
        if self.game.recording_started {
            self.game.recording_started = false;
            if self.ui.recording_time <= 0.0 {
                self.ui.recording_time = story::RECORDING_DURATION;
                self.game.school_caption=0.;
                self.audio.start_recording();
                self.ui.save(&self.game, &self.slot, false);
            }
        }
        self.ui.recording_time = (self.ui.recording_time - dt).max(0.0);
        let intro_active = focused && self.ui.page == Page::Intro;
        let voice=if intro_active {ui::intro_voice(self.ui.intro_elapsed)}else{None};
        if voice.map(|v|v.0)!=self.narrating {
            if let Some((lida,elapsed))=voice {self.audio.start_intro(lida,elapsed);}
            else {self.audio.stop_recording();}
        }
        if self.ui.page==Page::Title {self.audio.stop_recording();}
        self.narrating=voice.map(|v|v.0);
        if let Some(line) = self.game.driver_line.take() { self.audio.play_driver(line); }
        let playing = self.ui.page==Page::Playing;
        let radio=if !playing { 3 } else if self.game.battery>0. && self.game.aboard { self.game.channel } else { 0 };
        if self.game.road.thud {self.game.road.thud=false;self.audio.footfall();}
        if self.game.road.clink {self.game.road.clink=false;self.audio.glass();}
        if self.game.road.whistle {self.game.road.whistle=false;self.audio.horn(true);}
        let running=playing && focused && !browsing && self.game.yard.is_none();
        self.audio.rail_state(if running {self.game.speed} else {0.},if running {0.12+self.game.storm()} else {0.},
            (self.game.track_yaw(self.game.train+6.)-self.game.track_yaw(self.game.train-6.)).abs());
        self.audio.room=self.game.acoustics();self.audio.pump(self.ui.settings,radio,if running && self.game.biome(if self.game.aboard {self.game.train}else{self.game.z})!=4 {self.game.rain()} else {0.},self.game.storm_clock);


        true
    }

    fn finish(&mut self){
        if !self.crew.as_ref().is_some_and(|c|c.guest) && self.ui.has_active_journey() && !self.game.dead() {
            self.ui.save(&self.game,&self.slot,false);
        }
    }
}
