#![windows_subsystem = "windows"]
mod game;
mod gpu;
mod render;
mod terrain;

use std::{mem::zeroed, ptr::null_mut, thread, time::{Duration, Instant}};
use game::Game;
use render::draw;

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
    fn ClientToScreen(window: Handle, point: *mut Point) -> i32;
    fn GetCursorPos(point: *mut Point) -> i32;
    fn SetCursorPos(x: i32, y: i32) -> i32;
    fn ShowCursor(show: i32) -> i32;
    fn GetClientRect(window: Handle, rect: *mut Rect) -> i32;
    fn GetDC(window: Handle) -> Handle;
    fn ReleaseDC(window: Handle, dc: Handle) -> i32;
    fn FillRect(dc: Handle, rect: *const Rect, brush: Handle) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" { fn GetModuleHandleW(name: *const u16) -> Handle; }

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(dc: Handle) -> Handle;
    fn CreateCompatibleBitmap(dc: Handle, w: i32, h: i32) -> Handle;
    fn SelectObject(dc: Handle, object: Handle) -> Handle;
    fn DeleteObject(object: Handle) -> i32;
    fn DeleteDC(dc: Handle) -> i32;
    fn BitBlt(dst: Handle, x: i32, y: i32, w: i32, h: i32, src: Handle, sx: i32, sy: i32, op: u32) -> i32;
}

extern "system" fn window_proc(window: Handle, msg: u32, w: usize, l: isize) -> isize {
    unsafe {
        match msg {
            2 => { PostQuitMessage(0); 0 }
            20 => 1,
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
        let dc = GetDC(window);
        let renderer = gpu::Renderer::new(dc);
        if let Some(report_path) = std::env::args_os().nth(2)
            .filter(|_| std::env::args_os().nth(1).is_some_and(|arg| arg == "--check-shaders"))
        {
            let result = renderer.and_then(|mut renderer| {
                let mut rect = Rect::default();
                GetClientRect(window, &mut rect);
                renderer.verify(rect.right, rect.bottom)
            });
            let report = result.as_ref().map_or_else(|error| error.as_str(), |_| "Shader frame verified");
            std::fs::write(report_path, report).expect("write shader check");
            std::process::exit(i32::from(result.is_err()));
        }
        let mut renderer = renderer.ok();
        let mut game = Game::new();
        let mut last = Instant::now();
        let (mut previous_e, mut previous_r, mut previous_escape) = (false, false, false);
        let mut previous_actions = [false; 3];
        let mut paused = false;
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
            let e = key(69);
            let r = key(82);
            let actions = [key(32), key(49), key(50)];
            let pressed = |index: usize| actions[index] && !previous_actions[index];
            let escape = key(27);
            if escape && !previous_escape { paused = !paused; }
            if paused && key(81) { break; }

            let mut rect = Rect::default();
            GetClientRect(window, &mut rect);
            mouse.update(window, &rect, focused && !paused, &mut game);
            if focused && !paused {
                if r && !previous_r { game = Game::new(); }
                if e && !previous_e { game.interact(); }
                if pressed(0) { game.jump(); }
                if pressed(1) { game.eat(false); }
                if pressed(2) { game.eat(true); }
                game.update(dt, direction(87, 83), direction(68, 65));
                game.work(dt, e);
                if key(1) { game.fire(); }
            }
            previous_actions = actions;
            previous_e = e;
            previous_r = r;
            previous_escape = escape;
            if rect.right > 0 && rect.bottom > 0 {
                if let Some(renderer) = &mut renderer {
                    renderer.draw(dc, rect.right, rect.bottom, &game, paused);
                } else {
                    let buffer = CreateCompatibleDC(dc);
                    let bitmap = CreateCompatibleBitmap(dc, rect.right, rect.bottom);
                    if !buffer.is_null() && !bitmap.is_null() {
                        let old = SelectObject(buffer, bitmap);
                        draw(buffer, rect.right, rect.bottom, &game, paused);
                        BitBlt(dc, 0, 0, rect.right, rect.bottom, buffer, 0, 0, 0xcc0020);
                        SelectObject(buffer, old);
                    }
                    if !bitmap.is_null() { DeleteObject(bitmap); }
                    if !buffer.is_null() { DeleteDC(buffer); }
                }
            }
            thread::sleep(Duration::from_millis(12));
        }
        drop(renderer);
        ReleaseDC(window, dc);
    }
}

