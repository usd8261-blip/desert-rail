pub const FORK_LENGTH: f32 = 520.0;
const FIRST_FORK: i64 = 225;
const FORK_SPACING: i64 = 760;
const JUNCTION_INTERVAL: i64 = 3;

#[derive(Clone, Copy)]
pub struct Tunnel { pub id: i64, pub start: f32 }

impl Tunnel {
    const FIRST: i64 = FIRST_FORK + 568;
    const SPACING: i64 = FORK_SPACING * JUNCTION_INTERVAL;
    pub const LENGTH: f32 = 156.0;
    pub const HALF_WIDTH: f32 = 4.65;

    pub fn near(origin: i64, z: f32, radius: f32) -> Option<Self> {
        let id = (origin + (z + radius).floor() as i64 - Self::FIRST).div_euclid(Self::SPACING);
        let start = (Self::FIRST + id * Self::SPACING - origin) as f32;
        (id >= 0 && start + Self::LENGTH >= z - radius).then_some(Self { id, start })
    }

    pub fn end(self) -> f32 { self.start + Self::LENGTH }
    pub fn blockage(self) -> f32 { self.start + 96.0 }

    pub fn contains(self, x: f32, z: f32) -> bool {
        (self.start..self.end()).contains(&z) && x.abs() < Self::HALF_WIDTH
    }
}

#[derive(Clone, Copy)]
pub struct Lake { pub z: f32 }

impl Lake {
    pub const X: f32 = -22.0;
    pub const WIDTH: f32 = 13.0;
    pub const LENGTH: f32 = 12.0;

    pub fn near(origin: i64, z: f32, radius: f32) -> Option<Self> {
        let first = Tunnel::FIRST + 174;
        let id = (origin + (z + radius).floor() as i64 - first).div_euclid(Tunnel::SPACING);
        let center = (first + id * Tunnel::SPACING - origin) as f32;
        (id >= 0 && (center - z).abs() <= radius).then_some(Self { z: center })
    }

    pub fn depth(self, x: f32, z: f32) -> f32 {
        ((x - Self::X) / Self::WIDTH).hypot((z - self.z) / Self::LENGTH)
    }
}


#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Route { Water, Depot }

impl Route {
    pub fn label(self) -> &'static str {
        match self { Self::Water => "Водонапорная башня", Self::Depot => "Промышленная станция" }
    }
}

#[derive(Clone, Copy)]
pub struct Fork { pub id: i64, pub start: f32 }

impl Fork {
    pub fn enabled(self, dense_through: i64) -> bool {
        self.id <= dense_through || self.id % JUNCTION_INTERVAL == 0
    }
    pub fn from_position(origin: i64, z: f32) -> Self {
        let id = (origin + z.floor() as i64 - FIRST_FORK).div_euclid(FORK_SPACING).max(0);
        Self::new(origin, id)
    }

    pub fn new(origin: i64, id: i64) -> Self {
        Self { id, start: (FIRST_FORK + id * FORK_SPACING - origin) as f32 }
    }

    pub fn track_x(self, z: f32, route: Route) -> f32 {
        let distance = z - self.start;
        let ease = |start: f32, end: f32| {
            let t = ((distance - start) / (end - start)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        match route {
            Route::Water => -(31.0 * ease(0.0, 95.0) + 17.0 * ease(32.0, 225.0))
                * (1.0 - ease(260.0, FORK_LENGTH)),
            Route::Depot => (43.0 * ease(0.0, 114.0) + 23.0 * ease(52.0, 242.0))
                * (1.0 - ease(312.0, FORK_LENGTH)),
        }
    }

    pub fn station(self) -> Station {
        let z = self.start + 179.0;
        Station { id: self.id, x: self.track_x(z, Route::Depot) + 11.5, z }
    }
}

#[derive(Clone, Copy)]
pub struct Station { pub id: i64, pub x: f32, pub z: f32 }

impl Station {
    pub const WIDTH: f32 = 9.0;
    pub const LENGTH: f32 = 11.0;

    pub fn generator(self) -> (f32, f32) {
        (self.x - Self::WIDTH * 0.5 - 1.6, self.z + 3.7)
    }

    pub fn contains(self, x: f32, z: f32) -> bool {
        (x - self.x).abs() < Self::WIDTH * 0.5 - 0.2 && (z - self.z).abs() < Self::LENGTH * 0.5 - 0.2
    }

    pub fn wall(self, x: f32, z: f32, open: bool) -> bool {
        let dx = x - self.x;
        let dz = (z - self.z).abs();
        let hx = Self::WIDTH * 0.5;
        let hz = Self::LENGTH * 0.5;
        dx.abs() < hx + 0.2 && dz < hz + 0.2 && (dx.abs() > hx - 0.28 || dz > hz - 0.28)
            && !(open && dx < 0.0 && dz < 1.15)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wagon { Flatbed, Water, Workshop, Spotlight, Shelter, Cargo }

impl Wagon {
    pub const ALL: [Self; 6] = [Self::Flatbed, Self::Water, Self::Workshop, Self::Spotlight, Self::Shelter, Self::Cargo];

    pub fn code(self) -> u8 { Self::ALL.iter().position(|&wagon| wagon == self).unwrap() as u8 }

    pub fn recipe(self) -> (u32, u32) {
        match self {
            Self::Flatbed => (4, 6), Self::Water => (5, 8),
            Self::Workshop => (7, 9), Self::Spotlight => (4, 10),
            Self::Shelter => (8, 8), Self::Cargo => (9, 7),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Flatbed => "Платформа", Self::Water => "Цистерна",
            Self::Workshop => "Мастерская", Self::Spotlight => "Прожектор",
            Self::Shelter => "Крытый вагон", Self::Cargo => "Складской вагон",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Flatbed => "Открытая площадка",
            Self::Water => "Запас воды из башен",
            Self::Workshop => "Ремонт за металлолом",
            Self::Spotlight => "Свет вокруг поезда",
            Self::Shelter => "Стены и крыша от бури",
            Self::Cargo => "До 40 досок и 40 металла",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Furniture { Table, Cupboard }

impl Furniture {
    pub const ALL: [Self; 2] = [Self::Table, Self::Cupboard];

    pub fn code(self) -> u8 { if self == Self::Table { 0 } else { 1 } }

    pub fn label(self) -> &'static str {
        match self { Self::Table => "Стол", Self::Cupboard => "Шкаф" }
    }

    pub fn recipe(self) -> (u32, u32) {
        match self { Self::Table => (3, 1), Self::Cupboard => (5, 2) }
    }
}
