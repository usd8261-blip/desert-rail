#![windows_subsystem = "windows"]
mod game;
mod audio;
mod gpu;
mod render;
mod route;
mod settings;
mod story;
mod terrain;
mod ui;

use std::{mem::zeroed, ptr::null_mut, thread, time::{Duration, Instant}};
use game::{Action, Game, save::Slot};
use route::Wagon;
use ui::{Page, Ui};


type Handle = *mut core::ffi::c_void;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Point { x: i32, y: i32 }

#[repr(C)]
#[derive(Default)]
struct Rect { left: i32, top: i32, right: i32, bottom: i32 }

#[repr(C)]
struct Message { window: Handle, id: u32, w: usize, l: isize, time: u32, point: Point, private: u32 }

#[repr(C)]
struct WindowClass {
    style: u32, proc: extern "system" fn(Handle, u32, usize, isize) -> isize,
    class_extra: i32, window_extra: i32, instance: Handle, icon: Handle,
    cursor: Handle, background: Handle, menu: *const u16, name: *const u16,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterClassW(class: *const WindowClass) -> u16;
    fn CreateWindowExW(ex: u32, class: *const u16, title: *const u16, style: u32,
        x: i32, y: i32, w: i32, h: i32, parent: Handle, menu: Handle, instance: Handle, param: Handle) -> Handle;
    fn DefWindowProcW(window: Handle, msg: u32, w: usize, l: isize) -> isize;
    fn LoadCursorW(instance: Handle, cursor: usize) -> Handle;
    fn PostQuitMessage(code: i32);
    fn PeekMessageW(msg: *mut Message, window: Handle, min: u32, max: u32, remove: u32) -> i32;
    fn TranslateMessage(msg: *const Message) -> i32;
    fn DispatchMessageW(msg: *const Message) -> isize;
    fn GetAsyncKeyState(key: i32) -> i16;
    fn GetForegroundWindow() -> Handle;
    fn ScreenToClient(window: Handle, point: *mut Point) -> i32;
    fn ClientToScreen(window: Handle, point: *mut Point) -> i32;
    fn GetCursorPos(point: *mut Point) -> i32;
    fn SetCursorPos(x: i32, y: i32) -> i32;
    fn ShowCursor(show: i32) -> i32;
    fn GetClientRect(window: Handle, rect: *mut Rect) -> i32;
    fn DestroyWindow(window: Handle) -> i32;
    fn MessageBoxW(window: Handle, text: *const u16, caption: *const u16, kind: u32) -> i32;
    fn FillRect(dc: Handle, rect: *const Rect, brush: Handle) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" { fn GetModuleHandleW(name: *const u16) -> Handle; }

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(dc: Handle) -> Handle;
    fn SelectObject(dc: Handle, object: Handle) -> Handle;
    fn DeleteObject(object: Handle) -> i32;
    fn DeleteDC(dc: Handle) -> i32;
}

extern "system" fn window_proc(window: Handle, msg: u32, w: usize, l: isize) -> isize {
    unsafe {
        match msg {
            2 | 0x10 => { PostQuitMessage(0); 0 }
            20 => 1,
            0x24 => {
                // MINMAXINFO stores the minimum tracking size as its fourth POINT.
                let min_size = (l as *mut Point).add(3);
                *min_size = Point { x: 760, y: 565 };
                0
            }
            _ => DefWindowProcW(window, msg, w, l),
        }
    }
}

fn wide(text: &str) -> Vec<u16> { text.encode_utf16().chain([0]).collect() }

#[derive(Default)]
struct MouseLook {
    captured: bool,
    center: Point,
}

impl MouseLook {
    fn update(&mut self, window: Handle, rect: &Rect, active: bool, game: &mut Game, settings:&settings::Settings) {
        if !active || rect.right <= 0 || rect.bottom <= 0 {
            self.release();
            return;
        }
        let mut center = Point { x: rect.right / 2, y: rect.bottom / 2 };
        unsafe {
            if ClientToScreen(window, &mut center) == 0 { return; }
            if self.captured && self.center.x == center.x && self.center.y == center.y {
                let mut cursor = Point::default();
                if GetCursorPos(&mut cursor) != 0 && (cursor.x != center.x || cursor.y != center.y)
                    && SetCursorPos(center.x, center.y) != 0
                {
                    let k=settings.sensitivity as f32*0.1;
                    game.look((cursor.x-center.x) as f32*k,(cursor.y-center.y) as f32*if settings.invert{-k}else{k});
                }
            } else if SetCursorPos(center.x, center.y) != 0 {
                self.center = center;
                if !self.captured {
                    ShowCursor(0);
                    self.captured = true;
                }
            }
        }
    }

    fn release(&mut self) {
        if self.captured {
            unsafe { ShowCursor(1); }
            self.captured = false;
        }
    }
}

impl Drop for MouseLook {
    fn drop(&mut self) { self.release(); }
}

fn main() {
    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let name = wide("DesertRail");
        let class = WindowClass {
            style: 0x20, proc: window_proc, class_extra: 0, window_extra: 0, instance,
            icon: null_mut(), cursor: LoadCursorW(null_mut(), 32512), background: null_mut(),
            menu: std::ptr::null(), name: name.as_ptr(),
        };
        assert_ne!(RegisterClassW(&class), 0);
        let window = CreateWindowExW(0, name.as_ptr(), wide("Пыльный перегон").as_ptr(),
            0x10cf0000, i32::MIN, i32::MIN, 1100, 720, null_mut(), null_mut(), instance, null_mut());
        assert!(!window.is_null());
        let mut rect = Rect::default();
        GetClientRect(window, &mut rect);
        let renderer = gpu::Renderer::new(instance, window, rect.right as u32, rect.bottom as u32);
        if let Some(report_path) = std::env::args_os().nth(2)
            .filter(|_| std::env::args_os().nth(1).is_some_and(|arg| arg == "--check-shaders"))
        {
            let result = renderer.and_then(|mut renderer| renderer.verify());
            let report = result.as_ref().unwrap_or_else(|error| error);
            std::fs::write(report_path, report).expect("write Vulkan check");
            std::process::exit(i32::from(result.is_err()));
        }
        let mut renderer = match renderer {
            Ok(renderer) => renderer,
            Err(error) => {
                let message = format!("{error}\n\nПроверь, что драйвер видеокарты поддерживает Vulkan.");
                MessageBoxW(window, wide(&message).as_ptr(), wide("Пыльный перегон").as_ptr(), 0x10);
                DestroyWindow(window);
                return;
            }
        };
        let mut game = Game::new();
        let slot = Slot::user();
        let mut ui = Ui::new(&slot);
        let mut audio = audio::Audio::new();
        let mut last = Instant::now();
        let mut narrating = None;
        let mut crew:Option<game::crew::Crew>=None;
        let mut previous_keys = [false; 52];
        let mut previous_left=false;
        let mut space_down=false;
        let mut suppress_fire = false;
        let mut autosave_elapsed = 0.0;
        let mut tunnel_signal = 0.0_f32;
        let mut mouse = MouseLook::default();
        let mut msg: Message = zeroed();
        'running: loop {
            let mut captured=None;
            while PeekMessageW(&mut msg, null_mut(), 0, 0, 1) != 0 {
                if msg.id == 0x12 { break 'running; }
                if ui.binding.is_some() && captured.is_none(){
                    captured=match msg.id{
                        0x100 if msg.l & (1<<30)==0 => Some(msg.w as u8),
                        0x201=>Some(1),0x204=>Some(2),0x207=>Some(4),
                        0x20b=>Some(if msg.w>>16==1{5}else{6}),
                        _=>None
                    };
                }
                if msg.id==0x100 {
                    if let Some(input)=ui.direct.as_mut(){
                        let ch=match msg.w{
                            48..=57=>Some(msg.w as u8 as char),
                            96..=105=>Some((msg.w as u8-96+b'0') as char),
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
                        if msg.w!=13{ui.vpn_error.clear();}
                    }
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let now = Instant::now();
            let dt = (now - last).as_secs_f32().min(0.05);
            last = now;
            let focused = GetForegroundWindow() == window;
            let key = |k| focused && GetAsyncKeyState(k) < 0;
            let keys=ui.settings.keys.map(|vk|key(vk as i32));
            let direction=|positive:usize,negative:usize| i32::from(keys[positive]) as f32-i32::from(keys[negative]) as f32;
            let previous_space=space_down;space_down=key(32);
            let left=key(1);
            let click=left && !previous_left;
            previous_left=left;
            if ui.binding.is_some(){
                if focused && let Some(vk)=captured{ui.bind_input(vk,&slot);}
                previous_keys=ui.settings.keys.map(|vk|key(vk as i32));
                GetClientRect(window,&mut rect);
                if renderer.draw(rect.right as u32,rect.bottom as u32,&game,&ui).is_err(){break;}
                thread::sleep(Duration::from_millis(12));
                continue;
            }
            let pressed = |index: usize| keys[index] && !previous_keys[index];
            if pressed(46) && ui.page==Page::Title && crew.is_none(){ui.profile=(ui.profile+1)%9;}
            let item=10+[2,3,0,1,4,5,6][game.road.order[game.road.selected] as usize];
            if ui.page==Page::Title && focused && ui.settings.title_motion{ui.title_time+=dt;}
            ui.help=keys[47] && ui.page==Page::Playing && ui.direct.is_none();
            let cutscene = ui.village_scene.is_some();
            if pressed(36) && !cutscene && matches!(ui.page,Page::Title|Page::Playing){
                if let Some(c)=&crew{
                    if !c.guest{
                        if ui.room.is_empty(){ui.room=c.room();}else{ui.room.clear();}
                    }
                }else if ui.direct.is_none(){
                    ui.direct=Some(String::new());
                    ui.vpn_error.clear();
                }
            }
            if pressed(47) && ui.direct.is_some() && ui.page==Page::Playing{ui.seats=if ui.seats==4{2}else{ui.seats+1};}
            if let Some(input)=&ui.direct{
                mouse.release();
                if pressed(0){ui.direct=None;}
                else if pressed(10){
                    let guest=ui.page==Page::Title;
                    match game::crew::Crew::direct(guest,input){
                        Ok(mut c)=>{
                            c.preferred=ui.profile;
                            if guest{
                                game=Game::new();
                                ui.status="Подключение по IP… Esc — отмена".into();
                            }else{ui.room=c.room();c.limit=ui.seats-1;}
                            crew=Some(c);
                            ui.direct=None;
                        }
                        Err(e)=>ui.vpn_error=e.into()
                    }
                }
                previous_keys=keys;
                GetClientRect(window,&mut rect);
                if renderer.draw(rect.right as u32,rect.bottom as u32,&game,&ui).is_err(){break;}
                thread::sleep(Duration::from_millis(12));
                continue;
            }
            if pressed(34) && ui.page==Page::Title && crew.is_none(){
                match game::crew::Crew::new(true){
                    Ok(mut c)=>{c.preferred=ui.profile;crew=Some(c);game=Game::new();ui.status="Поиск рейса в локальной сети… Esc — отмена".into();}
                    Err(_)=>ui.status="Сеть недоступна".into()
                }
            }
            let mode=if !ui.settings.mic || !focused || ui.page!=Page::Playing || pressed(35) || game.road.panel!=0{0}else if keys[51]{2}else if keys[50]{1}else{0};
            audio.chat(crew.as_mut(),&mut game,mode);
            if crew.as_ref().is_some_and(|c|c.guest){
                let c=crew.as_mut().unwrap();
                GetClientRect(window,&mut rect);
                let panel=game.road.panel;
                if c.connected() && (pressed(28)||pressed(29)||(pressed(0)&&panel!=0)){
                    let next=if pressed(28){1}else if pressed(29){2}else{0};
                    game.road.panel=if panel==next{0}else{next};game.road.drag=None;
                }
                let browse=game.road.panel!=0 || panel!=0;
                if game.road.panel==1{
                    GetCursorPos(&mut ui.mouse);ScreenToClient(window,&mut ui.mouse);
                    let (cw,ch)=render::pointer(rect.right,rect.bottom,&mut ui.mouse);
                    game.road.bag_input(cw,ch,ui.mouse.x,ui.mouse.y,left,click);
                }
                if pressed(30) && game.road.charge>0.{game.lamp_key(false);}
                mouse.update(window,&rect,focused && c.connected() && !browse,&mut game,&ui.settings);
                let event=if pressed(45){item}else if pressed(44){8}else if browse{0}
                    else if (pressed(31) && game.road.charge<99.) || (pressed(30) && game.road.charge<=0.){17}
                    else if pressed(4){18}else if pressed(5){19}else if pressed(2) && (game.aboard || ((game.z-game.train).abs()<6. && (game.x-game.train_x()).abs()<6.)){5}
                    else if pressed(2){1}else if pressed(27){2}else if pressed(1){3}else if pressed(20){4}else if pressed(3){6}else if pressed(12){7}else{0};
                let active=c.client(&mut game,dt,direction(11,49),direction(7,6),event);
                if !active || (!browse && pressed(0))||pressed(35){
                    crew=None;game=Game::new();ui.open(Page::Title,&game);ui.status=if !active{"Проверьте IP, код и свободный позывной".into()}else{"Сеанс завершён".into()};
                }else if c.connected(){ui.page=Page::Playing;}
                previous_keys=keys;
                audio.rail_state(game.speed,game.storm(),0.);
                audio.room=game.acoustics();audio.pump(ui.settings,0,game.rain(),game.storm_clock);
                if renderer.draw(rect.right as u32,rect.bottom as u32,&game,&ui).is_err(){break;}
                thread::sleep(Duration::from_millis(12));continue;
            }
            if pressed(33) && ui.page==Page::Playing && crew.is_none(){
                match game::crew::Crew::new(false){
                    Ok(c)=>{crew=Some(c);game.message("Рейс открыт в локальной сети · F8 закрыть");}
                    Err(_)=>game.message("Порт 38572 занят")
                }
            }
            if pressed(35)||ui.page==Page::Title {ui.room.clear();crew=None;game.road.net=0;game.road.field.driver=0;game.road.field.down=false;game.road.peers.clear();}
            if let Some(c)=&mut crew{
                c.host(&mut game,dt);
                if game.road.peers.is_empty(){game.road.field.down=false;}
                if game.road.field.down && game.road.field.ids.iter().all(|id|game.road.field.packs[id][7]==0){
                    game.road.field.down=false;game.health=0.;
                }
                if ui.page==Page::Playing && !game.road.field.down{
                    if pressed(43){c.command(&mut game,9);}
                    if pressed(44){c.command(&mut game,8);}
                    if pressed(45){c.command(&mut game,item as usize);}
                }
            }
            if let Some(time) = ui.village_scene.as_mut() {
                *time += dt;
                if *time >= story::ARRIVAL_LENGTH || pressed(0) || pressed(10) {
                    ui.village_scene = None;
                    game.message("Диктофон на ящике справа. Q — осмотреть вещи.");
                    suppress_fire = true;
                }
            }
            let panel=game.road.panel;
            if focused && ui.page==Page::Playing && !cutscene && game.yard.is_none() && game.furniture_edit.is_none(){
                if pressed(28) || pressed(29) || (pressed(0) && panel!=0) {
                    let next=if pressed(28){1}else if pressed(29){2}else{0};
                    game.road.panel=if panel==next {0}else{next};game.road.drag=None;suppress_fire=true;
                }
                if game.road.panel==1 {
                    if pressed(48) && !game.road.field.down{game.drop_or_take();}
                    GetClientRect(window,&mut rect);
                    GetCursorPos(&mut ui.mouse);ScreenToClient(window,&mut ui.mouse);
                    let (cw,ch)=render::pointer(rect.right,rect.bottom,&mut ui.mouse);
                    game.road.bag_input(cw,ch,ui.mouse.x,ui.mouse.y,left,click);
                }
            }
            let browsing=panel!=0 || game.road.panel!=0;
            let managing=game.yard.is_some();
            if !browsing && focused && ui.page==Page::Playing && !cutscene && game.furniture_edit.is_none() {
                if managing {
                    for k in [0,19,10,22,23,24,25] {
                        if pressed(k) {game.yard_key(k);break;}
                    }
                    if game.yard.is_none() {ui.save(&game,&slot,false);}
                } else if pressed(19) { game.yard_key(19); }
            }
            let was_playing = !browsing && ui.page == Page::Playing && !cutscene && !managing && game.yard.is_none();
            if focused && ui.page == Page::Intro {
                if key(32) && !previous_space {
                    ui.intro_elapsed=ui::next_cue(ui.intro_elapsed);
                    narrating=None;
                    audio.stop_recording();
                } else {ui.intro_elapsed += dt;}
                if ui.intro_elapsed >= ui::INTRO_LENGTH || pressed(10) || pressed(0) {
                    ui.apply(ui::Choice::StartJourney, &mut game, &slot);
                    autosave_elapsed = 0.0;
                    suppress_fire = true;
                }
            }
            let editing = game.furniture_edit.is_some();
            if !cutscene && pressed(0) && (was_playing || ui.page != Page::Playing) {
                if editing { game.furniture_edit = None; }
                else { ui.escape(&game); }
            }

            let mut rect = Rect::default();
            GetClientRect(window, &mut rect);
            if !game.road.field.down && !game.road.field.driving && !editing && ui.page == Page::Playing && focused && was_playing && (pressed(2) || pressed(8)) {
                let action = game.action();
                match action {
                    _ if pressed(8) && game.can_bunk() => game.toggle_rest(),
                    Some(Action::Craft) => ui.open(Page::Craft, &game),
                    Some(Action::PlaceFurniture(index)) if pressed(2) => ui.open(Page::Furnish(index), &game),
                    Some(Action::WagonService(Wagon::Cargo)) if pressed(2) => ui.open(Page::Cargo, &game),
                    _ if pressed(2) => game.interact(),
                    _ => {}
                }
            }

            mouse.update(window, &rect, !browsing && focused && ui.page == Page::Playing && !cutscene && game.yard.is_none(), &mut game,&ui.settings);
            if focused && editing && game.furniture_edit.is_some() {
                game.notice_time -= dt;
                let aiming = game.aim_furniture(pressed(12));
                if aiming && (pressed(1) || pressed(2)) {
                    game.finish_furniture_edit();
                    suppress_fire = true;
                }
            }
            if focused && ui.page != Page::Playing {
                if GetCursorPos(&mut ui.mouse) != 0 { ScreenToClient(window, &mut ui.mouse); }
                let (cw,ch)=render::pointer(rect.right,rect.bottom,&mut ui.mouse);
                if !was_playing && !pressed(0) {
                    let choice = if click { ui.hovered(cw,ch,&game) }
                        else if pressed(10) && ui.page == Page::Title {
                            ui.default_title_choice()
                        } else { None };
                    if let Some(choice) = choice {
                        if !ui.apply(choice, &mut game, &slot) { break; }
                        if ui.page == Page::Playing {
                            suppress_fire = true;
                            if matches!(choice, ui::Choice::Continue | ui::Choice::New | ui::Choice::ConfirmNew) {
                                autosave_elapsed = 0.0;
                            }
                        }
                    }
                }
            } else if focused && was_playing && !game.road.field.down && !editing && game.furniture_edit.is_none() {
                let previous_radio_time = game.radio_time;
                let previous_stage = game.signal_stage;
                for i in 37..43{if pressed(i){game.field_key(i-34);}}
                if pressed(48){game.drop_or_take();}
                if pressed(3) && !game.road.field.driving { game.jump(); }
                if pressed(4) { game.eat(false); }
                if pressed(5) { game.eat(true); }
                if pressed(6) { game.select_route(route::Route::Water); }
                if pressed(7) { game.select_route(route::Route::Depot); }
                if pressed(11) { game.select_route(route::Route::Straight); }
                if pressed(9) { game.listen(); }
                if pressed(26) && game.aboard {if game.speed==0. {game.reverse=!game.reverse;if !game.cab {game.yaw=game.track_yaw(game.train)+if game.reverse{std::f32::consts::PI}else{0.};}}else{game.message("Сначала останови поезд");}}
                if pressed(27) && !game.aboard {
                    if game.village_clue().is_some_and(|(_,line)|line==story::JACKET_LINE)
                        && ui.recording_time<=0. && game.school_caption<=0. && !game.recording_started {
                        audio.inspect_jacket();
                    }
                    game.explore();
                }
                if pressed(30)||pressed(31){game.lamp_key(pressed(31));}
                if pressed(32) && game.aboard {game.road.opened=!game.road.opened;}
                if pressed(12) && !game.aboard {game.elevator(-1.);}
                if pressed(20) { game.toggle_door(); }
                if pressed(21) && game.aboard {
                    game.road.field.noise=10.;audio.horn(game.tunnel_near(game.train,0.).is_some());
                }
                for i in 13..19 { if pressed(i) { game.controls(i); } }
                let forward = crew.as_ref().and_then(|c|c.remote).unwrap_or_else(||direction(11,49));
                let strafe = direction(7,6);
                if game.resting && (forward != 0.0 || strafe != 0.0 || keys[1] || keys[3]) {
                    game.toggle_rest();
                }
                if game.road.dream>0. {game.road.dream=(game.road.dream-dt).max(0.);}else{game.update(dt, forward, strafe);}
                for _ in 0..7 {
                    if !game.resting || game.road.dream>0. { break; }
                    game.update(dt, 0.0, 0.0);
                }
                game.work(dt, keys[2]);
                if !keys[1] { suppress_fire = false; }
                if keys[1] && !suppress_fire {
                    let ammo = game.ammo;
                    game.fire();
                    if game.ammo < ammo { audio.play(audio::Sound::Shot); }
                }
                if previous_stage == 0 && game.signal_stage >= 1 && game.radio == story::SIGNAL {
                    audio.start_signal();
                } else if game.radio_time > previous_radio_time {
                    if game.radio==game::SECRET_FM {audio.start_secret();}
                    audio.play(audio::Sound::Radio);
                }
                if let Some(interval) = game.tunnel_warning_interval() {
                    tunnel_signal = (tunnel_signal - dt).min(interval);
                    if tunnel_signal <= 0.0 {
                        tunnel_signal = interval;
                        audio.play(audio::Sound::Tunnel);
                    }
                } else {
                    tunnel_signal = 0.0;
                }
                autosave_elapsed += dt;
                if game.dead() && game.road.net==1 && game.road.field.ids.iter().any(|id|game.road.field.packs[id][7]>0){game.health=1.;game.road.field.down=true;}
                if game.dead() {
                    ui.open(Page::Title, &game);
                    ui.status = "Рейс окончен. Можно продолжить с последнего сохранения.".into();
                } else if autosave_elapsed >= 20.0 {
                    autosave_elapsed = 0.0;
                    if !ui.save(&game, &slot, false) {
                        game.message("Не удалось выполнить автосохранение.");
                    }
                }
            }
            previous_keys = keys;
            if game.village_arrival {
                game.village_arrival = false;
                ui.village_scene = Some(0.0);
                ui.save(&game, &slot, false);
            }
            game.school_caption=(game.school_caption-dt).max(0.);
            if focused && was_playing && ui.page==Page::Playing && ui.village_scene.is_none()
                && ui.recording_time<=0. && !game.recording_started && game.furniture_edit.is_none()
                && game.sees_school_window() {
                game.school_seen=true;
                game.school_caption=audio::SCHOOL_SECONDS;
                audio.start_school();
                ui.save(&game,&slot,false);
            }
            if game.recording_started {
                game.recording_started = false;
                if ui.recording_time <= 0.0 {
                    ui.recording_time = story::RECORDING_DURATION;
                    game.school_caption=0.;
                    audio.start_recording();
                    ui.save(&game, &slot, false);
                }
            }
            ui.recording_time = (ui.recording_time - dt).max(0.0);
            let intro_active = focused && ui.page == Page::Intro;
            let voice=if intro_active {ui::intro_voice(ui.intro_elapsed)}else{None};
            if voice.map(|v|v.0)!=narrating {
                if let Some((lida,elapsed))=voice {audio.start_intro(lida,elapsed);}
                else {audio.stop_recording();}
            }
            if ui.page==Page::Title {audio.stop_recording();}
            narrating=voice.map(|v|v.0);
            if let Some(line) = game.driver_line.take() { audio.play_driver(line); }
            let playing = ui.page==Page::Playing;
            let radio=if !playing { 3 } else if game.battery>0. && game.aboard { game.channel } else { 0 };
            if game.road.thud {game.road.thud=false;audio.footfall();}
            if game.road.clink {game.road.clink=false;audio.glass();}
            if game.road.whistle {game.road.whistle=false;audio.horn(true);}
            let running=playing && focused && !browsing && game.yard.is_none();
            audio.rail_state(if running {game.speed} else {0.},if running {0.12+game.storm()} else {0.},
                (game.track_yaw(game.train+6.)-game.track_yaw(game.train-6.)).abs());
            audio.room=game.acoustics();audio.pump(ui.settings,radio,if running && game.biome(if game.aboard {game.train}else{game.z})!=4 {game.rain()} else {0.},game.storm_clock);

            if rect.right > 0 && rect.bottom > 0
                && let Err(error) = renderer.draw(rect.right as u32, rect.bottom as u32, &game, &ui)
            {
                MessageBoxW(window, wide(&error).as_ptr(), wide("Ошибка Vulkan").as_ptr(), 0x10);
                break;
            }
            thread::sleep(Duration::from_millis(12));
        }
        if !crew.as_ref().is_some_and(|c|c.guest) && ui.has_active_journey() && !game.dead() {
            ui.save(&game, &slot, false);
        }
        drop(renderer);
        DestroyWindow(window);
    }
}

