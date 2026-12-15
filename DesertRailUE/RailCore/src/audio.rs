use crate::{Handle, settings::Settings};
use std::{f32::consts::TAU, ptr::null_mut};

const RATE: u32 = 22_050;
const FRAMES: usize = 768;
const DONE: u32 = 1;
// Mono signed 16-bit little-endian PCM at the same sample rate as the mixer.
const INTRO: &[u8] = include_bytes!("../assets/driver-intro.pcm");
pub const INTRO_SECONDS: f32 = INTRO.len() as f32 / (2 * RATE) as f32;
const _: () = assert!(INTRO.len()%2 == 0 && INTRO_SECONDS > 6.6);
const SCHOOL:&[u8]=include_bytes!("../assets/kolya-school.pcm");
pub const SCHOOL_SECONDS:f32=SCHOOL.len() as f32/(2*RATE) as f32;
const _: () = assert!(!SCHOOL.is_empty() && SCHOOL.len()%2==0);
const LIDA: &[u8] = include_bytes!("../assets/lida-radio.pcm");
const _: () = assert!(LIDA.len()>0 && LIDA.len()%2==0);
pub const SIGNAL_SECONDS: f32 = LIDA.len() as f32 / (2 * RATE) as f32;
const RECORDING: &[u8] = include_bytes!("../assets/last-signal.pcm");
const _: () = assert!(RECORDING.len() > 0 && RECORDING.len() % 2 == 0);
pub const RECORDING_SECONDS: f32 = RECORDING.len() as f32 / (2 * RATE) as f32;

#[repr(C, packed(1))]
struct Format {
    tag: u16, channels: u16, rate: u32, bytes_per_second: u32,
    block_size: u16, bits: u16, extra: u16,
}

#[repr(C)]
struct Header {
    data: *mut u8, length: u32, recorded: u32, user: usize,
    flags: u32, loops: u32, next: *mut Header, reserved: usize,
}

#[link(name = "winmm")]
unsafe extern "system" {
    fn waveOutOpen(handle: *mut Handle, device: u32, format: *const Format, callback: usize, instance: usize, flags: u32) -> u32;
    fn waveOutPrepareHeader(handle: Handle, header: *mut Header, size: u32) -> u32;
    fn waveOutWrite(handle: Handle, header: *mut Header, size: u32) -> u32;
    fn waveOutReset(handle: Handle) -> u32;
    fn waveOutUnprepareHeader(handle: Handle, header: *mut Header, size: u32) -> u32;
    fn waveOutClose(handle: Handle) -> u32;
}

struct Buffer {
    pcm: [i16; FRAMES],
    header: Header,
    prepared: bool,
    queued: bool,
}

impl Buffer {
    fn new() -> Box<Self> {
        let mut buffer = Box::new(Self {
            pcm: [0; FRAMES],
            header: Header { data: null_mut(), length: (FRAMES * 2) as u32, recorded: 0, user: 0,
                flags: 0, loops: 0, next: null_mut(), reserved: 0 },
            prepared: false,
            queued: false,
        });
        buffer.header.data = buffer.pcm.as_mut_ptr().cast();
        buffer
    }
}

#[derive(Clone, Copy)]
pub enum Sound { Shot, Radio, Tunnel }

#[derive(Clone, Copy)]
pub enum DriverLine { Hit, TrainHit, Crash }

const DRIVER_FILES: [&str; 3] = ["zombie-hit.pcm", "train-hit.pcm", "crash.pcm"];
const ZOMBIE_HIT: &[u8] = include_bytes!("../assets/zombie-hit.pcm");
const _: () = assert!(!ZOMBIE_HIT.is_empty() && ZOMBIE_HIT.len() % 2 == 0);

include!("voice.rs");
pub struct Audio {
    mic:Option<Mic>,speech:std::collections::VecDeque<f32>,
    pub room:usize, tail:Vec<f32>, tap:usize,
    output: Handle,
    buffers: [Box<Buffer>; 2],
    sample: u32,
    voices: [Option<u32>; 3],
    recording_cursor: Option<(&'static [u8], usize)>,
    driver_clips: [Vec<u8>; 3],
    driver_voice: Option<(usize, usize)>,
    driver_cooldowns: [u32; 3],
    noise: u32,
    rail: [f32;3], phase:f32, wind:f32, shards:f32,foot:f32,whistle:f32, echo:bool, secret_cursor:Option<usize>,
}

impl Audio {
    pub fn open(mute:bool) -> Self {
        let format = Format { tag: 1, channels: 1, rate: RATE, bytes_per_second: RATE * 2,
            block_size: 2, bits: 16, extra: 0 };
        let mut output = null_mut();
        if mute || unsafe { waveOutOpen(&mut output, u32::MAX, &format, 0, 0, 0) } != 0 { output = null_mut(); }
        let directory = std::env::current_exe().ok()
            .and_then(|exe| exe.parent().map(|parent| parent.join("voices")));
        let driver_clips = DRIVER_FILES.map(|name| {
            directory.as_ref().and_then(|dir| std::fs::read(dir.join(name)).ok())
                .filter(|bytes| bytes.len() >= 2 && bytes.len() % 2 == 0 && bytes.len() <= RATE as usize * 20)
                .unwrap_or_else(|| if name == "zombie-hit.pcm" { ZOMBIE_HIT.to_vec() } else { Vec::new() })
        });
        Self { mic:None,speech:Default::default(),room:0,tail:vec![0.;8192],tap:0,output, buffers: std::array::from_fn(|_| Buffer::new()), sample: 0,
            voices: [None; 3], recording_cursor: None, driver_clips,
            driver_voice: None, driver_cooldowns: [0; 3], noise: 0x243f6a88, rail:[0.;3],phase:0.,wind:0.,shards:1.,foot:1.,whistle:3.,echo:false,secret_cursor:None }
    }

    pub fn play(&mut self, sound: Sound) { self.voices[sound as usize] = Some(0); }

    pub fn start_intro(&mut self, lida:bool, elapsed: f32) {
        let clip=if lida {LIDA}else{INTRO};
        self.secret_cursor=None;
        let cursor = (elapsed * RATE as f32) as usize * 2;
        self.recording_cursor = (cursor < clip.len()).then_some((clip, cursor));
        self.driver_voice = None;
    }

    pub fn inspect_jacket(&mut self) {
        const JACKET:&[u8]=include_bytes!("../assets/kolya-jacket.pcm");
        const _:()=assert!(JACKET.len()%2==0 && JACKET.len()>10*RATE as usize);
        if self.recording_cursor.is_none() && self.driver_voice.is_none() {
            self.recording_cursor=Some((JACKET,0));
        }
    }

    pub fn start_school(&mut self) {
        self.recording_cursor=Some((SCHOOL,0));
        self.driver_voice=None;
    }

    pub fn start_signal(&mut self) {
        self.secret_cursor=None;
        self.recording_cursor = Some((LIDA,0));
        self.driver_voice = None;
    }

    pub fn start_recording(&mut self) {
        self.recording_cursor = Some((RECORDING,0));
        self.driver_voice = None;
    }

    pub fn play_driver(&mut self, line: DriverLine) {
        let index = line as usize;
        if self.recording_cursor.is_none() && self.driver_voice.is_none()
            && self.driver_cooldowns[index] == 0 && !self.driver_clips[index].is_empty() {
            self.driver_voice = Some((index, 0));
            self.driver_cooldowns[index] = RATE * if matches!(line, DriverLine::Hit) { 60 } else { 4 };
        }
    }

    pub fn stop_recording(&mut self) { self.recording_cursor = None; }

    pub fn glass(&mut self){self.shards=0.;}
    pub fn footfall(&mut self){self.foot=0.;}
    pub fn horn(&mut self,echo:bool) {self.whistle=0.;self.echo=echo;}
    pub fn rail_state(&mut self,speed:f32,wind:f32,bend:f32) {
        self.rail=[speed,wind,(bend*9.).min(1.)];
    }

    pub fn start_secret(&mut self) { self.secret_cursor=Some(0); }

    pub fn pump(&mut self, settings: Settings, radio:u8, rain:f32, clock:f32) {
        if self.output.is_null() { return; }
        let size = std::mem::size_of::<Header>() as u32;
        if radio!=2 && radio!=3 { self.secret_cursor=None; }
        let [speed,wind,bend]=self.rail;
        for buffer in &mut self.buffers {
            let header = &raw mut buffer.header;
            if !buffer.prepared {
                buffer.prepared = unsafe { waveOutPrepareHeader(self.output, header, size) } == 0;
                if !buffer.prepared { continue; }
            }
            if buffer.queued && unsafe { std::ptr::read_volatile(&raw const (*header).flags) } & DONE == 0 {
                continue;
            }
            for value in &mut buffer.pcm {
                let mut sample = if settings.music != 0 { music(match radio {2=>self.sample/2,1=>(self.sample*2)%(RATE*24),_=>self.sample}) * f32::from(settings.music) / 5.0 } else { 0.0 };
                if radio==2 && let Some(i)=self.secret_cursor {
                    let clip=i16::from_le_bytes([SECRET[i],SECRET[i+1]]) as f32/32768.;
                    let t=i as f32/(2.*RATE as f32);
                    let fade=(t*4.).min(1.)*((SECRET_SECONDS-t)*3.).clamp(0.,1.);
                    let gain=if self.driver_voice.is_some(){0.18}else{1.};
                    sample=sample*(1.-0.88*fade)+clip*gain*settings.sound as f32/5.;
                    self.secret_cursor=(i+2<SECRET.len()).then_some(i+2);
                }
                for cooldown in &mut self.driver_cooldowns {
                    *cooldown = cooldown.saturating_sub(1);
                }
                if let Some((index, cursor)) = self.driver_voice {
                    let clip = &self.driver_clips[index];
                    let voice = i16::from_le_bytes([clip[cursor], clip[cursor + 1]]);
                    sample += voice as f32 / 32768.0 * f32::from(settings.dialogue) / 5.0;
                    let next = cursor + 2;
                    self.driver_voice = (next < clip.len()).then_some((index, next));
                }
                if let Some((clip,cursor)) = self.recording_cursor {
                    let voice = i16::from_le_bytes([clip[cursor], clip[cursor + 1]]);
                    let volume = f32::from(settings.dialogue) / 5.0;
                    sample *= 1.0 - 0.65 * volume;
                    sample += voice as f32 / 32768.0 * volume;
                    let next = cursor + 2;
                    self.recording_cursor = (next < clip.len()).then_some((clip,next));
                }
                self.sample = (self.sample + 1) % (RATE * 24);
                self.noise = self.noise.wrapping_mul(1664525).wrapping_add(1013904223);
                let noise = (self.noise >> 16) as f32 / 32768.0 - 1.0;
                let t=self.sample as f32/RATE as f32;
                self.phase=(self.phase+speed/RATE as f32)%12.;
                self.wind+=0.041*(noise-self.wind);
                let roll=speed/24.;
                let mut rail=self.wind*(0.16*wind+0.16*roll);
                if speed>0. {
                    let hit=self.phase.min((self.phase+10.2)%12.)/speed;
                    rail+=roll.sqrt()*((-hit*43.).exp()*(0.19*(hit*620.).sin()+noise*0.082)
                        +bend*0.029*(t*TAU*932.+(t*TAU*5.).sin()*4.).sin());
                }
                if self.shards<0.7{
                    let t=self.shards;
                    rail+=0.19*noise*(-24.*t).exp();
                    for i in [0.,1.,2.,3.,4.]{
                        let a=t-0.017*i*i;
                        if a>=0.{rail+=0.046*(-21.*a).exp()*(TAU*(1820.+i*481.)*a).sin();}
                    }
                    self.shards+=1./RATE as f32;
                }
                if self.foot<0.32{
                    rail+=(-self.foot*21.).exp()*(0.23*(self.foot*490.).sin()+0.09*noise);
                    self.foot+=1./RATE as f32;
                }
                if self.whistle<2.8 {
                    rail+=horn_sample(self.whistle,self.echo);
                    self.whistle+=1./RATE as f32;
                }
                sample+=rail*f32::from(settings.sound)/5.;
                let static_gain=if radio==2 {0.023+0.07*(t*2.7).sin().max(0.).powi(16)} else if radio==1 {0.004} else {0.};
                let age=(clock-31.6).rem_euclid(12.);
                let thunder=if clock>31.6 && clock<47. {(-age*1.72).exp()} else {0.};
                sample+=(noise*(static_gain+0.025*rain)+rain*thunder*(0.14*(t*248.).sin()+0.09*(t*295.).sin()+noise*0.08))*f32::from(settings.sound)/5.;
                for (index, voice) in self.voices.iter_mut().enumerate() {
                    if let Some(frame) = *voice {
                        let time = frame as f32 / RATE as f32;
                        if time >= 0.32 { *voice = None; }
                        else {
                            sample += effect(index, time, noise) * f32::from(settings.sound) / 5.0;
                            *voice = Some(frame + 1);
                        }
                    }
                }
                sample+=self.speech.pop_front().unwrap_or(0.)*f32::from(settings.chat)/5.;
                let lag=[0,1051,5351][self.room];
                let reflected=self.tail[(self.tap+8192-lag)%8192];
                if lag>0{sample+=reflected*if self.room==2{0.43}else{0.22};}
                self.tail[self.tap]=if lag>0{sample}else{0.};
                self.tap=(self.tap+1)%8192;
                sample*=settings.master as f32/5.;
                *value = (sample.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
            }
            buffer.queued = unsafe { waveOutWrite(self.output, header, size) } == 0;
        }
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        if self.output.is_null() { return; }
        unsafe {
            waveOutReset(self.output);
            for buffer in &mut self.buffers {
                if buffer.prepared {
                    waveOutUnprepareHeader(self.output, &mut buffer.header, std::mem::size_of::<Header>() as u32);
                }
            }
            waveOutClose(self.output);
        }
    }
}

fn horn_sample(time:f32,echo:bool)->f32 {
    let tone=|t:f32| {
        if !(0.0..1.32).contains(&t){return 0.;}
        let env=(t*14.).min(1.)*((1.32-t)*3.2).min(1.);
        let phase=TAU*(t+0.002*(-24.*t).exp());
        env*(0.16*(phase*196.).sin()+0.11*(phase*247.).sin()+0.069*(phase*294.).sin())
    };
    tone(time)+if echo {0.38*tone(time-0.36)+0.21*tone(time-0.76)+0.1*tone(time-1.21)} else {0.}
}

const SECRET: &[u8] = include_bytes!("../assets/secret-radio.pcm");
const _: () = assert!(!SECRET.is_empty() && SECRET.len()%2==0);
pub const SECRET_SECONDS:f32 = SECRET.len() as f32 / (2.*RATE as f32);

fn music(sample: u32) -> f32 {
    let time = sample as f32 / RATE as f32;
    let chord = (sample / (RATE * 6)) as usize;
    let local = (sample % (RATE * 6)) as f32 / RATE as f32;
    let chords = [[110.0, 130.81, 164.81, 246.94], [87.31, 130.81, 174.61, 220.0],
        [98.0, 146.83, 196.0, 246.94], [82.41, 123.47, 164.81, 196.0]];
    let envelope = (local / 0.8).min(1.0) * ((6.0 - local) / 1.45).min(1.0);
    let pad = chords[chord].into_iter().map(|note| (note * time * TAU).sin()).sum::<f32>() * 0.034 * envelope;
    let beat = (local / 1.5) as usize;
    let age = local % 1.5;
    let note = chords[chord][[2, 3, 1, 2][beat.min(3)]] * 2.0;
    let pluck = (age * 24.0).min(1.0) * (1.0 - age / 1.5).powi(3)
        * ((note * age * TAU).sin() + 0.20 * (note * age * TAU * 2.0).sin());
    pad + pluck * 0.065
}

fn effect(index: usize, time: f32, noise: f32) -> f32 {
    let fade = (1.0 - time / 0.32).max(0.0);
    match index {
        0 => (noise * 0.61 * (-time * 37.0).exp()
            + (TAU * (105.0 * time - 110.0 * time * time)).sin() * 0.45 * (-time * 22.0).exp()) * fade,
        1 => ((620.0 * TAU * time).sin() * 0.17 + noise * 0.06) * fade.powi(3),
        _ => ((146.0 * TAU * time).sin() * 0.23 + (218.0 * TAU * time).sin() * 0.09) * fade.powi(2),
    }
}
