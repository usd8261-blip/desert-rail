#![windows_subsystem = "windows"]
mod game;
mod gpu;
mod render;
mod route;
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

#[link(name = "winmm")]
unsafe extern "system" {
    fn PlaySoundW(sound: *const u16, module: Handle, flags: u32) -> i32;
}

fn play_signal(tunnel_warning: bool) {
    // PlaySound keeps the memory address for asynchronous playback.
    static RADIO: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    static TUNNEL: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    let sound = if tunnel_warning { &TUNNEL } else { &RADIO };
    let wave = sound.get_or_init(|| {
        const RATE: u32 = 16000;
        const SAMPLES: u32 = RATE / 5;
        let mut bytes = b"RIFF".to_vec();
        bytes.extend((36 + SAMPLES).to_le_bytes());
        bytes.extend(b"WAVEfmt ");
        bytes.extend(16_u32.to_le_bytes());
        bytes.extend(1_u16.to_le_bytes()); // PCM
        bytes.extend(1_u16.to_le_bytes()); // mono
        bytes.extend(RATE.to_le_bytes());
        bytes.extend(RATE.to_le_bytes());
        bytes.extend(1_u16.to_le_bytes());
        bytes.extend(8_u16.to_le_bytes());
        bytes.extend(b"data");
        bytes.extend(SAMPLES.to_le_bytes());
        let mut state = 0x243f6a88_u32;
        for i in 0..SAMPLES {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            let time = i as f32 / RATE as f32;
            let burst = if tunnel_warning {
                (146.0 * std::f32::consts::TAU * time).sin() * 30.0
                    + (218.0 * std::f32::consts::TAU * time).sin() * 16.0
            } else {
                (620.0 * std::f32::consts::TAU * time).sin() * if time < 0.07 { 12.0 } else { 3.0 }
            };
            let noise = ((state >> 24) as f32 - 128.0) * if tunnel_warning { 0.09 } else { 0.20 };
            let envelope = (time * 150.0).min(1.0) * ((0.2 - time) * 13.0).clamp(0.0, 1.0);
            bytes.push((128.0 + envelope * (noise + burst)) as u8);
        }
        bytes
    });
    const SND_ASYNC_MEMORY_NO_DEFAULT: u32 = 0x0007;
    // The UTF-16 pointer parameter is an opaque byte pointer in SND_MEMORY mode.
    unsafe { PlaySoundW(wave.as_ptr().cast(), null_mut(), SND_ASYNC_MEMORY_NO_DEFAULT); }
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
    fn update(&mut self, window: Handle, rect: &Rect, active: bool, game: &mut Game) {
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
                    game.look((cursor.x - center.x) as f32, (cursor.y - center.y) as f32);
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
        let mut last = Instant::now();
        let mut previous_keys = [false; 11];
        let mut suppress_fire = false;
        let mut autosave_elapsed = 0.0;
        let mut tunnel_signal = 0.0_f32;
        let mut mouse = MouseLook::default();
        let mut msg: Message = zeroed();
        'running: loop {
            while PeekMessageW(&mut msg, null_mut(), 0, 0, 1) != 0 {
                if msg.id == 0x12 { break 'running; }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let now = Instant::now();
            let dt = (now - last).as_secs_f32().min(0.05);
            last = now;
            let focused = GetForegroundWindow() == window;
            let key = |k| focused && GetAsyncKeyState(k) < 0;
            let direction = |positive, negative| i32::from(key(positive)) as f32 - i32::from(key(negative)) as f32;
            let keys = [key(27), key(1), key(69), key(32), key(49), key(50), key(65), key(68), key(88), key(84), key(13)];
            let pressed = |index: usize| keys[index] && !previous_keys[index];
            let was_playing = ui.page == Page::Playing;
            if pressed(0) { ui.escape(&game); }

            let mut rect = Rect::default();
            GetClientRect(window, &mut rect);
            if ui.page == Page::Playing && focused && was_playing && (pressed(2) || pressed(8)) {
                let action = game.action();
                match action {
                    Some(Action::Craft) => ui.open(Page::Craft, &game),
                    Some(Action::PlaceFurniture(index)) if pressed(2) => ui.open(Page::Furnish(index), &game),
                    Some(Action::WagonService(Wagon::Cargo)) if pressed(2) => ui.open(Page::Cargo, &game),
                    _ if pressed(2) => game.interact(),
                    _ => {}
                }
            }

            mouse.update(window, &rect, focused && ui.page == Page::Playing, &mut game);
            if focused && ui.page != Page::Playing {
                if GetCursorPos(&mut ui.mouse) != 0 { ScreenToClient(window, &mut ui.mouse); }
                if !was_playing && !pressed(0) {
                    let choice = if pressed(1) { ui.hovered(rect.right, rect.bottom, &game) }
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
            } else if focused && was_playing {
                let previous_radio_time = game.radio_time;
                if pressed(3) { game.jump(); }
                if pressed(4) { game.eat(false); }
                if pressed(5) { game.eat(true); }
                if pressed(6) { game.select_route(route::Route::Water); }
                if pressed(7) { game.select_route(route::Route::Depot); }
                if pressed(9) { game.listen(); }
                game.update(dt, direction(87, 83), direction(68, 65));
                game.work(dt, keys[2]);
                if !keys[1] { suppress_fire = false; }
                if keys[1] && !suppress_fire { game.fire(); }
                if game.radio_time > previous_radio_time { play_signal(false); }
                if let Some(interval) = game.tunnel_warning_interval() {
                    tunnel_signal = (tunnel_signal - dt).min(interval);
                    if tunnel_signal <= 0.0 {
                        tunnel_signal = interval;
                        play_signal(true);
                    }
                } else {
                    tunnel_signal = 0.0;
                }
                autosave_elapsed += dt;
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

            if rect.right > 0 && rect.bottom > 0
                && let Err(error) = renderer.draw(rect.right as u32, rect.bottom as u32, &game, &ui)
            {
                MessageBoxW(window, wide(&error).as_ptr(), wide("Ошибка Vulkan").as_ptr(), 0x10);
                break;
            }
            thread::sleep(Duration::from_millis(12));
        }
        if !matches!(ui.page, Page::Title | Page::ConfirmNew | Page::ConfirmDelete) && !game.dead() {
            ui.save(&game, &slot, false);
        }
        drop(renderer);
        DestroyWindow(window);
    }
}

