pub const DUNE_COLUMNS: i32 = 12;
pub const DUNE_ROWS: i32 = 10;

pub struct Dune {
    pub x: f32,
    pub z: f32,
    peak: f32,
}

impl Dune {
    pub fn overlaps_village(&self, village: Option<(f32, f32)>) -> bool {
        village.is_some_and(|(x, z)| (self.x - x).abs() < 36.0 && (self.z - z).abs() < 38.0)
    }
    pub fn new(origin: i64, dense_through: i64, segment: i32, side: f32) -> Self {
        let seed = (origin / 20 + i64::from(segment)).rem_euclid(65_536) as f32;
        let z = segment as f32 * 20.0 + (seed * 1.74 + side).sin() * 8.0;
        use crate::route::{Fork, Route};
        let fork = Fork::from_position(origin, z);
        let route = if side < 0.0 { Route::Water } else { Route::Depot };
        let station = fork.station();
        // Keep the entire footprint of each dune outside the branch and its trackside buildings.
        let rail_clearance = [z-18.0, z, z+18.0].into_iter()
            .map(|at| {
                let fork = Fork::from_position(origin, at);
                if fork.enabled(dense_through) { fork.track_x(at, route).abs() } else { 0.0 }
            })
            .fold(0.0, f32::max);
        let setback = if side > 0.0 && fork.enabled(dense_through) { (1.0 - (z - station.z).abs() / 44.0).max(0.0) * 17.0 } else { 0.0 };
        let distance = 44.0 + (seed * 3.78).cos() * 12.0 + setback + rail_clearance;
        let lake_bank = side < 0.0 && crate::route::Lake::near(origin, z, 35.0).is_some();
        Self {
            x: side * if lake_bank { distance.max(56.0) } else { distance },
            z,
            peak: 5.3 + (seed * 2.56 + side).sin() * 3.7,
        }
    }

    pub fn vertex(&self, column: i32, row: i32) -> [f32; 3] {
        let u = 2.0 * column as f32 / DUNE_COLUMNS as f32 - 1.0;
        let v = 2.0 * row as f32 / DUNE_ROWS as f32 - 1.0;
        let y = self.peak * (1.0 - u * u).max(0.0).powf(1.7)
            * (1.0 - v * v).max(0.0).powf(1.5);
        [self.x + 15.0 * u + 3.0 * v, y, self.z + 15.0 * v + 3.0 * u]
    }

    fn height(&self, x: f32, z: f32) -> f32 {
        let dx = x - self.x;
        let dz = z - self.z;
        let u = (15.0 * dx - 3.0 * dz) / 216.0;
        let v = (15.0 * dz - 3.0 * dx) / 216.0;
        if u.abs() >= 1.0 || v.abs() >= 1.0 { return 0.0; }
        let column = (u + 1.0) * 0.5 * DUNE_COLUMNS as f32;
        let row = (v + 1.0) * 0.5 * DUNE_ROWS as f32;
        let i = (column as i32).min(DUNE_COLUMNS - 1);
        let j = (row as i32).min(DUNE_ROWS - 1);
        let s = column - i as f32;
        let t = row - j as f32;
        let b = self.vertex(i, j + 1)[1];
        let d = self.vertex(i + 1, j)[1];
        if s + t <= 1.0 {
            self.vertex(i, j)[1] * (1.0 - s - t) + b * t + d * s
        } else {
            self.vertex(i + 1, j + 1)[1] * (s + t - 1.0) + b * (1.0 - s) + d * (1.0 - t)
        }
    }
}

pub fn height(origin: i64, dense_through: i64, village: Option<(f32, f32)>, x: f32, z: f32) -> f32 {
    let rock = if x.abs() >= crate::route::Tunnel::HALF_WIDTH * 1.14 {
        crate::route::Tunnel::near(origin, z, 0.0).map_or(0.0, |tunnel| tunnel.mountain_height(x, z))
    } else { 0.0 };
    if x.abs() <= 14.0 { return rock; }
    let segment = (z / 20.0).floor() as i32;
    (segment - 1..=segment + 2).map(|i| Dune::new(origin, dense_through, i, x.signum()))
        .filter(|dune| !dune.overlaps_village(village))
        .map(|dune| dune.height(x, z))
        .fold(rock, f32::max)
}
