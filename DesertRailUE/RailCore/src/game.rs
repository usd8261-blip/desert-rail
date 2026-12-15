use std::{collections::{HashMap, HashSet}, f32::consts::TAU};

use crate::route::{FORK_LENGTH, Fork, Furniture, FurniturePose, Lake, Route, Station, Tunnel, Wagon};

#[path = "save.rs"]
pub mod save;
#[path = "journey.rs"]
mod journey;
#[path="expedition.rs"] mod expedition;
#[path="consist.rs"]
mod consist;

const SPACING: i64 = 190;
const FIRST_HOUSE: i64 = 150;
const REBASE: i64 = SPACING * 16;
const FUEL_PER_CAN: f32 = 27.0;
const COOLING_RANGE: f32 = 600.0;
const FUEL_PATCH_RANGE: f32 = 800.0;
pub const PUMP_PRICE: u32 = 3;
pub const DECK: f32 = 1.11;
pub const STEPS: [(f32, f32, f32); 3] = [
    (-5.9, -5.42, 0.28),
    (-5.42, -4.94, 0.56),
    (-4.94, -4.46, 0.84),
];
pub const WAGON_LENGTH: f32 = 7.0;
pub const TRAIN_WIDTH_SCALE: f32 = 1.28;
pub const SHELTER_ENTRY: f32 = 0.83;
pub const WALK_HALF:f32=0.86;
pub struct Gangway {
    pub x:f32, pub z:f32, pub yaw:f32, pub length:f32,
}
impl Gangway {
    fn local(&self,x:f32,z:f32)->(f32,f32) {
        let (s,c)=self.yaw.sin_cos();
        let (dx,dz)=(x-self.x,z-self.z);
        (dx*c-dz*s,dx*s+dz*c)
    }
}

const FIRST_WAGON: f32 = 11.6;
const WAGON_SPACING: f32 = 8.15;
pub const BENCH_X: f32 = -0.75;
pub const BENCH_Z: f32 = -2.05;
pub const DAY_LENGTH: f32 = 160.0;
pub const NIGHT_START: f32 = 94.0;
const NIGHT_END: f32 = 148.0;

pub struct Zombie {
    pub x: f32,
    pub z: f32,
    pub y: f32,
    pub yaw: f32,
    pub stride: f32,
    attack: f32,
}

impl Zombie {
    fn new(x: f32, z: f32, y: f32) -> Self {
        Self { x, z, y, yaw: 0.0, stride: 0.0, attack: 0.25 }
    }
}

#[derive(Clone, Copy)]
pub struct Horse {
    pub id: i64,
    pub x: f32,
    pub z: f32,
}

#[derive(Clone, Copy)]
pub enum Action {
    VoiceRecording,
    Dismount,
    Mount(Horse),
    Loot(House),
    Salvage(House),
    ClearTunnel(Tunnel),
    FillAtLake,
    CoolEngine,
    PatchFuelLine,
    Trade,
    Drive,
    Craft,
    WagonService(Wagon),
    Generator(Station),
    StationCache(Station),
    PlaceFurniture(u32),
    FindFurniture(House, Furniture),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum WorkSite { Wreck(i64), Tunnel(i64) }

#[derive(Clone, Copy)]
pub struct House {
    pub id: i64,
    pub x: f32,
    pub z: f32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SiteKind { House, WaterTower, Wreck }

impl SiteKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::House => "Дом",
            Self::WaterTower => "Водонапорная башня",
            Self::Wreck => "Разбитый вагон",
        }
    }
}

impl House {
    pub fn in_signal_village(self) -> bool { self.id < 0 }

    pub fn kind(self) -> SiteKind {
        match self.id % 8 {
            1 | 5 => SiteKind::WaterTower,
            3 | 7 => SiteKind::Wreck,
            _ => SiteKind::House,
        }
    }

    pub fn supplies(self) -> (f32, f32) {
        match self.kind() {
            SiteKind::House => (self.x, self.z),
            SiteKind::WaterTower => (self.x - self.x.signum() * 1.4, self.z),
            SiteKind::Wreck => (self.x - self.x.signum() * 2.2, self.z + 1.3),
        }
    }
    pub fn furniture(self) -> [(f32, f32, f32, f32); 4] {
        let side = self.x.signum();
        // Center x and z, then the half-extents of the table, chair, shelves, and wardrobe.
        [(self.x + side * 1.58, self.z + 1.68, 0.69, 0.48),
         (self.x + side * 1.52, self.z + 2.51, 0.29, 0.28),
         (self.x + side * 2.60, self.z - 1.35, 0.31, 1.02),
         (self.x - side * 1.73, self.z - 2.42, 0.58, 0.49)]
    }

    pub fn pump(self) -> Option<(f32, f32)> {
        (!self.in_signal_village() && self.id % 4 == 2)
            .then_some((self.x - self.x.signum() * 5.7, self.z + 3.2))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Loot {
    cans: u32,
    wood: u32,
    metal: u32,
    food: u32,
    water: u32,
}

fn mix_seed(mut value: u64) -> u64 {
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d049bb133111eb);
    value ^ (value >> 31)
}

pub const SECRET_FM:&str="107.7 FM · Что это было?!";
include!("field.rs");
include!("road.rs");
#[path="crew.rs"] pub mod crew;
#[cfg(test)] #[path="road_tests.rs"] mod road_tests;
pub struct Game {
    pub road:Road,
    pub driver_line: Option<crate::audio::DriverLine>,
    pub(crate) signal_site: i64,
    pub(crate) signal_stage: u8,
    pub village_arrival: bool,
    pub school_seen: bool,
    pub school_caption: f32,
    pub recording_started: bool,
    pub(crate) loot_seed: u64,
    pub storm_clock: f32,
    pub day_clock: f32,
    pub day: u32,
    pub zombies: Vec<Zombie>,
    zombie_serial: u64,
    spawn_timer: f32,
    pub ammo: u32,
    shot_cooldown: f32,
    pub shot_flash: f32,
    pub hit_flash: f32,
    pub hurt_flash: f32,
    pub salvage_progress: f32,
    salvage_site: Option<WorkSite>,
    origin: i64,
    pub train: f32,
    pub speed: f32,
    pub fuel: f32,
    pub cans: u32,
    pub wood: u32,
    pub metal: u32,
    pub food: u32,
    pub water: u32,
    pub hunger: f32,
    pub thirst: f32,
    pub health: f32,
    pub wagons: Vec<Wagon>,
    pub parked: Vec<Wagon>,
    pub yard: Option<usize>,
    pub doors: HashMap<u32,f32>,
    pub closed: HashMap<u32,bool>,
    pub reverse:bool,pub sidings:Vec<f64>,pub powered:HashSet<i64>,pub searched:HashSet<i64>,
    pub grit:f32, pub wheel_distance:f32, pub flock:Option<(f32,f32)>,
    pub recipe: Wagon,
    pub condition: f32,
    pub resting: bool,
    pub cooling_remaining: f32,
    pub fuel_patch_remaining: f32,
    pub reserve_water: u32,
    pub cargo_wood: u32,
    pub cargo_metal: u32,
    pub furniture_stock: (u32, u32),
    furniture_on_wagons: HashMap<u32, u8>,
    furniture_poses: HashMap<(u32, u8), FurniturePose>,
    extra_furniture: HashMap<u8, u32>,
    pub furniture_edit: Option<(u32, Furniture, FurniturePose)>,
    furniture_taken: HashMap<i64, u8>,
    pub battery: f32, pub lights: bool, pub generator: bool,
    pub paint: u8, pub trim: u8, pub channel: u8,
    pub crops: HashMap<u32,f32>, pub cab: bool, pub throttle: f32, pub pressure: f32,
    pub prints: Vec<(f32,f32,f32,f32)>, pub broadcast: f32, radio_roll:u64, secret_wait:f32, pub motion_time: f32,
    pub spotlight_on: bool,
    route_choices: HashMap<i64, Route>,
    pub(crate) dense_forks_through: i64,
    pub(crate) cleared_tunnels: HashSet<i64>,
    open_stations: HashSet<i64>,
    looted_stations: HashSet<i64>,
    pub radio: String,
    pub radio_time: f32,
    last_radio_fork: Option<i64>,
    storm_warning_given: bool,
    pub mounted: Option<i64>,
    pub horse_stride: f32,
    hoof_phase: f32,
    parked_horses: HashMap<i64, (f32, f64)>,
    pub y: f32,
    vertical_speed: f32,
    grounded: bool,
    pub x: f32,
    pub z: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub aboard: bool,
    looted: HashSet<i64>,
    pub notice: String,
    pub notice_time: f32,
}

impl Game {
    pub fn new() -> Self {
        let elapsed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        Self::with_seed(elapsed.map_or(0, |time| time.as_nanos() as u64))
    }

    pub(crate) fn with_seed(loot_seed: u64) -> Self {
        Self {
            road:Road::new(),signal_site: 404, signal_stage: 0, village_arrival: false, recording_started: false, school_seen:false, school_caption:0.,
            driver_line: None,
            loot_seed,
            storm_clock: 0.0, day_clock: 24.0, day: 1, zombies: Vec::new(),
            zombie_serial: 0, spawn_timer: 0.0, ammo: 8, shot_cooldown: 0.0,
            shot_flash: 0.0, hit_flash: 0.0, hurt_flash: 0.0, salvage_progress: 0.0, salvage_site: None,
            origin: 0, train: 0.0, speed: 0.0, fuel: 55.0, cans: 0,
            wood: 0, metal: 0, food: 1, water: 1, hunger: 100.0, thirst: 100.0,
            health: 100.0, wagons: Vec::new(), parked:Vec::new(), yard:None, doors:HashMap::new(), closed:HashMap::new(),
            reverse:false,sidings:vec![],powered:HashSet::new(),searched:HashSet::new(),grit:0.,wheel_distance:0.,flock:None, recipe: Wagon::Flatbed, condition: 100.0,
            cooling_remaining: 0.0, fuel_patch_remaining: 0.0,
            resting: false,
            reserve_water: 0, cargo_wood: 0, cargo_metal: 0,
            battery: 85., lights: true, generator: true, paint: 0, trim: 0, channel: 0,
            crops: HashMap::new(), cab: false, throttle: 0., pressure: 0.,
            prints: Vec::new(), broadcast: 0., radio_roll:0,secret_wait:0., motion_time: 0.,
            furniture_stock: (0, 0), furniture_on_wagons: HashMap::new(), furniture_taken: HashMap::new(), spotlight_on: false, route_choices: HashMap::new(), dense_forks_through: -1, open_stations: HashSet::new(), cleared_tunnels: HashSet::new(),
            furniture_poses: HashMap::new(), extra_furniture: HashMap::new(), furniture_edit: None,
            looted_stations: HashSet::new(), radio: String::new(), radio_time: 0.0, last_radio_fork: None,
            storm_warning_given: false, mounted: None, horse_stride: 0.0, hoof_phase: 0.0, parked_horses: HashMap::new(),
            y: 0.0, vertical_speed: 0.0, grounded: true,
            x: 0.0, z: 0.0, yaw: -0.24, pitch: -0.16, aboard: true,
            looted: HashSet::new(), notice: String::new(), notice_time: 0.0,
        }
    }

    pub fn origin(&self) -> i64 { self.origin }

    pub fn signal_village(&self) -> Option<(f32, f32)> {
        if self.signal_site == 0 { return None; }
        let z = (self.signal_site - self.origin) as f32;
        let fork = self.fork_at(z);
        let rail = if fork.story { fork.track_x(z, Route::Story) } else { self.track_x(z) };
        Some((rail + 24.0, z))
    }

    pub fn village_clue(&self)->Option<(&'static str,&'static str)> {
        if self.signal_stage<2 || self.aboard || self.mounted.is_some() || self.dead(){return None;}
        let (vx,vz)=self.signal_village()?;
        let (x,z)=(self.x-vx,self.z-vz);
        if x.abs()>19. || z.abs()>10. {return None;}
        crate::story::CLUES.iter().filter_map(|&((a,b),name,line)|{
            let d=(x-a).hypot(z-b);
            let in_class=crate::story::inside_school(x,z) && z>2.;
            if d>2.42 || (a>6.)!=in_class || (a<6. && x>5.85) {return None;}
            Some((d,name,line))
        }).min_by(|a,b|a.0.total_cmp(&b.0)).map(|(_,n,l)|(n,l))
    }

    pub fn sees_school_window(&self)->bool {
        if self.school_seen || self.signal_stage<2 || self.aboard || self.dead() || self.mounted.is_some() {return false;}
        let Some((vx,vz))=self.signal_village() else {return false;};
        let (x,z)=(self.x-vx,self.z-vz);
        // From the square or inside the kitchen, never through the classroom partition.
        if x>6. && (!crate::story::inside_school(x,z) || z>=1.8) {return false;}
        let (dx,dy,dz)=(6.-x,1.31-self.eye_height(),-z);
        let dist=dx.hypot(dz).hypot(dy);
        let (s,c)=self.yaw.sin_cos();
        let facing=(dx*s+dz*c)*self.pitch.cos()+dy*self.pitch.sin();
        dist<6.8 && facing>0.92*dist && (1..16).all(|i| {
            let t=i as f32/16.;
            let px=x+dx*t;
            (px-6.).abs()<0.24 || !crate::story::school_wall(px,z+dz*t)
        })
    }

    fn mark_story_fork(&self, mut fork: Fork) -> Fork {
        fork.story = self.signal_site > 0 && (self.signal_site - self.origin) as f32 == fork.start + 179.0;
        fork
    }

    pub(crate) fn fork_at(&self, z: f32) -> Fork { self.mark_story_fork(Fork::from_position(self.origin, z)) }

    fn update_signal_story(&mut self) {
        if self.signal_site == 0 || (self.signal_stage < 2 && (self.signal_site - 404).rem_euclid(760) != 0) {
            let floor = self.origin + self.train.ceil() as i64;
            self.signal_site = 404 + ((floor - 225).max(0) + 2279) / 2280 * 2280;
            self.signal_stage = 0;
        }
        let Some((x, z)) = self.signal_village() else { return; };
        let remaining = z - self.train;
        if self.aboard && self.signal_stage == 0 && remaining <= 304.0 {
            self.signal_stage = 1;
            self.route_choices.insert(self.fork_at(z).id,Route::Story);
            self.receive(crate::story::SIGNAL);
            self.radio_time = crate::audio::SIGNAL_SECONDS + 0.25;
        }
        let arrived = if self.aboard { (-18.0..=5.0).contains(&remaining)
            && self.chosen_route(self.fork_at(z)) == Route::Story }
            else { (self.x - x).hypot(self.z - z) < 18.0 };
        if self.signal_stage == 1 && arrived {
            self.signal_stage = 2;
            self.speed = 0.0;
            self.village_arrival = true;
            for (dx, dz) in [(-8.0, -7.0), (4.0, 8.0), (4.0, -6.0)] {
                self.zombies.push(Zombie::new(x + dx, z + dz, self.surface(x + dx, z + dz)));
            }
        }
    }

    pub fn distance(&self) -> u64 {
        (self.origin as f64 + f64::from(self.train)).max(0.0) as u64
    }

    pub fn forks_near(&self, z: f32, radius: f32) -> impl Iterator<Item = Fork> + '_ {
        let first = Fork::from_position(self.origin, z - radius).id;
        let last = Fork::from_position(self.origin, z + radius).id;
        (first..=last).map(|id| self.mark_story_fork(Fork::new(self.origin, id)))
            .filter(move |fork| fork.enabled(self.dense_forks_through) && fork.start <= z + radius && fork.start + FORK_LENGTH >= z - radius)
    }

    pub fn approach(&self) -> Option<(Fork, f32)> {
        self.forks_near(self.train, 115.0).find_map(|fork| {
            let distance = fork.start - self.train;
            (!fork.story && distance >= 0.0).then_some((fork, distance))
        })
    }

    pub fn chosen_route(&self, fork: Fork) -> Route {
        if fork.story {return Route::Story;}
        self.route_choices.get(&fork.id).copied().unwrap_or(Route::Water)
    }

    pub fn select_route(&mut self, route: Route) {
        if self.aboard && !self.dead() && let Some((fork, _)) = self.approach() {
            if !matches!(route,Route::Depot|Route::Water) {return;}
            self.route_choices.insert(fork.id, route);
            self.message(format!("Стрелка переведена. Впереди — {}.", route.label()));
        }
    }

    pub fn track_x(&self, z: f32) -> f32 {
        let fork = self.fork_at(z);
        if fork.enabled(self.dense_forks_through) { fork.track_x(z, self.chosen_route(fork)) } else { 0.0 }
    }

    pub fn track_yaw(&self, z: f32) -> f32 {
        (self.track_x(z + 0.5) - self.track_x(z - 0.5)).atan()
    }

    pub fn train_x(&self) -> f32 { self.track_x(self.train) }

    fn carriage_local(&self, x: f32, z: f32, center: f32) -> (f32, f32) {
        let (sin, cos) = self.track_yaw(center).sin_cos();
        let dx = x - self.track_x(center);
        let dz = z - center;
        ((dx * cos - dz * sin) / TRAIN_WIDTH_SCALE, dx * sin + dz * cos)
    }

    pub fn stations_near(&self, z: f32, radius: f32) -> impl Iterator<Item = Station> + '_ {
        self.forks_near(z, radius).filter(|fork| !fork.story).map(Fork::station).filter(move |station| (station.z - z).abs() <= radius)
    }

    pub fn station_open(&self, station: Station) -> bool { self.open_stations.contains(&station.id) }

    pub fn station_has_cache(&self, station: Station) -> bool { !self.looted_stations.contains(&station.id) }

    pub fn can_craft(&self, wagon: Wagon) -> bool {
        let (wood, metal) = wagon.recipe();
        self.wood >= wood && self.metal >= metal
    }

    pub fn craft(&mut self, wagon: Wagon) -> bool {
        if self.clearance()<WAGON_SPACING {self.message("Сначала отъедь от стоящего вагона.");return false;}
        if !matches!(self.action(), Some(Action::Craft)) || !self.can_craft(wagon) { return false; }
        let (wood, metal) = wagon.recipe();
        self.wood -= wood;
        self.metal -= metal;
        self.recipe = wagon;
        self.wagons.push(wagon);
        if wagon == Wagon::Water { self.reserve_water += 2; }
        if wagon == Wagon::Spotlight { self.spotlight_on = true; }
        self.message(format!("Вагон «{}» прицеплен.", wagon.label()));
        true
    }

    pub fn house_furniture(&self, house: House, slot: usize) -> bool {
        let hash = mix_seed(self.loot_seed ^ (house.id as u64).wrapping_mul(0x9e3779b97f4a7c15));
        let village_slot = house.in_signal_village().then_some((-house.id / 8) % 3);
        let item = match slot {
            0 | 1 if hash % 11 == 0 || village_slot == Some(1) => Furniture::Table,
            2 => return (hash >> 12) % 8 == 0,
            3 if (hash >> 24) % 14 == 0 || village_slot == Some(2) => Furniture::Cupboard,
            _ => return false,
        };
        self.furniture_taken.get(&house.id).copied().unwrap_or(0) & (1 << item.code()) == 0
    }

    pub fn furniture_count(&self, furniture: Furniture) -> u32 {
        match furniture { Furniture::Table => self.furniture_stock.0, Furniture::Cupboard => self.furniture_stock.1,
            _ => self.extra_furniture.get(&furniture.code()).copied().unwrap_or(0) }
    }

    fn furniture_count_mut(&mut self, furniture: Furniture) -> &mut u32 {
        match furniture { Furniture::Table => &mut self.furniture_stock.0, Furniture::Cupboard => &mut self.furniture_stock.1,
            _ => self.extra_furniture.entry(furniture.code()).or_default() }
    }

    pub fn has_wagon_furniture(&self, index: u32, furniture: Furniture) -> bool {
        self.furniture_on_wagons.get(&index).copied().unwrap_or(0) & (1 << furniture.code()) != 0
    }

    pub fn furniture_pose(&self, index: u32, furniture: Furniture) -> FurniturePose {
        self.furniture_poses.get(&(index, furniture.code())).copied().unwrap_or_else(|| furniture.default_pose())
    }

    pub fn begin_furniture_edit(&mut self, index: u32, furniture: Furniture) -> bool {
        if !matches!(self.action(), Some(Action::PlaceFurniture(at)) if at == index)
            || !self.has_wagon_furniture(index, furniture) { return false; }
        let pose = self.furniture_pose(index, furniture);
        self.furniture_edit = Some((index, furniture, pose));
        self.notice_time = 0.0;
        let center = self.train - FIRST_WAGON - index as f32 * WAGON_SPACING;
        self.yaw = self.track_yaw(center) + (pose.center[0] * TRAIN_WIDTH_SCALE).atan2(pose.center[2]);
        self.pitch = (DECK - 2.85).atan2((pose.center[0] * TRAIN_WIDTH_SCALE).hypot(pose.center[2]));
        true
    }

    pub fn edit_camera(&self) -> Option<[f32; 3]> {
        self.furniture_edit.map(|(index, _, _)| {
            let z = self.train - FIRST_WAGON - index as f32 * WAGON_SPACING;
            [self.track_x(z), 2.85, z]
        })
    }

    pub fn aim_furniture(&mut self, rotate: bool) -> bool {
        let Some((index, furniture, mut pose)) = self.furniture_edit else { return false; };
        if self.pitch >= -0.12 { return false; }
        let center = self.train - FIRST_WAGON - index as f32 * WAGON_SPACING;
        let (sin, cos) = (self.yaw - self.track_yaw(center)).sin_cos();
        let reach = (DECK - 2.85) / self.pitch.tan();
        let quarter = std::f32::consts::FRAC_PI_2;
        pose.rotation = [0.0, ((pose.rotation[1] / quarter).round() + f32::from(u8::from(rotate)))
            .rem_euclid(4.0) * quarter, 0.0];
        let [x, y, z] = pose.extent(furniture);
        let snap = |position: f32| (position * 10.0).round() / 10.0;
        pose.center[0] = snap(reach * sin / TRAIN_WIDTH_SCALE).clamp(x - 1.18, 1.18 - x);
        pose.center[1] = DECK + y;
        pose.center[2] = snap(reach * cos).clamp(z - 2.70, 2.70 - z);
        self.furniture_edit = Some((index, furniture, pose));
        true
    }

    pub fn finish_furniture_edit(&mut self) {
        if let Some((index, furniture, pose)) = self.furniture_edit {
            let center = self.train - FIRST_WAGON - index as f32 * WAGON_SPACING;
            let (x, z) = self.carriage_local(self.x, self.z, center);
            let [w, h, d] = pose.extent(furniture);
            if (x - pose.center[0]).abs() < w + 0.2 && (z - pose.center[2]).abs() < d + 0.2 {
                self.message("Мебель пересекает твоё место. Сдвинь её и нажми E.");
                return;
            }
            let [x, y, z] = pose.center;
            if self.wagons[index as usize] == Wagon::Shelter
                && ((x + w > 0.78 && z.abs() < SHELTER_ENTRY + d)
                    || ((x - 0.75).abs() < 0.34 + w && (z + 1.66).abs() < 0.87 + d && y - h < DECK + 0.50))
            {
                self.message("Освободи вход и место у койки.");
                return;
            }
            if self.furniture_overlaps(index, furniture, pose) {
                self.message("Предметы пересекаются. Освободи место.");
                return;
            }
            self.furniture_poses.insert((index, furniture.code()), pose);
            self.furniture_edit = None;
            self.message("Расстановка сохранена.");
        }
    }

    fn furniture_overlaps(&self, index: u32, furniture: Furniture, pose: FurniturePose) -> bool {
        let half = pose.extent(furniture);
        Furniture::ALL.into_iter().any(|other| other != furniture && self.has_wagon_furniture(index, other) && {
            let other_pose = self.furniture_pose(index, other);
            let other_half = other_pose.extent(other);
            (0..3).all(|axis| (pose.center[axis] - other_pose.center[axis]).abs() + 0.025 < half[axis] + other_half[axis])
        })
    }

    pub fn can_craft_furniture(&self, furniture: Furniture) -> bool {
        let (wood, metal) = furniture.recipe();
        self.wood >= wood && self.metal >= metal
    }

    pub fn craft_furniture(&mut self, furniture: Furniture) -> bool {
        if !matches!(self.action(), Some(Action::Craft)) || !self.can_craft_furniture(furniture) { return false; }
        let (wood, metal) = furniture.recipe();
        self.wood -= wood;
        self.metal -= metal;
        *self.furniture_count_mut(furniture) += 1;
        true
    }

    pub fn place_furniture(&mut self, index: u32, furniture: Furniture) -> bool {
        if !matches!(self.action(), Some(Action::PlaceFurniture(at)) if at == index)
            || self.has_wagon_furniture(index, furniture) || self.furniture_count(furniture) == 0
        { return false; }
        if self.furniture_overlaps(index, furniture, furniture.default_pose()) {
            self.message("Освободи место для нового предмета.");
            return false;
        }
        *self.furniture_count_mut(furniture) -= 1;
        *self.furniture_on_wagons.entry(index).or_default() |= 1 << furniture.code();
        true
    }

    pub fn cargo_capacity(&self) -> u32 {
        (self.wagons.iter().filter(|&&wagon| wagon == Wagon::Cargo).count() as u32).saturating_mul(40)
    }

    pub fn move_cargo(&mut self, store: bool) {
        if !matches!(self.action(), Some(Action::WagonService(Wagon::Cargo))) { return; }
        let capacity = self.cargo_capacity();
        if store {
            let wood = self.wood.min(capacity.saturating_sub(self.cargo_wood));
            let metal = self.metal.min(capacity.saturating_sub(self.cargo_metal));
            self.wood -= wood;
            self.metal -= metal;
            self.cargo_wood += wood;
            self.cargo_metal += metal;
        } else {
            self.wood = self.wood.saturating_add(std::mem::take(&mut self.cargo_wood));
            self.metal = self.metal.saturating_add(std::mem::take(&mut self.cargo_metal));
        }
    }

    pub fn spotlight(&self) -> Option<(f32, f32)> {
        let index = self.wagons.iter().enumerate().position(|(i,&wagon)| wagon == Wagon::Spotlight || self.road.field.mods.get(&(i as u32)).is_some_and(|m|m&2!=0))?;
        let z = self.train - FIRST_WAGON - index as f32 * WAGON_SPACING;
        (self.spotlight_on && self.battery>0.).then_some((self.track_x(z), z))
    }

    pub fn tunnel_near(&self, z: f32, radius: f32) -> Option<Tunnel> {
        Tunnel::near(self.origin, z, radius)
    }

    pub fn tunnel_blocked(&self, tunnel: Tunnel) -> bool {
        mix_seed(self.loot_seed ^ (tunnel.id as u64).wrapping_mul(0x9e3779b97f4a7c15)) % 10 == 7
            && !self.cleared_tunnels.contains(&tunnel.id)
    }

    pub fn tunnel_stop_distance(&self) -> Option<f32> {
        let tunnel = self.tunnel_near(self.train, 0.0)?;
        let distance = tunnel.blockage() - 5.65 - self.train;
        (distance >= 0.0 && self.tunnel_blocked(tunnel)).then_some(distance)
    }

    pub fn tunnel_warning_interval(&self) -> Option<f32> {
        let distance = self.tunnel_stop_distance()?;
        (self.aboard && self.spotlight().is_none() && distance > 0.0 && distance < 30.0)
            .then_some(0.31 + distance * 0.034)
    }

    fn receive(&mut self, text: impl Into<String>) {
        if self.radio_time > 0.0 && self.radio == crate::story::SIGNAL { return; }
        self.radio = text.into();
        self.radio_time = 8.0;
    }

    pub fn village_distance(&self)->Option<f32>{
        let d=(self.signal_site-self.origin) as f32-self.train;
        (self.signal_stage==1 && (0.0..=900.).contains(&d)).then_some(d)
    }

    pub fn listen(&mut self) {
        if self.dead() { return; }
        let upcoming_station = self.stations_near(self.train + 73.0, 76.0).next();
        if !self.aboard && !self.near_train() {
            self.message("Для связи подойди к кабине локомотива.");
        } else if self.storm() > 0.05 {
            self.receive("Буря на линии. Кабина и дома укроют от ветра.");
        } else if self.storm_eta() < 23.0 {
            self.receive(format!("Песчаная буря через {:.0} с. Проверь запасы воды.", self.storm_eta().ceil()));
        } else if let Some(d)=self.village_distance() {
            self.receive(format!("Северная через {d:.0} м. Поезд остановится сам."));
        } else if let Some((_, distance)) = self.approach() {
            self.receive(format!("Стрелка через {:.0} м. Слева вода, справа склад.", distance));
        } else if let Some(station) = upcoming_station {
            self.receive(format!("Восточный склад через {:.0} м. Нужна канистра.", (station.z - self.train).max(0.0)));
        } else if let Some(site) = self.next_house() {
            self.receive(format!("{} через {:.0} м. Припасы ещё на месте.", site.kind().label(), (site.z - self.train).max(0.0)));
        } else {
            self.receive("Связь есть. Новых сообщений с линии нет.");
        }
    }

    fn update_radio(&mut self, dt: f32) {
        self.radio_time -= dt;
        if !self.aboard { return; }
        let eta = self.storm_eta();
        if eta < 14.0 && !self.storm_warning_given {
            self.storm_warning_given = true;
            self.listen();
        } else if eta > 28.0 {
            self.storm_warning_given = false;
        }
        if let Some((fork, _)) = self.approach() && self.last_radio_fork != Some(fork.id) {
            self.last_radio_fork = Some(fork.id);
            self.receive("Впереди развилка. A — к воде, D — к складу.");
        }
    }

    fn house(&self, id: i64) -> House {
        // Vary positions within each segment without leaving an unrefuelable gap.
        let mut hash = (id as u64).wrapping_add(0x9e3779b97f4a7c15);
        hash = (hash ^ (hash >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        let jitter = if id == 0 { 0 } else { (hash % 29) as i64 - 14 };
        let z = (FIRST_HOUSE + id * SPACING + jitter - self.origin) as f32;
        let fork = self.fork_at(z);
        let branch = fork.enabled(self.dense_forks_through) && (fork.start..fork.start + FORK_LENGTH).contains(&z);
        let route = if branch && fork.story {Route::Story} else if branch && id % 2 == 0 { self.chosen_route(fork) }
            else if id % 2 == 0 { Route::Depot } else { Route::Water };
        let side = if route == Route::Water { -1.0 } else { 1.0 };
        let rail = if branch { fork.track_x(z, route) } else { 0.0 };
        House { id, x: rail + side * 14.0, z }
    }

    pub fn houses_near(&self, center: f32, radius: f32) -> impl Iterator<Item = House> + '_ {
        let base = |z: f32| (self.origin + z.floor() as i64 - FIRST_HOUSE).div_euclid(SPACING);
        let first = (base(center - radius) - 1).max(0);
        let last = base(center + radius) + 1;
        let village = self.signal_village();
        (first..=last).map(|id| self.house(id))
            .filter(move |house| !village.is_some_and(|(x,z)| (house.x-x-11.).abs()<9. && (house.z-z-2.).abs()<10.))
            .filter(move |house| !village.is_some_and(|(x, z)| crate::story::BUILDINGS.iter().any(|&(dx, dz)| {
                (house.x - x - dx).abs() < 8.0 && (house.z - z - dz).abs() < 8.0
            })))
            .chain(village.into_iter().flat_map(|(x, z)| crate::story::BUILDINGS.into_iter().enumerate()
                .map(move |(i, (dx, dz))| House { id: -(i as i64 + 1) * 8, x: x + dx, z: z + dz })))
            .filter(move |house| (house.z - center).abs() <= radius)
    }

    pub fn has_loot(&self, house: House) -> bool {
        !self.looted.contains(&house.id)
    }

    fn loot(&self, house: House) -> Loot {
        let base = self.loot_seed.wrapping_add((house.id as u64).wrapping_mul(0x9e3779b97f4a7c15));
        let roll = |slot: u64, count: u64| (mix_seed(base.wrapping_add(slot)) % count) as u32;
        // Two cans cover the longest gap between guaranteed fuel stops.
        let supply_stop = house.id % 2 == 0;
        match house.kind() {
            SiteKind::WaterTower => return Loot { cans: 0, wood: 0, metal: 0, food: 0, water: 2 + roll(4, 2) },
            SiteKind::Wreck => return Loot {
                cans: roll(0, 2), wood: 2 + roll(1, 3), metal: 4 + roll(2, 4), food: 0, water: roll(4, 2),
            },
            SiteKind::House => {}
        }
        Loot {
            cans: if supply_stop { 2 + roll(0, 2) } else { roll(0, 2) },
            wood: 1 + roll(1, 4),
            metal: 1 + roll(2, 5),
            food: u32::from(supply_stop) + roll(3, 2),
            water: u32::from(supply_stop) + roll(4, 2),
        }
    }

    pub fn next_house(&self) -> Option<House> {
        self.houses_near(self.train + 112.0, 125.0).find(|&house| self.has_loot(house))
    }

    pub fn look(&mut self, dx: f32, dy: f32) {
        self.yaw = (self.yaw + dx * 0.0028).rem_euclid(TAU);
        let down = if self.furniture_edit.is_some() { -1.56 } else { -1.25 };
        self.pitch = (self.pitch - dy * 0.0028).clamp(down, if self.aboard { 0.13 } else { 1.25 });
    }

    pub(crate) fn message(&mut self, message: impl Into<String>) {
        self.notice = message.into();
        self.notice_time = 3.0;
    }

    pub fn is_night(&self) -> bool {
        (NIGHT_START..NIGHT_END).contains(&self.day_clock)
    }

    pub fn darkness(&self) -> f32 {
        ((self.day_clock - 78.0) / 18.0).min((159.0 - self.day_clock) / 14.0).clamp(0.0, 1.0)
    }

    pub fn eye_height(&self) -> f32 {
        self.y + if self.mounted.is_some() { 2.72 } else { 1.65 }
    }

    pub fn fire(&mut self) {
        if self.dead() || self.aboard || self.shot_cooldown > 0.0 { return; }
        self.shot_cooldown = 0.36;
        if self.ammo == 0 {
            self.message("Нет патронов. Поищи боеприпасы в доме.");
            return;
        }
        self.ammo -= 1;
        self.shot_flash = 0.09;
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        let [dx, dy, dz] = [sy * cp, sp, cy * cp];
        let eye = self.eye_height();

        let target = self.zombies.iter().enumerate().filter_map(|(i, zombie)| {
            let [x, y, z] = [zombie.x - self.x, zombie.y + 1.1 - eye, zombie.z - self.z];
            let t = x * dx + y * dy + z * dz;
            let horizontal = (x - dx * t).hypot(z - dz * t);
            let vertical = (y - dy * t).abs();
            ((0.1..=58.0).contains(&t) && horizontal < 0.47 && vertical < 0.90).then_some((i, t))
        }).min_by(|a, b| a.1.total_cmp(&b.1));

        if let Some((index, distance)) = target {
            let blocked = (1..(distance * 6.0) as i32).any(|step| {
                let t = step as f32 / 6.0;
                let x = self.x + dx * t;
                let y = eye + dy * t;
                let z = self.z + dz * t;
                y <= self.surface(x, z) || (y < 3.0 && self.wall(x, z) && !self.window(x, y, z))
            });
            if !blocked {
                self.zombies.swap_remove(index);
                self.hit_flash = 0.18;
            }
        }
    }

    fn zombie_train_body(&self, x: f32, z: f32, padding: f32) -> Option<(f32, f32, f32)> {
        std::iter::once((self.train + 0.1, 1.53, 5.0))
            .chain(self.wagon_centers(z, 6.0).map(|(center, _, _)| (center, 1.47, WAGON_LENGTH * 0.5)))
            .find(|&(center, half_width, half_length)| {
                let (x, z) = self.carriage_local(x, z, center);
                x.abs() < half_width + padding / TRAIN_WIDTH_SCALE && z.abs() < half_length + padding
            })
    }

    fn update_zombies(&mut self, dt: f32) {
        let night = self.is_night();
        let player_z = if self.aboard { self.train } else { self.z };
        let near_village = self.signal_stage >= 2
            && self.signal_village().is_some_and(|(_, z)| (player_z - z).abs() < 68.0);
        if self.in_haven() { self.zombies.retain(|m| (m.x-30.).hypot(m.z-self.road.haven)>35.);return; }
        if !night && !near_village {
            self.zombies.clear();
            self.spawn_timer = 0.0;
            return;
        }

        let target_z = if self.aboard { self.train } else { self.z };
        let target_x = if self.aboard { self.train_x() } else { self.x };
        let protected = self.aboard || (self.y<3.32 && self.y >= DECK - 0.06
            && (self.in_cabin(1.13) || self.wagon_centers(self.z, 3.2).any(|(center, wagon, _)| {
                let (x, z) = self.carriage_local(self.x, self.z, center);
                matches!(wagon, Wagon::Shelter | Wagon::Cargo) && x.abs() < 1.19 && z.abs() < 2.85
            })));
        let spawn_ahead = if self.aboard { self.speed * 0.8 } else { 0.0 };
        let mut zombies = std::mem::take(&mut self.zombies);
        zombies.retain(|zombie| (zombie.x - target_x).hypot(zombie.z - target_z) < 70.0);
        self.spawn_timer -= dt;
        if night && self.spawn_timer <= 0.0 && zombies.len() < if self.blood(){56}else{7} {
            let roll = mix_seed(self.loot_seed.wrapping_add(self.zombie_serial));
            let side = if self.zombie_serial % 2 == 0 { 1.0 } else { -1.0 };
            self.zombie_serial = self.zombie_serial.wrapping_add(1);
            let x = (target_x + side * (8.0 + (roll % 9) as f32)).clamp(-147.0, 147.0);
            let z = if self.blood(){target_z+((roll>>8)%80) as f32-50.}else{target_z + 9.0 + ((roll >> 8) % 18) as f32 + spawn_ahead};
            if !self.wall(x, z) && self.zombie_train_body(x, z, 0.24).is_none() && self.surface(x, z) < 1.3 {
                zombies.push(Zombie::new(x, z, self.surface(x, z)));
            }
            self.spawn_timer = if self.blood(){0.21}else if zombies.is_empty() { 1.0 } else { 3.6 };
        }

        for zombie in &mut zombies {
            if self.climber(zombie,dt){continue;}
            if let Some((center, half_width, half_length)) = self.zombie_train_body(zombie.x, zombie.z, 0.24) {
                let (x, z) = self.carriage_local(zombie.x, zombie.z, center);
                let width = half_width + 0.33 / TRAIN_WIDTH_SCALE;
                let length = half_length + 0.33;
                let (sin, cos) = self.track_yaw(center).sin_cos();
                let mut sides = [(width.copysign(x), z), (-width.copysign(x), z),
                    (x, length.copysign(z)), (x, -length.copysign(z))];
                sides.sort_by(|a, b| ((a.0 - x) * TRAIN_WIDTH_SCALE).hypot(a.1 - z)
                    .total_cmp(&(((b.0 - x) * TRAIN_WIDTH_SCALE).hypot(b.1 - z))));
                for (x, z) in sides {
                    let world_x = self.track_x(center) + x * TRAIN_WIDTH_SCALE * cos + z * sin;
                    let world_z = center - x * TRAIN_WIDTH_SCALE * sin + z * cos;
                    if !self.wall(world_x, world_z) && self.zombie_train_body(world_x, world_z, 0.24).is_none() {
                        (zombie.x, zombie.z) = (world_x, world_z);
                        zombie.y = self.surface(world_x, world_z);
                        break;
                    }
                }
            }
            let nearest=self.road.peers.iter().enumerate().filter(|(i,p)|{
                self.road.net==1 && self.road.field.ids.get(*i).and_then(|id|self.road.field.packs.get(id)).is_some_and(|v|v[7]>0)
                    && (p[0]-self.train_x()).hypot(p[2]-self.train)>2. && (p[1]-zombie.y).abs()<1.55
            }).map(|(_,p)|((p[0]-zombie.x).hypot(p[2]-zombie.z),p)).min_by(|a,b|a.0.total_cmp(&b.0));
            let lure=(zombie.x-self.train_x()).hypot(zombie.z-self.train)<if self.road.field.noise>0.{66.}else{self.speed*1.6};
            let (target_x,target_z,protected)=if lure{(self.train_x(),self.train,true)}else{(target_x,target_z,protected)};
            let guest_target=nearest.filter(|(d,_)|!lure && *d<(target_x-zombie.x).hypot(target_z-zombie.z));
            let (target_x,target_z)=guest_target.map_or((target_x,target_z),|(_,p)|(p[0],p[2]));
            let x = target_x - zombie.x;
            let z = target_z - zombie.z;
            let distance = x.hypot(z);
            zombie.attack -= dt;
            if zombie.attack <= 0.0 && guest_target.is_none() {
                if protected && distance < 5.5 && self.zombie_train_body(zombie.x, zombie.z, 0.75).is_some() {
                    self.condition = (self.condition - 2.0).max(0.0);
                    self.driver_line.get_or_insert(crate::audio::DriverLine::TrainHit);
                    zombie.attack = 1.15;
                } else if !protected && distance < 1.25 && (self.y - zombie.y).abs() < 1.55
                    && (1..=4).all(|step| {
                        let t = step as f32 / 5.0;
                        let (x, z) = (zombie.x + x * t, zombie.z + z * t);
                        !self.wall(x, z) && self.zombie_train_body(x, z, 0.0).is_none()
                    })
                {
                    self.health = (self.health - 12.0).max(0.0);
                    self.hurt_flash = 0.24;
                    self.driver_line = Some(crate::audio::DriverLine::Hit);
                    zombie.attack = 1.15;
                }
            }
            if distance <= 0.8 { continue; }
            let heading = x.atan2(z);
            let stride = (2.5 * dt).min(distance);
            for offset in [0.0, 0.65, -0.65, 1.24, -1.24, 1.65, -1.65] {
                let yaw = heading + offset;
                let next_x = zombie.x + yaw.sin() * stride;
                let next_z = zombie.z + yaw.cos() * stride;
                let floor = self.surface(next_x, next_z);
                if floor <= zombie.y + 0.30 && !self.wall(next_x, next_z)
                    && self.zombie_train_body(next_x, next_z, 0.24).is_none() {
                    zombie.x = next_x;
                    zombie.z = next_z;
                    zombie.y = floor;
                    zombie.yaw = yaw;
                    zombie.stride = (zombie.stride + stride * 3.8).rem_euclid(TAU);
                    break;
                }
            }
        }
        self.zombies = zombies;
    }

    pub fn storm_eta(&self) -> f32 {
        let start = 64.0 + (self.loot_seed % 29) as f32;
        (start - self.storm_clock).rem_euclid(112.0)
    }

    pub fn storm(&self) -> f32 {
        let elapsed = (112.0 - self.storm_eta()) % 112.0;
        (elapsed / 3.0).min((24.0 - elapsed) / 4.0).clamp(0.0, 1.0)
    }

    fn inside_shelter(&self) -> bool {
        self.y<3.32 && self.y >= DECK - 0.06 && self.wagon_centers(self.z, 4.0).any(|(center, wagon, _)| {
            let (x, z) = self.carriage_local(self.x, self.z, center);
            wagon == Wagon::Shelter && x.abs() < 1.19 && z.abs() < 2.85
        })
    }

    pub fn can_bunk(&self) -> bool {
        !self.aboard && self.mounted.is_none() && !self.dead() && self.y < 3.2 && self.inside_shelter()
    }

    pub fn toggle_rest(&mut self) {
        if self.resting {
            self.resting = false;
            self.message("Ты прервал отдых.");
        } else if self.can_bunk() {
            if !self.is_night() {
                self.message("Здесь можно переждать ночь после заката.");
            } else {
                self.resting = true;
                if mix_seed(self.loot_seed^self.day as u64)%3==0 {self.road.dream=5.;self.road.thud=true;}
                self.message("Отдых до рассвета. X — встать.");
            }
        }
    }

    pub fn sheltered(&self) -> bool {
        self.aboard || self.tower_at(self.x,self.z).is_some()
            || self.tunnel_near(self.z, 0.0).is_some_and(|tunnel| tunnel.contains(self.x, self.z))
            || (self.y >= DECK - 0.05 && self.in_cabin(1.12))
            || self.inside_shelter()
            || self.signal_village().is_some_and(|(x,z)|crate::story::inside_school(self.x-x,self.z-z))
            || self.stations_near(self.z, 5.5).any(|station| station.contains(self.x, self.z))
            || self.houses_near(self.z, 3.0).any(|site| {
                site.kind() == SiteKind::House && self.y < 2.0 && (self.x - site.x).abs() < 2.85
            })
    }

    pub fn work(&mut self, dt: f32, held: bool) {
        let action = if held { self.action() } else { None };
        let site = match action {
            Some(Action::Salvage(house)) => Some(WorkSite::Wreck(house.id)),
            Some(Action::ClearTunnel(tunnel)) => Some(WorkSite::Tunnel(tunnel.id)),
            _ => None,
        };
        if self.salvage_site != site || site.is_none() {
            self.salvage_progress = 0.0;
            self.salvage_site = site;
        }
        if site.is_none() { return; }
        self.salvage_progress += dt / 2.4;
        if self.salvage_progress >= 1.0 {
            match action {
                Some(Action::Salvage(house)) => self.collect(house),
                Some(Action::ClearTunnel(tunnel)) => {
                    self.cleared_tunnels.insert(tunnel.id);
                    self.message("Завал разобран. Путь свободен.");
                }
                _ => {}
            }
            self.salvage_progress = 0.0;
            self.salvage_site = None;
        }
    }

    pub fn dead(&self) -> bool { self.health <= 0.0 }

    pub fn eat(&mut self, drink: bool) {
        if self.dead() { return; }
        let (supply, meter, recovery) = if drink {
            (&mut self.water, &mut self.thirst, 52.0)
        } else {
            (&mut self.food, &mut self.hunger, 42.0)
        };
        if *supply == 0 {
            self.message(if drink { "Фляги закончились." } else { "Припасы закончились." });
        } else if *meter < 99.0 {
            *supply -= 1;
            *meter = (*meter + recovery).min(100.0);
            self.message(if drink { "Ты выпил воду." } else { "Ты съел порцию припасов." });
        }
    }

    pub fn jump(&mut self) {
        if !self.dead() && !self.aboard && self.mounted.is_none() && self.grounded {
            self.vertical_speed = 5.3;
            self.grounded = false;
        }
    }

    pub fn engine_fault(&self) -> Option<&'static str> {
        (self.condition <= 65.0 && self.cooling_remaining <= 0.0).then_some("Перегрев")
    }

    pub fn fuel_leak(&self) -> bool { self.condition <= 30.0 && self.fuel_patch_remaining <= 0.0 }

    pub fn update(&mut self, dt: f32, forward: f32, strafe: f32) {
        if self.dead() { return; }
        let had_leak = self.fuel_leak();
        let was_overheated = self.engine_fault().is_some();
        self.notice_time -= dt;
        self.shot_cooldown -= dt;
        self.shot_flash = (self.shot_flash - dt).max(0.0);
        self.hit_flash = (self.hit_flash - dt).max(0.0);
        self.hurt_flash = (self.hurt_flash - dt).max(0.0);
        self.day_clock += dt;
        if self.day_clock >= DAY_LENGTH {
            self.day_clock = self.day_clock.rem_euclid(DAY_LENGTH);
            self.day += 1;
        }
        self.storm_clock = (self.storm_clock + dt).rem_euclid(112.0);
        let exposure = if self.sheltered() { 0.0 } else { self.storm() };
        self.hunger = (self.hunger - 0.14 * dt).max(0.0);
        self.thirst = (self.thirst - (0.23 + exposure * 0.38) * dt).max(0.0);
        let depleted = u8::from(self.hunger == 0.0) + u8::from(self.thirst == 0.0);
        if depleted > 0 {
            self.health = (self.health - 7.0 * f32::from(depleted) * dt).max(0.0);
        } else {
            let recovery = if self.resting { 4.5 } else { 1.5 };
            self.health = (self.health + recovery * dt).min(100.0);
        }
        if self.aboard {
            if forward > 0.0 && self.fuel > 0.0 {
                let fork = self.fork_at(self.train);
                let depot_track = fork.enabled(self.dense_forks_through) && self.chosen_route(fork) == Route::Depot
                    && (fork.start..fork.start + FORK_LENGTH).contains(&self.train);
                let limit: f32 = if depot_track { 17.0 } else { 24.0 + self.road.field.motor as f32*2. };
                let limit = if self.reverse {6.} else {limit-self.storm()*5.-self.rain()*3.};
                let limit = limit.min(9.0 + self.condition * 0.30);
                let limit = if self.engine_fault().is_some() { limit.min(15.0) } else { limit };
                self.speed = self.speed + (limit - self.speed).clamp(-8.0 * dt, (14.0+self.road.field.motor as f32*2.) * dt);
            } else {
                let deceleration = if forward < 0.0 { 38.0-6.*self.rain() } else { 6.0 };
                self.speed = (self.speed - deceleration * dt).max(0.0);
            }
            let mut distance = self.speed * dt;
            if self.reverse {
                let room=self.clearance().min((self.origin as f64+self.train as f64) as f32).max(0.);
                if distance>=room && self.speed>0. {distance=room;self.speed=0.;self.message(if self.clearance()<1. {"Сцепка рядом. B — прицепить вагон"}else{"Начало пути"});}
            } else if let Some(remaining) = self.tunnel_stop_distance().filter(|&remaining| remaining <= distance) {
                distance = remaining;
                if remaining > 0.0 {
                    let damage = (self.speed - 9.0).max(0.0) * 1.4;
                    if damage > 0.0 { self.driver_line = Some(crate::audio::DriverLine::Crash); }
                    self.condition = (self.condition - damage).max(0.0);
                    self.message(if damage > 0.0 { "Удар о завал! Локомотив повреждён." } else { "Поезд остановился перед завалом." });
                }
                self.speed = 0.0;
            }
            let fuel_per_metre = if self.fuel_leak() { 0.173 } else { 0.115 };
            self.fuel = (self.fuel - distance * fuel_per_metre).max(0.0);
            self.condition = (self.condition - distance * 0.006).max(0.0);
            self.cooling_remaining = (self.cooling_remaining - distance).max(0.0);
            self.fuel_patch_remaining = (self.fuel_patch_remaining - distance).max(0.0);
            if self.reverse {distance= -distance;}
            self.train += distance;
            self.wheel_distance=(self.wheel_distance+distance).rem_euclid(TAU*14.4);
        } else {
            self.walk(dt, forward, strafe);
        }
        self.update_zombies(dt);
        if self.resting && (self.hurt_flash > 0.0 || !self.is_night() || !self.can_bunk()) {
            self.resting = false;
            self.message(if self.hurt_flash > 0.0 { "Нападение прервало отдых!" } else { "Отдых завершён." });
        }
        if self.fuel_leak() && !had_leak {
            self.message("Течь топлива. Остановись и подойди сбоку к передней части локомотива.");
        } else if self.engine_fault().is_some() && !was_overheated {
            self.message("Локомотив перегрелся. Остановись и подойди сбоку к котлу.");
        }
        self.update_radio(dt);
        self.journey_tick(dt,forward);
        self.update_cars(dt);
        self.road_tick(dt);
        self.update_signal_story();

        // Keep local coordinates precise even after a long trip.
        let anchor = if self.aboard { self.train } else { self.z };
        if anchor.abs() >= REBASE as f32 {
            let shift = if anchor.is_sign_positive() { REBASE } else { -REBASE };
            self.origin += shift;
            self.road.haven-=shift as f32;self.road.start[2]-=shift as f32;
            for v in &mut self.road.shards {v[2]-=shift as f32;}
            if let Some((z,_))=&mut self.flock {*z-=shift as f32;}
            for p in &mut self.prints {p.1-=shift as f32;}
            self.train -= shift as f32;
            self.z -= shift as f32;
            for zombie in &mut self.zombies { zombie.z -= shift as f32; }
        }
    }

    pub fn wagon_centers(&self, center: f32, radius: f32) -> impl Iterator<Item = (f32, Wagon, u32)> + '_ {
        let start = ((self.train - FIRST_WAGON - center - radius) / WAGON_SPACING).ceil().max(0.0) as usize;
        let end = ((self.train - FIRST_WAGON - center + radius) / WAGON_SPACING).floor() as i64;
        (start..self.wagons.len().min((end + 1).max(0) as usize))
            .map(|index| (self.train - FIRST_WAGON - index as f32 * WAGON_SPACING, self.wagons[index], index as u32))
    }

    // Join the actual deck ends, including the lateral offset on curved branches.
    pub fn gangway(&self, rear:f32, index:u32)->Gangway {
        let front=if index==0 {self.train} else {rear+WAGON_SPACING};
        let end=|center:f32,d:f32| {
            let (s,c)=self.track_yaw(center).sin_cos();
            (self.track_x(center)+s*d,center+c*d)
        };
        let (ax,az)=end(rear,WAGON_LENGTH*0.5-0.18);
        let (bx,bz)=end(front,if index==0 {-4.28} else {-WAGON_LENGTH*0.5+0.18});
        Gangway {x:(ax+bx)*0.5,z:(az+bz)*0.5,yaw:(bx-ax).atan2(bz-az),length:(bx-ax).hypot(bz-az)}
    }

    fn crossing(&self,x:f32,z:f32)->Option<(f32,f32,u32)> {
        self.wagon_centers(z,8.5).find_map(|(rear,_,index)| {
            if z-rear<2.0 {return None;}
            let span=self.gangway(rear,index);
            let (across,along)=span.local(x,z);
            (along.abs()<=span.length*0.5).then_some((across.abs(),along,index))
        })
    }

    fn in_cabin(&self, width: f32) -> bool {
        let (x, z) = self.carriage_local(self.x, self.z, self.train);
        x.abs() < width && (-3.15..-0.8).contains(&z)
    }

    fn surface(&self, x: f32, z: f32) -> f32 {
        let (local_x, offset) = self.carriage_local(x, z, self.train);
        if let Some((across,along,index))=self.crossing(x,z) {
            if across<WALK_HALF {return DECK;}
            if index==0 && along.abs()<0.65 && across<WALK_HALF+1.44 {
                return if across<WALK_HALF+0.48 {0.84} else if across<WALK_HALF+0.96 {0.56} else {0.28};
            }
        }
        if self.wagons.is_empty() && local_x.abs() < 0.7 {
            for (start, end, height) in STEPS {
                if (start..end).contains(&offset) { return height; }
            }
        }
        if local_x.abs() < 1.48 && (-4.46..4.25).contains(&offset) {
            return if offset > -0.6 { 3.1 } else { DECK };
        }
        if self.wagon_centers(z, WAGON_LENGTH * 0.5 + 1.0).any(|(center, _, _)| {
            let (x, z) = self.carriage_local(x, z, center);
            x.abs() < 1.42 && z.abs() < WAGON_LENGTH * 0.5
        }) { return DECK; }
        for (center, kind, _) in self.wagon_centers(z, 4.0) {
            let (x, z) = self.carriage_local(x, z, center);
            let (entry_z, entry_width) = kind.entry();
            if (z - entry_z).abs() < entry_width && (1.42..2.86).contains(&x) {
                return if x < 1.90 { 0.84 } else if x < 2.38 { 0.56 } else { 0.28 };
            }
        }
        crate::terrain::height(self, x, z)
    }

    fn window(&self, x: f32, y: f32, z: f32) -> bool {
        (1.08..2.14).contains(&y) && self.houses_near(z, 3.65).any(|house| {
            let outer_wall = (z - house.z).abs();
            house.kind() == SiteKind::House && (2.85..3.65).contains(&outer_wall)
                && (x - house.x).abs() < 0.82
        })
    }

    fn wall(&self, x: f32, z: f32) -> bool {
        if (x-31.).abs()<7. && ((z-self.road.haven).abs()-12.).abs()<3. {return true;}
        if self.road.door>0.6 && {let (a,b)=self.carriage_local(x,z,self.train);a.abs()<0.65 && (b+3.34).abs()<0.2} {return true;}
        if self.site_wall(x,z) || self.sidings.iter().any(|&p|{
            let c=(p-self.origin as f64) as f32;
            if (c-z).abs()>5. {return false;}
            let (a,b)=self.carriage_local(x,z,c); a.abs()<1.55 && b.abs()<3.54
        }) {return true;}
        if self.coach_wall(x,z) {return true;}
        if self.signal_village().is_some_and(|(vx,vz)|crate::story::school_wall(x-vx,z-vz) || crate::story::outside_wall(x-vx,z-vz)) {return true;}
        if (z-self.bridge(z)).abs()<48. && (5.0..86.).contains(&x.abs()) {return true;}
        if Lake::near(self.origin, z, 14.0).is_some_and(|lake| if self.biome(lake.z)==4 {self.road.field.hole==Some(self.origin+lake.z.round() as i64) && lake.depth(x,z)<0.68}else{lake.depth(x,z)<0.86}) {
            return true;
        }
        if let Some((across,along,index))=self.crossing(x,z)
            && (WALK_HALF-0.12..WALK_HALF+0.06).contains(&across)
            && !(index==0 && along.abs()<0.65) { return true; }
        let (cab_x, cab_z) = self.carriage_local(x, z, self.train);
        let cabin = (-3.46..-0.60).contains(&cab_z) && cab_x.abs() < 1.37
            && (cab_x.abs() > 1.13 || cab_z > -0.83 || (cab_z < -3.19 && cab_x.abs() > 0.54));
        let bench = (cab_x - BENCH_X).abs() < 0.34 && (cab_z - BENCH_Z).abs() < 0.40;
        let equipment = self.wagon_centers(z, 4.5).any(|(center, wagon, index)| {
            let (x, z) = self.carriage_local(x, z, center);
            let furniture = Furniture::ALL.into_iter().any(|item| self.has_wagon_furniture(index, item) && {
                let pose = self.furniture_pose(index, item);
                let [w, _, d] = pose.extent(item);
                (x - pose.center[0]).abs() < w && (z - pose.center[2]).abs() < d
            });
            let door=self.doors.get(&index).copied().unwrap_or(0.);
            let blocked=matches!(wagon,Wagon::Cargo|Wagon::Shelter) && (1.17..1.52).contains(&x)
                && z.abs()<wagon.entry().1 && z.abs()>=wagon.entry().1*(1.-door) && door>0.;
            blocked || furniture || match wagon {
                Wagon::Power => x.abs()>0.68 && x.abs()<1.44 && z.abs()<2.3,
                Wagon::Greenhouse => (0.66..1.34).contains(&x.abs()) && z.abs()<2.45,
                Wagon::Flatbed => false,
                Wagon::Water => x.abs() < 0.96 && z.abs() < 2.38,
                Wagon::Workshop => x.abs() < 0.85 && z.abs() < 0.48,
                Wagon::Spotlight => x.abs() < 0.88 && z.abs() < 0.80,
                Wagon::Shelter => ((0.49..1.43).contains(&x.abs()) && (2.70..2.92).contains(&z.abs()))
                    || ((1.19..1.43).contains(&x.abs()) && z.abs() < 2.83
                        && !(x >= 0.0 && z.abs() < SHELTER_ENTRY))
                    || ((0.41..1.09).contains(&x) && (-2.53..-0.79).contains(&z)),
                Wagon::Cargo => ((0.53..1.14).contains(&x.abs()) && (1.56..2.70).contains(&z.abs()))
                    || ((1.19..1.43).contains(&x.abs()) && z.abs() < 2.83
                        && !(x >= 0.0 && z.abs() < 0.62)),
            }
        });
        cabin || bench || equipment || self.tunnel_near(z, 0.0).is_some_and(|tunnel| {
            (Tunnel::HALF_WIDTH..Tunnel::HALF_WIDTH + 0.65).contains(&x.abs())
                || self.tunnel_blocked(tunnel) && x.abs() < 1.75 * TRAIN_WIDTH_SCALE && (z - tunnel.blockage()).abs() < 1.05
        }) || self.stations_near(z, 5.8).any(|station| station.wall(x, z, self.station_open(station)))
            || self.houses_near(z, 3.65).any(|house| {
            let (dx, dz) = (x - house.x, (z - house.z).abs());
            match house.kind() {
                SiteKind::House => (dx.abs() < 3.65 && (dz > 2.85 || dx.abs() > 2.85)
                    && !(dz < 0.95 && dx * house.x < 0.0 && !self.road.field.boards.contains(&house.id)))
                    || (dx.abs() < 2.95 && dz < 2.95 && house.furniture().into_iter().enumerate()
                        .any(|(slot, (cx, cz, w, d))| self.house_furniture(house, slot)
                            && (x - cx).abs() < w && (z - cz).abs() < d)),
                SiteKind::Wreck => dx.abs() < 1.53 && dz < 3.5,
                SiteKind::WaterTower => dx.abs() < 0.68 && dz < 0.85,
            }
        })
    }

    fn walk(&mut self, dt: f32, forward: f32, strafe: f32) {
        if self.road.lift.is_some(){return;}
        let riding = self.mounted.is_some();
        let strafe=if self.road.field.driving{0.}else{strafe};
        let stride = if self.road.field.driving{20.}else if riding { 15.0 } else { 6.5 };
        let stride = if self.sheltered() { stride } else { stride * (1.0 - self.storm() * 0.25) };
        let scale = stride * dt / forward.hypot(strafe).max(1.0);
        let (sin, cos) = self.yaw.sin_cos();
        let x = (self.x + (forward * sin + strafe * cos) * scale).clamp(-150.0, 150.0);
        let rear_limit = self.train - FIRST_WAGON - self.wagons.len() as f32 * WAGON_SPACING;
        let z = (self.z + (forward * cos - strafe * sin) * scale).max(((-self.origin - 40) as f32).min(rear_limit));
        let step = if self.grounded { if riding { 0.24 } else { 0.31 } } else { 0.0 };
        let can_move = |x, z| (self.y>3.32 && self.roof(x,z).is_some()) || !self.wall(x, z) && self.surface(x, z) <= self.y + step + 0.001;
        let x = if can_move(x, self.z) { x } else { self.x };
        let z = if can_move(x, z) { z } else { self.z };
        if riding {
            let distance = (x - self.x).hypot(z - self.z);
            self.hoof_phase = (self.hoof_phase + distance * 3.3).rem_euclid(TAU);
            self.horse_stride = if distance > 0.001 { self.hoof_phase.sin() * 0.26 } else { 0.0 };
        }
        self.x = x;
        self.z = z;
        let floor = self.indoor_floor(x,z).or_else(||self.roof(x,z).filter(|h| self.y>=h-0.18)).unwrap_or_else(||self.surface(x,z));
        self.vertical_speed -= 16.0 * dt;
        self.y += self.vertical_speed * dt;
        self.grounded = self.y <= floor && self.vertical_speed <= 0.0;
        if self.grounded {
            self.y = floor;
            self.vertical_speed = 0.0;
        }
    }

    fn nearby_loot(&self) -> Option<House> {
        self.houses_near(self.z, 3.2).find(|&site| {
            let (x, z) = site.supplies();
            self.has_loot(site) && (self.x - x).hypot(self.z - z) < 1.8
        })
    }

    pub fn near_ladder(&self) -> bool {
        let (x, z) = self.carriage_local(self.x, self.z, self.train);
        self.mounted.is_none() && x.abs() < 2.5 && (-7.5..-3.5).contains(&z)
    }

    pub fn near_train(&self) -> bool {
        (self.x - self.train_x()).abs() < 5.5 && (self.z - self.train).abs() < 8.0
    }

    pub fn horses_near(&self, center: f32, radius: f32) -> impl Iterator<Item = Horse> + '_ {
        let wild = self.houses_near(center - 6.0, radius).filter(|house| {
            !house.in_signal_village() && house.id % 3 == 0 && !self.parked_horses.contains_key(&house.id) && self.mounted != Some(house.id)
        }).map(|house| Horse { id: house.id, x: house.x * 1.43, z: house.z + 6.0 });
        let parked = self.parked_horses.iter().filter_map(move |(&id, &(x, absolute_z))| {
            let z = (absolute_z - self.origin as f64) as f32;
            ((z - center).abs() <= radius && self.mounted != Some(id)).then_some(Horse { id, x, z })
        });
        wild.chain(parked)
    }

    pub fn action(&self) -> Option<Action> {
        if self.aboard || self.dead() || self.y>3.32 && self.roof(self.x,self.z).is_some() { return None; }
        if self.mounted.is_some() { return Some(Action::Dismount); }
        if self.signal_stage >= 2 && self.signal_village().is_some_and(|(x, z)| {
            (self.x - x).hypot(self.z - (z - 1.0)) < 2.3
        }) { return Some(Action::VoiceRecording); }
        let (engine_x, engine_z) = self.carriage_local(self.x, self.z, self.train);
        if self.fuel_leak() && (1.55..4.0).contains(&engine_x.abs())
            && (1.7..5.8).contains(&engine_z) && self.y < 1.6
        {
            return Some(Action::PatchFuelLine);
        }
        if self.engine_fault().is_some() && (1.55..3.5).contains(&engine_x.abs())
            && (-0.6..5.4).contains(&engine_z) && self.y < 1.6
        {
            return Some(Action::CoolEngine);
        }
        if Lake::near(self.origin, self.z, 15.0).is_some_and(|lake| lake.depth(self.x, self.z) < 1.16) {
            return Some(Action::FillAtLake);
        }
        if let Some(tunnel) = self.tunnel_near(self.z, 0.0).filter(|&tunnel| {
            self.tunnel_blocked(tunnel) && (self.x * 0.65 / TRAIN_WIDTH_SCALE).hypot(self.z - tunnel.blockage()) < 2.15
        }) {
            return Some(Action::ClearTunnel(tunnel));
        }
        if self.y >= DECK - 0.05 && self.in_cabin(1.04) {
            let (x, z) = self.carriage_local(self.x, self.z, self.train);
            if (x - BENCH_X).hypot(z - BENCH_Z) < 0.67 {
                return Some(Action::Craft);
            }
            return Some(Action::Drive);
        }
        for station in self.stations_near(self.z, 5.8) {
            if !self.station_open(station) {
                let (x, z) = station.generator();
                if (self.x - x).hypot(self.z - z) < 1.8 { return Some(Action::Generator(station)); }
            } else if self.station_has_cache(station) && (self.x - station.x).hypot(self.z - station.z) < 1.85 {
                return Some(Action::StationCache(station));
            }
        }
        for (z, wagon, index) in self.wagon_centers(self.z, 1.35) {
            let (x, _) = self.carriage_local(self.x, self.z, z);
            if x.abs() >= 2.82 { continue; }
            if x>1.17 && self.doors.get(&index).copied().unwrap_or(0.)>0.05 {return None;}
            if matches!(wagon, Wagon::Flatbed | Wagon::Shelter) {
                return Some(Action::PlaceFurniture(index));
            }
            return Some(Action::WagonService(wagon));
        }
        if let Some(site) = self.nearby_loot() {
            return Some(if site.kind() == SiteKind::Wreck { Action::Salvage(site) } else { Action::Loot(site) });
        }
        for house in self.houses_near(self.z, 4.0).filter(|site| site.kind() == SiteKind::House) {
            for (slot, furniture) in [(0, Furniture::Table), (3, Furniture::Cupboard)] {
                let (x, z, _, _) = house.furniture()[slot];
                if self.house_furniture(house, slot) && (self.x - x).hypot(self.z - z) < 1.24 {
                    return Some(Action::FindFurniture(house, furniture));
                }
            }
        }
        if self.houses_near(self.z, 5.0).filter_map(House::pump)
            .any(|(x, z)| (self.x - x).hypot(self.z - z) < 1.65)
        {
            return Some(Action::Trade);
        }
        self.horses_near(self.z, 2.6).find(|horse| {
            self.y - self.surface(self.x, self.z) < 0.5
                && (horse.x - self.x).hypot(horse.z - self.z) < 2.6
        }).map(Action::Mount)
    }

    fn collect(&mut self, house: House) {
        let loot = self.loot(house);
        self.looted.insert(house.id);
        if house.id.rem_euclid(3)==0 {self.road.cells+=1;}
        self.cans += loot.cans;
        self.wood += loot.wood;
        self.metal += loot.metal;
        self.food += loot.food;
        self.water += loot.water;
        let cisterns = self.wagons.iter().filter(|&&wagon| wagon == Wagon::Water).count() as u32;
        let fill_tank = house.kind() == SiteKind::WaterTower && cisterns > 0
            && (house.z - self.train).abs() <= 38.0 && (house.x - self.train_x()).abs() <= 30.0;
        if fill_tank {
            self.reserve_water = (self.reserve_water + 4).min(6 * cisterns);
        }
        let ammo = match house.kind() {
            SiteKind::House => 3 + (mix_seed(self.loot_seed ^ house.id as u64) % 5) as u32,
            SiteKind::Wreck => (mix_seed(self.loot_seed ^ house.id as u64) % 4) as u32,
            SiteKind::WaterTower => 0,
        };
        self.ammo += ammo;
        let found: Vec<_> = [
            ("Топливо", loot.cans), ("Доски", loot.wood), ("Металл", loot.metal),
            ("Батарейки",u32::from(house.id.rem_euclid(3)==0)), ("Еда", loot.food), ("Вода", loot.water), ("Патроны", ammo),
            ("Цистерна", if fill_tank { self.reserve_water } else { 0 }),
        ].into_iter().filter(|&(_, count)| count > 0)
            .map(|(name, count)| format!("{name} ×{count}")).collect();
        self.message(found.join("  ·  "));
    }

    fn power_station(&mut self, station: Station) {
        if self.cans > 0 {
            self.cans -= 1;
        } else if self.fuel >= FUEL_PER_CAN {
            self.fuel -= FUEL_PER_CAN;
        } else {
            self.message("Генератору нужна канистра или 27 л из бака.");
            return;
        }
        self.open_stations.insert(station.id);
        if self.is_night() {
            for (x, z) in [(station.x - 8.0, station.z - 10.0), (station.x - 8.0, station.z + 11.0),
                (station.x + 5.7, station.z + 8.0)] {
                self.zombies.push(Zombie::new(x, z, self.surface(x, z)));
            }
            self.message("Ворота открыты. Шум привлёк зомби.");
        } else {
            self.message("Генератор заработал. Ворота склада открыты.");
        }
    }

    pub fn interact(&mut self) {
        if self.road.field.driving{return;} self.road.field.reach=0.46;
        if self.dead() { return; }
        if self.aboard {
            let side = self.houses_near(self.train, 30.0)
                .min_by(|a, b| (a.z - self.train).abs().total_cmp(&(b.z - self.train).abs()))
                .map_or_else(|| if self.yaw.sin() < -0.2 { -1.0 } else { 1.0 },
                    |house| house.x.signum());
            if self.speed > 0.1 { self.message("Поезд остановлен аварийным тормозом."); }
            self.speed = 0.0;
            self.aboard = false;
            let (sin, cos) = self.track_yaw(self.train).sin_cos();
            self.x = self.train_x() + side * 2.6 * TRAIN_WIDTH_SCALE * cos;
            self.z = self.train - side * 2.6 * TRAIN_WIDTH_SCALE * sin;
            self.y = DECK;
            self.vertical_speed = 0.0;
            self.grounded = false;
            self.pitch = -0.06;
            return;
        }

        match self.action() {
            Some(Action::VoiceRecording) => {
                self.signal_stage = 3;
                self.recording_started = true;
            }
            Some(Action::Drive) => {
                self.road.board=0.94;
                self.road.start=[self.x,self.eye_height(),self.z,self.yaw,self.pitch];
                self.aboard = true;
                self.pitch = -0.16;
                if self.cans > 0 {
                    self.fuel += self.cans as f32 * FUEL_PER_CAN;
                    self.cans = 0;
                    self.message("Топливо перелито в бак.");
                }
            }
            Some(Action::Craft | Action::PlaceFurniture(_) | Action::WagonService(Wagon::Cargo | Wagon::Shelter)) => {},
            Some(Action::FindFurniture(house, furniture)) => {
                *self.furniture_taken.entry(house.id).or_default() |= 1 << furniture.code();
                *self.furniture_count_mut(furniture) += 1;
                self.message(format!("Найдена мебель: {}.", furniture.label()));
            }
            Some(Action::WagonService(Wagon::Water)) => {
                if self.reserve_water == 0 { self.message("Цистерна пуста. Наполни её у башни."); }
                else {
                    self.reserve_water -= 1;
                    self.water += 1;
                    self.message("Фляга наполнена из цистерны.");
                }
            }
            Some(Action::WagonService(Wagon::Workshop)) => {
                if self.condition >= 99.95 { self.message("Поезд исправен."); }
                else if self.metal < 2 { self.message("Для ремонта нужны 2 металлолома."); }
                else {
                    self.metal -= 2;
                    let had_leak = self.fuel_leak();
                    let overheated = self.engine_fault().is_some();
                    self.condition = (self.condition + 35.0).min(100.0);
                    if self.condition > 65.0 { self.cooling_remaining = 0.0; }
                    if self.condition > 30.0 { self.fuel_patch_remaining = 0.0; }
                    self.message(if had_leak && !self.fuel_leak() {
                        "Течь устранена. Проверь состояние локомотива."
                    } else if overheated && self.engine_fault().is_none() {
                        "Охлаждение восстановлено. Ограничение скорости снято."
                    } else {
                        "Локомотив отремонтирован."
                    });
                }
            }
            Some(Action::WagonService(Wagon::Spotlight)) => {
                self.spotlight_on = !self.spotlight_on;
                self.message(if self.spotlight_on { "Прожектор включён." } else { "Прожектор выключен." });
            }
            Some(Action::WagonService(Wagon::Power)) => {
                self.generator=!self.generator;
                self.message(if self.generator {"Электростанция включена"}else{"Электростанция выключена"});
            }
            Some(Action::WagonService(Wagon::Greenhouse)) => self.garden(),
            Some(Action::WagonService(Wagon::Flatbed)) => {}
            Some(Action::Generator(station)) => self.power_station(station),
            Some(Action::StationCache(station)) => {
                self.looted_stations.insert(station.id);
                self.cans += 2;
                self.metal += 8;
                self.wood += 6;
                self.ammo += 14;
                self.water += 2;
                self.message("Склад: топливо ×2, металл ×8, доски ×6, патроны ×14, вода ×2.");
            }
            Some(Action::Loot(site)) => self.collect(site),
            Some(Action::CoolEngine) => {
                if self.water == 0 {
                    self.message("Для охлаждения нужна одна фляга воды.");
                } else {
                    self.water -= 1;
                    self.cooling_remaining = COOLING_RANGE;
                    self.message("Локомотив охлаждён на следующие 600 м.");
                }
            }
            Some(Action::PatchFuelLine) => {
                self.fuel_patch_remaining = FUEL_PATCH_RANGE;
                self.message("Течь временно устранена на 800 м пути.");
            }
            Some(Action::FillAtLake) => {
                if self.water < 6 {
                    let filled = 6 - self.water;
                    self.water = 6;
                    self.message(format!("У озера набрано фляг: {filled}."));
                } else {
                    self.message("Все фляги полны.");
                }
            }
            Some(Action::Salvage(_) | Action::ClearTunnel(_)) => {},
            Some(Action::Trade) => {
                if self.metal < PUMP_PRICE {
                    self.message("Для обмена нужно 3 металлолома.");
                } else {
                    self.metal -= PUMP_PRICE;
                    self.cans += 1;
                    self.message("Обмен: получена канистра топлива.");
                }
            }
            Some(Action::Mount(horse)) => {
                self.mounted = Some(horse.id);
                self.x = horse.x;
                self.z = horse.z;
                self.y = self.surface(horse.x, horse.z);
                self.vertical_speed = 0.0;
                self.grounded = true;
            }
            Some(Action::Dismount) => {
                if let Some(id) = self.mounted.take() {
                    self.parked_horses.insert(id, (self.x, self.origin as f64 + f64::from(self.z)));
                }
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::{FRAC_PI_2, PI};

    fn walk_to_z(game: &mut Game, target: f32) {
        let delta = target - game.z;
        game.yaw = if delta < 0.0 { PI } else { 0.0 };
        walk(game, delta.abs());
    }

    fn walk_to_x(game: &mut Game, target: f32) {
        let delta = target - game.x;
        game.yaw = delta.signum() * FRAC_PI_2;
        walk(game, delta.abs());
    }

    fn walk(game: &mut Game, distance: f32) {
        let (start_x, start_z) = (game.x, game.z);
        for _ in 0..2450 {
            let remaining = distance - (game.x - start_x).hypot(game.z - start_z);
            if remaining <= 0.002 { return; }
            game.update((remaining / 6.5).clamp(0.001, 0.01), 1.0, 0.0);
        }
        panic!("walking path blocked from ({start_x}, {start_z}) at ({}, {})", game.x, game.z);
    }

    fn walk_into_cab(game: &mut Game) {
        let (sin, cos) = game.track_yaw(game.train).sin_cos();
        let train_x = game.train_x();
        let train_z = game.train;
        let world = |x, z| (train_x + x*cos + z*sin, train_z - x*sin + z*cos);
        let side = game.carriage_local(game.x, game.z, game.train).0.signum();
        let stairs=if game.wagons.is_empty() {-6.29} else {-6.19};
        for (x, z) in [(side*3.4,stairs), (0.0,stairs), (0.0,-2.45)] {
            let (x, z) = world(x, z);
            let dx: f32 = x-game.x;
            let dz: f32 = z-game.z;
            game.yaw = dx.atan2(dz);
            walk(game, dx.hypot(dz));
        }
        assert!(game.y >= DECK - 0.001);
        assert!(matches!(game.action(), Some(Action::Drive)));
    }

    #[test]
    fn new_runs_have_2280_metres_between_junctions_even_after_rebase() {
        let mut game = Game::with_seed(11);
        let starts: Vec<_> = game.forks_near(2400.0, 2500.0).map(|fork| fork.start).collect();
        assert_eq!(starts, [225.0, 2505.0, 4785.0]);
        let skipped = Fork::new(game.origin, 1);
        assert_eq!(game.track_x(skipped.start + 150.0), 0.0);
        assert!(game.stations_near(skipped.station().z, 10.0).next().is_none());
        game.origin = REBASE;
        let starts: Vec<_> = game.forks_near(1750.0, 2300.0)
            .map(|fork| fork.start + game.origin as f32).collect();
        assert_eq!(starts, [2505.0, 4785.0, 7065.0]);
    }

    #[test]
    fn furniture_can_be_made_placed_and_found_rarely_without_duplication() {
        let mut game = Game::with_seed(11);
        game.interact();
        game.wood = 50;
        game.metal = 50;
        assert!(!game.craft_furniture(Furniture::Table));
        walk_into_cab(&mut game);
        walk_to_x(&mut game, -0.37);
        assert!(game.craft(Wagon::Shelter));
        assert!(game.craft_furniture(Furniture::Table));
        assert!(game.craft_furniture(Furniture::Cupboard));
        assert_eq!((game.wood, game.metal), (34, 39));
        assert_eq!(game.furniture_stock, (1, 1));
        game.x = 2.72;
        game.y = 0.28;
        game.z = -FIRST_WAGON;
        game.grounded = true;
        walk_to_x(&mut game, 0.0);
        assert!(game.sheltered());
        assert_eq!(game.y, DECK);
        assert!(game.place_furniture(0, Furniture::Table));
        assert!(!game.place_furniture(0, Furniture::Table));
        assert!(game.place_furniture(0, Furniture::Cupboard));
        assert_eq!(game.furniture_stock, (0, 0));

        let houses: Vec<_> = (0..256).map(|id| game.house(id)).filter(|house| house.kind() == SiteKind::House).collect();
        let rare: Vec<_> = houses.iter().copied().filter(|&house| game.house_furniture(house, 3)).collect();
        assert!(!rare.is_empty() && rare.len() < houses.len() / 4);
        let house = rare[0];
        let (x, z, _, _) = house.furniture()[3];
        game.x = x + 0.65;
        game.y = 0.0;
        game.z = z;
        game.interact();
        assert_eq!(game.furniture_count(Furniture::Cupboard), 1);
        assert!(!game.house_furniture(house, 3));
        game.interact();
        assert_eq!(game.furniture_count(Furniture::Cupboard), 1);
    }

    #[test]
    fn cargo_can_store_and_return_materials_without_exceeding_capacity() {
        let mut game = Game::with_seed(11);
        game.wagons = vec![Wagon::Cargo];
        game.aboard = false;
        game.wood = 56;
        game.metal = 28;
        game.x = 2.50;
        game.z = -FIRST_WAGON;
        game.move_cargo(true);
        assert_eq!((game.wood, game.metal), (16, 0));
        assert_eq!((game.cargo_wood, game.cargo_metal), (40, 28));
        game.move_cargo(true);
        assert_eq!(game.wood, 16);
        game.move_cargo(false);
        assert_eq!((game.wood, game.metal), (56, 28));
        assert_eq!((game.cargo_wood, game.cargo_metal), (0, 0));
    }

    #[test]
    fn both_routes_diverge_rejoin_and_announce_the_switch() {
        let mut left = Game::with_seed(11);
        let mut right = Game::with_seed(11);
        let fork = Fork::new(0, 3);
        left.train = fork.start - 20.0;
        right.train = left.train;
        right.listen();
        assert!(right.radio.contains("Стрелка"));
        right.select_route(Route::Depot);
        for game in [&mut left, &mut right] {
            while game.train < fork.start + 100.0 { game.update(0.01, 1.0, 0.0); }
        }
        assert!(left.train_x() < -33.0);
        assert!(right.train_x() > 40.0);
        for distance in [55.0, 90.0, 150.0] {
            let z = fork.start + distance;
            assert!(left.track_yaw(z) < 0.0 && right.track_yaw(z) > 0.0);
        }
        let tower = left.house(13);
        assert!((tower.x - left.track_x(tower.z)).abs() < 15.0);
        let station = fork.station();
        assert!((station.x - right.track_x(station.z)).abs() < 12.0);
        assert!(left.speed > right.speed + 3.0);
        right.select_route(Route::Water);
        assert_eq!(right.chosen_route(fork), Route::Depot);
        assert_eq!(right.track_x(fork.start + FORK_LENGTH + 1.0), 0.0);

        right.train = fork.start + 14.0;
        right.interact();
        assert!(!right.aboard);
        walk_into_cab(&mut right);
        right.interact();
        assert!(right.aboard);
    }

    #[test]
    fn station_consumes_fuel_opens_a_real_gate_and_rewards_once() {
        let mut game = Game::with_seed(11);
        let station = Fork::new(0, 3).station();
        game.aboard = false;
        (game.x, game.z) = station.generator();
        game.fuel = 15.0;
        game.day_clock = NIGHT_START + 3.0;
        assert!(matches!(game.action(), Some(Action::Generator(_))));
        game.interact();
        assert!(!game.station_open(station));
        let gate_x = station.x - Station::WIDTH * 0.5;
        assert!(game.wall(gate_x, station.z));

        game.cans = 1;
        game.interact();
        assert_eq!((game.cans, game.fuel), (0, 15.0));
        assert!(game.station_open(station));
        assert_eq!(game.zombies.len(), 3);
        assert!(!game.wall(gate_x, station.z));
        assert!(game.wall(gate_x, station.z + 2.0));
        walk_to_z(&mut game, station.z);
        walk_to_x(&mut game, station.x);
        assert!(matches!(game.action(), Some(Action::StationCache(_))));
        game.interact();
        assert_eq!((game.cans, game.wood, game.metal, game.ammo), (2, 6, 8, 22));
        game.interact();
        assert_eq!(game.cans, 2);
    }

    #[test]
    fn wagon_recipes_build_serviceable_water_workshop_and_spotlight() {
        let mut game = Game::with_seed(11);
        game.interact();
        walk_into_cab(&mut game);
        walk_to_x(&mut game, -0.37);
        game.wood = 24;
        game.metal = 29;
        for kind in [Wagon::Water, Wagon::Workshop, Wagon::Spotlight] {
            assert!(game.craft(kind));
            assert_eq!(game.recipe, kind);
        }
        assert_eq!(game.wagons, [Wagon::Water, Wagon::Workshop, Wagon::Spotlight]);
        assert_eq!((game.wood, game.metal), (8, 2));
        let tower = game.house(1);
        game.train = tower.z;
        game.collect(tower);
        assert_eq!(game.reserve_water, 6);

        game.y = 0.0;
        game.z = game.train - FIRST_WAGON;
        game.x = game.track_x(game.z) + 2.3;
        let water = game.water;
        game.interact();
        assert_eq!((game.reserve_water, game.water), (5, water + 1));

        game.z -= WAGON_SPACING;
        game.x = game.track_x(game.z) + 2.3;
        game.condition = 54.0;
        game.interact();
        assert_eq!((game.condition, game.metal), (89.0, 0));

        game.z -= WAGON_SPACING;
        game.x = game.track_x(game.z) + 2.3;
        assert!(game.spotlight().is_some());
        game.interact();
        assert!(game.spotlight().is_none());
    }

    #[test]
    fn radio_reports_storm_and_nearby_station() {
        let mut game = Game::with_seed(11);
        game.storm_clock = game.storm_eta() - 10.0;
        game.listen();
        assert!(game.radio.contains("Песчаная буря"));
        game.storm_clock = 0.0;
        game.train = Fork::new(0, 3).station().z - 40.0;
        game.listen();
        assert!(game.radio.contains("склад"));
    }

    #[test]
    fn zombies_hit_the_train_without_hurting_the_driver_and_leave_at_dawn() {
        let mut game = Game::with_seed(11);
        game.update(0.01, 0.0, 0.0);
        assert!(game.zombies.is_empty());
        game.day_clock = NIGHT_START;
        game.update(0.01, 0.0, 0.0);
        assert!(!game.zombies.is_empty());

        game.zombies.clear();
        game.zombies.push(Zombie::new(1.86, game.train + 0.9, 0.0));
        for _ in 0..30 { game.update(0.01, 0.0, 0.0); }
        assert_eq!(game.health, 100.0);
        assert!(game.condition < 100.0);
        assert!(game.zombies.iter().all(|zombie| game.zombie_train_body(zombie.x, zombie.z, 0.24).is_none()));
        game.day_clock = NIGHT_END - 0.01;
        game.update(0.02, 0.0, 0.0);
        assert!(!game.is_night());
        assert!(game.zombies.is_empty());
        game.day_clock = DAY_LENGTH - 0.01;
        game.update(0.02, 0.0, 0.0);
        assert_eq!(game.day, 2);
    }

    #[test]
    fn shooting_uses_ammo_and_honors_house_walls_and_windows() {
        let mut game = Game::with_seed(11);
        game.aboard = false;
        game.yaw = 0.0;
        game.pitch = 0.0;
        game.x = 5.0;
        game.zombies.push(Zombie::new(5.0, 8.0, 0.0));
        let ammo = game.ammo;
        game.fire();
        assert_eq!(game.ammo, ammo - 1);
        assert!(game.zombies.is_empty());
        game.fire();
        assert_eq!(game.ammo, ammo - 1);

        let house = game.house(0);
        game.x = house.x + 1.4;
        game.z = house.z;
        game.zombies.push(Zombie::new(game.x, game.z + 7.0, 0.0));
        game.shot_cooldown = 0.0;
        game.fire();
        assert_eq!(game.zombies.len(), 1);
        game.x = house.x;
        game.zombies[0].x = house.x;
        game.shot_cooldown = 0.0;
        game.fire();
        assert!(game.zombies.is_empty());
        assert_eq!(game.ammo, ammo - 3);
    }

    #[test]
    fn tower_refills_water_and_wreck_requires_uninterrupted_work() {
        let mut game = Game::with_seed(11);
        game.aboard = false;
        let tower = game.house(1);
        (game.x, game.z) = tower.supplies();
        let initial_water = game.water;
        game.interact();
        assert!(game.water > initial_water);
        assert!(game.has_loot(game.house(3)));
        assert_eq!((game.cans, game.wood, game.metal), (0, 0, 0));

        let wreck = game.house(3);
        (game.x, game.z) = wreck.supplies();
        game.interact();
        game.work(1.5, true);
        game.work(0.01, false);
        game.work(1.5, true);
        assert!(game.has_loot(wreck));
        game.work(1.0, true);
        assert!(!game.has_loot(wreck));
        assert!(game.metal >= 4);
    }

    #[test]
    fn storm_shelter_prevents_extra_thirst_and_slowdown() {
        let mut outside = Game::with_seed(11);
        let mut inside = Game::with_seed(11);
        let house = inside.house(0);
        (inside.x, inside.z) = (house.x, house.z);
        inside.aboard = false;
        outside.aboard = false;
        outside.x = 5.0;
        outside.storm_clock = outside.storm_eta() + 5.0;
        inside.storm_clock = outside.storm_clock;
        outside.update(1.0, 0.0, 0.0);
        inside.update(1.0, 0.0, 0.0);
        assert!(!outside.sheltered());
        assert!(inside.sheltered());
        assert!(outside.thirst < inside.thirst - 0.3);
        let before = outside.z;
        outside.yaw = 0.0;
        outside.update(0.1, 1.0, 0.0);
        assert!(outside.z - before < 0.55);
    }

    #[test]
    fn loot_varies_by_house_and_run_without_creating_fuel_gaps() {
        let game = Game::with_seed(11);
        let another = Game::with_seed(12);
        let rolls: Vec<_> = (0..24).map(|id| game.loot(game.house(id))).collect();
        assert_ne!(rolls, (0..24).map(|id| another.loot(another.house(id))).collect::<Vec<_>>());
        assert!(rolls.windows(2).any(|pair| pair[0] != pair[1]));
        assert!(rolls.iter().any(|loot| loot.cans == 0));
        for id in (0..22).step_by(2) {
            let from = game.house(id);
            let to = game.house(id + 2);
            let fuel_needed = (to.z - from.z) * 0.115;
            assert!(game.loot(from).cans as f32 * FUEL_PER_CAN > fuel_needed);
        }
    }

    #[test]
    fn school_reaction_needs_a_clear_view_and_an_open_door() {
        let mut g=Game::with_seed(11);
        g.signal_site=2684;
        g.signal_stage=2;
        g.aboard=false;
        let (x,z)=g.signal_village().unwrap();
        g.x=x+3.;g.z=z;g.pitch=0.;g.yaw=0.;
        assert!(!g.sees_school_window());
        g.yaw=TAU/4.;
        assert!(g.sees_school_window());
        assert!(g.wall(x+6.,z));
        g.z=z+4.;
        walk_to_x(&mut g,x+8.);
        assert!(g.sheltered());
        g.yaw=(-2.0_f32).atan2(-4.);
        assert!(!g.sees_school_window());
        walk_to_z(&mut g,z);
        g.yaw=-TAU/4.;
        assert!(g.sees_school_window());
        g.school_seen=true;
        assert!(!g.sees_school_window());
    }

    #[test]
    fn inspect_village_without_skipping_story(){
        let mut g=Game::with_seed(11);g.aboard=false;g.signal_stage=2;
        let (x,z)=g.signal_village().unwrap();
        for ((a,b),name,line) in crate::story::CLUES{
            g.x=x+a-if a>15.{1.}else if name=="Брошенная машина"{1.52}else{0.};
            g.z=z+b+if name=="Коляска" || name=="Лекарства"{1.1}else{0.};
            assert!(!g.wall(g.x,g.z),"{name}");
            assert_eq!(g.village_clue(),Some((name,line)));
            g.explore();assert_eq!(g.notice,line);assert_eq!(g.signal_stage,2);
        }
        g.x=x+12.65;g.z=z+8.5;assert!(g.village_clue().is_none());
        g.x=x;g.z=z-1.;assert!(g.village_clue().is_none());
        assert!(matches!(g.action(),Some(Action::VoiceRecording)));
    }

    #[test]
    fn last_signal_stops_the_train_and_leaves_a_playable_recording() {
        let mut game = Game::with_seed(11);
        game.update(0.01, 0.0, 0.0);
        let (x, z) = game.signal_village().unwrap();
        let fork = game.fork_at(z);
        assert!(fork.story);
        assert_eq!(z,404.);
        assert_eq!(game.signal_stage,0);
        for _ in 0..120 {
            game.update(0.05,1.,0.);
            if game.signal_stage==1 {break;}
        }
        assert!((100.0..102.0).contains(&game.train));
        assert_eq!(game.radio,crate::story::SIGNAL);
        assert!(game.stations_near(z,50.).next().is_none());
        for _ in 0..550 {
            for r in [Route::Water,Route::Straight,Route::Depot] {game.select_route(r);}
            assert!(game.approach().is_none());
            assert_eq!(game.chosen_route(fork),Route::Story);
            game.update(0.05,1.,0.);
            if game.village_arrival {break;}
        }
        assert!(game.village_arrival);
        assert!(game.fuel>0. && (399.0..401.0).contains(&game.train));
        assert_eq!(game.speed, 0.0);
        assert_eq!(game.zombies.len(), 3);
        game.interact();
        game.x = x;
        game.z = z - 1.0;
        assert!(matches!(game.action(), Some(Action::VoiceRecording)));
        game.interact();
        assert!(game.recording_started);
        assert_eq!(game.signal_stage, 3);
        let house = game.houses_near(z, 20.0).find(|house| house.in_signal_village()).unwrap();
        game.x = house.x - 4.1;
        game.z = house.z;
        assert!(!game.wall(house.x - 3.35, house.z));
        assert!(game.wall(house.x - 3.35, house.z + 2.0));
        walk_to_x(&mut game, house.x);
        assert!(matches!(game.action(), Some(Action::Loot(site)) if site.id == house.id));
        game.interact();
        assert!(!game.has_loot(house));
    }

    #[test]
    fn garden_needs_water_and_light_and_only_harvests_once() {
        let mut g=Game::with_seed(11);
        g.aboard=false;
        g.wagons.push(Wagon::Greenhouse);
        g.z=-FIRST_WAGON;
        g.x=0.;
        g.interact();
        assert_eq!(g.water,0);
        g.day_clock=106.;
        g.battery=0.;
        g.journey_tick(1.,0.);
        assert_eq!(g.crops[&0],0.);
        g.speed=12.;
        g.journey_tick(3.,1.);
        assert!(g.battery>0.);
        g.journey_tick(60.,1.);
        g.interact();
        g.interact();
        assert_eq!(g.food,4);
        assert!(g.crops.is_empty());
    }

    #[test]
    fn gorge_mesh_meets_the_rim_at_track_level() {
        for dense in [-1,50] {
            let mut g=Game::with_seed(12);
            g.dense_forks_through=dense;
            for center in [1196.,10316.] {
                let bridge=g.bridge(center);
                for j in -13..=13 {
                    let row=crate::terrain::Row::new(&g,(bridge/4.) as i32+j);
                    for i in -22..=22 {
                        assert_eq!(row.vertex(i)[1],0.);
                    }
                }
                assert!(crate::terrain::Row::new(&g,(bridge/4.) as i32).vertex(32)[1]>0.);
            }
        }
    }

    #[test]
    fn bridges_clear_branches_and_allow_dismount() {
        for dense in [-1,50] {
            let mut g=Game::with_seed(12);
            g.dense_forks_through=dense;
            g.train=g.bridge(1196.);
            assert_eq!(g.track_x(g.train),0.);
            assert!(g.houses_near(g.train,49.).next().is_none());
            g.interact();
            assert!(!g.wall(g.x,g.z));
            assert!(g.wall(5.2,g.z));
        }
    }

    #[test]
    fn gangways_are_walkable_both_ways_on_straight_and_curved_track() {
        for train in [0.,281.] {
            let mut g=Game::with_seed(11);
            g.train=train;
            g.wagons=vec![Wagon::Shelter,Wagon::Cargo,Wagon::Greenhouse,Wagon::Flatbed,Wagon::Shelter];
            let branch=g.fork_at(train);
            g.route_choices.insert(branch.id,Route::Depot);
            if train>0. {assert!(g.track_yaw(train).abs()>0.1);}
            g.aboard=false;
            g.y=DECK;
            g.z=train-2.45;
            g.x=g.track_x(g.z);
            let rear=train-FIRST_WAGON-4.*WAGON_SPACING;
            for goal in [rear,train-2.45] {
                for _ in 0..1400 {
                    if (goal-g.z).abs()<0.08 {break;}
                    let next=g.z+0.12*(goal-g.z).signum();
                    g.yaw=(g.track_x(next)-g.x).atan2(next-g.z);
                    g.walk(0.01,1.,0.);
                    assert_eq!(g.y,DECK,"lost deck at {} {}",g.x,g.z);
                }
                assert!((g.z-goal).abs()<0.08,"blocked at {} {}",g.x,g.z);
            }
            assert!(matches!(g.action(),Some(Action::Drive)));
        }
    }

    #[test]
    fn every_wagon_has_walkable_steps() {
        for wagon in Wagon::ALL {
            let mut game = Game::with_seed(11);
            game.wagons = vec![wagon];
            game.aboard = false;
            game.x = 4.0;
            game.z = -FIRST_WAGON + wagon.entry().0;
            walk_to_x(&mut game, 1.5);
            assert!((game.y - DECK).abs() < 0.001, "{wagon:?}");
        }
    }

    #[test]
    fn pump_charges_metal_and_leaves_existing_fuel_intact() {
        let mut game = Game::with_seed(11);
        let (x, z) = game.house(2).pump().unwrap();
        game.aboard = false;
        game.x = x;
        game.z = z;
        game.metal = PUMP_PRICE;
        let fuel = game.fuel;
        assert!(matches!(game.action(), Some(Action::Trade)));
        game.interact();
        assert_eq!((game.metal, game.cans, game.fuel), (0, 1, fuel));
        game.interact();
        assert_eq!((game.metal, game.cans, game.fuel), (0, 1, fuel));
    }

    #[test]
    fn fuel_and_supplies_can_sustain_route_beyond_rebasing() {
        let mut game = Game::with_seed(11);
        for id in 0..22 {
            let stop = game.house(id);
            let loot = game.loot(stop);
            let distance = game.origin as f32 + stop.z;
            for _ in 0..4200 {
                let remaining = distance - (game.origin as f32 + game.train);
                if remaining <= 0.3 { break; }
                let braking_distance = game.tunnel_stop_distance().map_or(remaining, |tunnel| remaining.min(tunnel));
                let input = if game.speed > 0.0 && braking_distance <= game.speed * game.speed / 76.0 { -1.0 } else { 1.0 };
                game.update(0.01, input, 0.0);
                if game.tunnel_stop_distance() == Some(0.0) {
                    let tunnel = game.tunnel_near(game.train, 0.0).unwrap();
                    game.interact();
                    walk_to_z(&mut game, tunnel.blockage());
                    game.work(2.5, true);
                    assert!(!game.tunnel_blocked(tunnel));
                    walk_into_cab(&mut game);
                    game.interact();
                }
            }
            assert!((distance - (game.origin as f32 + game.train)).abs() < 2.0);
            game.interact();
            assert!(!game.aboard);
            assert_eq!(game.speed, 0.0);
            let (supply_x, supply_z) = game.house(id).supplies();
            let portal = game.tunnel_near(game.train, 0.0).map(|tunnel| {
                if game.train - tunnel.start < tunnel.end() - game.train { tunnel.start - 1.0 } else { tunnel.end() + 1.0 }
            });
            if let Some(portal) = portal {
                walk_to_z(&mut game, portal);
                walk_to_x(&mut game, stop.x.signum() * 10.15);
                walk_to_z(&mut game, supply_z);
                walk_to_x(&mut game, supply_x);
            } else {
                walk_to_z(&mut game, supply_z);
                walk_to_x(&mut game, supply_x);
            }
            let fuel = game.fuel;
            game.interact();
            if stop.kind() == SiteKind::Wreck {
                for _ in 0..250 { game.work(0.01, true); }
            }
            assert!(game.looted.contains(&id));
            assert_eq!(game.cans, loot.cans);
            assert_eq!(game.fuel, fuel);
            game.interact();
            assert_eq!(game.cans, loot.cans);
            if game.hunger < 58.0 { game.eat(false); }
            if game.thirst < 48.0 { game.eat(true); }

            let return_x = game.train_x() + stop.x.signum() * 2.7;
            if let Some(portal) = portal {
                walk_to_x(&mut game, stop.x.signum() * 10.15);
                walk_to_z(&mut game, portal);
            }
            walk_to_x(&mut game, return_x);
            walk_into_cab(&mut game);
            game.interact();
            assert!(game.aboard);
            assert_eq!(game.fuel, fuel + loot.cans as f32 * FUEL_PER_CAN);
            assert_eq!(game.cans, 0);
        }
        assert!(game.distance() > 4000);
        assert!(game.origin > 0);
        assert!(!game.dead());
    }

    #[test]
    fn lake_refills_flasks_only_near_the_bank() {
        let mut game = Game::with_seed(11);
        let lake = Lake::near(game.origin(), 967.0, 0.0).unwrap();
        game.aboard = false;
        game.water = 1;
        game.z = lake.z;
        game.x = Lake::X + Lake::WIDTH + 4.0;
        assert!(!matches!(game.action(), Some(Action::FillAtLake)));
        game.x = Lake::X + Lake::WIDTH;
        assert!(matches!(game.action(), Some(Action::FillAtLake)));
        game.interact();
        game.interact();
        assert_eq!(game.water, 6);
        assert!(game.wall(Lake::X, lake.z));
    }

    #[test]
    fn shelter_has_a_walkable_entry_and_furniture_can_move_and_turn() {
        let mut game = Game::with_seed(11);
        game.wagons = vec![Wagon::Shelter];
        game.aboard = false;
        game.z = -FIRST_WAGON;
        game.x = 3.9;
        walk_to_x(&mut game, 0.0);
        assert!(game.can_bunk());
        game.furniture_stock.0 = 1;
        assert!(game.place_furniture(0, Furniture::Table));
        assert!(game.begin_furniture_edit(0, Furniture::Table));
        game.yaw = -2.8;
        game.pitch = -0.9;
        assert!(game.aim_furniture(true));
        game.finish_furniture_edit();
        assert!(game.furniture_edit.is_none());
        let pose = game.furniture_pose(0, Furniture::Table);
        assert_eq!(pose.rotation, [0.0, std::f32::consts::FRAC_PI_2, 0.0]);
        assert_ne!(pose.center, Furniture::Table.default_pose().center);
        assert_eq!(game.furniture_count(Furniture::Table), 0);
    }

    #[test]
    fn shelter_rest_is_free_heals_and_ends_at_dawn() {
        let mut game = Game::with_seed(11);
        game.wagons = vec![Wagon::Shelter];
        game.day_clock = NIGHT_START;
        game.toggle_rest();
        assert!(!game.resting);
        game.aboard = false;
        game.z = -FIRST_WAGON;
        game.y = DECK;
        game.health = 50.0;
        game.food = 0;
        game.water = 0;
        let (hunger, thirst) = (game.hunger, game.thirst);
        game.toggle_rest();
        assert!(game.resting);
        assert_eq!((game.food, game.water), (0, 0));
        assert_eq!((game.hunger, game.thirst), (hunger, thirst));
        game.update(0.05, 0.0, 0.0);
        assert!(game.health > 50.2);
        game.day_clock = NIGHT_END - 0.01;
        game.update(0.05, 0.0, 0.0);
        assert!(!game.resting);
    }

    #[test]
    fn fuel_line_can_be_patched_with_no_materials_at_zero_condition() {
        let mut game = Game::with_seed(11);
        game.condition = 0.0;
        game.metal = 0;
        game.interact();
        game.z = game.train + 3.0;
        assert!(matches!(game.action(), Some(Action::PatchFuelLine)));
        game.interact();
        assert!(!game.fuel_leak());
        assert_eq!(game.fuel_patch_remaining, FUEL_PATCH_RANGE);
        assert_eq!(game.metal, 0);
        game.aboard = true;
        game.fuel_patch_remaining = 0.1;
        game.speed = 8.0;
        game.update(0.05, 1.0, 0.0);
        assert!(game.fuel_leak());
    }

    #[test]
    fn water_cools_engine_without_repairing_it() {
        let mut game = Game::with_seed(11);
        game.condition = 25.0;
        game.water = 1;
        game.interact();
        assert!(matches!(game.action(), Some(Action::CoolEngine)));
        game.interact();
        assert_eq!((game.water, game.condition, game.cooling_remaining), (0, 25.0, COOLING_RANGE));
        assert!(game.fuel_leak());
        assert!(game.engine_fault().is_none());
        game.aboard = true;
        game.cooling_remaining = 0.1;
        game.speed = 10.0;
        game.update(0.03, 1.0, 0.0);
        assert!(game.engine_fault().is_some());
    }

    #[test]
    fn worn_locomotive_slows_and_burns_more_fuel() {
        let mut game = Game::with_seed(11);
        game.condition = 30.0;
        game.speed = 15.0;
        let fuel = game.fuel;
        game.update(0.1, 1.0, 0.0);
        assert_eq!(game.speed, 15.0);
        assert!((fuel - game.fuel - 1.5 * 0.173).abs() < 0.001);
        game.condition = 66.0;
        let fuel = game.fuel;
        let train = game.train;
        game.update(0.1, 1.0, 0.0);
        assert!(game.speed > 15.0);
        assert!((fuel - game.fuel - (game.train - train) * 0.115).abs() < 0.001);
    }

    #[test]
    fn tunnel_warning_collision_and_clearance() {
        let mut game = Game::with_seed(11);
        let tunnel = game.tunnel_near(800.0, 0.0).unwrap();
        let mut clear_run = Game::with_seed(0);
        assert!(!clear_run.tunnel_blocked(tunnel));
        clear_run.train = tunnel.blockage() - 6.0;
        clear_run.speed = 22.0;
        clear_run.update(0.035, 1.0, 0.0);
        assert!(clear_run.train > tunnel.blockage() - 5.65);
        game.train = tunnel.blockage() - 29.0;
        let early = game.tunnel_warning_interval().unwrap();
        game.wagons = vec![Wagon::Spotlight];
        game.spotlight_on = true;
        assert!(game.tunnel_warning_interval().is_none());
        game.wagons.clear();
        game.train = tunnel.blockage() - 6.0;
        assert!(game.tunnel_warning_interval().unwrap() < early);
        game.speed = 22.0;
        game.update(0.035, 1.0, 0.0);
        assert_eq!(game.tunnel_stop_distance(), Some(0.0));
        assert_eq!(game.speed, 0.0);
        assert!(game.condition < 83.0);
        let (fuel, condition) = (game.fuel, game.condition);
        game.update(0.035, 1.0, 0.0);
        assert_eq!((game.fuel, game.condition), (fuel, condition));
        game.interact();
        walk_to_z(&mut game, tunnel.blockage());
        assert!(game.sheltered());
        game.work(1.3, true);
        game.work(0.01, false);
        game.work(1.3, true);
        assert!(game.tunnel_blocked(tunnel));
        game.work(1.2, true);
        assert!(!game.tunnel_blocked(tunnel));
        walk_into_cab(&mut game);
        game.interact();
        for _ in 0..100 { game.update(0.01, 1.0, 0.0); }
        assert!(game.train > tunnel.blockage());
    }

    #[test]
    fn exit_between_landmarks_and_board_via_steps_only() {
        let mut game = Game::new();
        for _ in 0..200 { game.update(0.01, 1.0, 0.0); }
        assert!(game.speed > 0.0);
        let position = game.train;
        game.look(100.0, 100.0);
        let heading = game.yaw;
        game.interact();
        assert_eq!(game.train, position);
        assert!(!game.aboard);
        assert_eq!(game.speed, 0.0);
        assert_eq!(game.yaw, heading);
        assert!(game.near_train());
        game.interact();
        assert!(!game.aboard);
        walk_into_cab(&mut game);
        game.interact();
        assert!(game.aboard);
    }

    #[test]
    fn world_mesh_survives_rebase_and_respects_the_track() {
        use crate::terrain::{Row, height};
        let mut game = Game::with_seed(371);
        let other = Game::with_seed(372);
        let sample = |g: &Game| height(g,92.5,(REBASE-g.origin) as f32+51.25);
        let before = sample(&game);
        assert!(before.is_finite() && before > 0.);
        assert_ne!(before,sample(&other));
        game.origin=REBASE;
        assert_eq!(before,sample(&game));
        for j in 0..1000 {
            let row = Row::new(&game,j);
            let fork = game.fork_at(row.z);
            for r in [Route::Water,Route::Story,Route::Straight] {
                let x = if fork.enabled(game.dense_forks_through) {fork.track_x(row.z,r)} else {0.};
                for dx in [-4.,0.,4.] {
                    assert_eq!(row.vertex(((x+dx)/4.).round() as i32)[1],0.);
                }
            }
        }
    }

    #[test]
    fn jump_and_land_without_clipping_below_ground() {
        let mut game = Game::new();
        game.interact();
        game.update(0.5, 0.0, 0.0);
        assert!(game.grounded);
        game.jump();
        for _ in 0..20 { game.update(0.01, 0.0, 0.0); }
        assert!(game.y > 0.65);
        for _ in 0..70 { game.update(0.01, 0.0, 0.0); }
        assert!(game.grounded);
        assert_eq!(game.y, 0.0);
    }

    #[test]
    fn craft_at_bench_only_and_charge_materials_once() {
        let mut game = Game::new();
        (game.wood, game.metal) = Wagon::Flatbed.recipe();
        game.interact();
        game.interact();
        assert!(game.wagons.is_empty());
        walk_into_cab(&mut game);
        walk_to_x(&mut game, -0.37);
        assert!(matches!(game.action(), Some(Action::Craft)));
        assert!(game.craft(Wagon::Flatbed));
        assert!(!game.craft(Wagon::Flatbed));
        assert_eq!(game.wagons, [Wagon::Flatbed]);
        assert_eq!((game.wood, game.metal), (0, 0));
        assert_eq!(game.surface(0.0, -FIRST_WAGON), DECK);
    }

    #[test]
    fn horse_moves_faster_and_can_be_found_where_left() {
        let mut game = Game::new();
        game.train = game.house(0).z;
        game.interact();
        let horse_z = game.train + 6.0;
        walk_to_z(&mut game, horse_z);
        walk_to_x(&mut game, 18.0);
        game.interact();
        assert_eq!(game.mounted, Some(0), "position: ({}, {}, {})", game.x, game.y, game.z);
        game.yaw = 0.0;
        let start = game.z;
        for _ in 0..100 { game.update(0.01, 1.0, 0.0); }
        assert!(game.z - start > 14.0);
        game.interact();
        assert!(game.mounted.is_none());
        let horse = game.horses_near(game.z, 3.0).next().unwrap();
        assert!((horse.z - game.z).abs() < 2.0);
        game.interact();
        assert_eq!(game.mounted, Some(0), "position: ({}, {}, {})", game.x, game.y, game.z);
    }

    #[test]
    fn hunger_and_thirst_affect_health_and_supplies_restore_meters() {
        let mut game = Game::new();
        game.hunger = 1.0;
        game.thirst = 1.0;
        game.update(6.0, 0.0, 0.0);
        assert_eq!(game.thirst, 0.0);
        assert!(game.health < 100.0);
        game.eat(false);
        game.eat(true);
        assert_eq!(game.food, 0);
        assert_eq!(game.water, 0);
        assert!(game.hunger > 40.0 && game.thirst >= 52.0);
        game.update(1.0, 0.0, 0.0);
        assert!(game.health > 58.0);
    }
}
