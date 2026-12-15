use super::*;
use std::net::{SocketAddr,UdpSocket};
const PORT:u16=38572;
const ASK:&[u8]=b"DR15?";
const STATE:&[u8]=b"DR15!";
fn local(a:SocketAddr)->bool{matches!(a.ip(),std::net::IpAddr::V4(ip) if ip.is_private()||ip.is_loopback()||ip.is_link_local())}
pub const NAMES:[&str;9]=["Машинист","Сокол","Лиса","Рысь","Ворон","Иней","Кедр","Шмель","Маяк"];
fn bag(g:&Game)->Vec<u32>{vec![g.wood,g.metal,g.food,g.water,g.cans,g.ammo,g.road.cells,g.health.ceil() as u32]}
fn load(g:&mut Game,v:&[u32]){
    (g.wood,g.metal,g.food,g.water,g.cans,g.ammo,g.road.cells,g.health)=(v[0],v[1],v[2],v[3],v[4],v[5],v[6],v[7] as f32);
}
fn gap(a:[f32;4],b:[f32;4])->f32{(a[0]-b[0]).hypot(a[2]-b[2]).hypot(a[1]-b[1])}
fn give(g:&mut Game,id:u8,i:usize){
    let mut own=bag(g);
    if own[i]>0 && let Some(v)=g.road.field.packs.get_mut(&id){
        v[i]=v[i].saturating_add(1);own[i]-=1;let health=g.health;load(g,&own);g.health=health;
    }
}
struct Member{metabolism:f32,id:u8,aboard:bool,gas:f32,addr:SocketAddr,pos:[f32;4],age:f32,seq:u32}
pub struct Crew{
    pub limit:usize,pub preferred:u8,pub remote:Option<f32>,pub incoming:Vec<Vec<u8>>,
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
        let pin=if guest || input.split_whitespace().count()>1{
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
        Ok(Self{limit:3,preferred:0,remote:None,incoming:vec![],socket,pin,clients:vec![],server:None,target,age:0.,delay:0.,seq:0,ack:0,event:0,guest,joined:false})
    }
    fn pos(g:&Game)->[f32;4]{
        if g.aboard{[g.train_x(),DECK,0.,g.yaw]}else{[g.x,g.y,g.z-g.train,g.yaw]}
    }
    fn append(b:&mut Vec<u8>,p:[f32;4]){for v in p{b.extend(v.to_le_bytes());}}
    fn read(b:&[u8])->[f32;4]{std::array::from_fn(|i|f32::from_le_bytes(b[4*i..4*i+4].try_into().unwrap()))}
    fn relay(&mut self,g:&Game,sender:Option<SocketAddr>,mode:u8,data:&[u8]){
        let here=Self::pos(g);
        let source=if let Some(addr)=sender{
            let Some(m)=self.clients.iter().find(|m|m.addr==addr)else{return;};m.pos
        }else{here};
        let mut frame=b"DR15V".to_vec();frame.push(0);frame.extend(data);
        let gain=|p|if mode==2{202}else{(255.*(1.-gap(p,source)/32.).clamp(0.,1.)) as u8};
        for dest in &self.clients{
            if Some(dest.addr)==sender{continue;}
            frame[5]=gain(dest.pos);
            if frame[5]>0{let _=self.socket.send_to(&frame,dest.addr);}
        }
        frame[5]=gain(here);
        if sender.is_some() && frame[5]>0 && self.incoming.len()<8{self.incoming.push(frame);}
    }
    pub fn speak(&mut self,g:&Game,mode:u8,data:&[u8]){
        if !self.guest{self.relay(g,None,mode,data);}
        else if let Some(server)=self.server{
            let mut out=b"DR15V".to_vec();out.push(mode);out.extend(data);
            let _=self.socket.send_to(&out,server);
        }
    }
    pub fn host(&mut self,g:&mut Game,dt:f32){
        g.road.net=1;
        for m in &mut self.clients{m.age+=dt;}
        self.clients.retain(|m|m.age<7.);
        let mut b=[0u8;1100];
        for _ in 0..32{
            let Ok((n,addr))=self.socket.recv_from(&mut b)else{break;};
            if n==774 && b.starts_with(b"DR15V") && matches!(b[5],1|2){self.relay(g,Some(addr),b[5],&b[6..n]);continue;}
            if !b[..n].starts_with(ASK){continue;}
            match self.pin{
                Some(pin) if n==37 && b[33..37]==pin.to_le_bytes()=>{},
                None if n==33 && local(addr)=>{},
                _=>continue
            }
            let p=Self::read(&b[5..]);
            let pitch=f32::from_le_bytes(b[21..25].try_into().unwrap());
            if !p.iter().all(|v|v.is_finite()) || p[0].abs()>151. || p[1].abs()>64. || p[2].abs()>600. || !( -1.6..1.6).contains(&pitch){continue;}
            let seq=u32::from_le_bytes(b[25..29].try_into().unwrap());
            if !self.clients.iter().any(|m|m.addr==addr){
                if seq!=0 {continue;}
                if self.clients.len()>=self.limit {continue;}
                let available=|id:&u8|!self.clients.iter().any(|m|m.id==*id);
                let Some(id)=(if (1..=8).contains(&b[30]){Some(b[30]).filter(available)}
                    else{(1..=8).filter(available).min_by_key(|i|g.road.field.packs.contains_key(i))})else{continue;};
                g.road.field.packs.entry(id).or_insert_with(||vec![0,0,0,0,0,0,0,100,0,100,100]);
                self.clients.push(Member{metabolism:0.,id,aboard:true,gas:0.,addr,pos:p,age:0.,seq:0});
            }
            let m=self.clients.iter_mut().find(|m|m.addr==addr).unwrap();
            m.age=0.;m.pos=p;m.aboard=b[31]!=0 && p[2].abs()<5.;m.gas=b[32].min(2) as f32-1.;
            let id=m.id;
            if seq<=m.seq {continue;}
            m.seq=seq;
            if g.road.field.packs[&id][7]==0{continue;}
            if (17..=19).contains(&b[29]){
                let v=g.road.field.packs.get_mut(&id).unwrap();
                if b[29]==17 && v[6]>0{v[6]-=1;v[8]=v[8].wrapping_add(1);}
                if b[29]>=18{
                    let i=(b[29]-18) as usize;
                    if v[2+i]>0 && v[9+i]<99{v[2+i]-=1;v[9+i]=(v[9+i]+45).min(100);}
                }
                continue;
            }
            if b[29]==8 && gap(p,Self::pos(g))<4. && g.road.field.down{g.health=45.;g.road.field.down=false;continue;}
            if (10..=16).contains(&b[29]){
                let other=self.clients.iter().filter(|o|o.id!=id).min_by(|a,b|gap(a.pos,p).total_cmp(&gap(b.pos,p)));
                let to_host=gap(p,Self::pos(g));
                let recipient=other.filter(|o|gap(o.pos,p)<4. && gap(o.pos,p)<to_host).map(|o|o.id);
                if recipient.is_none() && to_host>=4.{continue;}
                let i=(b[29]-10) as usize;
                let v=g.road.field.packs.get_mut(&id).unwrap();
                if v[i]>0{v[i]-=1;if let Some(other)=recipient{let dst=&mut g.road.field.packs.get_mut(&other).unwrap()[i];*dst=dst.saturating_add(1);continue;}let mut own=bag(g);own[i]=own[i].saturating_add(1);let hp=g.health;load(g,&own);g.health=hp;}
                continue;
            }
            if b[29]==8{
                for other in &self.clients{
                    if gap(other.pos,p)<4. && g.road.field.packs[&other.id][7]==0{g.road.field.packs.get_mut(&other.id).unwrap()[7]=45;break;}
                }
                continue;
            }
            if b[31]!=0{continue;}
            let pack=bag(g);let hp=g.health;
            let guest=g.road.field.packs[&id].clone();load(g,&guest);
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
            let mut updated=bag(g);updated.extend(&guest[8..]);g.road.field.packs.insert(id,updated);load(g,&pack);g.health=hp;
        }
        g.road.field.ids=self.clients.iter().map(|m|m.id).collect();
        let driver=self.clients.iter().find(|m|m.id==g.road.field.driver && m.aboard && m.age<0.6 && g.road.field.packs[&m.id][7]>0);
        self.remote=driver.map(|m|m.gas);
        if self.remote.is_none() || !g.aboard{g.road.field.driver=0;self.remote=None;}
        for m in &mut self.clients{
            m.metabolism+=dt;
            if m.metabolism>=5.{
                m.metabolism-=5.;
                let v=g.road.field.packs.get_mut(&m.id).unwrap();
                v[9]=v[9].saturating_sub(1);v[10]=v[10].saturating_sub(1);
                if v[9]==0 || v[10]==0{v[7]=v[7].saturating_sub(6);}
            }
            if m.aboard{continue;}
            let z=g.train+m.pos[2];
            if g.zombies.iter().any(|a| (a.x-m.pos[0]).hypot(a.z-z)<1.3 && (1..=4).any(|k|{
                let t=k as f32/5.;let x=a.x+(m.pos[0]-a.x)*t;let u=a.z+(z-a.z)*t;
                g.wall(x,u) || g.zombie_train_body(x,u,0.).is_some()
            })){continue;}
            let hp=&mut g.road.field.packs.get_mut(&m.id).unwrap()[7];
            if *hp>0 && let Some(enemy)=g.zombies.iter_mut().find(|a|a.attack<=0. && (a.x-m.pos[0]).hypot(a.z-z)<1.3 && (a.y-m.pos[1]).abs()<1.55){
                *hp=hp.saturating_sub(12);enemy.attack=1.15;
            }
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
            out.extend([m.id,g.road.field.driver,if g.road.field.down{128}else{0}]);
            for other in self.clients.iter().filter(|o|o.addr!=m.addr){out.push(other.id);}
            out.extend(&state);
            if let Some(pin)=self.pin{out.extend(pin.to_le_bytes());}
            if out.len()<=65000{let _=self.socket.send_to(&out,m.addr);}
        }
    }
    pub fn client(&mut self,g:&mut Game,dt:f32,forward:f32,side:f32,event:u8)->bool{
        self.age+=dt;self.delay-=dt;
        if self.joined{
            if !g.road.field.down && event==5 && (g.z-g.train).abs()<9.{g.aboard=!g.aboard;g.x=g.train_x()+3.6;g.y=0.;g.z=g.train;}
            if !g.aboard && !g.road.field.down {
                if event==1 || event==2{g.road.field.reach=0.46;}
                if event==6 {g.jump();}
                if event==7 {g.elevator(-1.);}
                if event==2 {g.elevator(1.);}
                g.walk(dt,forward,side);
                if (g.z-g.train).abs()>480.{g.aboard=true;}
                if event>0 && event<=4 && self.event==0{self.seq+=1;self.event=event;self.delay=0.;}
            }
            if (event==8 || (10..=19).contains(&event)) && self.event==0{self.seq+=1;self.event=event;self.delay=0.;}
            g.motion_time+=dt;
            g.road_tick(dt);
        }
        if self.delay<=0.{
            let mut out=ASK.to_vec();Self::append(&mut out,Self::pos(g));out.extend(g.pitch.to_le_bytes());out.extend(self.seq.to_le_bytes());out.push(self.event);out.extend([self.preferred,g.aboard as u8,(forward+1.).clamp(0.,2.) as u8]);
            if let Some(pin)=self.pin{out.extend(pin.to_le_bytes());}
            let _=self.socket.send_to(&out,self.server.unwrap_or(self.target));self.delay=if self.joined{0.044}else{0.55};
        }
        let mut buf=[0u8;65536];
        for _ in 0..8{
            let Ok((n,addr))=self.socket.recv_from(&mut buf)else{break;};
            if n==774 && self.server==Some(addr) && buf.starts_with(b"DR15V") && self.incoming.len()<8{self.incoming.push(buf[..n].to_vec());continue;}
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
            let offset=14+16*count;
            if n<offset+2+count{continue;}
            let id=buf[offset];
            let Ok(mut next)=Game::decode(&buf[offset+2+count..n])else{continue;};
            let Some(v)=next.road.field.packs.get(&id).cloned()else{continue;};
            load(&mut next,&v);next.hunger=v[9] as f32;next.thirst=v[10] as f32;
            next.road.field.me=id;next.road.field.down=v[7]==0;next.road.field.driver=buf[offset+1];
            next.road.field.ids=buf[offset+2..offset+2+count].to_vec();
            next.road.field.talk=g.road.field.talk;
            next.road.field.reach=g.road.field.reach;next.road.field.ice=g.road.field.ice;
            next.road.field.speed=g.road.field.speed;next.road.field.velocity=g.road.field.velocity;
            next.road.field.slide=g.road.field.slide;next.road.field.sparks=g.road.field.sparks;
            if next.origin.abs_diff(0)>1_000_000_000 || next.train.abs()>10000. || next.wagons.len()>1024 {continue;}
            if u32::from_le_bytes(buf[9..13].try_into().unwrap())==self.seq{self.event=0;}
            self.ack=tick;self.age=0.;self.server=Some(addr);
            if self.joined{
                next.x=g.x;next.y=g.y;next.z=g.z+(g.origin-next.origin) as f32;
                next.vertical_speed=g.vertical_speed;next.grounded=g.grounded;next.yaw=g.yaw;next.pitch=g.pitch;
                next.aboard=g.aboard;next.road.lift=g.road.lift;next.motion_time=g.motion_time;
                next.road.haven=g.road.haven;
                next.road.window=g.road.window;
                next.road.lamp=g.road.lamp;next.road.charge=g.road.charge;
                if g.road.field.packs.get(&id).is_some_and(|old|old[8]!=v[8]){next.road.lamp=true;next.road.charge=100.;}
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
    pub fn command(&self,g:&mut Game,k:usize){
        if k==9 && g.aboard{
            g.road.field.driver=if g.road.field.driver!=0{0}else{self.clients.iter().find(|m|m.aboard).map_or(0,|m|m.id)};
            g.message(if g.road.field.driver==0{"Управление у ведущего"}else{"Управление передано · 9 вернуть"});
            return;
        }
        let here=Self::pos(g);
        let mut close:Vec<_>=self.clients.iter().collect();
        close.sort_by(|a,b|gap(here,a.pos).total_cmp(&gap(here,b.pos)));
        for m in close{
            if gap(here,m.pos)>4.{continue;}
            if k==8{
                let hp=&mut g.road.field.packs.get_mut(&m.id).unwrap()[7];
                if *hp==0{*hp=45;g.message("Товарищ снова на ногах");return;}
            }else if (10..=16).contains(&k){give(g,m.id,k-10);return;}
        }
    }
    pub fn connected(&self)->bool{self.joined}
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn team_session(){
        let endpoint:SocketAddr=([127,0,0,1],0).into();
        let mut h=Crew::bind(false,endpoint,endpoint,None).unwrap();
        let mut c=Crew::bind(true,endpoint,h.socket.local_addr().unwrap(),None).unwrap();
        c.preferred=2;
        let mut g=Game::with_seed(73);g.aboard=true;g.wood=8;
        let mut v=Game::new();
        let tick=|h:&mut Crew,c:&mut Crew,g:&mut Game,v:&mut Game,e|{
            for j in 0..5{
                c.client(v,0.06,1.,0.,if j==0{e}else{0});h.host(g,0.06);
                std::thread::sleep(std::time::Duration::from_millis(4));
            }
        };
        tick(&mut h,&mut c,&mut g,&mut v,0);
        assert!(c.connected());assert_eq!(v.wood,0);
        h.command(&mut g,10);h.command(&mut g,9);
        tick(&mut h,&mut c,&mut g,&mut v,0);
        assert_eq!(h.remote,Some(1.));assert_eq!((g.wood,v.wood),(7,1));
        assert_eq!(Game::decode(&g.encode()).unwrap().road.field.packs[&2][0],1);
        tick(&mut h,&mut c,&mut g,&mut v,10);
        assert_eq!((g.wood,v.wood),(8,0));
        g.road.field.packs.get_mut(&2).unwrap()[7]=0;
        h.command(&mut g,8);assert_eq!(g.road.field.packs[&2][7],45);
        let source=h.clients[0].addr;
        h.clients[0].pos[2]=80.;
        h.relay(&g,Some(source),1,&[0;768]);assert!(h.incoming.is_empty());
        h.relay(&g,Some(source),2,&[0;768]);assert_eq!(h.incoming.len(),1);
    }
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