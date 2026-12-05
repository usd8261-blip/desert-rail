use std::{ffi::{c_char, c_void}, mem::{size_of, zeroed}, ptr::null_mut};
use crate::{CreateCompatibleDC, DeleteDC, DeleteObject, Handle, SelectObject};
use crate::game::Game;
use crate::render::{Scene, hud, scenery};

#[repr(C)]
struct PixelFormat {
    size: u16, version: u16, flags: u32,
    kind: u8, color: u8, layout: [u8; 8], accumulation: [u8; 5],
    depth: u8, stencil: u8, aux: u8, layer: u8, reserved: u8, masks: [u32; 3],
}

#[repr(C)]
struct BitmapHeader {
    size: u32, width: i32, height: i32, planes: u16, bits: u16,
    compression: u32, image_size: u32, resolution: [i32; 2], colors: [u32; 2],
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn ChoosePixelFormat(dc: Handle, format: *const PixelFormat) -> i32;
    fn SetPixelFormat(dc: Handle, id: i32, format: *const PixelFormat) -> i32;
    fn SwapBuffers(dc: Handle) -> i32;
    fn CreateDIBSection(dc: Handle, header: *const BitmapHeader, usage: u32,
        bits: *mut *mut u32, section: Handle, offset: u32) -> Handle;
    fn GdiFlush() -> i32;
}

#[link(name = "opengl32")]
unsafe extern "system" {
    fn wglCreateContext(dc: Handle) -> Handle;
    fn wglMakeCurrent(dc: Handle, context: Handle) -> i32;
    fn wglDeleteContext(context: Handle) -> i32;
    fn wglGetProcAddress(name: *const c_char) -> *const c_void;
    fn glBegin(mode: u32);
    fn glEnd();
    fn glVertex3f(x: f32, y: f32, z: f32);
    fn glNormal3f(x: f32, y: f32, z: f32);
    fn glColor3ub(r: u8, g: u8, b: u8);
    fn glViewport(x: i32, y: i32, w: i32, h: i32);
    fn glClear(mask: u32);
    fn glEnable(capability: u32);
    fn glDisable(capability: u32);
    fn glAlphaFunc(function: u32, threshold: f32);
    fn glRasterPos2f(x: f32, y: f32);
    fn glDrawPixels(w: i32, h: i32, format: u32, kind: u32, data: *const u32);
    fn glReadPixels(x: i32, y: i32, w: i32, h: i32, format: u32, kind: u32, data: *mut u8);
    fn glGetError() -> u32;
}

const DEPTH_TEST: u32 = 0x0b71;
const ALPHA_TEST: u32 = 0x0bc0;
const BYTE: u32 = 0x1401;

macro_rules! shader_api {
    ($($name:ident($($arg:ty),*) $(-> $ret:ty)?;)+) => {
        #[allow(non_snake_case)]
        struct ShaderApi {
            $($name: unsafe extern "system" fn($($arg),*) $(-> $ret)?,)+
        }
        impl ShaderApi {
            fn load() -> Result<Self, String> {
                unsafe {
                    Ok(Self {
                        $($name: {
                            let ptr = wglGetProcAddress(concat!(stringify!($name), "\0").as_ptr().cast());
                            if matches!(ptr as usize, 0..=3 | usize::MAX) {
                                return Err(format!("OpenGL entry point {} is unavailable", stringify!($name)));
                            }
                            std::mem::transmute::<*const c_void, unsafe extern "system" fn($($arg),*) $(-> $ret)?>(ptr)
                        },)+
                    })
                }
            }
        }
    };
}

shader_api! {
    glCreateShader(u32) -> u32;
    glShaderSource(u32, i32, *const *const u8, *const i32);
    glCompileShader(u32);
    glGetShaderiv(u32, u32, *mut i32);
    glGetShaderInfoLog(u32, i32, *mut i32, *mut u8);
    glDeleteShader(u32);
    glCreateProgram() -> u32;
    glAttachShader(u32, u32);
    glLinkProgram(u32);
    glGetProgramiv(u32, u32, *mut i32);
    glGetProgramInfoLog(u32, i32, *mut i32, *mut u8);
    glUseProgram(u32);
    glGetUniformLocation(u32, *const c_char) -> i32;
    glUniform1i(i32, i32);
    glUniform1f(i32, f32);
    glUniform3f(i32, f32, f32, f32);
    glUniform2fv(i32, i32, *const f32);
    glUniform4f(i32, f32, f32, f32, f32);
}

impl ShaderApi {
    fn compile(&self, stage: u32, source: &str) -> Result<u32, String> {
        unsafe {
            let shader = (self.glCreateShader)(stage);
            (self.glShaderSource)(shader, 1, &source.as_ptr(), &(source.len() as i32));
            (self.glCompileShader)(shader);
            check(shader, 0x8b81, self.glGetShaderiv, self.glGetShaderInfoLog)?;
            Ok(shader)
        }
    }

    fn program(&self) -> Result<u32, String> {
        let vertex = self.compile(0x8b31, include_str!("shaders/desert.vert"))?;
        let fragment = self.compile(0x8b30, include_str!("shaders/desert.frag"))?;
        unsafe {
            let program = (self.glCreateProgram)();
            (self.glAttachShader)(program, vertex);
            (self.glAttachShader)(program, fragment);
            (self.glLinkProgram)(program);
            (self.glDeleteShader)(vertex);
            (self.glDeleteShader)(fragment);
            check(program, 0x8b82, self.glGetProgramiv, self.glGetProgramInfoLog)?;
            Ok(program)
        }
    }
}

fn check(id: u32, status: u32, get: unsafe extern "system" fn(u32, u32, *mut i32),
    log: unsafe extern "system" fn(u32, i32, *mut i32, *mut u8)) -> Result<(), String> {
    unsafe {
        let mut ok = 0;
        get(id, status, &mut ok);
        if ok != 0 { return Ok(()); }
        let mut size = 0;
        get(id, 0x8b84, &mut size);
        let mut bytes = vec![0; size.max(1) as usize];
        let mut written = 0;
        log(id, bytes.len() as i32, &mut written, bytes.as_mut_ptr());
        bytes.truncate(written.max(0) as usize);
        Err(format!("GLSL: {}", String::from_utf8_lossy(&bytes)))
    }
}

struct Overlay {
    dc: Handle, bitmap: Handle, old: Handle, bits: *mut u32, size: (i32, i32),
}

impl Overlay {
    fn new((width, height): (i32, i32)) -> Option<Self> {
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() { return None; }
            let header = BitmapHeader {
                size: size_of::<BitmapHeader>() as u32, width, height, planes: 1, bits: 32, ..zeroed()
            };
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(dc, &header, 0, &mut bits, null_mut(), 0);
            if bitmap.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bitmap);
            Some(Self { dc, bitmap, old, bits, size: (width, height) })
        }
    }

    fn draw(&mut self, game: &Game, paused: bool) {
        let (w, h) = self.size;
        unsafe {
            let count = w as usize * h as usize;
            std::ptr::write_bytes(self.bits, 0, count);
            hud(self.dc, w, h, game, paused);
            GdiFlush();
            for pixel in std::slice::from_raw_parts_mut(self.bits, count) {
                if *pixel & 0x00ff_ffff != 0 { *pixel |= 0xff00_0000; }
            }
            glEnable(ALPHA_TEST);
            glAlphaFunc(0x0204, 0.5);
            glRasterPos2f(-1.0, -1.0);
            glDrawPixels(w, h, 0x80e1, BYTE, self.bits);
            glDisable(ALPHA_TEST);
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

struct Context(Handle);

impl Drop for Context {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                wglMakeCurrent(null_mut(), null_mut());
                wglDeleteContext(self.0);
            }
        }
    }
}

pub struct Renderer {
    _context: Context, api: ShaderApi, program: u32,
    eye: i32, angles: i32, viewport: i32, sky: i32, train: i32,
    houses: i32,
    texture_origin: i32,
    weather: i32,
    light_cycle: i32,
    overlay: Option<Overlay>,
}

impl Renderer {
    pub fn new(dc: Handle) -> Result<Self, String> {
        unsafe {
            let format = PixelFormat {
                size: size_of::<PixelFormat>() as u16, version: 1,
                flags: 0x25, color: 32, depth: 24, ..zeroed()
            };
            let id = ChoosePixelFormat(dc, &format);
            if id == 0 || SetPixelFormat(dc, id, &format) == 0 {
                return Err("Could not set the OpenGL pixel format".into());
            }
            let context = Context(wglCreateContext(dc));
            if context.0.is_null() || wglMakeCurrent(dc, context.0) == 0 {
                return Err("Could not create an OpenGL context".into());
            }
            let api = ShaderApi::load()?;
            let program = api.program()?;
            let uniform = |name: &std::ffi::CStr| (api.glGetUniformLocation)(program, name.as_ptr());
            Ok(Self {
                _context: context, program, eye: uniform(c"eye"), angles: uniform(c"angles"),
                viewport: uniform(c"viewport"), sky: uniform(c"sky"), train: uniform(c"train"),
                houses: uniform(c"houses[0]"), texture_origin: uniform(c"texture_origin"),
                weather: uniform(c"weather"), light_cycle: uniform(c"light_cycle"),
                api, overlay: None,
            })
        }
    }

    fn frame(&mut self, w: i32, h: i32, game: &Game, paused: bool) {
        let mut scene = Scene::new(game, w, h);
        scene.mesh = Some(Vec::with_capacity(2_000));
        scenery(&mut scene, game);

        unsafe {
            glViewport(0, 0, w, h);
            glClear(0x0100);
            (self.api.glUseProgram)(self.program);
            let [x, y, z] = scene.eye;
            (self.api.glUniform3f)(self.eye, x, y, z);
            (self.api.glUniform4f)(self.angles, scene.sin, scene.cos, scene.pitch_sin, scene.pitch_cos);
            (self.api.glUniform4f)(self.viewport, w as f32 * 0.5, h as f32 * 0.5, scene.focal, 0.0);
            (self.api.glUniform1f)(self.train, game.train);
            (self.api.glUniform4f)(self.weather, game.storm(), game.storm_clock, 0.0, 0.0);
            (self.api.glUniform4f)(self.light_cycle, game.darkness(), game.shot_flash * 11.1, f32::from(u8::from(!game.aboard)), 0.0);
            (self.api.glUniform1f)(self.texture_origin, game.origin().rem_euclid(65_536) as f32);
            let mut shadows = [[10_000.0_f32; 2]; 3];
            for (shadow, house) in shadows.iter_mut().zip(game.houses_near(z, 270.0)) {
                *shadow = [house.x + 2.0, house.z - 3.0];
            }
            (self.api.glUniform2fv)(self.houses, shadows.len() as i32, shadows.as_ptr().cast());

            (self.api.glUniform1i)(self.sky, 1);
            glBegin(0x0007);
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                glVertex3f(x, y, 0.0);
            }
            glEnd();

            (self.api.glUniform1i)(self.sky, 0);
            glEnable(DEPTH_TEST);
            glBegin(0x0004);
            let ground = [[x-600.0,0.0,z-600.0], [x-600.0,0.0,z+600.0],
                [x+600.0,0.0,z+600.0], [x+600.0,0.0,z-600.0]];
            glColor3ub(205, 151, 96);
            glNormal3f(0.0, 1.0, 0.0);
            for i in [0, 1, 2, 0, 2, 3] {
                let [x, y, z] = ground[i];
                glVertex3f(x, y, z);
            }
            for (vertices, [r, g, b], [nx, ny, nz]) in scene.mesh.unwrap_or_default() {
                glColor3ub(r, g, b);
                glNormal3f(nx, ny, nz);
                for [x, y, z] in vertices {
                    glVertex3f(x, y, z);
                }
            }
            glEnd();
            glDisable(DEPTH_TEST);
            (self.api.glUseProgram)(0);
        }

        if self.overlay.as_ref().map(|overlay| overlay.size) != Some((w, h)) {
            self.overlay = Overlay::new((w, h));
        }
        if let Some(overlay) = &mut self.overlay { overlay.draw(game, paused); }
    }

    pub fn draw(&mut self, dc: Handle, w: i32, h: i32, game: &Game, paused: bool) {
        self.frame(w, h, game, paused);
        unsafe { SwapBuffers(dc); }
    }

    pub fn verify(&mut self, w: i32, h: i32) -> Result<(), String> {
        let mut game = Game::new();
        self.frame(w, h, &game, false);
        unsafe {
            let mut sky = [0; 4];
            let mut ground = [0; 4];
            glReadPixels(w * 3 / 4, h * 9 / 10, 1, 1, 0x1907, BYTE, sky.as_mut_ptr());
            glReadPixels(w * 3 / 4, h / 4, 1, 1, 0x1907, BYTE, ground.as_mut_ptr());
            let mut before_turn = [0; 4];
            let mut turned = [0; 4];
            glReadPixels(w * 3 / 10, h * 9 / 10, 1, 1, 0x1907, BYTE, before_turn.as_mut_ptr());
            game.look(380.0, 0.0);
            self.frame(w, h, &game, false);
            glReadPixels(w * 3 / 10, h * 9 / 10, 1, 1, 0x1907, BYTE, turned.as_mut_ptr());

            game.interact();
            self.frame(w, h, &game, false);
            let mut crosshair = [0; 4];
            glReadPixels(w / 2, h - h / 2 - 1, 1, 1, 0x1907, BYTE, crosshair.as_mut_ptr());

            let mut before_storm = [0; 4];
            glReadPixels(w * 3 / 4, h / 4, 1, 1, 0x1907, BYTE, before_storm.as_mut_ptr());
            game.storm_clock = game.storm_eta() + 6.0;
            self.frame(w, h, &game, false);
            let mut storm_pixel = [0; 4];
            glReadPixels(w * 3 / 4, h / 4, 1, 1, 0x1907, BYTE, storm_pixel.as_mut_ptr());
            game.day_clock = 106.0;
            self.frame(w, h, &game, false);
            let mut night_pixel = [0; 4];
            glReadPixels(w * 3 / 4, h / 4, 1, 1, 0x1907, BYTE, night_pixel.as_mut_ptr());
            let error = glGetError();
            if error == 0 && sky[2] > sky[0] && ground[0] > ground[2]
                && turned != before_turn && crosshair[..3] == [255, 242, 211]
                && storm_pixel != before_storm && night_pixel[0] < storm_pixel[0]
            {
                Ok(())
            } else {
                Err(format!("Unexpected render: GL error {error:#x}, sky {sky:?}, ground {ground:?}, before {before_turn:?}, turned {turned:?}, crosshair {crosshair:?}"))
            }
        }
    }
}
