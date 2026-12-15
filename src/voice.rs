#[link(name="winmm")]
unsafe extern "system"{
    fn waveInOpen(h:*mut Handle,id:u32,format:*const Format,callback:usize,user:usize,flags:u32)->u32;
    fn waveInPrepareHeader(h:Handle,b:*mut Header,size:u32)->u32;
    fn waveInAddBuffer(h:Handle,b:*mut Header,size:u32)->u32;
    fn waveInStart(h:Handle)->u32;
    fn waveInReset(h:Handle)->u32;
    fn waveInUnprepareHeader(h:Handle,b:*mut Header,size:u32)->u32;
    fn waveInClose(h:Handle)->u32;
}
struct Mic{handle:Handle,blocks:[Box<Buffer>;5],index:usize}
const HEADER:u32=std::mem::size_of::<Header>() as u32;
impl Mic{
    fn open()->Option<Self>{
        let fmt=Format{tag:1,channels:1,rate:RATE,bytes_per_second:RATE*2,block_size:2,bits:16,extra:0};
        let mut h=null_mut();
        unsafe{
            if waveInOpen(&mut h,u32::MAX,&fmt,0,0,0)!=0{return None;}
            let mut mic=Self{handle:h,blocks:std::array::from_fn(|_|Buffer::new()),index:0};
            for b in &mut mic.blocks{
                if waveInPrepareHeader(h,&raw mut b.header,HEADER)!=0{return None;}
                b.prepared=true;
                if waveInAddBuffer(h,&raw mut b.header,HEADER)!=0{return None;}
            }
            if waveInStart(h)!=0{return None;}
            Some(mic)
        }
    }
    fn read(&mut self)->Option<Vec<u8>>{
        let b=&mut self.blocks[self.index];
        unsafe{
            if std::ptr::read_volatile(&raw const b.header.flags)&DONE==0{return None;}
            let n=(b.header.recorded as usize/2).min(FRAMES);
            let data=b.pcm[..n].iter().map(|&s|(s>>8) as u8).collect();
            b.header.recorded=0;
            waveInAddBuffer(self.handle,&raw mut b.header,HEADER);
            self.index=(self.index+1)%5;
            Some(data)
        }
    }
}
impl Drop for Mic{
    fn drop(&mut self){
        unsafe{
            waveInReset(self.handle);
            for b in &mut self.blocks{
                if b.prepared && waveInUnprepareHeader(self.handle,&raw mut b.header,HEADER)!=0{
                    // A driver retaining the buffer must never see freed memory.
                    Box::leak(std::mem::replace(b,Buffer::new()));
                }
            }
            waveInClose(self.handle);
        }
    }
}
impl Audio{
    pub fn chat(&mut self,crew:Option<&mut crate::game::crew::Crew>,g:&mut crate::game::Game,mode:u8){
        g.road.field.talk=0;
        if mode==0 || crew.is_none(){self.mic=None;}
        let Some(c)=crew else{self.speech.clear();return;};
        if mode!=0{
            if self.mic.is_none(){self.mic=Mic::open();}
            if let Some(mic)=&mut self.mic{
                g.road.field.talk=mode;
                for _ in 0..5{
                    let Some(data)=mic.read()else{break;};
                    if data.len()==FRAMES{c.speak(g,mode,&data);}
                }
            }else{g.road.field.talk=3;}
        }
        for packet in c.incoming.drain(..){
            if self.speech.len()>FRAMES*6{break;}
            let gain=packet[5] as f32/(255.*128.);
            self.speech.extend(packet[6..].iter().map(|&s|s as i8 as f32*gain));
        }
    }
}