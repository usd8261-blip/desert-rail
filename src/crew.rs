use super::*;
use std::net::{SocketAddr,UdpSocket};
const PORT:u16=38572;
const ASK:&[u8]=b"DR14?";
const STATE:&[u8]=b"DR14!";
fn local(a:SocketAddr)->bool{matches!(a.ip(),std::net::IpAddr::V4(ip) if ip.is_private()||ip.is_loopback()||ip.is_link_local())}
struct Member{addr:SocketAddr,pos:[f32;4],age:f32,seq:u32}
pub struct Crew{
    socket:UdpSocket,pin:Option<u32>,clients:Vec<Member>,server:Option<SocketAddr>,target:SocketAddr,
    age:f32,delay:f32,seq:u32,ack:u32,event:u8,pub guest:bool,joined:bool,
}
impl Crew{
    pub fn new(guest:bool)->std::io::Result<Self>{
        Self::open(guest,if guest{0}else{PORT},([255,255,255,255],PORT).into())
    }
    fn open(guest:bool,port:u16,target:SocketAddr)->std::io::Result<Self>{
        Self::bind(guest,([0,0,0,0],port).into(),target,None)
    }
    pub fn direct(guest:bool,input:&str)->Result<Self,&'static str>{
        use std::hash::{BuildHasher,Hasher};
        let mut fields=input.split_whitespace();
        let ip=fields.next().and_then(|s|s.parse::<std::net::Ipv4Addr>().ok())
            .filter(|ip|!ip.is_unspecified() && !ip.is_multicast() && !ip.is_broadcast())
            .ok_or("Проверьте IPv4")?;
        let pin=if guest{
            fields.next().filter(|s|s.len()==6).and_then(|s|s.parse::<u32>().ok())
                .filter(|n|*n>=100000).ok_or("После IP введите пробел и 6 цифр кода")?
        }else{
            let random=std::collections::hash_map::RandomState::new();
            100000+(random.build_hasher().finish()%900000) as u32
        };
        if fields.next().is_some(){return Err("Лишние данные после адреса или кода");}
        let target=(ip,PORT).into();
        let bind=if guest{([0,0,0,0],0).into()}else{target};
        Self::bind(guest,bind,target,Some(pin)).map_err(|e|match e.kind(){
            std::io::ErrorKind::AddrNotAvailable=>"Укажите свой IPv4 из программы VPN",
            std::io::ErrorKind::AddrInUse=>"Порт UDP 38572 занят",
            _=>"Не удалось открыть соединение"
        })
    }
    pub fn room(&self)->String{
        match self.pin{
            Some(pin)=>format!("{}  {}   ·   F9 скрыть   F8 закрыть",self.target.ip(),pin),
            None=>String::new()
        }
    }
    fn bind(guest:bool,bind:SocketAddr,target:SocketAddr,pin:Option<u32>)->std::io::Result<Self>{
        let socket=UdpSocket::bind(bind)?;
        socket.set_nonblocking(true)?;socket.set_broadcast(guest && pin.is_none())?;
        Ok(Self{socket,pin,clients:vec![],server:None,target,age:0.,delay:0.,seq:0,ack:0,event:0,guest,joined:false})
    }
    fn pos(g:&Game)->[f32;4]{
        if g.aboard{[g.train_x(),DECK,0.,g.yaw]}else{[g.x,g.y,g.z-g.train,g.yaw]}
    }
    fn append(b:&mut Vec<u8>,p:[f32;4]){for v in p{b.extend(v.to_le_bytes());}}
    fn read(b:&[u8])->[f32;4]{std::array::from_fn(|i|f32::from_le_bytes(b[4*i..4*i+4].try_into().unwrap()))}
    pub fn host(&mut self,g:&mut Game,dt:f32){
        g.road.net=1;
        for m in &mut self.clients{m.age+=dt;}
        self.clients.retain(|m|m.age<7.);
        let mut b=[0u8;64];
        for _ in 0..32{
            let Ok((n,addr))=self.socket.recv_from(&mut b)else{break;};
            if !b[..n].starts_with(ASK){continue;}
            match self.pin{
                Some(pin) if n==34 && b[30..34]==pin.to_le_bytes()=>{},
                None if n==30 && local(addr)=>{},
                _=>continue
            }
            let p=Self::read(&b[5..]);
            let pitch=f32::from_le_bytes(b[21..25].try_into().unwrap());
            if !p.iter().all(|v|v.is_finite()) || p[0].abs()>151. || p[1].abs()>64. || p[2].abs()>600. || !( -1.6..1.6).contains(&pitch){continue;}
            let seq=u32::from_le_bytes(b[25..29].try_into().unwrap());
            if !self.clients.iter().any(|m|m.addr==addr){
                if seq!=0 {continue;}
                if self.clients.len()>=3 {continue;}
                self.clients.push(Member{addr,pos:p,age:0.,seq:0});
            }
            let m=self.clients.iter_mut().find(|m|m.addr==addr).unwrap();
            m.age=0.;m.pos=p;
            if seq<=m.seq {continue;}
            m.seq=seq;
            let old=(g.x,g.y,g.z,g.yaw,g.pitch,g.aboard,g.mounted);
            (g.x,g.y,g.z,g.yaw,g.pitch,g.aboard,g.mounted)=(p[0],p[1],g.train+p[2],p[3],pitch,false,None);
            match b[29]{
                1=>if let Some(h)=g.nearby_loot(){g.collect(h);},
                2=>{
                    let in_lift=g.tower_at(g.x,g.z).is_some_and(|t|t.a>3.55 && t.b.abs()<1.1);
                    if !in_lift{g.road_action();}
                },
                3=>g.fire(),
                4=>g.toggle_door(),
                _=>{}
            }
            (g.x,g.y,g.z,g.yaw,g.pitch,g.aboard,g.mounted)=old;
        }
        g.road.peers=self.clients.iter().map(|m|{let mut p=m.pos;p[2]+=g.train;p}).collect();
        self.delay-=dt;
        if self.delay>0. || self.clients.is_empty(){return;}
        self.delay=0.05;self.seq=self.seq.wrapping_add(1);
        let state=g.encode();
        for m in &self.clients{
            let mut out=STATE.to_vec();
            out.extend(self.seq.to_le_bytes());out.extend(m.seq.to_le_bytes());out.push(self.clients.len() as u8);
            Self::append(&mut out,Self::pos(g));
            for other in self.clients.iter().filter(|o|o.addr!=m.addr){Self::append(&mut out,other.pos);}
            out.extend(&state);
            if let Some(pin)=self.pin{out.extend(pin.to_le_bytes());}
            if out.len()<=65000{let _=self.socket.send_to(&out,m.addr);}
        }
    }
    pub fn client(&mut self,g:&mut Game,dt:f32,forward:f32,side:f32,event:u8)->bool{
        self.age+=dt;self.delay-=dt;
        if self.joined{
            if event==5 && (g.z-g.train).abs()<9.{g.aboard=!g.aboard;g.x=g.train_x()+3.6;g.y=0.;g.z=g.train;}
            if !g.aboard {
                if event==6 {g.jump();}
                if event==7 {g.elevator(-1.);}
                if event==2 {g.elevator(1.);}
                g.walk(dt,forward,side);
                if (g.z-g.train).abs()>480.{g.aboard=true;}
                if event>0 && event<=4 && self.event==0{self.seq+=1;self.event=event;self.delay=0.;}
            }
            g.road_tick(dt);
        }
        if self.delay<=0.{
            let mut out=ASK.to_vec();Self::append(&mut out,Self::pos(g));out.extend(g.pitch.to_le_bytes());out.extend(self.seq.to_le_bytes());out.push(self.event);
            if let Some(pin)=self.pin{out.extend(pin.to_le_bytes());}
            let _=self.socket.send_to(&out,self.server.unwrap_or(self.target));self.delay=if self.joined{0.044}else{0.55};
        }
        let mut buf=[0u8;65536];
        for _ in 0..8{
            let Ok((n,addr))=self.socket.recv_from(&mut buf)else{break;};
            if n<32 || !buf.starts_with(STATE){continue;}
            let n=match self.pin{
                Some(pin) if addr==self.target && buf[n-4..n]==pin.to_le_bytes()=>n-4,
                None if local(addr) && self.server.is_none_or(|s|s==addr)=>n,
                _=>continue
            };
            let count=buf[13] as usize;
            if !(1..=3).contains(&count)||n<14+count*16{continue;}
            let tick=u32::from_le_bytes(buf[5..9].try_into().unwrap());
            if tick<=self.ack{continue;}
            let Ok(mut next)=Game::decode(&buf[14+16*count..n])else{continue;};
            if next.origin.abs_diff(0)>1_000_000_000 || next.train.abs()>10000. || next.wagons.len()>1024 {continue;}
            if u32::from_le_bytes(buf[9..13].try_into().unwrap())==self.seq{self.event=0;}
            self.ack=tick;self.age=0.;self.server=Some(addr);
            if self.joined{
                next.x=g.x;next.y=g.y;next.z=g.z+(g.origin-next.origin) as f32;
                next.vertical_speed=g.vertical_speed;next.grounded=g.grounded;next.yaw=g.yaw;next.pitch=g.pitch;
                next.aboard=g.aboard;next.road.lift=g.road.lift;next.motion_time=g.motion_time;
                next.road.haven=g.road.haven;
                next.road.window=g.road.window;
                next.road.lamp=g.road.lamp;next.road.charge=g.road.charge;next.road.cells=g.road.cells;
                next.road.panel=g.road.panel;next.road.selected=g.road.selected;
                next.road.angle=g.road.angle;next.road.tilt=g.road.tilt;
                next.road.drag=g.road.drag;next.road.pointer=g.road.pointer;next.road.order=g.road.order.clone();
            }else{next.aboard=true;self.joined=true;}
            next.mounted=None;next.road.net=2;
            if next.aboard{next.x=next.train_x();next.z=next.train;}
            if next.condition<0. || next.condition>100. || next.signal_site>2_000_000_000 || next.speed.abs()>100. {continue;}
            for k in 0..count{let mut p=Self::read(&buf[14+16*k..]);p[2]+=next.train;next.road.peers.push(p);}
            *g=next;
        }
        self.age<8.
    }
    pub fn connected(&self)->bool{self.joined}
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn direct_session(){
        let endpoint:SocketAddr=([127,0,0,1],0).into();
        let mut host=Crew::bind(false,endpoint,endpoint,Some(123456)).unwrap();
        let target=host.socket.local_addr().unwrap();
        let mut g=Game::with_seed(92);
        for pin in [None,Some(654321),Some(123456)]{
            let mut guest=Crew::bind(true,endpoint,target,pin).unwrap();
            let mut v=Game::new();
            for _ in 0..6{
                guest.client(&mut v,0.06,0.,0.,0);
                host.host(&mut g,0.06);
                std::thread::sleep(std::time::Duration::from_millis(4));
            }
            assert_eq!(guest.connected(),pin==Some(123456));
            assert_eq!(host.clients.len(),usize::from(guest.connected()));
            if guest.connected(){assert_eq!(v.loot_seed,g.loot_seed);}
        }
    }
    #[test]fn direct_address(){
        let guest=Crew::direct(true,"26.12.34.56 123456").unwrap();
        assert!(!local(guest.target));
        assert!(!guest.socket.broadcast().unwrap());
        for value in ["0.0.0.0 123456","255.255.255.255 123456","26.12.34.56","26.12.34.56 12"]{
            assert!(Crew::direct(true,value).is_err());
        }
    }
    #[test]fn four_seats_and_shared_pickup(){
        let mut host=Crew::open(false,0,([127,0,0,1],0).into()).unwrap();
        let target=([127,0,0,1],host.socket.local_addr().unwrap().port()).into();
        let mut g=Game::with_seed(11);g.train=140.;
        let mut clients:Vec<_>=(0..4).map(|_|(Crew::open(true,0,target).unwrap(),Game::new())).collect();
        for _ in 0..6{
            for (c,v) in &mut clients{c.client(v,0.06,0.,0.,0);}
            host.host(&mut g,0.06);
            std::thread::sleep(std::time::Duration::from_millis(4));
        }
        assert_eq!(clients.iter().filter(|(c,_)|c.connected()).count(),3);
        assert_eq!(g.road.peers.len(),3);
        let (c,v)=clients.iter_mut().find(|(c,_)|c.connected()).unwrap();
        assert_eq!(v.loot_seed,g.loot_seed);assert_eq!(v.train,140.);
        v.aboard=false;(v.x,v.z)=g.house(0).supplies();c.client(v,0.06,0.,0.,1);
        std::thread::sleep(std::time::Duration::from_millis(8));host.host(&mut g,0.06);
        assert!(g.looted.contains(&0));
    }
}