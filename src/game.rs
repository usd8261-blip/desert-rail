use std::{collections::{HashMap, HashSet}, f32::consts::TAU};

const SPACING: i64 = 190;
const FIRST_HOUSE: i64 = 150;
const REBASE: i64 = SPACING * 16;
const FUEL_PER_CAN: f32 = 27.0;
pub const PUMP_PRICE: u32 = 3;
pub const WAGON_WOOD: u32 = 4;
pub const WAGON_METAL: u32 = 6;
pub const DECK: f32 = 1.11;
pub const STEPS: [(f32, f32, f32); 3] = [
    (-5.9, -5.42, 0.28),
    (-5.42, -4.94, 0.56),
    (-4.94, -4.46, 0.84),
];
pub const WAGON_LENGTH: f32 = 7.0;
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
    Dismount,
    Mount(Horse),
    Loot(House),
    Salvage(House),
    Trade,
    Drive,
    Craft,
}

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
    pub fn furniture(self) -> [(f32, f32, f32, f32); 3] {
        let side = self.x.signum();
        // Center x and z, then the half-extents of the table, chair, and shelves.
        [(self.x + side * 1.58, self.z + 1.68, 0.69, 0.48),
         (self.x + side * 1.52, self.z + 2.51, 0.29, 0.28),
         (self.x + side * 2.60, self.z - 1.35, 0.31, 1.02)]
    }

    pub fn pump(self) -> Option<(f32, f32)> {
        (self.id % 4 == 2).then_some((self.x - self.x.signum() * 5.7, self.z + 3.2))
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

pub struct Game {
    loot_seed: u64,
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
    salvage_site: Option<i64>,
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
    pub wagons: u32,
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

    fn with_seed(loot_seed: u64) -> Self {
        Self {
            loot_seed,
            storm_clock: 0.0, day_clock: 24.0, day: 1, zombies: Vec::new(),
            zombie_serial: 0, spawn_timer: 0.0, ammo: 8, shot_cooldown: 0.0,
            shot_flash: 0.0, hit_flash: 0.0, hurt_flash: 0.0, salvage_progress: 0.0, salvage_site: None,
            origin: 0, train: 0.0, speed: 0.0, fuel: 28.0, cans: 0,
            wood: 0, metal: 0, food: 1, water: 1, hunger: 100.0, thirst: 100.0,
            health: 100.0, wagons: 0, mounted: None, horse_stride: 0.0, hoof_phase: 0.0, parked_horses: HashMap::new(),
            y: 0.0, vertical_speed: 0.0, grounded: true,
            x: 0.0, z: 0.0, yaw: -0.24, pitch: -0.16, aboard: true,
            looted: HashSet::new(), notice: String::new(), notice_time: 0.0,
        }
    }

    pub fn origin(&self) -> i64 { self.origin }

    pub fn distance(&self) -> u64 {
        (self.origin as f64 + f64::from(self.train)).max(0.0) as u64
    }

    fn house(&self, id: i64) -> House {
        // Vary positions within each segment without leaving an unrefuelable gap.
        let mut hash = (id as u64).wrapping_add(0x9e3779b97f4a7c15);
        hash = (hash ^ (hash >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        let jitter = if id == 0 { 0 } else { (hash % 29) as i64 - 14 };
        House {
            id,
            x: if id % 2 == 0 { 14.0 } else { -14.0 },
            z: (FIRST_HOUSE + id * SPACING + jitter - self.origin) as f32,
        }
    }

    pub fn houses_near(&self, center: f32, radius: f32) -> impl Iterator<Item = House> + '_ {
        let base = |z: f32| (self.origin + z.floor() as i64 - FIRST_HOUSE).div_euclid(SPACING);
        let first = (base(center - radius) - 1).max(0);
        let last = base(center + radius) + 1;
        (first..=last).map(|id| self.house(id))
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
        self.pitch = (self.pitch - dy * 0.0028).clamp(-1.25, if self.aboard { 0.13 } else { 1.25 });
    }

    fn message(&mut self, message: impl Into<String>) {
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

    fn update_zombies(&mut self, dt: f32) {
        if !self.is_night() {
            self.zombies.clear();
            self.spawn_timer = 0.0;
            return;
        }

        let target_z = if self.aboard { self.train } else { self.z };
        let target_x = if self.aboard { 0.0 } else { self.x };
        let spawn_ahead = if self.aboard { self.speed * 0.8 } else { 0.0 };
        let mut zombies = std::mem::take(&mut self.zombies);
        zombies.retain(|zombie| (zombie.x - target_x).hypot(zombie.z - target_z) < 70.0);
        self.spawn_timer -= dt;
        if self.spawn_timer <= 0.0 && zombies.len() < 7 {
            let roll = mix_seed(self.loot_seed.wrapping_add(self.zombie_serial));
            let side = if self.zombie_serial % 2 == 0 { 1.0 } else { -1.0 };
            self.zombie_serial = self.zombie_serial.wrapping_add(1);
            let x = (target_x + side * (8.0 + (roll % 9) as f32)).clamp(-72.0, 72.0);
            let z = target_z + 9.0 + ((roll >> 8) % 18) as f32 + spawn_ahead;
            if !self.wall(x, z) && self.surface(x, z) < 1.3 {
                zombies.push(Zombie::new(x, z, self.surface(x, z)));
            }
            self.spawn_timer = if zombies.is_empty() { 1.0 } else { 3.6 };
        }

        for zombie in &mut zombies {
            let goal_x = if self.aboard { 1.85 * zombie.x.signum() } else { target_x };
            let x = goal_x - zombie.x;
            let z = target_z - zombie.z;
            let distance = x.hypot(z);
            zombie.attack -= dt;
            let target_floor = if self.aboard { DECK } else { self.y };
            if distance < 1.25 && (target_floor - zombie.y).abs() < 1.55 && zombie.attack <= 0.0 {
                self.health = (self.health - 12.0).max(0.0);
                self.hurt_flash = 0.24;
                zombie.attack = 1.15;
            }
            if distance <= 0.8 { continue; }
            let heading = x.atan2(z);
            let stride = (2.5 * dt).min(distance);
            for offset in [0.0, 0.65, -0.65, 1.24, -1.24, 1.65, -1.65] {
                let yaw = heading + offset;
                let next_x = zombie.x + yaw.sin() * stride;
                let next_z = zombie.z + yaw.cos() * stride;
                let floor = self.surface(next_x, next_z);
                if floor <= zombie.y + 0.30 && !self.wall(next_x, next_z) {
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

    pub fn sheltered(&self) -> bool {
        self.aboard
            || (self.y >= DECK - 0.05 && self.x.abs() < 1.12 && (-3.15..-0.8).contains(&(self.z - self.train)))
            || self.houses_near(self.z, 3.0).any(|site| {
                site.kind() == SiteKind::House && self.y < 2.0 && (self.x - site.x).abs() < 2.85
            })
    }

    pub fn work(&mut self, dt: f32, held: bool) {
        if let Some(Action::Salvage(site)) = self.action().filter(|_| held) {
            if self.salvage_site != Some(site.id) {
                self.salvage_site = Some(site.id);
                self.salvage_progress = 0.0;
            }
            self.salvage_progress += dt / 2.4;
            if self.salvage_progress >= 1.0 {
                self.collect(site);
                self.salvage_progress = 0.0;
                self.salvage_site = None;
            }
        } else {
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

    pub fn update(&mut self, dt: f32, forward: f32, strafe: f32) {
        if self.dead() { return; }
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
            self.health = (self.health + 1.5 * dt).min(100.0);
        }
        if self.aboard {
            if forward > 0.0 && self.fuel > 0.0 {
                self.speed = (self.speed + 14.0 * dt).min(24.0);
            } else {
                let deceleration = if forward < 0.0 { 38.0 } else { 6.0 };
                self.speed = (self.speed - deceleration * dt).max(0.0);
            }
            self.fuel = (self.fuel - self.speed * dt * 0.115).max(0.0);
            self.train += self.speed * dt;
        } else {
            self.walk(dt, forward, strafe);
        }
        self.update_zombies(dt);

        // Keep local coordinates precise even after a long trip.
        let anchor = if self.aboard { self.train } else { self.z };
        if anchor.abs() >= REBASE as f32 {
            let shift = if anchor.is_sign_positive() { REBASE } else { -REBASE };
            self.origin += shift;
            self.train -= shift as f32;
            self.z -= shift as f32;
            for zombie in &mut self.zombies { zombie.z -= shift as f32; }
        }
    }

    pub fn wagon_centers(&self, center: f32, radius: f32) -> impl Iterator<Item = f32> + '_ {
        let start = ((self.train - FIRST_WAGON - center - radius) / WAGON_SPACING).ceil().max(0.0) as u32;
        let end = ((self.train - FIRST_WAGON - center + radius) / WAGON_SPACING).floor() as i64;
        (start..self.wagons.min((end + 1).max(0) as u32))
            .map(|index| self.train - FIRST_WAGON - index as f32 * WAGON_SPACING)
    }

    fn surface(&self, x: f32, z: f32) -> f32 {
        let offset = z - self.train;
        if x.abs() < 0.7 {
            for (start, end, height) in STEPS {
                if (start..end).contains(&offset) { return height; }
            }
        }
        if x.abs() < 1.48 && (-4.46..4.25).contains(&offset) {
            return if offset > -0.6 { 3.1 } else { DECK };
        }
        if x.abs() < 1.42 && self.wagon_centers(z, WAGON_LENGTH * 0.5).next().is_some() {
            return DECK;
        }
        crate::terrain::height(self.origin, x, z)
    }

    fn window(&self, x: f32, y: f32, z: f32) -> bool {
        (1.08..2.14).contains(&y) && self.houses_near(z, 3.65).any(|house| {
            let outer_wall = (z - house.z).abs();
            house.kind() == SiteKind::House && (2.85..3.65).contains(&outer_wall)
                && (x - house.x).abs() < 0.82
        })
    }

    fn wall(&self, x: f32, z: f32) -> bool {
        let cab_z = z - self.train;
        let cabin = (-3.46..-0.60).contains(&cab_z) && x.abs() < 1.37
            && (x.abs() > 1.13 || cab_z > -0.83 || (cab_z < -3.19 && x.abs() > 0.54));
        let bench = (x - BENCH_X).abs() < 0.34 && (cab_z - BENCH_Z).abs() < 0.40;
        cabin || bench || self.houses_near(z, 3.65).any(|house| {
            let (dx, dz) = (x - house.x, (z - house.z).abs());
            match house.kind() {
                SiteKind::House => (dx.abs() < 3.65 && (dz > 2.85 || dx.abs() > 2.85)
                    && !(dz < 0.95 && dx * house.x < 0.0))
                    || (dx.abs() < 2.95 && dz < 2.95 && house.furniture().into_iter()
                        .any(|(cx, cz, w, d)| (x - cx).abs() < w && (z - cz).abs() < d)),
                SiteKind::Wreck => dx.abs() < 1.53 && dz < 3.5,
                SiteKind::WaterTower => dx.abs() < 0.68 && dz < 0.85,
            }
        })
    }

    fn walk(&mut self, dt: f32, forward: f32, strafe: f32) {
        let riding = self.mounted.is_some();
        let stride = if riding { 15.0 } else { 6.5 };
        let stride = if self.sheltered() { stride } else { stride * (1.0 - self.storm() * 0.25) };
        let scale = stride * dt / forward.hypot(strafe).max(1.0);
        let (sin, cos) = self.yaw.sin_cos();
        let x = (self.x + (forward * sin + strafe * cos) * scale).clamp(-75.0, 75.0);
        let z = (self.z + (forward * cos - strafe * sin) * scale).max((-self.origin - 40) as f32);
        let step = if self.grounded { if riding { 0.24 } else { 0.31 } } else { 0.0 };
        let can_move = |x, z| !self.wall(x, z) && self.surface(x, z) <= self.y + step + 0.001;
        let x = if can_move(x, self.z) { x } else { self.x };
        let z = if can_move(x, z) { z } else { self.z };
        if riding {
            let distance = (x - self.x).hypot(z - self.z);
            self.hoof_phase = (self.hoof_phase + distance * 3.3).rem_euclid(TAU);
            self.horse_stride = if distance > 0.001 { self.hoof_phase.sin() * 0.26 } else { 0.0 };
        }
        self.x = x;
        self.z = z;
        let floor = self.surface(x, z);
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
        self.mounted.is_none() && self.x.abs() < 2.5
            && (-7.5..-3.5).contains(&(self.z - self.train))
    }

    pub fn near_train(&self) -> bool {
        self.x.abs() < 5.5 && (self.z - self.train).abs() < 8.0
    }

    pub fn horses_near(&self, center: f32, radius: f32) -> impl Iterator<Item = Horse> + '_ {
        let wild = self.houses_near(center - 6.0, radius).filter(|house| {
            house.id % 3 == 0 && !self.parked_horses.contains_key(&house.id) && self.mounted != Some(house.id)
        }).map(|house| Horse { id: house.id, x: house.x * 1.43, z: house.z + 6.0 });
        let parked = self.parked_horses.iter().filter_map(move |(&id, &(x, absolute_z))| {
            let z = (absolute_z - self.origin as f64) as f32;
            ((z - center).abs() <= radius && self.mounted != Some(id)).then_some(Horse { id, x, z })
        });
        wild.chain(parked)
    }

    pub fn action(&self) -> Option<Action> {
        if self.aboard || self.dead() { return None; }
        if self.mounted.is_some() { return Some(Action::Dismount); }
        if self.y >= DECK - 0.05 && self.x.abs() < 1.04
            && (-3.14..-0.86).contains(&(self.z - self.train))
        {
            if (self.x - BENCH_X).hypot(self.z - self.train - BENCH_Z) < 0.67 {
                return Some(Action::Craft);
            }
            return Some(Action::Drive);
        }
        if let Some(site) = self.nearby_loot() {
            return Some(if site.kind() == SiteKind::Wreck { Action::Salvage(site) } else { Action::Loot(site) });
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
        self.cans += loot.cans;
        self.wood += loot.wood;
        self.metal += loot.metal;
        self.food += loot.food;
        self.water += loot.water;
        let ammo = match house.kind() {
            SiteKind::House => 3 + (mix_seed(self.loot_seed ^ house.id as u64) % 5) as u32,
            SiteKind::Wreck => (mix_seed(self.loot_seed ^ house.id as u64) % 4) as u32,
            SiteKind::WaterTower => 0,
        };
        self.ammo += ammo;
        let found: Vec<_> = [
            ("Топливо", loot.cans), ("Доски", loot.wood), ("Металл", loot.metal),
            ("Еда", loot.food), ("Вода", loot.water), ("Патроны", ammo),
        ].into_iter().filter(|&(_, count)| count > 0)
            .map(|(name, count)| format!("{name} ×{count}")).collect();
        self.message(found.join("  ·  "));
    }

    pub fn interact(&mut self) {
        if self.dead() { return; }
        if self.aboard {
            let side = self.houses_near(self.train, 30.0)
                .min_by(|a, b| (a.z - self.train).abs().total_cmp(&(b.z - self.train).abs()))
                .map_or_else(|| if self.yaw.sin() < -0.2 { -1.0 } else { 1.0 },
                    |house| house.x.signum());
            if self.speed > 0.1 { self.message("Поезд остановлен аварийным тормозом."); }
            self.speed = 0.0;
            self.aboard = false;
            self.x = side * 2.6;
            self.z = self.train;
            self.y = DECK;
            self.vertical_speed = 0.0;
            self.grounded = false;
            self.pitch = -0.06;
            return;
        }

        match self.action() {
            Some(Action::Drive) => {
                self.aboard = true;
                self.pitch = -0.16;
                if self.cans > 0 {
                    self.fuel += self.cans as f32 * FUEL_PER_CAN;
                    self.cans = 0;
                    self.message("Топливо перелито в бак.");
                }
            }
            Some(Action::Craft) => {
                if self.wood < WAGON_WOOD || self.metal < WAGON_METAL {
                    self.message("Для вагона нужны 4 доски и 6 металлолома.");
                } else {
                    self.wood -= WAGON_WOOD;
                    self.metal -= WAGON_METAL;
                    self.wagons += 1;
                    self.message("Грузовая платформа прицеплена к поезду.");
                }
            }
            Some(Action::Loot(site)) => self.collect(site),
            Some(Action::Salvage(_)) => {},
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
        for _ in 0..800 {
            let remaining = distance - (game.x - start_x).hypot(game.z - start_z);
            if remaining <= 0.002 { return; }
            game.update((remaining / 6.5).clamp(0.001, 0.01), 1.0, 0.0);
        }
        panic!("walking path blocked from ({start_x}, {start_z}) at ({}, {})", game.x, game.z);
    }

    fn walk_into_cab(game: &mut Game) {
        walk_to_z(game, game.train - 6.25);
        walk_to_x(game, 0.0);
        walk_to_z(game, game.train - 2.45);
        assert!(game.y >= DECK - 0.001);
        assert!(matches!(game.action(), Some(Action::Drive)));
    }

    #[test]
    fn zombies_arrive_at_night_damage_a_stopped_player_and_leave_at_dawn() {
        let mut game = Game::with_seed(11);
        game.update(0.01, 0.0, 0.0);
        assert!(game.zombies.is_empty());
        game.day_clock = NIGHT_START;
        game.update(0.01, 0.0, 0.0);
        assert!(!game.zombies.is_empty());

        game.zombies.clear();
        game.zombies.push(Zombie::new(1.86, game.train + 0.9, 0.0));
        for _ in 0..30 { game.update(0.01, 0.0, 0.0); }
        assert!(game.health < 90.0);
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
            for _ in 0..3000 {
                let remaining = distance - (game.origin as f32 + game.train);
                if remaining <= 0.3 { break; }
                let input = if remaining <= game.speed * game.speed / 76.0 { -1.0 } else { 1.0 };
                game.update(0.01, input, 0.0);
            }
            assert!((distance - (game.origin as f32 + game.train)).abs() < 2.0);
            game.interact();
            assert!(!game.aboard);
            assert_eq!(game.speed, 0.0);
            let (supply_x, supply_z) = game.house(id).supplies();
            walk_to_z(&mut game, supply_z);
            walk_to_x(&mut game, supply_x);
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

            walk_to_x(&mut game, stop.x.signum() * 2.6);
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
        game.wood = WAGON_WOOD;
        game.metal = WAGON_METAL;
        game.interact();
        game.interact();
        assert_eq!(game.wagons, 0);
        walk_into_cab(&mut game);
        walk_to_x(&mut game, -0.37);
        assert!(matches!(game.action(), Some(Action::Craft)));
        game.interact();
        game.interact();
        assert_eq!(game.wagons, 1);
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
