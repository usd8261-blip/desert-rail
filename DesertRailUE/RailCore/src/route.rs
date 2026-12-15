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

    pub fn mountain_width(self, z: f32) -> f32 {
        let ridge = (1.0 - ((z - self.start - 58.0) / 58.0).abs()).max(0.0);
        10.0 + 14.0 * ridge
    }

    pub fn mountain_height(self, x: f32, z: f32) -> f32 {
        let ridge = (1.0 - ((z - self.start - 58.0) / 58.0).abs()).max(0.0);
        let slope = ((self.mountain_width(z) - x.abs()) / (self.mountain_width(z) - 5.35)).clamp(0.0, 1.0);
        let rock = (0.73 * x + 0.28 * z - 0.28 * self.start).sin();
        slope * (9.3 + ridge * (15.0 + 3.2 * rock) + 0.9 * (0.83 * x).cos())
    }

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
        let winter=2140+2280*(origin+z.floor() as i64-1000).div_euclid(2280).max(0);
        let center=(winter-origin) as f32;
        if (center-z).abs()<=radius{return Some(Self{z:center});}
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
pub enum Route { Water, Depot, Straight, Story }

impl Route {
    pub fn label(self) -> &'static str {
        match self { Self::Water => "Водонапорная башня", Self::Depot => "Промышленная станция",
            Self::Straight => "Основной путь", Self::Story => "Северная" }
    }
}

#[derive(Clone, Copy)]
pub struct Fork { pub id: i64, pub start: f32, pub story: bool }

impl Fork {
    pub fn enabled(self, dense_through: i64) -> bool {
        self.story || self.id <= dense_through || self.id % JUNCTION_INTERVAL == 0
    }
    pub fn from_position(origin: i64, z: f32) -> Self {
        let id = (origin + z.floor() as i64 - FIRST_FORK).div_euclid(FORK_SPACING).max(0);
        Self::new(origin, id)
    }

    pub fn new(origin: i64, id: i64) -> Self {
        Self { id, start: (FIRST_FORK + id * FORK_SPACING - origin) as f32, story: false }
    }

    pub fn track_x(self, z: f32, route: Route) -> f32 {
        let route = if self.story && route == Route::Depot { Route::Water } else { route };
        let distance = z - self.start;
        let ease = |start: f32, end: f32| {
            let t = ((distance - start) / (end - start)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        match route {
            Route::Water => -(31.0 * ease(0.0, 95.0) + 17.0 * ease(32.0, 225.0))
                * (1.0 - ease(260.0, FORK_LENGTH)),
            Route::Depot | Route::Story => (43.0 * ease(0.0, 114.0) + 23.0 * ease(52.0, 242.0))
                * (1.0 - ease(312.0, FORK_LENGTH)),
            Route::Straight => 0.0,
        }
    }

    pub fn station(self) -> Station {
        let z = self.start + 179.0;
        Station { id: self.id, x: self.track_x(z, Route::Depot) + if self.story { -11.5 } else { 11.5 }, z }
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
pub enum Wagon { Flatbed, Water, Workshop, Spotlight, Shelter, Cargo, Greenhouse, Power }

impl Wagon {
    pub fn entry(self) -> (f32, f32) {
        match self {
            Self::Shelter => (0.0, crate::game::SHELTER_ENTRY),
            Self::Cargo => (0.0, 0.62),
            _ => (2.98, 0.45),
        }
    }
    pub const ALL: [Self; 8] = [Self::Flatbed, Self::Water, Self::Workshop, Self::Spotlight, Self::Shelter, Self::Cargo, Self::Greenhouse,Self::Power];

    pub fn code(self) -> u8 { Self::ALL.iter().position(|&wagon| wagon == self).unwrap() as u8 }

    pub fn recipe(self) -> (u32, u32) {
        match self {
            Self::Flatbed => (4, 6), Self::Water => (5, 8),
            Self::Workshop => (7, 9), Self::Spotlight => (4, 10),
            Self::Shelter => (8, 8), Self::Cargo => (9, 7), Self::Greenhouse => (7, 6),Self::Power=>(6,12),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Flatbed => "Платформа", Self::Water => "Цистерна",
            Self::Workshop => "Мастерская", Self::Spotlight => "Прожектор",
            Self::Shelter => "Крытый вагон", Self::Cargo => "Складской вагон", Self::Greenhouse => "Теплица",Self::Power=>"Энергоблок",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Flatbed => "Открытая площадка",
            Self::Water => "Запас воды из башен",
            Self::Workshop => "Ремонт за металлолом",
            Self::Spotlight => "Свет вокруг поезда",
            Self::Shelter => "Стены и крыша от бури",
            Self::Cargo => "До 40 досок и 40 металла", Self::Greenhouse => "Вода → 3 еды",Self::Power=>"Генератор и АКБ",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Furniture { Table, Cupboard, Chair, Chest }

impl Furniture {
    pub const ALL: [Self; 4] = [Self::Table, Self::Cupboard, Self::Chair, Self::Chest];

    pub fn code(self) -> u8 { self as u8 }

    pub fn label(self) -> &'static str {
        match self { Self::Table => "Стол", Self::Cupboard => "Шкаф", Self::Chair => "Стул", Self::Chest => "Сундук" }
    }

    pub fn recipe(self) -> (u32, u32) {
        match self { Self::Table => (3, 1), Self::Cupboard => (5, 2), Self::Chair => (2, 0), Self::Chest => (3, 2) }
    }

    pub fn half_size(self) -> [f32; 3] {
        match self {
            Self::Table => [0.53, 0.435, 0.42],
            Self::Cupboard => [0.40, 0.99, 0.57],
            Self::Chair => [0.25, 0.47, 0.25],
            Self::Chest => [0.28, 0.24, 0.34],
        }
    }

    pub fn default_pose(self) -> FurniturePose {
        let (x, z) = match self {
            Self::Table => (-0.62, 1.85),
            Self::Cupboard => (-0.73, -1.80),
            Self::Chair => (0.72, 1.50),
            Self::Chest => (-0.67, -0.74),
        };
        FurniturePose { center: [x, crate::game::DECK + self.half_size()[1], z], rotation: [0.0; 3] }
    }
}

#[derive(Clone, Copy)]
pub struct FurniturePose {
    pub center: [f32; 3],
    pub rotation: [f32; 3],
}

impl FurniturePose {
    pub fn axes(self) -> [[f32; 3]; 3] {
        let [x, y, z] = self.rotation;
        let (sx, cx) = x.sin_cos();
        let (sy, cy) = y.sin_cos();
        let (sz, cz) = z.sin_cos();
        [[cy * cz, cy * sz, -sy],
         [sx * sy * cz - cx * sz, sx * sy * sz + cx * cz, sx * cy],
         [cx * sy * cz + sx * sz, cx * sy * sz - sx * cz, cx * cy]]
    }

    pub fn extent(self, furniture: Furniture) -> [f32; 3] {
        let axes = self.axes();
        let half = furniture.half_size();
        std::array::from_fn(|axis| (0..3).map(|i| axes[i][axis].abs() * half[i]).sum())
    }
}
