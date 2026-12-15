//! Render description for UE's local vertex factory. Coordinates in the
//! simulation are right/up/forward metres. UE uses forward/right/up cm.
use std::ptr::null_mut;
use super::*;
use render::{DrawVertex,Scene,hud,scenery};

#[derive(Clone,Copy,PartialEq)]
struct Extent{width:u32,height:u32}

#[repr(C)]
struct BitmapHeader {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bits: u16,
    compression: u32,
    image_size: u32,
    resolution: [i32; 2],
    colors: [u32; 2],
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateDIBSection(dc: Handle, header: *const BitmapHeader, usage: u32,
        bits: *mut *mut u8, section: Handle, offset: u32) -> Handle;
    fn GdiFlush() -> i32;
}

// GDI rasterizes the existing Windows text into a top-down bitmap. Unreal composites it on the HUD.
struct HudBitmap {
    dc: Handle,
    bitmap: Handle,
    old: Handle,
    pixels: *mut u8,
    size: Extent,
}

impl HudBitmap {
    fn new(size: Extent) -> Result<Self, String> {
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() { return Err("Не удалось создать контекст интерфейса.".into()); }
            let header = BitmapHeader {
                size: size_of::<BitmapHeader>() as u32, width: size.width as i32, height: -(size.height as i32),
                planes: 1, bits: 32, compression: 0, image_size: 0, resolution: [0; 2], colors: [0; 2],
            };
            let mut pixels = null_mut();
            let bitmap = CreateDIBSection(dc, &header, 0, &mut pixels, null_mut(), 0);
            if bitmap.is_null() || pixels.is_null() {
                if !bitmap.is_null() { DeleteObject(bitmap); }
                DeleteDC(dc);
                return Err("Не удалось выделить буфер интерфейса.".into());
            }
            let old = SelectObject(dc, bitmap);
            if old.is_null() || old as isize == -1 {
                DeleteObject(bitmap);
                DeleteDC(dc);
                return Err("Не удалось выбрать буфер интерфейса.".into());
            }
            Ok(Self { dc, bitmap, old, pixels, size })
        }
    }

    fn rasterize(&mut self, game: &Game, menu: &Ui) -> &[u8] {
        let count = self.size.width as usize * self.size.height as usize * 4;
        unsafe {
            std::ptr::write_bytes(self.pixels, 0, count);
            hud(self.dc, self.size.width as i32, self.size.height as i32, game, menu);
            GdiFlush();
            let pixels=std::slice::from_raw_parts_mut(self.pixels.cast::<u32>(),count/4);
            let width=self.size.width as usize;
            let smooth=|a:f32,b:f32,x:f32| {let t=((x-a)/(b-a)).clamp(0.,1.);t*t*(3.-2.*t)};
            for (j,row) in pixels.chunks_exact_mut(width).enumerate(){
                let floor=0.60*smooth(0.68,1.,j as f32/self.size.height as f32);
                for (i,p) in row.iter_mut().enumerate(){
                    let rgb=*p & 0x00ff_ffff;
                    if rgb==0 {*p=0;continue;}
                    let alpha=match rgb{
                        0x09121c => ((0.99-0.98*smooth(0.08,0.69,i as f32/self.size.width as f32)).max(floor)*255.) as u32,
                        0x070e15=>158,0x101922=>240,_=>255,
                    };
                    *p=rgb|(alpha<<24);
                }
            }
            std::slice::from_raw_parts(self.pixels,count)
        }
    }
}

impl Drop for HudBitmap {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}


#[derive(Default)]
pub(super) struct Prepared {
    hud:Option<HudBitmap>,
    raw:Vec<DrawVertex>,
    positions:Vec<[f32;3]>,
    tangent_basis:Vec<[i8;8]>,
    colors:Vec<[u8;4]>,
    attributes:Vec<[f32;2]>,
    water:Vec<DrawVertex>,
    glass:Vec<DrawVertex>,
    fog:Vec<DrawVertex>,
}

#[repr(C)]
pub struct Frame {
    pub positions:*const [f32;3],
    pub tangents:*const [i8;8],
    pub colors:*const [u8;4],
    pub uv:*const [f32;2],
    pub hud:*const u8,
    pub ends:[u32;4],
    pub eye:[f32;4],       // forward/right/up cm, horizontal fov
    pub look:[f32;4],      // pitch, yaw, speed, fuel
    pub train:[f32;4],     // across, forward, yaw in radians, grime
    pub weather:[f32;4],   // night, rain, snow, dust
    pub clock:[f32;4],     // elapsed, day time, fog, lightning
    pub world:[f32;4],     // biome offset, view distance, wetness, texture offset
    pub tunnel:[f32;4],
    pub lake:[f32;4],
    pub light:[f32;4],     // spotlight x,z, active, flash
    pub station:[f32;4],
    pub houses:[[f32;4];3],
    pub grading:[f32;4],
    pub story:[f32;4],     // distance, nightmare, signal, health
    pub flags:u32,
    pub page:i32,
    pub wagons:u32,
    pub panel:u32,
}

fn transform([x,y,z]:[f32;3])->[f32;3]{[z*100.,x*100.,y*100.]}

fn basis([a,b,c]:[f32;3])->[i8;8]{
    let l=(a*a+b*b+c*c).sqrt();
    if l<0.00000001{return [127,0,0,0,0,0,127,127];}
    let (x,y,z)=(c/l,a/l,b/l);
    let inv=127./(x*x+y*y).sqrt().max(0.0001);
    let (u,v)=if z.abs()>0.99999{(127,0)}else{((-y*inv)as i8,(x*inv)as i8)};
    [u,v,0,0,(x*127.)as i8,(y*127.)as i8,(z*127.)as i8,127]
}

fn camera(scene:&mut Scene,game:&Game,menu:&Ui){
        if let Some(time) = menu.village_scene && let Some((x, z)) = game.signal_village() {
            let t = (time / crate::story::ARRIVAL_LENGTH).clamp(0.0, 1.0);
            let dx = -30.0 + t * 13.0;
            let dz = -21.0 + t * 32.0;
            let height = 14.0 - t * 5.0;
            let (sy, cy) = (-dx).atan2(-dz).sin_cos();
            let (sp, cp) = (2.0_f32 - height).atan2(dx.hypot(dz)).sin_cos();
            scene.eye = [x + dx, height, z + dz];
            scene.angles = [sy, cy, sp, cp];
        } else if matches!(menu.page, Page::Title | Page::Intro) {
            let intro = menu.page == Page::Intro;
            let phase = (menu.intro_elapsed / crate::ui::INTRO_LENGTH).clamp(0.0, 1.0);
            let bearing: f32 = if intro { 0.84 + phase * 2.26 } else { 1.04+(menu.title_time*0.095).sin()*0.13 };
            let radius = if intro { 14.0 + phase * 4.0 } else { 16.0-(menu.title_time*0.13).sin()*0.65 };
            let (side, forward) = bearing.sin_cos();
            let x = game.train_x();
            let yaw = (-side).atan2(-forward) - if intro { 0.0 } else { 0.35 };
            let height = if intro { 3.2 + phase * 3.8 } else { 3.65 };
            let pitch = (2.1_f32 - height).atan2(radius);
            let (sin, cos) = yaw.sin_cos();
            let (pitch_sin, pitch_cos) = pitch.sin_cos();
            scene.eye = [x + side * radius, height, game.train + forward * radius];
            scene.angles = [sin, cos, pitch_sin, pitch_cos];
            if intro {
                let t=menu.intro_elapsed;
                if (35.0..51.0).contains(&t) || (125.0..132.0).contains(&t) {
                    let pull=if t<51. {(t-35.)*0.024}else{(t-125.)*0.08};
                    scene.eye=[x+0.31,2.95,game.train-1.82-pull];
                    scene.angles=[0.,1.,0.035,0.9993873];
                } else if (82.0..100.0).contains(&t) {
                    scene.eye=[x,0.76,game.train+6.+(t-82.)*0.21];
                    scene.angles=[0.,-1.,0.18,0.9836666];
                } else if (100.0..125.0).contains(&t) {
                    scene.eye=[x+1.08,3.22,game.train-2.37];
                    let yaw=-0.42+(t-100.)*0.02;
                    scene.angles=[yaw.sin(),yaw.cos(),-0.09,0.9959418];
                }
            }
        }
        if game.road.dream>0. && menu.page==Page::Playing && let Some((x,z))=game.signal_village(){
            let t=game.road.dream;
            scene.eye=[x-0.9*t,1.3,z+0.04*(15.*t).sin()];
            scene.angles=[1.,0.,0.,1.];
        }

}

// Build a flat base with actual openings for the gorge and the bunker ramp.
// The terrain mesh supplies the sloped walls and elevated ground.
fn ground(s:&mut Scene,game:&Game){
    let [x,_,z]=s.eye;
    let bridge=game.bridge(z);
    let bunker=(1440+4560*(game.origin()+z.floor() as i64-1440+2280).div_euclid(4560)-game.origin()) as f32;
    let mut xs=vec![x-800.,x+800.];
    let mut zs=vec![z-800.,z+800.];
    if (bridge-z).abs()<850. {
        xs.extend([-86.,86.]); zs.extend([bridge-48.,bridge+48.]);
    }
    if (bunker-z).abs()<810. {
        xs.extend([16.,32.,48.]); zs.extend([bunker-8.,bunker-4.,bunker+4.,bunker+8.]);
    }
    xs.sort_by(f32::total_cmp);zs.sort_by(f32::total_cmp);
    for a in xs.windows(2){
        for b in zs.windows(2){
            let mx=(a[0]+a[1])*0.5;
            let mz=(b[0]+b[1])*0.5;
            if (mx.abs()<86. && (mz-bridge).abs()<48.) ||
                (mx>16. && mx<48. && (mz-bunker).abs()<if mx<32.{4.}else{8.}){continue;}
            for (i,j) in [(0,0),(0,1),(1,1),(0,0),(1,1),(1,0)]{
                let mut v=DrawVertex::new([a[i],-0.002,b[j]],[0.,1.,0.],[205,151,96]);
                v.color[3]=-0.75;
                s.vertices.push(v);
            }
        }
    }
}

impl Prepared {
    #[inline]
    fn push(&mut self,tri:&[DrawVertex]){
        let basis=basis(tri[0].normal);
        for v in tri{
            let [r,g,b,kind]=v.color;
            self.positions.push(transform(v.position));
            self.tangent_basis.push(basis);
            self.colors.push([(b*255.+0.5)as u8,(g*255.+0.5)as u8,(r*255.+0.5)as u8,255]);
            self.attributes.push([kind,0.]);
        }
    }

    fn sort_geometry(&mut self,scene:Scene)->[u32;4]{
        self.positions.clear();self.tangent_basis.clear();self.colors.clear();self.attributes.clear();
        let mut ranges=[0;4];
        for tri in scene.vertices.chunks_exact(3){
            let kind=tri[0].color[3];
            if kind==3. { self.water.extend_from_slice(tri); }
            else if kind>=5. && kind!=7. { self.fog.extend_from_slice(tri); }
            else { self.push(tri); }
        }
        self.raw=scene.vertices;
        ranges[0]=self.positions.len() as u32;
        for pane in scene.panes {self.glass.extend(pane);}
        let mut water=std::mem::take(&mut self.water);
        let mut glass=std::mem::take(&mut self.glass);
        let mut fog=std::mem::take(&mut self.fog);
        for (i,batch) in [&mut water,&mut glass,&mut fog].into_iter().enumerate(){
            for tri in batch.chunks_exact(3){self.push(tri);}
            batch.clear();
            ranges[i+1]=self.positions.len() as u32;
        }
        self.water=water; self.glass=glass;self.fog=fog;
        ranges
    }

    pub(super) fn build(&mut self,game:&Game,menu:&Ui,input:&Input,cursor:bool)->Result<Frame,String>{
        let size=Extent{width:input.width as u32,height:input.height as u32};
        let settings=menu.settings;
        let v=settings.video;
        if self.hud.as_ref().is_none_or(|h|h.size!=size) { self.hud=Some(HudBitmap::new(size)?); }
        let hud=self.hud.as_mut().unwrap().rasterize(game,menu).as_ptr();
        let mut scene=Scene::new(game,size.width,size.height,std::mem::take(&mut self.raw));
        camera(&mut scene,game,menu);
        scene.vertices.clear();
        let inspect=game.road.panel==1;
        if inspect {render::inspect(&mut scene,game);}
        else {ground(&mut scene,game);scenery(&mut scene,game,settings.draw_distance());}
        if menu.page==Page::Playing && game.road.panel==0 && menu.village_scene.is_none(){
            scene.focal*=settings.focal_scale();
        }
        let [sn,cs,sp,cp]=scene.angles;
        let [x,y,z]=scene.eye;
        let [a,b,c]=transform(scene.eye);
        let fov=2.*(size.width as f32*0.5/scene.focal).atan().to_degrees();
        let tunnel=game.tunnel_near(z, settings.draw_distance()).map_or([0.;4],|t|
            [t.start,t.end(),route::Tunnel::HALF_WIDTH, (t.contains(x,z) && y<7.) as u8 as f32]);
        let lake=route::Lake::near(game.origin(),z,settings.draw_distance()).map_or([0.;4],|l|
            [route::Lake::X,l.z,route::Lake::WIDTH,route::Lake::LENGTH]);
        let station=game.stations_near(z,115.).find(|&s|game.station_open(s)).map_or([0.;4],|s|[s.x-3.5,s.z,1.,0.]);
        let mut nearby:Vec<_>=game.houses_near(z,65.).filter(|h|h.kind()==game::SiteKind::House).collect();
        nearby.sort_by(|l,r|(l.z-z).abs().total_cmp(&(r.z-z).abs()));
        let mut houses=[[0.;4];3];
        for (light,h) in houses.iter_mut().zip(nearby){*light=[h.x,h.z,1.,0.];}
        let (sx,sz,lit)=game.spotlight().map_or((0.,0.,0.),|(x,z)|(x,z,1.));
        let mirrors=v.mirrors && game.aboard && game.cab && menu.page==Page::Playing &&
            game.road.panel==0 && game.road.dream<=0. && menu.village_scene.is_none() && size.width>=800;
        let flags=[cursor,settings.shadows,settings.effects,mirrors,v.reflections,v.rays,v.puddles,
            v.particles,v.drops,v.vignette,v.grain,game.lit(),game.road.lamp,game.blood(),game.aboard,
            game.cab,game.sheltered(),inspect,game.powered.contains(&game.site(z).0),game.reverse,
            game.dead(),menu.village_scene.is_some(),game.road.field.driving,game.resting]
            .into_iter().enumerate().fold(0u32,|mask,(i,b)|mask|((b as u32)<<i));
        let snow=game.biome(z)==4;
        let rain=if snow{0.}else{game.rain()};
        let age=(game.storm_clock-31.).rem_euclid(12.);
        let flash=if v.lightning && (30.9..=45.).contains(&game.storm_clock){
            rain*((-age*13.).exp()+0.4*(-(age-0.28).abs()*32.).exp())
        }else{0.};
        let mist=if v.mist{((12.-game.day_clock.min(160.-game.day_clock))/9.).clamp(0.,1.)}else{0.};
        let wet=if v.puddles&&!snow&&game.storm_clock>24.{
            rain.max(if game.storm_clock>48.{((90.-game.storm_clock)/37.).clamp(0.,1.)}else{0.})
        }else{0.};
        let ends=self.sort_geometry(scene);
        Ok(Frame{
            positions:self.positions.as_ptr(),tangents:self.tangent_basis.as_ptr(),colors:self.colors.as_ptr(),
            uv:self.attributes.as_ptr(),hud,ends,
            eye:[a,b,c,fov],look:[sp.atan2(cp).to_degrees(),sn.atan2(cs).to_degrees(),game.speed,game.fuel],
            train:[game.train_x(),game.train,game.track_yaw(game.train),game.grit],
            weather:[game.darkness(),rain,if snow{0.39+0.61*game.rain()}else{0.},game.storm()],
            clock:[game.motion_time,game.day_clock,mist,flash],
            world:[game.origin().rem_euclid(2280)as f32,settings.draw_distance(),wet,game.origin().rem_euclid(65536)as f32],
            tunnel,lake,light:[sx,sz,lit,game.shot_flash*11.1],station,houses,
            grading:[v.brightness as f32/10.,v.contrast as f32/10.,v.saturation as f32/10.,0.],
            story:[game.distance()as f32,game.road.dream,game.signal_stage as f32,game.health],
            flags,page:match menu.page{
                Page::Title=>0,Page::Intro=>1,Page::Playing=>2,Page::Pause=>3,Page::Settings=>4,
                Page::Craft=>5,Page::Furnish(_)=>6,Page::Cargo=>7,Page::SaveAs=>8,_=>9,
            },wagons:game.wagons.len()as u32,panel:game.road.panel as u32
        })
    }
}
