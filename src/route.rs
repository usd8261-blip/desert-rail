pub const FORK_LENGTH: f32 = 252.0;
const FIRST_FORK: i64 = 225;
const FORK_SPACING: i64 = 760;
const CONVERGENCE: f32 = 51.0;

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
    pub fn from_position(origin: i64, z: f32) -> Self {
        let id = (origin + z.floor() as i64 - FIRST_FORK).div_euclid(FORK_SPACING).max(0);
        Self::new(origin, id)
    }

    pub fn new(origin: i64, id: i64) -> Self {
        Self { id, start: (FIRST_FORK + id * FORK_SPACING - origin) as f32 }
    }

    pub fn track_x(self, z: f32, route: Route) -> f32 {
        let t = ((z - self.start).min(self.start + FORK_LENGTH - z) / CONVERGENCE).clamp(0.0, 1.0);
        let offset = match route { Route::Water => -8.0, Route::Depot => 12.0 };
        offset * t * t * (3.0 - 2.0 * t)
    }

    pub fn station(self) -> Station {
        Station { id: self.id, x: 23.5, z: self.start + 179.0 }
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