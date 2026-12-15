use crate::{game::Game, route::{Lake, Route, Tunnel}};

pub const STEP: f32 = 4.0;

fn smooth(x: f32) -> f32 {
    let a = x.clamp(0.,1.);
    a*a*(3.-2.*a)
}

pub fn roll(seed: u64, x: i32, z: i64) -> f32 {
    let mut v = seed ^ (x as u64).wrapping_mul(0x9e3779b97f4a7c15)
        ^ (z as u64).wrapping_mul(0xd1b54a32d192ed03);
    v = (v ^ (v>>30)).wrapping_mul(0xbf58476d1ce4e5b9);
    v = (v ^ (v>>27)).wrapping_mul(0x94d049bb133111eb);
    ((v ^ (v>>31)) >> 40) as f32 / 16777216.
}

// Integer lattice coordinates survive origin shifts even on very long journeys.
fn noise(seed: u64, x: i32, z: i64, size: i32) -> f32 {
    let (a,b) = (x.div_euclid(size),z.div_euclid(size as i64));
    let u = smooth(x.rem_euclid(size) as f32/size as f32);
    let v = smooth(z.rem_euclid(size as i64) as f32/size as f32);
    let line = |j| roll(seed,a,j)*(1.-u)+roll(seed,a+1,j)*u;
    line(b)*(1.-v)+line(b+1)*v
}

pub struct Row {
    pub z: f32,
    pub index: i64,
    pub rock: f32,
    pub scrub: f32,
    seed: u64,
    clear: [f32;2],
    gorge_end: f32, pit:f32,
}

impl Row {
    pub fn new(game: &Game, j: i32) -> Self {
        let z = j as f32 * STEP;
        let index = game.origin()/4 + j as i64;
        let seed = game.loot_seed;
        let rock = smooth((noise(seed ^ 172,7,index,80)-0.32)*3.2);
        let scrub = noise(seed ^ 911,3,index,47);
        let mut clear = [23.0_f32;2];
        for at in [z-8.,z,z+8.] {
            let fork = game.fork_at(at);
            if fork.enabled(game.dense_forks_through) {
                for (i,route) in [Route::Water,Route::Story].into_iter().enumerate() {
                    clear[i] = clear[i].max(fork.track_x(at,route).abs()+23.);
                }
            }
        }
        if Lake::near(game.origin(),z,23.).is_some() { clear[0]=clear[0].max(41.); }
        if let Some((x,v)) = game.signal_village() && (z-v).abs()<32. {
            let i = usize::from(x>0.);
            clear[i]=clear[i].max(x.abs()+30.);
        }
        let gorge_end = (z-game.bridge(z)).abs()-48.;
        let (_,kind,center)=game.site(z);
        if (index-2230+2280).rem_euclid(4560).abs_diff(2280)<28 {clear[1]=52.;}
        if (center-z).abs()<44. {clear[1]=80.;}
        if kind==0 && (center-z).abs()<74.{clear[1]=122.;}
        let pit=if kind==2 {(center-z).abs()}else{100.};
        Self { z,index,rock,scrub,seed,clear,gorge_end,pit }
    }

    pub fn vertex(&self, i: i32) -> [f32;3] {
        let x = i as f32 * STEP;
        if (self.pit<=4. && x>=16. && x<=48.) || (self.pit<=8. && x>=32. && x<=48.) {return [x,-((x-16.)*0.25).min(4.),self.z];}
        let d = x.abs()-self.clear[usize::from(x>0.)];
        // Keep a full mesh cell flat around the cut, including diagonal triangles.
        let rim = smooth((self.gorge_end.max(x.abs()-86.)-STEP)/32.);
        if rim==0. || d<=0. { return [x,0.,self.z]; }
        let (s,z) = (self.seed,self.index);
        let hills = noise(s,i,z,11);
        let detail = noise(s^31,i,z,4);
        let crest = 1.-(2.*noise(s^53,i+z.div_euclid(4).rem_euclid(65536) as i32,z,8)-1.).abs();
        let sand = 1.1 + hills*7. + crest*crest*5. + detail;
        let mesa = smooth((hills+detail*0.17-0.44)*4.7);
        let stone = 1.+detail*3.+mesa*(16.+hills*9.);
        let zone=(z.rem_euclid(570) as f32)*4.;
        let snow=smooth((zone-1730.)/120.)*smooth((2280.-zone)/88.);
        let canyon=smooth((zone-850.)/110.)*smooth((1420.-zone)/110.);
        let bog=smooth((zone-1310.)/100.)*smooth((1870.-zone)/100.);
        let far = smooth((d-21.)/65.)*noise(s^122,i,z,19)*29.;
        let ridge=(sand+(stone-sand)*self.rock+far)*(1.-bog*0.86);
        let rise=snow*(hills*36.+far*1.25)+canyon*(9.+mesa*24.);
        [x,rim*smooth(d/24.)*(ridge+rise),self.z]
    }
}

// Local floodplain coordinates, shared by the shoreline and walking collision.
pub fn flood_radius(t:f32)->f32{
    1.+0.056*(5.*t).sin()+0.034*(9.*t).cos()+0.018*(17.*t).sin()
}
pub fn flood_depth(x:f32,dz:f32)->f32{
    let (a,b)=((x-45.)/25.,dz/27.);
    0.62*smooth((1.-a.hypot(b)/flood_radius(b.atan2(a)))*4.)
}
pub fn height(game: &Game,x: f32,z: f32) -> f32 {
    let mountain = if x.abs() >= Tunnel::HALF_WIDTH*1.14 {
        Tunnel::near(game.origin(),z,0.).map_or(0.,|t|t.mountain_height(x,z))
    } else {0.};
    if x.abs()<16. {return mountain;}
    if (16.0..75.).contains(&x){
        let (_,i,c)=game.site(z);
        if i==3 && (c-z).abs()<31. {return -flood_depth(x,z-c);}
    }
    let (u,v)=(x/STEP,z/STEP);
    let (i,j)=(u.floor() as i32,v.floor() as i32);
    let (a,b)=(Row::new(game,j),Row::new(game,j+1));
    let (s,t)=(u-i as f32,v-j as f32);
    let (p,q)=(a.vertex(i+1)[1],b.vertex(i)[1]);
    let h = if s+t<=1. {a.vertex(i)[1]*(1.-s-t)+p*s+q*t}
        else {b.vertex(i+1)[1]*(s+t-1.)+p*(1.-t)+q*(1.-s)};
    if mountain>0. {mountain.max(h)}else{h}
}
